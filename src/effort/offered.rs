//! Which thinking levels a model has. The user's choice stays when a model lacks it: the nearest
//! one is used, until another model has it again.

use super::Effort;

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Offered {
    has: [bool; Effort::ALL.len()],
    /// Before the user has chosen one.
    usual: Effort,
}

impl Offered {
    pub const ALL: Self = Self { has: [true; Effort::ALL.len()], usual: Effort::High };

    #[cfg(any(test, feature = "strata"))]
    pub fn those(has: impl Fn(Effort) -> bool) -> Self {
        Self { has: Effort::ALL.map(has), ..Self::ALL }
    }

    #[cfg(any(test, feature = "strata"))]
    pub fn usually(self, usual: Effort) -> Self {
        Self { usual, ..self }
    }

    pub fn iter(self) -> impl DoubleEndedIterator<Item = Effort> {
        Effort::ALL.into_iter().zip(self.has).filter(|(_, has)| *has).map(|(effort, _)| effort)
    }

    /// Thinking stays thinking, and off stays off, if the model can do that.
    pub fn nearest(self, wish: Effort) -> Effort {
        let wish = if wish.is_usual() { self.usual } else { wish };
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
        assert_eq!(Offered::ALL.nearest(Effort::Usual), High);
        let small = only(&[High, Off]).usually(Off);
        assert_eq!((small.nearest(Effort::Usual), small.nearest(High)), (Off, High), "until the user has chosen");
        assert_eq!(only(&[XHigh, Low]).iter().collect::<Vec<_>>(), [XHigh, Low]);
    }
}
