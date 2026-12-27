# Auto tune

`anvillm-tune.exe` finds the fastest settings for AnviLLM on this computer, for people who don't want to
know what the settings mean. It is a program of its own. AnviLLM only has a button that starts it, and lets
go of its model meanwhile. The button is there when `anvillm-tune.exe` lies beside `anvillm-gui.exe`.

## What it tunes

| Setting | Why it differs | What it tries |
|---|---|---|
| `threads` | Processors have other numbers of cores | Half, all and a third of the processor's threads |
| `spec-draft-n-max`, `spec-type` | A guess costs more on some computers than it saves | No guess, 1 and 2 tokens |

Left out on purpose:

- Room for experts on the graphics card: the engine sets it from what is free. Too much looks fine and
  makes prefill 5 to 6 times slower.
- The chunk of prefill (`ubatch-size`): a bigger one takes the card's memory away from the experts, so it
  gives prefill and costs decode. It could be added to `plan.rs` once the engine makes room for it by itself.
- K/V types, model and answer settings: they change the answers.

## How it decides

- One run to warm up, one with the settings of now, then one for each candidate.
- A candidate has to decode at least 3 % faster, and prefill may not be more than 3 % slower. A card that is
  too full shows in prefill, so such settings never win.
- The winner runs against the old settings twice more, taking turns. Only if it wins again, it is saved.
- A setting that the user has written into the file or given as a flag is never changed. What Auto tune
  has set is noted in `anvillm-tune.json`, and "Back to the defaults" takes only that out again.
- Every measurement is a process of its own (`ANVILLM_TUNE_RUN`), because the engine takes the number of
  threads only once. It ends without saving which experts were used, so the tests don't change what the
  engine has learned from the user's chats.
- It doesn't start on battery power. Nothing goes online.

## Sharing a result

Auto tune is marked as beta until it has been tried on more kinds of computers. "Copy result" puts a few
lines on the clipboard for that: graphics card, processor, RAM, the two settings, decode and prefill. No name
of the user, the computer, a folder or the model's file is in it, and nothing is sent. The text is made in
`src/share.rs`, and the parts are looked up in `src/computer.rs`. The card is the first one of the NVIDIA
driver, which is the one that the engine uses.

## Build

    .\build-strata.ps1 build --release --features strata --manifest-path tuner\Cargo.toml --target-dir target-tune

Put `anvillm-tune.exe` beside `anvillm-gui.exe`. It needs the same DLLs and reads the same `anvillm-model.json`.
Without the feature, `anvillm-tune --simulated` shows the window with made-up speeds. Tests: `cargo test` in here.

`src/options/`, `src/palette.rs` and `src/engine/strata/settings.rs` of the window are used as they are, so
the list of settings is in one place. Everything that touches the engine is in `src/measure.rs`.
