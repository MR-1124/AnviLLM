//! Values that are fine alone but not together. llama.cpp would stop without a word
//! about the reason.

use super::list::named;
use super::{Mistake, Options};

/// A value with its default.
fn whole(options: &Options, name: &str) -> i64 {
    options.whole(name).or_else(|| named(name).default.parse().ok()).unwrap_or_default()
}

pub fn together(options: &Options) -> Result<(), Mistake> {
    let [context, batch, micro] = ["ctx-size", "batch-size", "ubatch-size"].map(|name| whole(options, name));
    let wrong = |setting, text| Err(Mistake { setting, text });
    if micro > context {
        return wrong("ubatch-size", format!("can't be larger than the context length, {context}"));
    }
    // The engine raises the default by itself.
    if options.get("batch-size").is_some() && batch < micro {
        return wrong("batch-size", format!("can't be smaller than the micro-batch size, {micro}"));
    }
    let text = |name| options.text(name).unwrap_or(named(name).default);
    if text("flash-attn") == "off" && text("cache-type-v") != "f16" {
        return wrong("flash-attn", "can only be off when --cache-type-v is f16".to_owned());
    }
    Ok(())
}
