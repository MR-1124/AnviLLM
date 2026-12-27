//! Where the `top_p` cut falls: on the shares after the temperature (RustingStrata's order) or before it
//! (llama.cpp's order, `Sampler::top_p_before_temp`).

/// How many leading candidates the `top_p` cut keeps.
pub(crate) fn top_p_keep(cands: &[(usize, f32)], top_p: f32, temp: f32, before_temp: bool) -> usize {
    let share = |w: f32| if before_temp { w.powf(temp) } else { w };
    let total: f32 = cands.iter().map(|x| share(x.1)).sum();
    let mut acc = 0.0;
    for (j, x) in cands.iter().enumerate() {
        acc += share(x.1);
        if acc >= top_p * total { return j + 1; }
    }
    cands.len()
}

#[cfg(test)]
mod tests {
    use crate::ops::{seed, Sampler};

    fn scores() -> Vec<f32> {
        (0..24).map(|i| (i as f32 * 1.7).sin() * 2.0 + (i as f32 * 0.3).cos()).collect()
    }

    /// The chain written out the simplest way: penalty, sort, keep `top_k`, shares, cut `top_p`,
    /// divide by the temperature, shares again.
    fn chain(
        scores: &[f32],
        penalty: f32,
        recent: &[usize],
        top_k: usize,
        top_p: f32,
        temp: f32,
        before_temp: bool,
    ) -> Vec<(usize, f32)> {
        let mut l = scores.to_vec();
        for &t in recent {
            let x = &mut l[t];
            *x = if *x > 0.0 { *x / penalty } else { *x * penalty };
        }
        let mut order: Vec<usize> = (0..l.len()).collect();
        order.sort_by(|&a, &b| l[b].total_cmp(&l[a]).then(a.cmp(&b)));
        if top_k > 0 { order.truncate(top_k); }
        let best = order.iter().map(|&i| l[i]).fold(f32::NEG_INFINITY, f32::max);
        let before: Vec<f32> = order.iter().map(|&i| (l[i] - best).exp()).collect();
        let weights: Vec<f32> = before.iter().map(|s| s.powf(1.0 / temp)).collect();
        let cut_on = if before_temp { &before } else { &weights };
        let total: f32 = cut_on.iter().sum();
        let (mut acc, mut keep) = (0.0, order.len());
        for (j, &x) in cut_on.iter().enumerate() {
            acc += x;
            if acc >= top_p * total { keep = j + 1; break; }
        }
        order.into_iter().take(keep).zip(weights.into_iter().take(keep)).collect()
    }

    fn assert_close(got: &[(usize, f32)], want: &[(usize, f32)], what: &str) {
        assert_eq!(got.len(), want.len(), "kept count: {what}");
        let total = |c: &[(usize, f32)]| c.iter().map(|x| x.1).sum::<f32>();
        let (gt, wt) = (total(got), total(want));
        for (a, b) in got.iter().zip(want) {
            assert_eq!(a.0, b.0, "token ids: {what}");
            assert!(((a.1 / gt) - (b.1 / wt)).abs() < 1e-4, "weight {a:?} vs {b:?}: {what}");
        }
    }

    #[test]
    fn top_p_cut_matches_the_chain_for_both_functions() {
        let base = scores();
        let recent = [3usize, 7, 11];
        let mut changed = false;
        for temp in [0.4f32, 0.6, 1.0, 1.5] {
            for top_p in [0.2f32, 0.5, 0.9, 0.95, 1.0] {
                for top_k in [4usize, 8, 16] {
                    let mut full = [Vec::new(), Vec::new()];
                    for (slot, before) in [true, false].into_iter().enumerate() {
                        let what = format!("temp {temp}, top_p {top_p}, top_k {top_k}, before {before}");
                        // Full logits, with the repeat penalty in place.
                        let s = Sampler {
                            temp, top_k, top_p, top_p_before_temp: before, repeat: 1.05, last_n: 64,
                            rng: seed(Some(1)), hist: recent.to_vec(), ..Sampler::greedy()
                        };
                        let mut logits = base.clone();
                        s.apply_penalties_mut(&mut logits);
                        let got = s.cands(&logits);
                        let want = chain(&base, 1.05, &recent, top_k, top_p, temp, before);
                        assert_close(&got, &want, &format!("cands: {what}"));
                        full[slot] = got;

                        // The GPU top-k pairs (no repeat penalty on that path).
                        let s_topk = Sampler {
                            temp, top_k, top_p, top_p_before_temp: before, rng: seed(Some(1)),
                            ..Sampler::greedy()
                        };
                        let mut ranked: Vec<(u32, f32)> = base.iter().enumerate().map(|(i, &v)| (i as u32, v)).collect();
                        ranked.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
                        let got_topk = s_topk.cands_from_topk(&ranked).unwrap();
                        let want_topk = chain(&base, 1.0, &[], top_k, top_p, temp, before);
                        assert_close(&got_topk, &want_topk, &format!("cands_from_topk: {what}"));
                    }
                    if full[0].len() != full[1].len() { changed = true; }
                }
            }
        }
        assert!(changed, "the switch never moved the cut");
    }
}
