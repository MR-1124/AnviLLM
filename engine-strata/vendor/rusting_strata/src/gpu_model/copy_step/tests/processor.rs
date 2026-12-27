//! A card played by the processor, for the tests beside it: the plain meaning of the few kernels that a small dense
//! model with recurrent layers needs, all numbers f32. The rows of a step are calculated one after the other, so a
//! step of many tokens gives the same bits as many steps of one.

use crate::backend::{Backend, Buf, GpuTensor};
use crate::ops::{sigmoid, silu, softplus};
use crate::quant::GgmlType;
use anyhow::{bail, ensure, Result};

pub(super) struct Processor;

/// The `n` numbers at an address, which is a real one here.
fn at<'x>(address: u64, n: usize) -> &'x mut [f32] {
    // SAFETY: addresses come from `alloc`, whose buffers live as long as the model; one thread runs the tests' kernels.
    unsafe { std::slice::from_raw_parts_mut(address as *mut f32, n) }
}
fn row<'x>(address: u64, i: usize, stride: usize, n: usize) -> &'x mut [f32] { at(address + 4 * (i * stride) as u64, n) }
fn position(step: u64) -> usize { unsafe { *(step as *const i32) as usize } }
fn dot(a: &[f32], b: &[f32]) -> f32 { a.iter().zip(b).map(|(a, b)| a * b).sum() }
fn not_here<T>(what: &str) -> Result<T> { bail!("the tests' processor has no {what}") }

impl Backend for Processor {
    fn name(&self) -> &'static str { "processor" }
    fn device(&self) -> String { "processor".into() }
    fn alloc(&self, bytes: usize) -> Result<Buf> {
        let mut own = vec![0u64; bytes.div_ceil(8).max(1)].into_boxed_slice();
        Ok(Buf::new(own.as_mut_ptr() as u64, bytes.max(1), own))
    }
    fn htod(&self, src: &[u8], dst: &Buf, off: usize) -> Result<()> {
        ensure!(off + src.len() <= dst.len(), "htod past the end");
        unsafe { std::ptr::copy_nonoverlapping(src.as_ptr(), (dst.addr() as *mut u8).add(off), src.len()) };
        Ok(())
    }
    fn dtoh(&self, src: &Buf, off: usize, dst: &mut [u8]) -> Result<()> {
        ensure!(off + dst.len() <= src.len(), "dtoh past the end");
        unsafe { std::ptr::copy_nonoverlapping((src.addr() as *const u8).add(off), dst.as_mut_ptr(), dst.len()) };
        Ok(())
    }
    fn dtod(&self, src: &Buf, src_off: usize, dst: &Buf, dst_off: usize, bytes: usize) -> Result<()> {
        ensure!(src_off + bytes <= src.len() && dst_off + bytes <= dst.len(), "dtod past the end");
        unsafe { std::ptr::copy((src.addr() as *const u8).add(src_off), (dst.addr() as *mut u8).add(dst_off), bytes) };
        Ok(())
    }
    fn memset(&self, dst: &Buf) -> Result<()> {
        unsafe { std::ptr::write_bytes(dst.addr() as *mut u8, 0, dst.len()) };
        Ok(())
    }
    fn mem_info(&self) -> Result<(usize, usize)> { Ok((4 << 30, 8 << 30)) }
    fn sync(&self) -> Result<()> { Ok(()) }
    fn graph(&self, _: u64, f: &mut dyn FnMut() -> Result<()>) -> Result<()> { f() }
    fn verify_rows(&self) -> usize { crate::cpu_worker::TMAX }
    /// Two of these halves hold one f32.
    fn kv_words(&self, n: usize, _: usize) -> usize { 2 * n }
    fn int8_gemm(&self, _: GgmlType) -> bool { false }

