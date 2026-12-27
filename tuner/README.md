# Auto tune

`anvillm-tune.exe` takes a beginner from nothing to a model that answers, without a word about context
windows or other settings. It looks at the computer, suggests a model that runs on it, loads it, checks it and
sets everything. A speed test then finds the fastest settings, for those who want it. It is a program of its
own. AnviLLM only has a button that starts it, and lets go of its model meanwhile. The button is there when
`anvillm-tune.exe` lies beside `anvillm-gui.exe` (on Linux `anvillm-tune` beside `anvillm`). What the computer is made of comes from
`computer.rs` and `setup/disk.rs`, for Linux in a file of their own each.

Without a model it opens with the suggestion, otherwise with the speed test. "Get another model" (`ui/another.slint`)
is on that page and on the one with the result.

The top bar (`ui/top_bar.slint`, `src/top_bar.rs`) is drawn like the one of AnviLLM, with its window buttons
(`ui/window_buttons.slint` there). `src/frame.rs` and `src/icon.rs` of AnviLLM are used as they are: they tell
Windows which part moves the window, and give it the icon in the right size.

## Getting a model (`src/setup/`)

| File | Job |
|---|---|
| `data/models.json` | The models: files, sizes, SHA-256, and the computers that each one runs on. From the smallest to the best |
| `fit.rs` | The best one that fits, and one smaller one to choose instead |
| `disk.rs` | Free room, and drives that are hard disks |
| `folder.rs`, `awake.rs` | Choosing a folder, and no sleep during a download. On Linux over the desktop's portal and `systemd-inhibit` |
| `fetch.rs`, `whole.rs` | The room first, then file by file, each one checked by its SHA-256 before it gets its name |
| `pieces.rs` | One file over 8 connections at once, in pieces of 32 MB |
| `configure.rs` | Sets everything in `anvillm-model.json` |
| `made_up.rs` | A site on this computer with small files, for the tests and `--simulated` |

- **Another model** is a few lines in `data/models.json` and nothing in the code. `fits` lists pairs of GB of RAM
  and GB of the card's memory, and one of them has to be reached. `settings` takes any setting of `src/options/list/`
  that has to differ from its default. The files are pinned to one commit, so that the SHA-256 stays right.
  Without the first part and the second one having the same name the engine doesn't find the second: `save_as`.
- **Nothing goes online before "Download" is pressed**, and then only to Hugging Face. No key and nothing about the
  user goes along.
- **A download goes on where it stopped**: after a broken connection by itself, after a stop or a restart with
  another click. Until a file is whole and checked its name ends in `.part`,
  and a small file beside it says how much of each piece is there. The computer doesn't go to sleep meanwhile.
- **8 connections at once**: Hugging Face names no limit for the speed, but a single connection, like that of a browser,
  can be far slower than the line. One user with 500 Mbit/s got about 7. Hugging Face allows 3,000 requests in
  5 minutes without an account; this makes about 1,200 at 1 Gbit/s. Its own client, `hf-xet`, is left out: it is
  another large library, and its users have reported stops on Windows. How fast this is there has not been measured yet.
- **The folder** is `AnviLLM models` in the user's own folder, or on the drive with the most room if it is too
  full there. 5 GB stay free. It can be changed.
- **Every file that it loads is noted** (`../src/downloads.rs`) before the first byte, so that uninstalling AnviLLM can offer
  to delete it. A file that was there already isn't noted, because it may be the user's own.
- **Settings**: the model, its pictures file, its name, and one thread for each real core of the processor. The
  context window, K/V types and the room on the graphics card have defaults that are right for Qwen4. Small models bring
  their own values in `data/models.json`: a context of 16,384, no guessing, and their maker's temperature, top-p and top-k. What the
  user has set stays: the model before this one keeps its settings, and one can go back to it in the settings.
- The table of computers is that of the README on GitHub. **Only 16 GB with a 6 GB card has been tried**, with another
  file of the same size. The other rows are calculated. ISTA's first part with Unsloth's second one has not been tried yet.

- **Weak computers** get Qwen3.5: 4B with a card from 4 GB, 2B on the processor without a card that can be used. A line
  under the offer says so, and what Qwen4 would need. On a processor the speed test reads a shorter text, and no
  answer takes longer than 20 seconds. 4B on a real card has not been tried yet.

## What it tunes

| Setting | Why it differs | What it tries |
|---|---|---|
| `threads` | Processors have other numbers of cores | Half of the real cores up to all of them, as RustingStrata's `calibrate` does, and all threads of the processor |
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
- It doesn't start on battery power, and nothing goes online for it.

## From RustingStrata

RustingStrata by Vasyl Trefilov has a speed search of its own, `rustingstrata calibrate`, and loads models for its chat
page. Taken from there, in `src/from_strata/` and under its license: the download of a part of a file (`hf.rs`), how real cores
are counted, and which numbers of threads are tried (`main.rs`). Its search itself is not used. It mixes prefill and
decode into one score, also tries the prefill chunk, and accepts 2 %, where two runs here differ by up to 3 %. It has no
list of models that fit a computer. What was changed: `engine-strata/CHANGES-TO-RUSTINGSTRATA.md`, 18.

## Sharing a result

Auto tune is marked as beta until it has been tried on more kinds of computers. "Copy result" puts a few
lines on the clipboard for that: graphics card, processor, RAM, the two settings, decode and prefill. No name
of the user, the computer, a folder or the model's file is in it, and nothing is sent. The text is made in
`src/share.rs`, and the parts are looked up in `src/computer.rs`. The card is the first one of the NVIDIA
driver, which is the one that the engine uses.

## Build

    .\build-strata.ps1 build --release --features strata --manifest-path tuner\Cargo.toml --target-dir target-tune

Put `anvillm-tune.exe` beside `anvillm-gui.exe`. It needs the same DLLs and reads the same `anvillm-model.json`.
Without the feature, `anvillm-tune --simulated` goes through every step with a made-up computer, download and speeds.
`ANVILLM_TUNE_COMPUTER=32,12` makes that one with 32 GB of RAM and a 12 GB card. Tests: `cargo test` in here.

`src/options/`, `src/palette.rs`, `src/frame.rs`, `src/icon.rs` and `src/engine/strata/settings.rs` of the window are used as they are, so
the list of settings is in one place. Everything that touches the engine is in `src/measure.rs`.
