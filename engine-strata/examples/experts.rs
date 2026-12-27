//! How long the processor needs for experts, alone, without the graphics card.
//!
//! `experts <model>`: 2 tokens a time as in a guessed step, 1 or 3 experts a layer, all of them already in RAM.

use std::time::Instant;

use anvillm_engine_strata as strata;
use rusting_strata::cpu_moe::MultiExpertScratch;
use rusting_strata::model::Model;

fn main() -> anyhow::Result<()> {
    let file = strata::open_gguf(std::path::Path::new(&std::env::args().nth(1).expect("the model file")))?;
    let model = Model::load(&file)?;
    let (layers, width) = (40, model.cfg.n_embd);
    for name in ["ffn_gate_exps.weight", "ffn_up_exps.weight", "ffn_down_exps.weight"] {
        let one = model.w.layer(5, name)?.expert(0, model.cfg.n_expert);
        println!("{name} {:?}, {} bytes an expert", one.ty, one.data.len());
    }
    let activation = |seed: usize| -> Vec<f32> { (0..width).map(|i| ((i * 7919 + seed * 104_729) % 2003) as f32 / 1001.5 - 1.0).collect() };
    let hidden = vec![activation(1), activation(2)];
    // `both`: how many of the experts both tokens want.
    let picks = |il: usize, count: usize, both: usize| -> Vec<Vec<(usize, f32)>> {
        let expert = |i: usize| (il * 37 + i * 61) % model.cfg.n_expert;
        let first = (0..count).filter(|&i| i < both || i % 2 == 0).map(|i| (expert(i), 0.1)).collect();
        let second = (0..count).filter(|&i| i < both || i % 2 == 1).map(|i| (expert(i), 0.2)).collect();
        vec![first, second]
    };
    for threads in [1, 5, 6] {
        let pool = rayon::ThreadPoolBuilder::new().num_threads(threads).build()?;
        pool.install(|| {
            let mut scratch = MultiExpertScratch::new();
            for (count, both) in [(1, 0), (1, 1), (3, 0), (3, 3)] {
                let (mut time, mut sum) = (0.0, 0.0f64);
                for round in 0..6 {
                    let begin = Instant::now();
                    for il in 0..layers {
                        let out = scratch.run(&model, il, &hidden, &picks(il, count, both)).expect("the fused way");
                        sum += out.iter().map(|&x| x as f64).sum::<f64>();
                    }
                    if round > 0 {
                        time += begin.elapsed().as_secs_f64();
                    }
                }
                println!("{threads:>2} threads, {both} of {count} shared: {:>4.0} us an expert | {:016x}", time / (5 * layers * count) as f64 * 1e6, sum.to_bits());
            }
        });
    }
    Ok(())
}
