//! Expert activity: which experts the model used in each step, and where they were.
//!
//! The brain view draws nothing on its own. Every flash is one [`ExpertUse`] that a
//! model has put on the [`ExpertBoard`]. The engine reports all
//! three facts for every layer.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard};

/// Where an expert was when the model needed it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Place {
    /// Already in graphics memory.
    Gpu,
    /// Copied from RAM to graphics memory first. This is what costs time.
    Copied,
    /// Computed by the processor.
    #[allow(dead_code)] // The recording was made with CPU sharing off.
    Cpu,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct ExpertUse {
    pub layer: u8,
    pub expert: u8,
    pub place: Place,
    /// How much the model counted on it in this step, up to 255. 0 when nobody says.
    pub weight: u8,
}

pub const LAYERS: usize = 40;
pub const EXPERTS: usize = 256;

/// For a model of another size. The places of the experts are worked out ahead, by `tools/bake_brain.py`.
pub const DOES_NOT_FIT: &str = "The brain is drawn for 40 layers with 256 experts each, and this model has a different size";

/// Steps that wait for the brain view. It takes them twenty times a second, so more than this
/// means that nobody looks.
const MOST_WAITING: usize = 64;

/// Where the model reports its experts and the brain view picks them up, on two threads.
pub struct ExpertBoard {
    requested: AtomicBool,
    board: Mutex<Board>,
}

struct Board {
    source: Source,
    steps: VecDeque<Vec<ExpertUse>>,
}

/// Where the reports come from.
#[derive(Clone, Copy, PartialEq)]
pub struct Source {
    /// Always shown in the panel.
    pub label: &'static str,
    pub details: &'static str,
    /// Layers that are reported. Those that live entirely in graphics memory never pass the
    /// expert cache.
    pub covered: [bool; LAYERS],
    /// Whether missing experts can be copied in. If not, the legend leaves that colour out.
    pub copies: bool,
    /// The model has as many layers and experts as the brain.
    pub fits: bool,
}

impl Default for ExpertBoard {
    fn default() -> Self {
        let source = Source {
            label: "No data",
            details: "This model does not show its experts.",
            covered: [false; LAYERS],
            copies: true,
            fits: true,
        };
        Self {
            requested: AtomicBool::new(false),
            board: Mutex::new(Board { source, steps: VecDeque::new() }),
        }
    }
}

impl ExpertBoard {
    fn board(&self) -> MutexGuard<'_, Board> {
        self.board.lock().unwrap_or_else(|broken| broken.into_inner())
    }

    /// The model says once what it will report.
    pub fn describe(&self, source: Source) {
        self.board().source = source;
    }

    /// Whether someone is looking. If not, the model should collect nothing.
    pub fn requested(&self) -> bool {
        self.requested.load(Ordering::Relaxed)
    }

    /// The experts of one finished model step.
    pub fn report(&self, step: Vec<ExpertUse>) {
        let mut board = self.board();
        if self.requested() {
            if board.steps.len() == MOST_WAITING {
                board.steps.pop_front();
            }
            board.steps.push_back(step);
        }
    }

    pub fn source(&self) -> Source {
        self.board().source
    }

    pub fn set_requested(&self, requested: bool) {
        let mut board = self.board();
        self.requested.store(requested, Ordering::Relaxed);
        board.steps.clear();
    }

    /// All steps since the last call.
    pub fn take(&self) -> Vec<Vec<ExpertUse>> {
        self.board().steps.drain(..).collect()
    }
}

/// 200 model steps of real expert picks, recorded on the user's PC. No text is included.
pub const RECORDING: &[u8] = include_bytes!("../data/experts.bin");

/// Real picks from an earlier run, packed by `tools/pack_experts.py`.
///
/// The prepared replies have no model, so they report these while they write.
pub struct RecordedExperts {
    next: usize,
    bytes: &'static [u8],
    /// Start of each step in `bytes`.
    steps: Vec<u32>,
    covered: [bool; LAYERS],
}

const MAGIC: &[u8] = b"AXR1";

