//! Added by AnviLLM, not part of the original RustingStrata.
//!
//! Which experts a forward used and whether they were in graphics memory. The numbers are the ones
//! `after_experts` has already read for its hit rate, so nothing more is read from the card.

/// One expert that one layer used.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct ObservedExpert {
    pub layer: u16,
    pub expert: u16,
    /// `false`: it was not in graphics memory, so the processor calculated it.
    pub on_gpu: bool,
    /// The router's weight, 0 to 255. At least 1, so it can be told from "not known".
    pub weight: u8,
}

/// Collects only while `on`.
#[derive(Default)]
pub struct ExpertObserver {
    pub on: bool,
    seen: Vec<ObservedExpert>,
}

impl ExpertObserver {
    /// `routing` as `CpuWorker::routing` gives it: expert, weight, and slot (below 0: not on the card).
    pub(crate) fn note(&mut self, layer: usize, routing: &[(i32, f32, i32)]) {
        if !self.on {
            return;
        }
        self.seen.extend(routing.iter().filter_map(|&(expert, weight, slot)| {
            Some(ObservedExpert { layer: u16::try_from(layer).ok()?, expert: u16::try_from(expert).ok()?, on_gpu: slot >= 0, weight: (weight * 255.0).clamp(1.0, 255.0) as u8 })
        }));
    }

    /// Everything since the last call.
    pub fn take(&mut self) -> Vec<ObservedExpert> {
        std::mem::take(&mut self.seen)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn collects_only_while_someone_looks() {
        let mut observer = ExpertObserver::default();
        observer.note(3, &[(7, 0.5, 2)]);
        assert!(observer.take().is_empty());
        observer.on = true;
        observer.note(3, &[(7, 0.5, 2), (200, 0.1, -1), (-1, 0.0, 0)]);
        let seen = |expert, on_gpu, weight| ObservedExpert { layer: 3, expert, on_gpu, weight };
        assert_eq!(observer.take(), [seen(7, true, 127), seen(200, false, 25)]);
        assert!(observer.take().is_empty());
    }
}
