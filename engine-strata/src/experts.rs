//! Which experts the model used for the tokens it just wrote, and where they were.

use rusting_strata::expert_observe::ObservedExpert;
use rusting_strata::gpu_model::GpuModel;

use crate::write::Step;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ExpertPlace {
    Gpu,
    /// Not on the card, so the processor calculated it (`moe_route` in the engine's `kernels.cu` marks
    /// it -1 and `cpu_worker.rs` calculates exactly those). Nothing is copied in for a step.
    Cpu,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct ExpertUse {
    pub layer: usize,
    pub expert: usize,
    pub place: ExpertPlace,
    /// The router's weight, 0 to 255.
    pub weight: u8,
}

/// The counts before an answer, handed to `report` afterwards.
pub fn counts(gpu: &GpuModel<'_>) -> (usize, usize, usize) {
    (gpu.hits, gpu.misses, gpu.cache.as_ref().map_or(0, |cache| cache.swaps))
}

/// What one answer found on the card and how often experts were swapped, behind the debug variable.
pub fn report(before: (usize, usize, usize), gpu: &GpuModel<'_>) {
    if std::env::var_os("ANVILLM_DEBUG_TIMING").is_none() {
        return;
    }
    let (hits, misses) = (gpu.hits - before.0, gpu.misses - before.1);
    let swaps = gpu.cache.as_ref().map_or(0, |cache| cache.swaps) - before.2;
    let asked = hits + misses;
    let share = if asked == 0 { 0.0 } else { 100.0 * hits as f64 / asked as f64 };
    eprintln!("[experts] hits {hits}, misses {misses}, found {share:.1} %, swaps {swaps}");
}

/// For `Writer::watch`. `wanted` is asked before every step, `report` gets what it used.
pub fn watcher<'m>(
    wanted: impl Fn() -> bool,
    report: impl Fn(Vec<ExpertUse>),
) -> impl FnMut(&mut GpuModel<'m>, Step) {
    let debug = std::env::var_os("ANVILLM_DEBUG_TIMING").is_some();
    let mut steps = 0_usize;
    move |gpu, step| match step {
        Step::Before => {
            gpu.observer.take();
            gpu.observer.on = wanted();
        }
        Step::After => {
            // Off again at once: nothing is collected while a prompt is read.
            if std::mem::take(&mut gpu.observer.on) {
                let used = used(gpu.observer.take());
                if debug && steps % 100 == 0 {
                    let layer: Vec<u8> = used.iter().filter(|one| one.layer == used[0].layer).map(|one| one.weight).collect();
                    eprintln!("[weights] step {steps}, first layer {layer:?}");
                }
                steps += 1;
                report(used);
            }
        }
    }
}

/// Each expert once per step, as with llama.cpp: two tokens of a step often choose the same one.
fn used(mut seen: Vec<ObservedExpert>) -> Vec<ExpertUse> {
    // One that the processor calculated for any token comes first, and is the one that is kept.
    seen.sort_unstable_by_key(|seen| (seen.layer, seen.expert, seen.on_gpu));
    seen.dedup_by(|again, kept| {
        let same = (again.layer, again.expert) == (kept.layer, kept.expert);
        if same {
            kept.weight = kept.weight.max(again.weight);
        }
        same
    });
    let place = |on_gpu| if on_gpu { ExpertPlace::Gpu } else { ExpertPlace::Cpu };
    seen.into_iter()
        .map(|seen| ExpertUse {
            layer: seen.layer.into(),
            expert: seen.expert.into(),
            place: place(seen.on_gpu),
            weight: seen.weight,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_expert_that_two_tokens_chose_counts_once() {
        let seen = |layer, expert, on_gpu, weight| ObservedExpert { layer, expert, on_gpu, weight };
        let use_of = |layer, expert, place, weight| ExpertUse { layer, expert, place, weight };
        assert_eq!(
            used(vec![seen(1, 9, true, 5), seen(0, 7, true, 3), seen(0, 9, true, 8), seen(0, 9, false, 2), seen(0, 7, true, 4)]),
            [use_of(0, 7, ExpertPlace::Gpu, 4), use_of(0, 9, ExpertPlace::Cpu, 8), use_of(1, 9, ExpertPlace::Gpu, 5)]
        );
    }
}
