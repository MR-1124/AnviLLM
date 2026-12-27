//! Why a graphics card can't run the kernels, as a type of its own, so that a program can say it in its own words.

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CannotRun {
    /// Older than sm_61.
    TooOld(String),
    /// The NVRTC here can't build for it, and no finished kernels came along.
    NoKernels(String),
    /// The driver didn't take the kernels.
    Refused,
}

impl std::fmt::Display for CannotRun {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::TooOld(why) | Self::NoKernels(why) => why,
            Self::Refused => "load cubin",
        })
    }
}

impl std::error::Error for CannotRun {}
