<p align="center">
  <img src="docs/pictures/forge.gif" width="720" alt="A forge in the evening: a fire, an anvil, a hammer and a sleeping cat">
</p>

# AnviLLM

A private AI chat app for Windows that runs locally on your PC. It works offline, requires no account, and keeps your chats private, unless you choose to connect a cloud model.

It started as a small terminal app I built for myself so I could work on projects with an AI when I didn't have internet. Now it has a proper window, a forge with a glowing fire, and a brain that lights up while it thinks.

* **No server needed.** The inference engine is built right into AnviLLM, so there's no llama.cpp, Ollama, or LM Studio to install or run in the background. Already have one running? You can connect to it if you want.
* **Fast.** Powered by [RustingStrata](https://github.com/RustingStudio/RustingStrata), an engine built for running models larger than your GPU's memory. A 35-billion-parameter model generates 40 to 43 tokens per second in tests on a laptop GPU with 6 GB of VRAM, and up to 49 in real chats on the same laptop. (49 is the highest seen in use, with an earlier version. It is not a benchmark.)
* **Lightweight.** The app itself uses 29 MB of RAM when idle and 64 MB while generating answers. It's written in Rust with no embedded web browser. The model comes on top of this and uses your GPU and system RAM.
* **Opens in an instant.** The window shows after 0.1 seconds, with no loading screen. You can start typing right away, and the first response begins about 4 seconds after launch when the model was used recently. The very first start [takes longer](#quick-start).

---

## What it does

*"Local model only" refers to models running in AnviLLM's built-in engine, rather than a cloud API or external server.*

### Working with files
* Reads, searches, writes, and edits files inside the folder you choose
* Highlights edits in red and green, and waits for your approval in Default mode
* Undo and redo for files modified by a response
* Compiles and runs tests using `cargo`, `rustc`, `gcc`, `clang`, and `cl`
* Checks HTML, JavaScript, Python, and JSON files for syntax errors
* Opens generated files (like a webpage or image) automatically, after asking, or never
* **Three permission modes:** **Default** asks before every tool call. **Auto** asks before commands, checks, and edits to build files. **Yolo** also runs commands without asking, and only asks before opening a program or script

### Chats
* Organize chats into projects, each with its own working folder and custom instructions
* Search across all chats by title and message text
* Edit a prompt, regenerate the last answer, or reply to a specific part of a message
* Type your next message while the AI is still generating its response
* Automatically frees up context space when a chat gets long, and shows you what the model can no longer see
* Use your own notes and past chats as context with `/rag` *(local model only)*

### Responses
* **Four reasoning levels:** Extra high, High, Low, and Off. You can expand and read the model's thought process
* Renders tables, syntax-highlighted code, and basic math formulas
* Reads images and text files: attach, paste, or drag and drop them *(cloud models and external servers must support images on their own)*
* Collapses long pasted text into a compact card
* Can react to your messages with an emoji

### Under the hood
* **The brain:** Dots represent parts of the model and light up when a step uses them. [How the brain works](docs/GUIDE.md#how-the-brain-works) *(local model only)*
* Shows the generation speed (decode) below each answer, and the prompt-processing speed (prefill) for longer prompts *(prefill: local model only)*
* Displays how full the context window is and what's taking up space
* Sends a desktop notification when a long response finishes or a tool is waiting for approval

### Make it yours
* Configure model settings in the UI, via startup flags, or in a config file. Each model remembers its own settings *(local model only)*
* **Auto tune (beta):** Tests two speed settings on your hardware, the number of processor threads and how far the model guesses ahead, and keeps the fastest *(local model only)*
* Four text sizes and four fonts
* A forge on the start screen that changes with the time of day
* Slash commands (`/`) and keyboard shortcuts

### Other models, if you want
* **Cloud APIs:** Connect a cloud provider using your own API key. Your chats are sent to that provider, and the window clearly indicates this. Keys are stored in Windows Credential Manager
* **Local servers:** Connect to an existing server on your machine, such as llama.cpp, LM Studio, or Ollama *(these three are currently untested)*

https://github.com/user-attachments/assets/24c147bc-7f8e-4d5e-abd1-76f3fa35d4ee

*The brain, while the local model writes code*

![A proposed file change, before it is approved](docs/pictures/change.png)

---

## How fast is it?

Benchmarked on a laptop with 16 GB of RAM and a 27 GB model (Qwen4 35B-A3B, Heretic v3, `GSQ-RCO-IQ3_XXS`).

| Metric | Speed / Time |
| :--- | :--- |
| **Decode (generation)** | 40.2 tokens/sec (story), 43.0 tokens/sec (code) |
| **Prefill (prompt reading)** | 367 tokens/sec (4,700 tokens), 382 tokens/sec (19,000 tokens) |
| **Startup to window** | 0.1 seconds |
| **Startup to first token** | 4 seconds, when the model was used recently (not on the very first start) |
| **RAM of the app itself** | 29 MB idle, 64 MB while answering |

*Specs: NVIDIA GTX 1660 Ti (6 GB VRAM), AMD Ryzen 5 4600H, 16 GB RAM, plugged into power. Measured with AnviLLM 0.39.0 on December 26, 2026. The speeds are the median of five runs. The first launch after a reboot takes longer and was not measured.*

---

## System requirements

* **OS:** Windows 11, 64-bit *(Linux support is coming)*
* **GPU:** NVIDIA GTX 16 or RTX 20 series or newer. GTX 10 cards are not supported by the installer. Needs official NVIDIA drivers *(NVIDIA only for now, tested on 6 GB VRAM)*
* **Memory & storage:** 16 GB of system RAM and an SSD with enough free space for the model (27 to 53 GB, see the table below)
* **CPU:** A processor with AVX2 support (such as AMD Ryzen, or Intel Core 4th Gen and newer)
* **Model:** Downloaded separately, see [Download the model](#download-the-model)

To check your hardware, press `Ctrl+Shift+Esc` and open the **Performance** tab: **Memory** shows your RAM, and **GPU** shows your graphics card and dedicated GPU memory (VRAM).

*This has only been tested on one machine so far. If it doesn't work on yours, please open an issue.*

---

## Which model file should I get?

AnviLLM's built-in engine currently supports one model: [**Qwen4 35B-A3B**](https://huggingface.co/Qwen/Qwen4-35B-A3B) in GGUF format. It comes in several quantization sizes. Larger files preserve more of the original model, but require more memory.

| System RAM | GPU VRAM | Quantization | Part 1 | Part 2 | Total download |
| :--- | :--- | :--- | :--- | :--- | :--- |
| 16 GB | 6 GB | [GSQ-RCO-IQ3_XXS](https://huggingface.co/ISTA-DASLab/Qwen4-35B-A3B-GSQ-RCO-GGUF) | 15.5 GB | 11.5 GB | 27.1 GB |
| 16 GB | 8 GB | [GSQ-RCO-Q3_K](https://huggingface.co/ISTA-DASLab/Qwen4-35B-A3B-GSQ-RCO-GGUF) | 16.6 GB | 11.5 GB | 28.1 GB |
| 16 GB | 12 GB | [GSQ-RCO-Q4_K_S](https://huggingface.co/ISTA-DASLab/Qwen4-35B-A3B-GSQ-RCO-GGUF) | 20.9 GB | 11.5 GB | 32.4 GB |
| 16 GB | 16 GB | [UD-Q4_K_XL](https://huggingface.co/unsloth/Qwen4-35B-A3B-GGUF/tree/main/UD-Q4_K_XL) | 24.7 GB | 11.5 GB | 36.2 GB |
| 32 GB | 6 or 8 GB | [UD-Q4_K_XL](https://huggingface.co/unsloth/Qwen4-35B-A3B-GGUF/tree/main/UD-Q4_K_XL) | 24.7 GB | 11.5 GB | 36.2 GB |
| 32 GB | 12 GB+ | [UD-Q5_K_M](https://huggingface.co/unsloth/Qwen4-35B-A3B-GGUF/tree/main/UD-Q5_K_M) | 27.0 GB | 15.4 GB | 42.4 GB |
| 64 GB | 6 GB+ | [UD-Q6_K_XL](https://huggingface.co/unsloth/Qwen4-35B-A3B-GGUF/tree/main/UD-Q6_K_XL) | 30.5 GB | 21.8 GB | 52.2 GB |

* **What has been tested:** One PC (16 GB RAM, 6 GB VRAM) using one file: [Heretic v3](https://huggingface.co/OS-Software/Qwen4-35B-A3B-Uncensored-Heretic-v3-GGUF) in `GSQ-RCO-IQ3_XXS`. This is a modified version of the model with most refusals removed. Its model card notes that it is more likely to generate harmful content and is intended for research only. The file in the first row of the table is the version without that modification. It has the same size, and Heretic's model card says that the format is the same.
* **What is calculated:** Every row in the table, including the first. Part 1 must fit into your combined system RAM and GPU VRAM with 8 GB of headroom, matching what the tested PC has free. Part 2 is a lookup table read from your SSD as needed. With 32 GB of RAM or more, larger files than those listed also fit. With 8 GB of RAM and up to 8 GB of VRAM, none of these files fit.

**About the quantizations:**
* **GSQ-RCO** is created by ISTA-DASLab. It selects a data type for each part of the model within a target size and learns how to round the weights. In their benchmarks, `IQ3_XXS` scored 76.1 on average, compared to 75.9 for the original model. They measured this with their 41.0 GB Part 2 file, not the 11.5 GB file above.
* **UD** is created by Unsloth.
* *File sizes were recorded in December 2026.*

---

## Download the model

These instructions are for the first row of the table (**16 GB RAM / 6 GB VRAM**):

1. Create a new folder on an SSD with at least 30 GB of free space, such as `C:\AnviLLM\models` (any folder will work).
2. Download these two files into that folder:
   * [**Part 1** (15.5 GB)](https://huggingface.co/ISTA-DASLab/Qwen4-35B-A3B-GSQ-RCO-GGUF/resolve/main/Qwen4-35B-A3B-GSQ-RCO-IQ3_XXS-00001-of-00002.gguf?download=true) from ISTA-DASLab
   * [**Part 2** (11.5 GB)](https://huggingface.co/unsloth/Qwen4-35B-A3B-GGUF/resolve/main/UD-Q4_K_XL/Qwen4-35B-A3B-UD-Q4_K_XL-00002-of-00002.gguf?download=true) from Unsloth

   *Why two sources? Part 2 is a separate lookup table for the same Qwen model. ISTA-DASLab only offers it in 21.8 GB and 41.0 GB sizes, whereas Unsloth provides the same table in 11.5 GB, the size and type that the tested model uses. This exact pair hasn't been tried in AnviLLM yet. If you prefer to get both parts from ISTA-DASLab, download [their 21.8 GB Part 2 file](https://huggingface.co/ISTA-DASLab/Qwen4-35B-A3B-GSQ-RCO-GGUF/resolve/main/ngram/Qwen4-35B-A3B-ngram-Q8_0.gguf?download=true) instead and rename it the same way. That requires around 40 GB of space and hasn't been tested in AnviLLM yet.*

3. By default, Windows hides file extensions. To make them visible, open File Explorer and select **View > Show > File name extensions** at the top.
4. Rename Part 2 so both filenames match except for the part number. Right-click it, choose **Rename**, and paste:

   ```
   Qwen4-35B-A3B-GSQ-RCO-IQ3_XXS-00002-of-00002.gguf
   ```

   Make sure the name ends in `.gguf` only once, not `.gguf.gguf`.

Your folder should now contain:
* `Qwen4-35B-A3B-GSQ-RCO-IQ3_XXS-00001-of-00002.gguf`
* `Qwen4-35B-A3B-GSQ-RCO-IQ3_XXS-00002-of-00002.gguf`

*(Optional)* If you want AnviLLM to read images, also download [the vision file (0.9 GB)](https://huggingface.co/unsloth/Qwen4-35B-A3B-GGUF/resolve/main/mmproj-BF16.gguf?download=true) into the same folder.

**For other rows in the table:**
* **GSQ-RCO-Q3_K and GSQ-RCO-Q4_K_S:** Part 1 has a different filename on [ISTA-DASLab's page](https://huggingface.co/ISTA-DASLab/Qwen4-35B-A3B-GSQ-RCO-GGUF/tree/main). Part 2 is the same Unsloth file as above. Rename it to match Part 1's filename.
* **UD files:** The link opens a page containing both parts. Download both files and leave their filenames as they are.

---

## Install

1. Download the installer, `AnviLLM-0.40.0.msi` (58.7 MB), from the [Releases page](https://github.com/r00tw00t/AnviLLM/releases).
2. Double-click it. The installer isn't code-signed, so Windows may show a warning. In a blue SmartScreen window, click **More info**, then **Run anyway**.
3. Wait for the progress bar. There is nothing to choose. AnviLLM is installed for your Windows account only, in `%LOCALAPPDATA%\Programs\AnviLLM`, and needs no administrator rights. The installer closes by itself when it is done, without a last page.
4. Open the Start menu. **AnviLLM** is there now. The [Quick start](#quick-start) shows what to do next.

To remove it, open **Settings > Apps > Installed apps** in Windows. Your chats and settings stay on the PC. *(Removing it hasn't been tried yet.)*

The installer contains the program without a model. You download the model separately, see [Download the model](#download-the-model).

SHA-256 of the installer: `02C07D30A9A123083EADC7802142FCF0F350F477312DC29B2E6C054322E80D95`

You can also build AnviLLM yourself, see [docs/CODE.md](docs/CODE.md#build-it).

---

## Quick start

You need the model files first, see [Download the model](#download-the-model).

**Open the settings.** Start **AnviLLM** from the Start menu. Click the three lines at the top left (1), then **File** (2) and **Settings** (3). `Ctrl` + `,` does the same.

<img src="docs/pictures/start-1-settings.png" width="560" alt="The menu at the top left, with File and Settings marked">

**Choose the model file.** Click **Model** (4), then **Choose** next to **Model file** (5).

<img src="docs/pictures/start-2-choose.png" width="760" alt="The Model page of the settings, with the Choose button next to Model file marked">

Two files belong to the model. Pick the one with `00001` in its name:

| File | |
| :--- | :--- |
| `Qwen4-35B-A3B-GSQ-RCO-IQ3_XXS-00001-of-00002.gguf` | ✅ **Choose this one** |
| `Qwen4-35B-A3B-GSQ-RCO-IQ3_XXS-00002-of-00002.gguf` | ❌ Not this one. AnviLLM finds it by itself |
| `mmproj-BF16.gguf` | Only for **File for pictures**, if you want AnviLLM to read images |

**Load it.** Check that the name ends in `-00001-of-00002.gguf` (6), then click **Load it again** at the bottom (7).

<img src="docs/pictures/start-3-load.png" width="760" alt="The same page with the chosen file, and the button Load it again marked at the bottom">

> **The first start takes longer.** AnviLLM prepares the engine for your graphics card, which took about 5 and a half minutes on the test laptop. The window shows "Loading 0 %" during that time. Leave it open. This happens only once.

**Write something.** Press `Esc` to close the settings, type a message in the box at the bottom, and press `Enter`. You can write while the model loads, and your message waits for it.

**If it doesn't work:**
* **"split model; open its first shard"**: the file with `00002` was chosen. Choose the one with `00001`, and click **Load it again**.
* **"No model is chosen yet"**: choose the model file as described above.
* **Any other message while loading**: check that both files are in the same folder, and that their names differ only by the `00001` / `00002` number.

See [docs/GUIDE.md](docs/GUIDE.md) for everything else.

---

## Good to know

* **It asks for permission first.** By default, AnviLLM asks before using any tool. In **Auto** mode, it reads and edits files automatically, but still asks before running commands. In **Yolo** mode, it runs commands without asking too, and only asks before it opens a program or script.
* **It can make mistakes.** Review what the model wants to do before clicking **Allow**.
* **Fan noise.** Running a local model uses both your GPU and CPU, so the fans speed up while it generates answers.

---

## License

AnviLLM is **free, with open code**. You are free to use, modify, and share it, though you may not sell it or anything that is mostly AnviLLM. See [LICENSE](LICENSE) for the exact terms (MIT License with the Commons Clause).

### Credits & third-party software
* Uses RustingStrata by Vasyl Trefilov as the inference engine, under its [own license](engine-strata/vendor/rusting_strata/LICENSE.md). [What was changed in it](engine-strata/CHANGES-TO-RUSTINGSTRATA.md)
* Thanks to [ISTA-DASLab](https://huggingface.co/ISTA-DASLab) for **GSQ-RCO**, the quantization format AnviLLM is tested with
* UI built with [Slint](https://slint.dev)
* **The brain:** ["Brain Model"](https://3d.nih.gov/entries/3DPX-002739) by Nevit Dilmen, [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/), simplified into dots and lines
* **Fonts:** Inter, Geist, Source Serif 4, and JetBrains Mono, SIL Open Font License
* Built with many Rust crates. "All licenses" under **About** in the app shows every license text

---

## Support AnviLLM

AnviLLM is free. Donations go through [Ko-fi](https://ko-fi.com/r00tw00t).

Made by **r00tw00t**
