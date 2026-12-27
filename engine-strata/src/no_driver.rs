//! Linux without NVIDIA's `libcuda.so.1`. There it can be missing although the screen already runs on NVIDIA's driver:
//! Debian has it in a package of its own.

pub const HELP: &str = "NVIDIA's driver for CUDA was not found. Install the NVIDIA driver of your system, on Debian also the \
    package libcuda1, and restart the computer.";

/// `None` when it is something else, and on Windows, where the driver always has it.
pub(crate) fn problem(problem: &anyhow::Error) -> Option<String> {
    let said = cfg!(target_os = "linux") && problem.chain().any(|part| part.to_string().starts_with("no NVIDIA driver"));
    said.then(|| HELP.to_owned())
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    #[test]
    fn says_what_to_install() {
        let missing = anyhow::anyhow!("no NVIDIA driver (libcuda.so)").context("CUDA init");
        assert!(super::problem(&missing).unwrap().contains("libcuda1"));
        assert_eq!(super::problem(&anyhow::anyhow!("something else")), None);
    }
}
