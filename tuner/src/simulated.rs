//! Made-up speeds, to try the window without a model: fewer threads are faster, and one guess is
//! the best.

use std::time::Duration;

use crate::options::Options;
use crate::speeds::Speeds;

pub fn speeds() -> Result<Speeds, String> {
    std::thread::sleep(Duration::from_secs(1));
    let options = Options::read()?;
    let threads = options.whole("threads").unwrap_or(6) as f64;
    let guesses = match options.text("spec-type") {
        Some("none") => 0,
        _ => options.whole("spec-draft-n-max").unwrap_or(1),
    };
    Ok(Speeds { prefill: 380.0, decode: 42.0 - threads / 1.5 - 5.0 * (guesses - 1).abs() as f64 })
}
