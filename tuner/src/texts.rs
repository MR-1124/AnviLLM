//! What the model reads and writes for a measurement. Never the user's own words.

pub const STORY: &str = "Write a story of about 400 words about a lighthouse keeper who finds a map.";
pub const CODE: &str = "Write a Rust program that reads a CSV file and prints the average of each column. Only the code.";
pub const WARM_UP: &str = "Write about 80 words about the sea.";

/// About 12 tokens an item.
pub fn long(items: usize) -> String {
    let items: String = (1..=items).map(|n| format!("Item {n} costs {} kronor. ", n * 7 % 90)).collect();
    format!("{items}\nWrite about 150 words about this price list.")
}
