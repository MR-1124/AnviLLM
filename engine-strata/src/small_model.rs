//! A model file with nothing but a tokenizer of single letters, so that prompts can be tested
//! without the real model.

use std::path::PathBuf;

use rusting_strata::gguf::Gguf;
use rusting_strata::tokenizer::Tokenizer;

/// Control tokens of Qwen4 that the prompts use. `<think>` and the tags of calls are tokens of their own.
const CONTROL: [&str; 10] = [
    "<|endoftext|>", "<|im_start|>", "<|im_end|>", "<|vision_start|>", "<|vision_end|>", "<|image_pad|>",
    "<think>", "</think>", "<tool_call>", "</tool_call>",
];

/// The letter that stands for a byte in such a vocabulary (GPT-2's table).
fn letter(byte: u8) -> char {
    let plain = |byte: u8| matches!(byte, b'!'..=b'~' | 0xa1..=0xac | 0xae..=0xff);
    if plain(byte) {
        return byte.into();
    }
    let before = (0..byte).filter(|&other| !plain(other)).count() as u32;
    char::from_u32(256 + before).unwrap()
}

fn text(out: &mut Vec<u8>, text: &str) {
    out.extend((text.len() as u64).to_le_bytes());
    out.extend(text.as_bytes());
}

fn list(out: &mut Vec<u8>, name: &str, kind: u32, count: usize) {
    text(out, name);
    out.extend(9_u32.to_le_bytes());
    out.extend(kind.to_le_bytes());
    out.extend((count as u64).to_le_bytes());
}

/// `name` keeps the files of tests that run at the same time apart.
pub fn file(name: &str, architecture: &str, template: Option<&str>) -> PathBuf {
    let tokens: Vec<String> = (0..=255).map(|byte| letter(byte).to_string()).chain(CONTROL.map(str::to_owned)).collect();
    let mut out = b"GGUF".to_vec();
    out.extend(3_u32.to_le_bytes());
    out.extend(0_u64.to_le_bytes());
    out.extend((6 + template.is_some() as u64).to_le_bytes());
    let mut texts = vec![
        ("general.architecture", architecture),
        ("tokenizer.ggml.model", "gpt2"),
        ("tokenizer.ggml.pre", "qwen4"),
    ];
    texts.extend(template.map(|template| ("tokenizer.chat_template", template)));
    for (name, value) in texts {
        text(&mut out, name);
        out.extend(8_u32.to_le_bytes());
        text(&mut out, value);
    }
    list(&mut out, "tokenizer.ggml.tokens", 8, tokens.len());
    tokens.iter().for_each(|token| text(&mut out, token));
    list(&mut out, "tokenizer.ggml.merges", 8, 0);
    list(&mut out, "tokenizer.ggml.token_type", 5, tokens.len());
    for at in 0..tokens.len() {
        // 3 is a control token.
        out.extend(if at < 256 { 1_i32 } else { 3 }.to_le_bytes());
    }
    out.resize(out.len().next_multiple_of(32), 0);
    let file = std::env::temp_dir().join(format!("anvillm-small-{}-{name}.gguf", std::process::id()));
    std::fs::write(&file, out).unwrap();
    file
}

pub fn open(name: &str, architecture: &str, template: Option<&str>) -> Gguf {
    let path = file(name, architecture, template);
    let gguf = crate::open_gguf(&path).unwrap();
    // On Windows an open file can't be deleted; it is tiny and lies in the temporary folder.
    let _ = std::fs::remove_file(path);
    gguf
}

pub fn tokenizer(name: &str) -> Tokenizer {
    Tokenizer::from_gguf(&open(name, "qwen4exp", None)).unwrap()
}