    fn gemv(&self, w: &GpuTensor, x: u64, y: u64) -> Result<()> { self.gemvn(w, x, w.cols, y, w.rows, 1) }
    fn gemvq(&self, w: &GpuTensor, x: u64, xs: usize, _: u64, y: u64, ys: usize, nt: usize) -> Result<()> { self.gemvn(w, x, xs, y, ys, nt) }
    fn gemvn(&self, w: &GpuTensor, x: u64, xs: usize, y: u64, ys: usize, nt: usize) -> Result<()> {
        ensure!(w.ty == GgmlType::F32, "only f32");
        for t in 0..nt {
            let (x, y) = (row(x, t, xs, w.cols), row(y, t, ys, w.rows));
            for (r, y) in y.iter_mut().enumerate() { *y = dot(row(w.ptr, r, w.cols, w.cols), x); }
        }
        Ok(())
    }
    fn quant_xq(&self, _: u64, _: usize, _: usize, _: usize, _: u64) -> Result<()> { Ok(()) }
    fn rms_norm(&self, x: u64, xs: usize, w: u64, out: u64, os: usize, n: usize, rows: usize, eps: f32) -> Result<()> {
        for r in 0..rows {
            let x = row(x, r, xs, n).to_vec();
            let scale = 1.0 / (dot(&x, &x) / n as f32 + eps).sqrt();
            for ((o, x), w) in row(out, r, os, n).iter_mut().zip(x).zip(at(w, n)) { *o = x * scale * *w; }
        }
        Ok(())
    }
    fn rms_norm_q(&self, x: u64, xs: usize, w: u64, out: u64, os: usize, n: usize, rows: usize, eps: f32, _: u64, res: u64) -> Result<()> {
        if res != 0 { for r in 0..rows { self.add(x + 4 * (r * xs) as u64, res + 4 * (r * xs) as u64, n)?; } }
        self.rms_norm(x, xs, w, out, os, n, rows, eps)
    }
    fn argmax_rows(&self, x: u64, n: usize, rows: usize, out: u64) -> Result<()> {
        for r in 0..rows {
            let x = row(x, r, n, n);
            let best = (0..n).fold(0, |best, i| if x[i] > x[best] { i } else { best });
            unsafe { *(out as *mut i32).add(r) = best as i32 };
        }
        Ok(())
    }
    fn l2_norm(&self, x: u64, n: usize, per: usize, stride: usize, rows: usize, eps: f32) -> Result<()> {
        for r in 0..rows {
            let x = at(x + 4 * (r / per * stride + r % per * n) as u64, n);
            let scale = 1.0 / dot(x, x).sqrt().max(eps);
            x.iter_mut().for_each(|x| *x *= scale);
        }
        Ok(())
    }
    fn rope_pairs(&self, x: u64, stride: usize, heads: usize, per: usize, n_rot: usize, step: u64, base: f32, lo: usize, hi: usize) -> Result<()> {
        for h in 0..heads {
            let (x, place) = (row(x, h, stride, n_rot), (position(step) + h / per) as f32);
            for i in lo..hi {
                let (sin, cos) = (place * base.powf(-2.0 * i as f32 / n_rot as f32)).sin_cos();
                let (a, b) = (x[i], x[i + n_rot / 2]);
                (x[i], x[i + n_rot / 2]) = (a * cos - b * sin, a * sin + b * cos);
            }
        }
        Ok(())
    }
    fn rms_norm_rope_kv(&self, x: u64, xs: usize, w: u64, out: u64, n: usize, rows: usize, eps: f32, per: usize, n_rot: usize, step: u64, base: f32, v: u64, kc: u64, vc: u64) -> Result<()> {
        self.rms_norm_rope(x, xs, w, out, n, rows, eps, per, n_rot, step, base)?;
        self.kv_store(out, v, kc, vc, per * n, rows / per, step, n)
    }
    fn kv_store(&self, k: u64, v: u64, kc: u64, vc: u64, n: usize, t: usize, step: u64, _: usize) -> Result<()> {
        for (from, to) in [(k, kc), (v, vc)] { row(to, position(step), n, n * t).copy_from_slice(at(from, n * t)); }
        Ok(())
    }
    fn attn_decode_gq(&self, q: u64, kc: u64, vc: u64, qg: u64, out: u64, _: u64, step: u64, nh: usize, nkv: usize, hd: usize, scale: f32, _: i32, nt: usize, sink: u64, win: usize) -> Result<()> {
        ensure!(sink == 0 && win == 0, "no sinks and no window");
        for (t, h) in (0..nt).flat_map(|t| (0..nh).map(move |h| (t, h))) {
            let (q, o) = (row(q, t * nh + h, hd, hd), row(out, t * nh + h, hd, hd));
            let head = |cache, p: usize| row(cache, p * nkv + h * nkv / nh, hd, hd);
            let fits: Vec<f32> = (0..=position(step) + t).map(|p| dot(q, head(kc, p)) * scale).collect();
            let most = fits.iter().copied().fold(f32::MIN, f32::max);
            let all: f32 = fits.iter().map(|fit| (fit - most).exp()).sum();
            o.fill(0.0);
            for (p, fit) in fits.iter().enumerate() {
                let share = (fit - most).exp() / all;
                for (o, v) in o.iter_mut().zip(head(vc, p)) { *o += share * *v; }
            }
            if qg != 0 { for (o, g) in o.iter_mut().zip(row(qg, 2 * (t * nh + h) + 1, hd, hd)) { *o *= sigmoid(*g); } }
        }
        Ok(())
    }
    fn add(&self, x: u64, y: u64, n: usize) -> Result<()> { at(x, n).iter_mut().zip(at(y, n)).for_each(|(x, y)| *x += *y); Ok(()) }
    fn swiglu(&self, g: u64, u: u64, n: usize) -> Result<()> { at(g, n).iter_mut().zip(at(u, n)).for_each(|(g, u)| *g = silu(*g) * *u); Ok(()) }
    fn conv_silu(&self, qkv: u64, state: u64, w: u64, y: u64, ch: usize, kw: usize, nn: usize, eps: f32) -> Result<()> {
        let (new, state) = (at(qkv, ch), at(state, (kw - 1) * ch));
        for (c, y) in at(y, ch).iter_mut().enumerate() {
            let w = row(w, c, kw, kw);
            *y = silu((0..kw - 1).map(|k| state[k * ch + c] * w[k]).sum::<f32>() + new[c] * w[kw - 1]);
        }
        state.copy_within(ch.., 0);
        state[(kw - 2) * ch..].copy_from_slice(new);
        if nn > 0 { self.l2_norm(y, 128, nn, ch, nn, eps)?; }
        Ok(())
    }
    fn conv_seq(&self, qkv: u64, state: u64, w: u64, y: u64, ch: usize, kw: usize, t: usize, snap: u64, nsnap: usize) -> Result<()> {
        for i in 0..t {
            self.conv_silu(qkv + 4 * (i * ch) as u64, state, w, y + 4 * (i * ch) as u64, ch, kw, 0, 0.0)?;
            if i < nsnap.min(t - 1) { row(snap, i, (kw - 1) * ch, (kw - 1) * ch).copy_from_slice(at(state, (kw - 1) * ch)); }
        }
        Ok(())
    }
    fn deltanet(&self, y: u64, s: u64, beta: u64, g: u64, dt_bias: u64, a: u64, o: u64, nk: usize, nv: usize, interleave: bool, dk: usize, dv: usize, scale: f32, t: usize, ych: usize, snap: u64, nsnap: usize) -> Result<()> {
        let size = nv * dv * dk;
        for i in 0..t {
            let y = row(y, i, ych, ych);
            for h in 0..nv {
                let from = if interleave { h / (nv / nk) } else { h % nk };
                let (q, k, v) = (&y[from * dk..][..dk], &y[(nk + from) * dk..][..dk], &y[2 * nk * dk + h * dv..][..dv]);
                let decay = (softplus(row(g, i, nv, nv)[h] + at(dt_bias, nv)[h]) * at(a, nv)[h]).exp();
                let learn = sigmoid(row(beta, i, nv, nv)[h]);
                for j in 0..dv {
                    let s = row(s, h * dv + j, dk, dk);
                    s.iter_mut().for_each(|s| *s *= decay);
                    let new = learn * (v[j] - dot(s, k));
                    s.iter_mut().zip(k).for_each(|(s, k)| *s += new * k);
                    if o != 0 { row(o, i * nv + h, dv, dv)[j] = dot(s, q) * scale; }
                }
            }
            if i < nsnap.min(t - 1) { row(snap, i, size, size).copy_from_slice(at(s, size)); }
        }
        Ok(())
    }
    fn norm_gate(&self, o: u64, w: u64, z: u64, n: usize, heads: usize, eps: f32) -> Result<()> {
        self.rms_norm(o, n, w, o, n, n, heads, eps)?;
        at(o, n * heads).iter_mut().zip(at(z, n * heads)).for_each(|(o, z)| *o *= silu(*z));
        Ok(())
    }

