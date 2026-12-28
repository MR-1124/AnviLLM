//! Why the graphics card can't be used at all, in plain words.

use rusting_strata::cuda::cannot_run::CannotRun;

use crate::{no_driver, Config};

/// `None` when it is something else.
pub fn card_problem(problem: &anyhow::Error, config: &Config) -> Option<String> {
    if let Some(help) = no_driver::problem(problem) {
        return Some(help);
    }
    let usual = Config::default();
    let usual_types = config.cache_type_k == usual.cache_type_k && config.cache_type_v == usual.cache_type_v;
    Some(match problem.downcast_ref::<CannotRun>()? {
        CannotRun::TooOld(_) => {
            "This graphics card is too old for AnviLLM. It needs a GeForce GTX 10 or newer.".to_owned()
        }
        CannotRun::NoKernels(_) if !usual_types => {
            "With this graphics card, AnviLLM can keep the chat only as q8_0. Choose q8_0 for \
             \"Chat memory, keys\" and \"Chat memory, values\" in Settings, then load the model again."
                .to_owned()
        }
        CannotRun::NoKernels(_) => {
            "This copy of AnviLLM has no code for this graphics card. Installing it again may help.".to_owned()
        }
        CannotRun::Refused => format!(
            "The graphics card's driver didn't take AnviLLM's code. Install the newest driver from nvidia.com, \
             then start AnviLLM again. ({problem:#})"
        ),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn says_what_helps() {
        let usual = Config::default();
        let other = Config { cache_type_v: "f16".to_owned(), ..Config::default() };
        let said = |why: CannotRun, config| {
            card_problem(&anyhow::Error::from(why).context("CUDA init").context("loading"), config).unwrap()
        };
        assert!(said(CannotRun::TooOld("sm_52".into()), &usual).contains("too old"));
        assert!(said(CannotRun::NoKernels("sm_61".into()), &other).contains("Chat memory, values"));
        assert!(said(CannotRun::NoKernels("sm_70".into()), &usual).contains("no code"));
        let driver = card_problem(&anyhow::anyhow!("CUDA_ERROR_INVALID_IMAGE").context(CannotRun::Refused), &usual);
        assert!(driver.unwrap().contains("CUDA_ERROR_INVALID_IMAGE"));
        assert_eq!(card_problem(&anyhow::anyhow!("something else"), &usual), None);
    }
}
