//! Added by AnviLLM: quicker dots for IQ2_XS and IQ3_S rows on AVX2, and one that serves both tokens of a guessed
//! step at once. Unpacking a row costs more than multiplying it, so the second token is nearly free.
//! Integer sums in the same order as `avx2::dotn_iq2xs` and `dotn_iq3s`: the same bits.

use super::{Q8K, SIGNS};
use crate::quant::GgmlType;
use crate::quant::tables::{IQ2XS_GRID, IQ3S_GRID};
use std::arch::x86_64::*;

type Dot<const N: usize> = fn(&[u8], [&[Q8K]; N]) -> [f32; N];

/// The dots for one token and for two.
#[derive(Clone, Copy)]
pub struct Fast(Dot<1>, Dot<2>);

impl Fast {
    /// For a type whose usual dot, `now`, is the AVX2 one. Not with an override or on AVX-512.
    pub fn of(ty: GgmlType, now: fn(&[u8], &[Q8K]) -> f32) -> Option<Fast> {
        match ty {
            GgmlType::IQ2XS if super::uses_avx2_dot(now, super::avx2::dot_iq2xs) => Some(Fast(iq2xs, iq2xs)),
            GgmlType::IQ3S if super::uses_avx2_dot(now, super::avx2::dot_iq3s) => Some(Fast(iq3s, iq3s)),
            _ => None,
        }
    }

    /// Row `w` for the tokens `x(0..o.len())`. False for more than two tokens: then nothing is done.
    #[inline(always)]
    pub fn row<'a>(self, w: &[u8], x: impl Fn(usize) -> &'a [Q8K], o: &mut [f32], scale: f32) -> bool {
        match o {
            [a] => { let [v] = self.0(w, [x(0)]); *a = v * scale; }
            [a, b] => { let [v, u] = self.1(w, [x(0), x(1)]); (*a, *b) = (v * scale, u * scale); }
            _ => return false,
        }
        true
    }
}

#[inline(always)]
unsafe fn scale(b: &[u8], d: f32) -> __m256 { unsafe {
    _mm256_mul_ps(_mm256_cvtph_ps(_mm_set1_epi16(i16::from_le_bytes([b[0], b[1]]))), _mm256_set1_ps(d))
} }

#[inline(always)]
unsafe fn sum(v: __m256) -> f32 { unsafe {
    let s = _mm_add_ps(_mm256_castps256_ps128(v), _mm256_extractf128_ps::<1>(v));
    let s = _mm_add_ps(s, _mm_movehl_ps(s, s));
    _mm_cvtss_f32(_mm_add_ss(s, _mm_movehdup_ps(s)))
} }

/// Picks 16-bit number `ib` of each half, eight times.
static WORD: [[u8; 32]; 8] = {
    let mut t = [[0; 32]; 8];
    let mut i = 0;
    while i < 8 { let mut j = 0; while j < 32 { t[i][j] = (2 * i + j % 2) as u8; j += 1; } i += 1; }
    t
};

fn iq2xs<const N: usize>(row: &[u8], xq: [&[Q8K]; N]) -> [f32; N] {
    let blocks = row.len() / 74;
    assert!(xq.iter().all(|x| x.len() >= blocks));
    unsafe {
        let mut acc = [_mm256_setzero_ps(); N];
        for i in 0..blocks {
            let b = row.as_ptr().add(74 * i);
            // The scales 2 s + 1: those of the first 16 weights of each part in the low half, the others in the high.
            let s = _mm_loadl_epi64(b.add(66).cast());
            let nib = _mm_set1_epi8(15);
            let s = _mm256_set_m128i(_mm_cvtepu8_epi16(_mm_and_si128(_mm_srli_epi16::<4>(s), nib)), _mm_cvtepu8_epi16(_mm_and_si128(s, nib)));
            let scales = _mm256_or_si256(_mm256_slli_epi16::<1>(s), _mm256_set1_epi16(1));
            let mut sums = [_mm256_setzero_si256(); N];
            for ib in 0..8 {
                let v = b.add(2 + 8 * ib).cast::<u64>().read_unaligned() as usize;
                let g = |at: usize| IQ2XS_GRID.as_ptr().add(at & 511).cast::<i64>();
                let sg = |at: usize| SIGNS.as_ptr().add(at & 127).cast::<i64>();
                let two = |lo: *const i64, hi: *const i64| _mm_castpd_si128(_mm_loadh_pd(_mm_castsi128_pd(_mm_loadl_epi64(lo.cast())), hi.cast()));
                let grid = _mm256_set_m128i(two(g(v >> 32), g(v >> 48)), two(g(v), g(v >> 16)));
                let signs = _mm256_set_m128i(two(sg(v >> 41), sg(v >> 57)), two(sg(v >> 9), sg(v >> 25)));
                let ls = _mm256_shuffle_epi8(scales, _mm256_loadu_si256(WORD[ib].as_ptr().cast()));
                for k in 0..N {
                    let x = _mm256_loadu_si256(xq[k].get_unchecked(i).qs.as_ptr().add(32 * ib).cast());
                    let dot = _mm256_maddubs_epi16(grid, _mm256_sign_epi8(x, signs));
                    sums[k] = _mm256_add_epi32(sums[k], _mm256_madd_epi16(dot, ls));
                }
            }
            let head = std::slice::from_raw_parts(b, 2);
            for k in 0..N { acc[k] = _mm256_fmadd_ps(scale(head, xq[k][i].d), _mm256_cvtepi32_ps(sums[k]), acc[k]); }
        }
        acc.map(|a| 0.125 * sum(a))
    }
}