    // What the tests never reach: reading in chunks, and experts.
    fn host_mailbox(&self, _: usize) -> Result<(Buf, *mut u32)> { not_here("experts") }
    fn gemm(&self, _: GgmlType, _: usize, _: usize, _: u64, _: usize, _: u64, _: usize, _: usize, _: u64, _: u64, _: usize, _: i32) -> Result<()> { not_here("chunks") }
    fn gemm_dense(&self, _: &GpuTensor, _: usize, _: u64, _: usize, _: u64, _: usize, _: i32) -> Result<()> { not_here("chunks") }
    fn moe_gemv(&self, _: GgmlType, _: usize, _: usize, _: u64, _: usize, _: u64, _: usize, _: u64, _: usize, _: usize, _: u64, _: Option<(i64, i64)>, _: u64) -> Result<()> { not_here("experts") }
    fn dequant(&self, _: &GpuTensor, _: usize, _: u64) -> Result<()> { not_here("other types") }
    fn ssm_gates(&self, _: u64, _: u64, _: u64, _: u64, _: usize, _: usize) -> Result<()> { not_here("chunks") }
    fn dflash2_conv(&self, _: u64, _: u64, _: u64, _: u64, _: usize, _: usize, _: usize, _: usize, _: usize) -> Result<()> { not_here("other drafters") }
    fn attn_prefill_m(&self, _: u64, _: u64, _: u64, _: u64, _: u64, _: u64, _: usize, _: usize, _: usize, _: usize, _: f32, _: u64, _: usize, _: u64, _: usize) -> Result<()> { not_here("chunks") }
    fn moe_combine_seq(&self, _: u64, _: u64, _: u64, _: u64, _: usize, _: u64, _: u64, _: usize, _: usize) -> Result<()> { not_here("experts") }
    fn router_topk(&self, _: u64, _: usize, _: usize, _: f32, _: u64, _: u64, _: usize, _: bool) -> Result<()> { not_here("experts") }
    fn moe_route(&self, _: u64, _: usize, _: usize, _: f32, _: u64, _: u64, _: u64, _: u64, _: u64, _: u64, _: u64, _: usize, _: usize, _: u64, _: usize, _: u64, _: bool, _: u64, _: i32) -> Result<()> { not_here("experts") }
    fn moe_combine(&self, _: u64, _: u64, _: u64, _: usize, _: u64, _: u64, _: u64, _: usize, _: u64, _: u64, _: usize, _: usize) -> Result<()> { not_here("experts") }
}