impl RecordedExperts {
    pub fn new(bytes: &'static [u8]) -> Option<Self> {
        let mut at = MAGIC.len();
        let mut steps = Vec::new();
        let mut covered = [false; LAYERS];
        if !bytes.starts_with(MAGIC) {
            return None;
        }
        while at < bytes.len() {
            let record = Record::read(bytes, at)?;
            if record.starts_step {
                steps.push(at as u32);
            }
            *covered.get_mut(usize::from(record.layer))? = true;
            at = record.end;
        }
        (!steps.is_empty()).then_some(Self {
            next: 0,
            bytes,
            steps,
            covered,
        })
    }

    pub fn source(&self) -> Source {
        Source {
            label: "Real recording",
            details: "From another chat. GPU or copied is reconstructed.",
            covered: self.covered,
            copies: true,
            fits: true,
        }
    }

    /// The next step. After the last one it starts over.
    pub fn next_step(&mut self) -> Vec<ExpertUse> {
        let mut uses = Vec::new();
        let step = self.next;
        self.next = (step + 1) % self.steps.len();
        let mut at = self.steps[step] as usize;
        let end = self.steps.get(step + 1).map_or(self.bytes.len(), |&end| end as usize);
        while at < end {
            let Some(record) = Record::read(self.bytes, at) else { break };
            let layer = record.layer;
            for (experts, place) in [(record.gpu, Place::Gpu), (record.copied, Place::Copied)] {
                uses.extend(experts.iter().map(|&expert| ExpertUse { layer, expert, place, weight: 0 }));
            }
            at = record.end;
        }
        uses
    }
}

struct Record {
    starts_step: bool,
    layer: u8,
    gpu: &'static [u8],
    copied: &'static [u8],
    end: usize,
}

impl Record {
    fn read(bytes: &'static [u8], at: usize) -> Option<Self> {
        let &[starts_step, layer, gpu, copied] = bytes.get(at..at + 4)? else {
            return None;
        };
        let middle = at + 4 + usize::from(gpu);
        let end = middle + usize::from(copied);
        Some(Self {
            starts_step: starts_step != 0,
            layer,
            gpu: bytes.get(at + 4..middle)?,
            copied: bytes.get(middle..end)?,
            end,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replays_steps_in_order_and_starts_over() {
        let mut recording = RecordedExperts::new(b"AXR1\x01\x00\x01\x01\x07\x09\x00\x02\x01\x00\x05\x01\x00\x00\x01\x08").unwrap();
        let covered = recording.source().covered;
        assert!(covered[2] && !covered[1]);
        let expected = |layer, expert, place| ExpertUse { layer, expert, place, weight: 0 };
        let first = recording.next_step();
        assert_eq!(
            first,
            [
                expected(0, 7, Place::Gpu),
                expected(0, 9, Place::Copied),
                expected(2, 5, Place::Gpu)
            ]
        );
        assert_eq!(recording.next_step(), [expected(0, 8, Place::Copied)]);
        assert_eq!(recording.next_step(), first);
    }

    #[test]
    fn the_board_keeps_only_what_someone_looks_at() {
        let board = ExpertBoard::default();
        board.report(Vec::new());
        assert!(board.take().is_empty(), "a closed panel collects nothing");
        board.set_requested(true);
        for expert in 0..=MOST_WAITING as u8 {
            board.report(vec![ExpertUse { layer: 0, expert, place: Place::Gpu, weight: 0 }]);
        }
        let steps = board.take();
        assert_eq!((steps.len(), steps[0][0].expert), (MOST_WAITING, 1));
        assert!(board.take().is_empty());
    }

    #[test]
    fn rejects_damaged_files() {
        assert!(RecordedExperts::new(b"nope").is_none());
        assert!(RecordedExperts::new(b"AXR1\x01\x00\x05\x00\x07").is_none());
        assert!(RecordedExperts::new(b"AXR1\x01\xff\x00\x00").is_none());
    }

    #[test]
    fn bundled_recording_matches_its_source() {
        let mut recording = RecordedExperts::new(RECORDING).unwrap();
        assert_eq!(recording.steps.len(), 200);
        assert_eq!(recording.covered.iter().filter(|&&covered| covered).count(), 38);
        let uses: Vec<_> = (0..200).flat_map(|_| recording.next_step()).collect();
        let gpu = uses.iter().filter(|used| used.place == Place::Gpu).count();
        assert_eq!((gpu, uses.len() - gpu), (81_170, 9_326));
    }
}
