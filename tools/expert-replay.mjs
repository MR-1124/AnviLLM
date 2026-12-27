// Replays which experts stay on the card, from a recording of `speed.rs` (SPEED_TRACE=<file>), without the model.
// Usage: node tools/expert-replay.mjs <trace> <profile.f32>
// Prints for each rule the experts a step that were not on the card, the copies a step, and about how many
// milliseconds a step both take (MISS and COPY were measured with `experts.rs` and `speed.rs`).
import fs from 'fs'
const [trace, profile] = process.argv.slice(2)
const answers = []
for (const line of fs.readFileSync(trace, 'utf8').split('\n')) {
  if (line.startsWith('answer')) answers.push({ kind: line.slice(7).trim(), steps: [] })
  else if (line.trim()) answers.at(-1).steps.push(line.trim().split(/\s+/).map(Number))
}
const bytes = fs.readFileSync(profile)
const long0 = Array.from({ length: bytes.length / 4 }, (_, i) => bytes.readFloatLE(4 * i))
const N = 40 * 256, SLOTS = 2026, MISS = 0.13, COPY = 0.2

function replay({ every = 8, swaps = 64, keep = 0.95, ratio = 1.5, plus = 2, weight = 1, steady = 1280 }) {
  const counts = new Float64Array(N)
  for (let il = 0; il < 40; il++) {
    let sum = 0
    for (let e = 0; e < 256; e++) sum += long0[il * 256 + e]
    for (let e = 0; e < 256; e++) counts[il * 256 + e] = sum ? long0[il * 256 + e] * steady / sum : 0
  }
  const on = new Uint8Array(N)
  ;[...counts.keys()].sort((a, b) => counts[b] - counts[a]).slice(0, SLOTS).forEach(i => on[i] = 1)
  const out = []
  let all = 0
  let tokens = 0
  for (const { kind, steps } of answers) {
    let missed = 0, copies = 0, asked = 0
    for (const step of steps) {
      for (const i of new Set(step)) { asked++; if (!on[i]) missed++ }
      for (const i of step) counts[i] += weight
      const now = tokens + step.length / 320
      if (Math.floor(tokens / every) < Math.floor(now / every)) {
        for (let i = 0; i < N; i++) counts[i] *= keep
        let least = Infinity, most = 0
        for (let i = 0; i < N; i++) on[i] ? counts[i] < least && (least = counts[i]) : counts[i] > most && (most = counts[i])
        const hot = [], cold = []
        for (let i = 0; i < N; i++) {
          if (on[i]) { if (most >= ratio * counts[i] + plus) cold.push(i) } else if (counts[i] >= ratio * least + plus) hot.push(i)
        }
        hot.sort((a, b) => counts[b] - counts[a]); cold.sort((a, b) => counts[a] - counts[b])
        for (let j = 0; j < Math.min(swaps, hot.length, cold.length) && counts[hot[j]] >= ratio * counts[cold[j]] + plus; j++) { on[hot[j]] = 1; on[cold[j]] = 0; copies++ }
      }
      tokens = now
    }
    all += (missed * MISS + copies * COPY) / steps.length / answers.length
    out.push(`${kind} ${(missed / steps.length).toFixed(0).padStart(3)}/${(asked / steps.length).toFixed(0)} +${(copies / steps.length).toFixed(1).padStart(4)}`)
  }
  return [all, `${all.toFixed(1)} ms | ${out.join(' | ')}`]
}
const rules = [{}]
for (const every of [2, 4]) for (const keep of [0.85, 0.9, 0.93, 0.95, 0.97]) for (const ratio of [1.2, 1.5, 2])
  for (const plus of [0.5, 1, 2, 3]) for (const steady of [1280, 8 * every / (1 - keep)]) rules.push({ every, keep, ratio, plus, steady: Math.round(steady) })
const results = rules.map(rule => [...replay(rule), rule])
const today = results[0]
results.sort((a, b) => a[0] - b[0])
for (const [, text, rule] of [today, ...results.slice(0, 14)]) console.log(JSON.stringify(rule).padEnd(64), text)
