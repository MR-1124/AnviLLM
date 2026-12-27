//! A model without its lookup table (the "n-gram table") finds the table in another file beside it, when that
//! file's name has "ple" in it. People who used the engine Strata before have their models split like that.

use std::path::Path;

const TABLE: &str = "per_layer_token_embd.weight";
const F32: u32 = 0;
const IQ4_XS: u32 = 23;

fn text(out: &mut Vec<u8>, text: &str) {
    out.extend((text.len() as u64).to_le_bytes());
    out.extend(text.as_bytes());
}

/// A GGUF file with one tensor of 256 numbers.
fn write(file: &Path, tensor: &str, kind: u32, bytes: usize) {
    let mut out = b"GGUF".to_vec();
    out.extend(3_u32.to_le_bytes());
    out.extend(1_u64.to_le_bytes());
    out.extend(2_u64.to_le_bytes());
    text(&mut out, "general.architecture");
    out.extend(8_u32.to_le_bytes());
    text(&mut out, "qwen4exp");
    text(&mut out, "qwen4exp.ple.heads_per_ngram");
    out.extend(4_u32.to_le_bytes());
    out.extend(1_u32.to_le_bytes());
    text(&mut out, tensor);
    out.extend(1_u32.to_le_bytes());
    out.extend(256_u64.to_le_bytes());
    out.extend(kind.to_le_bytes());
    out.extend(0_u64.to_le_bytes());
    out.resize(out.len().next_multiple_of(32) + bytes, 7);
    std::fs::write(file, out).unwrap();
}

#[test]
fn the_table_is_found_beside_the_model() {
    let folder = std::env::temp_dir().join(format!("anvillm-table-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let trunk = folder.join("qwen4-35b-iq4xs-trunk.gguf");
    write(&trunk, "blk.0.attn_norm.weight", F32, 1024);
    let alone = crate::open_gguf(&trunk).err().map(|problem| format!("{problem:#}"));
    assert!(alone.unwrap().contains("no n-gram table"), "says what is missing");

    write(&folder.join("qwen4-ple-iq4xs.gguf"), TABLE, IQ4_XS, 136);
    let both = crate::open_gguf(&trunk).unwrap();
    assert!(both.tensors.contains_key(TABLE) && both.tensors.contains_key("blk.0.attn_norm.weight"));
    drop(both);
    std::fs::remove_dir_all(folder).unwrap();
}
