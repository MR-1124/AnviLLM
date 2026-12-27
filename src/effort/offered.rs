//! Which thinking levels a model has. The user's choice stays when a model lacks it: the nearest
//! one is used, until another model has it again.

use super::Effort;

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Offered([bool; Effort::ALL.len()]);

impl Offered {
    pub const ALL: Self = Self([true; Effort::ALL.len()]);

    #[cfg(any(test, feature = "strata"))]
    pub fn those(has: impl Fn(Effort) -> bool) -> Self {
        Self(Effort::ALL.map(has))
    }

    pub fn iter(self) -> impl DoubleEndedIterator<Item = Effort> {
        Effort::ALL.into_iter().zip(self.0).filter(|(_, has)| *has).map(|(effort, _)| effort)
    }

    /// Thinking stays thinking, and off stays off, if the model can do that.
    pub fn nearest(self, wish: Effort) -> Effort {
        let place = |effort: Effort| Effort::ALL.iter().position(|&one| one == effort).unwrap_or(0);
        let far = |effort: &Effort| ((*effort == Effort::Off) != (wish == Effort::Off), place(*effort).abs_diff(place(wish)));
        self.iter().min_by_key(far).unwrap_or(Effort::Off)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Effort::{High, Low, Off, XHigh};

    #[test]
    fn a_level_that_is_missing_becomes_the_nearest() {
        for wish in Effort::ALL {
            assert_eq!(Offered::ALL.nearest(wish), wish);
        }
        let only = |levels: &'static [Effort]| Offered::those(move |effort| levels.contains(&effort));
        assert_eq!(only(&[High, Off]).nearest(XHigh), High);
        assert_eq!(only(&[High, Off]).nearest(Low), High, "it still thinks");
        assert_eq!(only(&[High, Low]).nearest(Off), Low, "it can't stop thinking, so as little as it can");
        assert_eq!(only(&[Off]).nearest(XHigh), Off);
        assert_eq!(only(&[]).nearest(High), Off);
        assert_eq!(only(&[XHigh, Low]).iter().collect::<Vec<_>>(), [XHigh, Low]);
    }
}
