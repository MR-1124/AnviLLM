//! How many rounds of tools the model gets for one question before it pauses. The user's choice.

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Limit {
        #[default]
    Standard,
    Fifty,
    Hundred,
    /// The model goes on until it is done or the user stops it.
    None,
}

impl Limit {
    pub const ALL: [Self; 4] = [Self::Standard, Self::Fifty, Self::Hundred, Self::None];

    pub const fn rounds(self) -> Option<usize> {
        match self {
            Self::Standard => Some(16),
            Self::Fifty => Some(50),
            Self::Hundred => Some(100),
            Self::None => None,
        }
    }

    /// In the settings, and in the saved list.
    pub fn name(self) -> String {
        self.rounds().map_or("No limit".to_owned(), |rounds| rounds.to_string())
    }

    pub fn named(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|one| one.name() == name)
    }

    /// Whether the model has to pause after so many rounds.
    pub fn reached(self, rounds: usize) -> bool {
        self.rounds().is_some_and(|most| rounds >= most)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_names_find_their_limits_again() {
        for one in Limit::ALL {
            assert_eq!(Limit::named(&one.name()), Some(one));
        }
        assert_eq!(Limit::named("17"), None);
    }

    #[test]
    fn it_pauses_at_the_limit_and_without_one_never() {
        assert_eq!(Limit::default().rounds(), Some(16));
        for (one, most) in [(Limit::Standard, 16), (Limit::Fifty, 50), (Limit::Hundred, 100)] {
            assert!(!one.reached(most - 1) && one.reached(most) && one.reached(most + 1));
        }
        assert!(!Limit::None.reached(usize::MAX));
    }
}
