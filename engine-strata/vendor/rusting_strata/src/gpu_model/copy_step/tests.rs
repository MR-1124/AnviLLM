//! Copies against plain steps, with a tiny made-up model that has recurrent layers, attention and a draft head.
//! The processor plays the card (`processor.rs`), so they run anywhere.

mod processor;

use super::*;
use crate::copy_guess::CopyGuesses;
use crate::gguf::Gguf;

const WIDTH: u64 = 128;
const WORDS: u64 = 96;

/// Two recurrent layers, one with attention, and the draft head's layer.
fn tiny(path: &std::path::Path) {
    let arch = "qwen35";
    let text = |b: &mut Vec<u8>, s: &str| { b.extend((s.len() as u64).to_le_bytes()); b.extend(s.as_bytes()); };
    let (mut keys, mut count) = (Vec::new(), 2u64);
    text(&mut keys, "general.architecture");
    keys.extend(8u32.to_le_bytes());
    text(&mut keys, arch);
    let numbers = [
        ("block_count", 4), ("nextn_predict_layers", 1), ("full_attention_interval", 3), ("embedding_length", WIDTH as u32),
        ("feed_forward_length", 128), ("attention.head_count", 2), ("attention.head_count_kv", 2), ("attention.key_length", 128),
        ("ssm.inner_size", 256), ("ssm.state_size", 128), ("ssm.group_count", 1), ("ssm.time_step_rank", 2), ("ssm.conv_kernel", 4),
    ];
    for (name, value) in numbers {
        text(&mut keys, &format!("{arch}.{name}"));
        keys.extend(4u32.to_le_bytes());
        keys.extend((value as u32).to_le_bytes());
        count += 1;
    }
    text(&mut keys, &format!("{arch}.attention.layer_norm_rms_epsilon"));
    keys.extend(6u32.to_le_bytes());
    keys.extend(1e-6f32.to_le_bytes());

    let (mut heads, mut body, mut tensors, mut seed) = (Vec::new(), Vec::new(), 0u64, 5u32);
    let mut tensor = |name: &str, dims: &[u64], size: f32| {
        text(&mut heads, name);
        heads.extend((dims.len() as u32).to_le_bytes());
        for d in dims { heads.extend(d.to_le_bytes()); }
        heads.extend(0u32.to_le_bytes());
        heads.extend((body.len() as u64).to_le_bytes());
        for _ in 0..dims.iter().product::<u64>() {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let v = if size == 0.0 { 1.0 } else { size * ((seed >> 8) as f32 / 16_777_216.0 * 2.0 - 1.0) };
            body.extend_from_slice(&v.to_le_bytes());
        }
        while body.len() % 32 != 0 { body.push(0); }
        tensors += 1;
    };
    let n = WIDTH;
    tensor("token_embd.weight", &[n, WORDS], 1.0);
    tensor("output_norm.weight", &[n], 0.0);
    tensor("output.weight", &[n, WORDS], 0.3);
    for l in 0..4 {
        let mut t = |name: &str, dims: &[u64], size: f32| tensor(&format!("blk.{l}.{name}"), dims, size);
        t("attn_norm.weight", &[n], 0.0);
        t("post_attention_norm.weight", &[n], 0.0);
        if l < 2 {
            t("attn_qkv.weight", &[n, 512], 0.2);
            t("attn_gate.weight", &[n, 256], 0.2);
            t("ssm_beta.weight", &[n, 2], 0.2);
            t("ssm_alpha.weight", &[n, 2], 0.2);
            t("ssm_dt.bias", &[2], 0.2);
            t("ssm_a", &[2], 0.2);
            t("ssm_conv1d.weight", &[4, 1, 512], 0.5);
            t("ssm_norm.weight", &[128], 0.0);
            t("ssm_out.weight", &[256, n], 0.2);
        } else {
            t("attn_q.weight", &[n, 512], 0.2);
            t("attn_k.weight", &[n, 256], 0.2);
            t("attn_v.weight", &[n, 256], 0.2);
            t("attn_q_norm.weight", &[128], 0.0);
            t("attn_k_norm.weight", &[128], 0.0);
            t("attn_output.weight", &[256, n], 0.2);
        }
        for part in ["gate", "up", "down"] { t(&format!("ffn_{part}.weight"), &[n, 128], 0.2); }
        if l == 3 {
            t("nextn.eh_proj.weight", &[2 * n, n], 0.2);
            for part in ["enorm", "hnorm", "shared_head_norm"] { t(&format!("nextn.{part}.weight"), &[n], 0.0); }
        }
    }
    let mut file = b"GGUF".to_vec();
    file.extend(3u32.to_le_bytes());
    file.extend(tensors.to_le_bytes());
    file.extend(count.to_le_bytes());
    file.extend(keys);
    file.extend(heads);
    while file.len() % 32 != 0 { file.push(0); }
    file.extend(body);
    std::fs::write(path, file).unwrap();
}