fn iq3s<const N: usize>(row: &[u8], xq: [&[Q8K]; N]) -> [f32; N] {
    let blocks = row.len() / 110;
    assert!(xq.iter().all(|x| x.len() >= blocks));
    unsafe {
        // Byte k of a lane picks sign byte k / 8, then bit k % 8.
        let m1 = _mm256_set_epi64x(0x0303030303030303, 0x0202020202020202, 0x0101010101010101, 0);
        let m2 = _mm256_set1_epi64x(0x8040201008040201u64 as i64);
        let bits = _mm_setr_epi16(1, 2, 4, 8, 16, 32, 64, 128);
        let mut acc = [_mm256_setzero_ps(); N];
        for i in 0..blocks {
            let b = row.as_ptr().add(110 * i);
            let mut sums = [_mm256_setzero_si256(); N];
            for ib in 0..8 {
                let lo = _mm_cvtepu8_epi16(_mm_loadl_epi64(b.add(2 + 8 * ib).cast()));
                let hi = _mm_and_si128(_mm_set1_epi16(*b.add(66 + ib) as i16), bits);
                let at = _mm_or_si128(lo, _mm_and_si128(_mm_cmpeq_epi16(hi, bits), _mm_set1_epi16(256)));
                let (p, q) = (_mm_cvtsi128_si64(at) as u64 as usize, _mm_extract_epi64::<1>(at) as u64 as usize);
                let g = |at: usize| IQ3S_GRID.as_ptr().add(at & 511).cast::<i32>().read_unaligned();
                let four = |v: usize| _mm_insert_epi32::<3>(_mm_insert_epi32::<2>(_mm_insert_epi32::<1>(
                    _mm_cvtsi32_si128(g(v)), g(v >> 16)), g(v >> 32)), g(v >> 48));
                let grid = _mm256_set_m128i(four(q), four(p));
                let sb = b.add(74 + 4 * ib).cast::<i32>().read_unaligned();
                let s = _mm256_cmpeq_epi8(_mm256_and_si256(_mm256_shuffle_epi8(_mm256_set1_epi32(sb), m1), m2), m2);
                let ls = _mm256_set1_epi16(2 * (*b.add(106 + ib / 2) >> (4 * (ib % 2)) & 0xF) as i16 + 1);
                for k in 0..N {
                    let x = _mm256_loadu_si256(xq[k].get_unchecked(i).qs.as_ptr().add(32 * ib).cast());
                    let dot = _mm256_maddubs_epi16(grid, _mm256_sub_epi8(_mm256_xor_si256(s, x), s));
                    sums[k] = _mm256_add_epi32(sums[k], _mm256_madd_epi16(dot, ls));
                }
            }
            let head = std::slice::from_raw_parts(b, 2);
            for k in 0..N { acc[k] = _mm256_fmadd_ps(scale(head, xq[k][i].d), _mm256_cvtepi32_ps(sums[k]), acc[k]); }
        }
        acc.map(|a| sum(a))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Rows of random bits against RustingStrata's own dot: the same bits, for one token and for two.
    #[test]
    fn the_same_bits_as_the_usual_dots() {
        let mut dice = 0x5eedu64;
        let mut roll = || { dice ^= dice << 13; dice ^= dice >> 7; dice ^= dice << 17; dice };
        let mut tokens = || (0..4).map(|_| {
            let x: Vec<f32> = (0..256).map(|_| (roll() % 2001) as f32 / 500.0 - 2.0).collect();
            super::super::quantize_q8k_block(&x)
        }).collect::<Vec<Q8K>>();
        let (x, y) = (tokens(), tokens());
        for (ty, bytes, usual) in [
            (GgmlType::IQ2XS, 74, crate::cpu_moe::avx2::dot_iq2xs as fn(&[u8], &[Q8K]) -> f32),
            (GgmlType::IQ3S, 110, crate::cpu_moe::avx2::dot_iq3s),
        ] {
            let Some(fast) = Fast::of(ty, usual) else { continue };
            for _ in 0..200 {
                let mut row: Vec<u8> = (0..4 * bytes).map(|_| roll() as u8).collect();
                for block in row.chunks_mut(bytes) { block[..2].copy_from_slice(&0x2e66u16.to_le_bytes()); }
                let want = [usual(&row, &x) * 0.7, usual(&row, &y) * 0.7].map(f32::to_bits);
                let (mut one, mut two) = ([0.0], [0.0; 2]);
                assert!(fast.row(&row, |_| &x, &mut one, 0.7) && fast.row(&row, |k| [&x[..], &y[..]][k], &mut two, 0.7));
                assert_eq!((one[0].to_bits(), two.map(f32::to_bits)), (want[0], want));
            }
        }
    }
}