fn with_tiny(name: &str, work: impl Fn(&mut GpuModel<'_>, &[u32])) {
    let path = std::env::temp_dir().join(format!("anvillm-copy-{}-{name}.gguf", std::process::id()));
    tiny(&path);
    {
        let file = Gguf::open(&path).unwrap();
        let model = Model::load(&file).unwrap();
        let mut gpu = GpuModel::load(&model, Box::new(processor::Processor), 512, 64, 0, 1).unwrap();
        assert!(gpu.can_copy() && gpu.has_delta() && gpu.nsnap == 1);
        let prompt: Vec<u32> = (0..40).map(|i| (i * 37 + 11) % WORDS as u32).collect();
        work(&mut gpu, &prompt);
    }
    let _ = std::fs::remove_file(path);
}

fn best(logits: &[f32]) -> u32 { (0..logits.len()).max_by(|&a, &b| logits[a].total_cmp(&logits[b])).unwrap() as u32 }

/// Reads the prompt token by token, the draft head too. Gives the first token of the reply.
fn start(gpu: &mut GpuModel<'_>, prompt: &[u32]) -> u32 {
    gpu.reset().unwrap();
    gpu.step(prompt[0]).unwrap();
    let mut next = 0;
    for &t in &prompt[1..] { next = gpu.check_copied(t, 0, &[], &mut Sampler::greedy()).unwrap().1; }
    gpu.reply_base = prompt.to_vec();
    next
}

/// `count` tokens after the prompt, one plain step for each, and the numbers of each step.
fn plain(gpu: &mut GpuModel<'_>, prompt: &[u32], count: usize) -> (Vec<u32>, Vec<Vec<f32>>) {
    let (mut tokens, mut logits) = (vec![start(gpu, prompt)], Vec::new());
    for i in 0..count {
        logits.push(gpu.step(tokens[i]).unwrap());
        tokens.push(best(&logits[i]));
    }
    (tokens, logits)
}

fn far(a: &[f32], b: &[f32]) -> f32 { a.iter().zip(b).map(|(a, b)| (a - b).abs()).fold(0.0, f32::max) }

/// The head's own numbers for the token after `t`, from where the last step left it.
fn head_logits(gpu: &mut GpuModel<'_>, t: u32, row: usize) -> Vec<f32> {
    let mut first = std::mem::take(&mut gpu.mtp.as_mut().unwrap().pend);
    if first.len() != row { first.clear(); }
    first.push(t);
    let rows = gpu.row_ptr(row + 1 - first.len());
    gpu.mtp_run_inner(&first, rows, true, false).unwrap();
    gpu.gpu.get::<f32>(&gpu.logits, 0, WORDS as usize).unwrap()
}

/// A copy of every size, wrong at every place, leaves the model and its draft head where plain steps leave them.
#[test]
fn a_copy_wrong_anywhere_changes_nothing() {
    with_tiny("wrong", |gpu, prompt| {
        let (tokens, logits) = plain(gpu, prompt, 24);
        assert!(tokens.iter().collect::<std::collections::HashSet<_>>().len() > 5, "too dull a text: {tokens:?}");
        let greedy = || Sampler::greedy();
        // The head after usual steps without a guess that was right, for each place.
        let mut heads = Vec::new();
        for at in 1..=17 {
            let first = start(gpu, prompt);
            let (mut next, mut row) = (first, 0);
            for _ in 0..at { (_, next, row) = gpu.check_copied(next, row, &[], &mut greedy()).unwrap(); }
            assert_eq!(next, tokens[at]);
            heads.push(head_logits(gpu, next, row));
        }
        let (mut worst, mut worst_head) = (0f32, 0f32);
        for size in [1, 2, 3, 7, 15] {
            for right in 0..=size {
                let first = start(gpu, prompt);
                let mut guess = tokens[1..=size].to_vec();
                if right < size { guess[right] = (guess[right] + 1) % WORDS as u32; }
                let (fed, next, row) = gpu.check_copied(first, 0, &guess, &mut greedy()).unwrap();
                assert_eq!((fed.as_slice(), next), (&tokens[..=right], tokens[right + 1]), "{size} copied, {right} right");
                assert_eq!(gpu.pos, prompt.len() + right + 1);
                let head = head_logits(gpu, next, row);
                assert_eq!(gpu.mtp.as_ref().unwrap().pos, gpu.pos, "the head stands behind");
                worst_head = worst_head.max(far(&head, &heads[right]));
                worst = worst.max(far(&gpu.step(next).unwrap(), &logits[right + 1]));
            }
        }
        assert_eq!((worst, worst_head), (0.0, 0.0), "the same bits");
    });
}

/// Whole replies, with copies chosen by the policy among the head's own guesses: the same tokens, and the next
/// message goes on from them.
#[test]
fn replies_with_copies_are_the_same() {
    with_tiny("whole", |gpu, prompt| {
        let (tokens, _) = plain(gpu, prompt, 200);
        // The chat already holds most of the reply, with a wrong token here and there.
        let mut chat = tokens[..180].to_vec();
        for at in (9..180).step_by(23) { chat[at] = (chat[at] + 1) % WORDS as u32; }
        let mut copies = CopyGuesses::new(vec![], WORDS as usize);
        for most in [200, 150, 41, 40, 39, 38, 2, 1] {
            let mut smp = Sampler::greedy();
            let (mut next, mut row, mut fed) = (start(gpu, prompt), 0, Vec::new());
            copies.for_reply(&[chat.as_slice(), prompt].concat());
            while fed.len() < most {
                let step = gpu.copy_spec_step(&mut copies, next, row, most - fed.len(), &mut smp).unwrap();
                fed.extend_from_slice(&step.0);
                (next, row) = (step.1, step.2);
            }
            let fed_most = fed.len();
            assert_eq!(fed, tokens[..fed_most]);
            assert!(fed_most <= most + 1);
            gpu.keep_reply(&fed, row, 0).unwrap();
            assert_eq!(gpu.saved_ids, [prompt, &fed].concat(), "the next message goes on from here");
            assert_eq!(gpu.mtp.as_ref().unwrap().pos + 1, gpu.pos);
        }
        println!("{:?}", copies.copied);
        assert!(copies.copied.right > 50 && copies.copied.right < copies.copied.guessed, "{:?}", copies.copied);
    });
}
