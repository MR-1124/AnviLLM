<p align="center">
  <img src="docs/pictures/forge.gif" width="720" alt="A forge in the evening: a fire, an anvil, a hammer and a sleeping cat">
</p>

# AnviLLM

A private AI chat app for Windows (and Linux, as a test version) that runs locally on your PC. It works offline, requires no account, and keeps your chats private, unless you choose to connect a cloud model.)

It started as a small terminal app I built for myself so I could work on projects with an AI when I didn't have internet. Now it has a proper window, a forge with a glowing fire, and a brain that lights up while it thinks.

* **No server needed.** The inference engine is built right into AnviLLM, so there's no llama.cpp, Ollama, or LM Studio to install or run in the background. Already have one running? You can connect to it if you want.
* **Fast.** Powered by [RustingStrata](https://github.com/RustingStudio/RustingStrata), an engine built for running models larger than your GPU's memory. A 35-billion-parameter model generates 40 to 43 tokens per second in tests on a laptop GPU with 6 GB of VRAM, and up to 49 in real chats on the same laptop. (49 is the highest seen in use, with an earlier version. It is not a benchmark.)
* **Lightweight.** The app itself uses 29 MB of RAM when idle and 64 MB while generating answers. It's written in Rust with no embedded web browser. The model comes on top of this and uses your GPU and system RAM.
* **Opens in an instant.** The window shows after 0.1 seconds, with no loading screen. You can start typing right away, and the first response begins about 4 seconds after launch when the model was used recently.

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
* **Three permission modes:** **Default** asks before every tool call. **Auto** asks before commands, checks, and edits to build files. **YOLO** also runs commands without asking, and only asks before opening a program or script
* Set how many rounds of tools the model may use for one question before it pauses: 16, 50, 100, or no limit
* **Page check:** After making a web page, the model opens it in a hidden browser without internet, sees errors and how the page looks, and can fix it. Off by default, 130 MB to download *(Windows only)*
* **PDF and Word files:** Reads and searches the text of `.pdf`, `.docx`, and `.docm` files, in the folder or added to a chat

### Chats
* Organize chats into projects, each with its own working folder and custom instructions
* Search across all chats by title and message text
* Edit a prompt, regenerate the last answer, or reply to a specific part of a message
* Type your next message while the AI is still generating its response
* Automatically frees up context space when a chat gets long, and shows you what the model can no longer see
* Use your own notes (text, PDF, and Word files) and past chats as context with `/rag` *(local model only)*
* Save a chat as a Markdown file. Paths in it don't show your user name

### Responses
* **Four reasoning levels:** Extra high, High, Low, and Off. You can expand and read the model's thought process
* Renders tables, syntax-highlighted code, and basic math formulas
* Reads images and text files: attach, paste, or drag and drop them *(cloud models and external servers must support images on their own)*. AnviLLM says when the model can't see an image
* Collapses long pasted text into a compact card
* Can react to your messages with an emoji

### Under the hood
* **The brain:** Dots represent parts of the model and light up when a step uses them. [How the brain works](docs/GUIDE.md#how-the-brain-works) *(Qwen4 as a local model only)*
* Shows the generation speed (decode) below each answer, and the prompt-processing speed (prefill) for longer prompts *(prefill: local model only)*
* Unload the model with one button to free its RAM and VRAM. The next message loads it again *(local model only)*
* Displays how full the context window is and what's taking up space
* Sends a desktop notification when a long response finishes or a tool is waiting for approval

### Make it yours
* **Skills:** Folders with instructions for one kind of work, in the [Agent Skills](https://agentskills.io/specification) format (`SKILL.md`). One for 3D pages with three.js is included. Scripts in a skill are not run. Off by default
* **MCP servers:** Give the model tools from other programs on your PC, such as Playwright, Blender, or Godot. A server runs with your own rights, so only add programs you trust. Off by default
* **Power mode:** **eco** takes short breaks while the model works, so the GPU and CPU are busy less of the time. Answers take longer *(local model only)*
* **PLE file:** Use a lookup table (PLE or n-gram table) that is already on your PC, for example from Strata, in another folder or with another name *(local model only)*
* **Check for updates:** Asks GitHub for the newest version, only when you press the button. It downloads nothing
* Configure model settings in the UI, via startup flags, or in a config file. Each model remembers its own settings *(local model only)*
* **Auto tune (beta), get a model:** Suggests a model that fits your PC, also one without a graphics card, downloads it from Hugging Face, and sets it up. You can stop the download and go on later *(local model only)*
* **Guesses repeated text:** Writes a file again faster when it is already in the chat: decode 61 instead of 51 tokens per second on the test laptop *(Qwen4 on the graphics card only)*
* **Auto tune (beta), speed test:** Tests two speed settings on your hardware, the number of processor threads and how far the model guesses ahead, and keeps the fastest *(local model only)*
* Four text sizes and four fonts
* A forge on the start screen that changes with the time of day
* Slash commands (`/`) and keyboard shortcuts

### Other models, if you want
* **Cloud APIs:** Connect a cloud provider using your own API key. Your chats are sent to that provider, and the window clearly indicates this. Keys are stored in Windows Credential Manager or your Linux desktop's keyring
* **Local servers:** Connect to an existing server on your machine, such as llama.cpp, LM Studio, or Ollama *(these three are currently untested)*

https://github.com/user-attachments/assets/24c147bc-7f8e-4d5e-abd1-76f3fa35d4ee

*The brain, while the local model writes code*

![A proposed file change, before it is approved](docs/pictures/change.png)

---

## What it can't do yet

* **Browse the web by itself:** The model can't search or open websites, unless you add an MCP server that does
* **Run other programs as commands:** Only `cargo`, `rustc`, `gcc`, `clang`, `cc`, and `cl` work, so no Python, Node.js, Godot, or shell commands. An MCP server can add tools for other programs
* **See pictures inside PDF or Word files:** It reads only their text, so a scanned PDF without text doesn't work
* **Use AMD or Intel graphics cards:** The built-in engine needs an NVIDIA card for Qwen4. The small Qwen3.5 models also run on the processor
* **Run any model you like:** The built-in engine is made for Qwen4 35B-A3B, Qwen3.5 2B, and Qwen3.5 4B. Other models need a cloud service or another local engine
* **Run on macOS:** There are only versions for Windows and Linux
* **Update itself:** It can check for a new version, but you download it from the Releases page
* **Page check on Linux:** On Linux, the model can't open the web pages it makes to look for errors (the page check). That works on Windows only

---

## How fast is it?

Benchmarked on a laptop with 16 GB of RAM and a 27 GB model (Qwen4 35B-A3B, Heretic v3, `GSQ-RCO-IQ3_XXS`).

| Metric | Speed / Time |
| :--- | :--- |
| **Decode (generation)** | 40.2 tokens/sec (story), 43.0 tokens/sec (code) |
| **Prefill (prompt reading)** | 367 tokens/sec (4,700 tokens), 382 tokens/sec (19,000 tokens) |
| **Startup to window** | 0.1 seconds |
| **Startup to first token** | 4 seconds, when the model was used recently |
| **RAM of the app itself** | 29 MB idle, 64 MB while answering |

*Specs: NVIDIA GTX 1660 Ti (6 GB VRAM), AMD Ryzen 5 4600H, 16 GB RAM, plugged into power. Measured with AnviLLM 0.39.0 on December 26, 2026. The speeds are the median of five runs. The first launch after a reboot takes longer and was not measured.*

**Reported by a user**, measured with Auto tune's speed test:

| Graphics card | Processor | RAM | Model file | Decode | Prefill |
| :--- | :--- | :--- | :--- | :--- | :--- |
| RTX 5070 Laptop (8 GB of VRAM) | AMD Ryzen 9 8940HX | 48 GB | `UD-Q4_K_XL` | 65.3 tok/s | 628.5 tok/s |

---

## System requirements

* **OS:** Windows 11, 64-bit, or Linux with glibc 2.39 or newer (test version, tried on Debian 13 and Ubuntu 24.04)
* **GPU:** NVIDIA GTX 16 or RTX 20 series or newer, with 6 GB of VRAM or more. GTX 10 cards (GTX 1060 6 GB and up) work since 0.41.0, users with a GTX 1080 and a GTX 1060 report. Needs official NVIDIA drivers *(NVIDIA only for now, tested cards are listed below)*
* **Without a card like that:** The small model Qwen3.5 2B runs on the processor with 8 GB of RAM. Qwen3.5 4B needs 8 GB of RAM and an NVIDIA card with 4 GB of VRAM
* **Memory & storage:** For Qwen4, 16 GB of system RAM and an SSD with enough free space for the model (27 to 53 GB, see the table below)
* **CPU:** A processor with AVX2 support (such as AMD Ryzen, or Intel Core 4th Gen and newer)
* **Model:** Downloaded separately, see [Download the model](#download-the-model)

To check your hardware, press `Ctrl+Shift+Esc` and open the **Performance** tab: **Memory** shows your RAM, and **GPU** shows your graphics card and dedicated GPU memory (VRAM).

*AnviLLM has run on a GTX 1660 Ti, an RTX 4050 Laptop and an RTX 5070 so far, each with 16 GB of RAM, and on an RTX 5070 Laptop (8 GB of VRAM) with 48 GB of RAM. Users report that it also works on a GTX 1080 and a GTX 1060. If it doesn't work on your PC, please open an issue.*

---

## Which model file should I get?

AnviLLM's built-in engine supports [**Qwen4 35B-A3B**](https://huggingface.co/Qwen/Qwen4-35B-A3B) in GGUF format, and two small models for computers it doesn't fit: **Qwen3.5 2B** and **4B**. Qwen4 comes in several quantization sizes. Larger files preserve more of the original model, but require more memory.

| System RAM | GPU VRAM | Quantization | Part 1 | Part 2 | Total download |
| :--- | :--- | :--- | :--- | :--- | :--- |
| 8 GB | none | [Qwen3.5 2B, Q4_K_M](https://huggingface.co/unsloth/Qwen3.5-2B-GGUF) | 1.3 GB | none | 1.3 GB |
| 8 GB | 4 GB | [Qwen3.5 4B, IQ4_XS](https://huggingface.co/unsloth/Qwen3.5-4B-GGUF) | 2.5 GB | none | 2.5 GB |
| 16 GB | 6 GB | [GSQ-RCO-IQ3_XXS](https://huggingface.co/ISTA-DASLab/Qwen4-35B-A3B-GSQ-RCO-GGUF) | 15.5 GB | 11.5 GB | 27.1 GB |
| 16 GB | 8 GB | [GSQ-RCO-Q3_K](https://huggingface.co/ISTA-DASLab/Qwen4-35B-A3B-GSQ-RCO-GGUF) | 16.6 GB | 11.5 GB | 28.1 GB |
| 16 GB | 12 GB | [GSQ-RCO-Q4_K_S](https://huggingface.co/ISTA-DASLab/Qwen4-35B-A3B-GSQ-RCO-GGUF) | 20.9 GB | 11.5 GB | 32.4 GB |
| 16 GB | 16 GB | [UD-Q4_K_XL](https://huggingface.co/unsloth/Qwen4-35B-A3B-GGUF/tree/main/UD-Q4_K_XL) | 24.7 GB | 11.5 GB | 36.2 GB |
| 32 GB | 6 or 8 GB | [UD-Q4_K_XL](https://huggingface.co/unsloth/Qwen4-35B-A3B-GGUF/tree/main/UD-Q4_K_XL) | 24.7 GB | 11.5 GB | 36.2 GB |
| 32 GB | 12 GB+ | [UD-Q5_K_M](https://huggingface.co/unsloth/Qwen4-35B-A3B-GGUF/tree/main/UD-Q5_K_M) | 27.0 GB | 15.4 GB | 42.4 GB |
| 64 GB | 6 GB+ | [UD-Q6_K_XL](https://huggingface.co/unsloth/Qwen4-35B-A3B-GGUF/tree/main/UD-Q6_K_XL) | 30.5 GB | 21.8 GB | 52.2 GB |

* **What has been tested:** Two files. A user reported that `UD-Q4_K_XL` runs on a laptop with 48 GB of RAM and an RTX 5070 Laptop with 8 GB of VRAM. AnviLLM's own speed measurements and tests are from one PC (16 GB RAM, 6 GB VRAM) with [Heretic v3](https://huggingface.co/OS-Software/Qwen4-35B-A3B-Uncensored-Heretic-v3-GGUF) in `GSQ-RCO-IQ3_XXS`. This is a modified version of the model with most refusals removed. Its model card notes that it is more likely to generate harmful content and is intended for research only. The `GSQ-RCO-IQ3_XXS` file in the table is the version without that modification. It has the same size, and Heretic's model card says that the format is the same.
* **What is calculated:** Which Qwen4 file fits which PC in the table. Part 1 must fit into your combined system RAM and GPU VRAM with 8 GB of headroom, matching what the tested PC has free. Part 2 is a lookup table read from your SSD as needed. With 32 GB of RAM or more, larger files than those listed also fit. With 8 GB of RAM and up to 8 GB of VRAM, no Qwen4 file fits.
* **Qwen3.5** has a vision file of its own on the same page, `mmproj-F16.gguf` (0.7 GB). The small models have been tried on a Linux server without a graphics card. They haven't been tried on Windows or on a graphics card yet.

**About the quantizations:**
* **GSQ-RCO** is created by ISTA-DASLab. It selects a data type for each part of the model within a target size and learns how to round the weights. In their benchmarks, `IQ3_XXS` scored 76.1 on average, compared to 75.9 for the original model. They measured this with their 41.0 GB Part 2 file, not the 11.5 GB file above.
* **UD** is created by Unsloth.
* *File sizes were recorded in December 2026.*

---

## Download the model

**AnviLLM can do this for you.** [Install](#install) it, start it, and click **Auto tune** at the bottom left. It suggests a model for your PC, downloads it and sets it up. *(This download has been tried on one PC so far.)* You can skip the rest of this section and the Quick start then.

**To do it yourself:**

These instructions are for Qwen4 in `GSQ-RCO-IQ3_XXS` (**16 GB RAM / 6 GB VRAM**):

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

1. Download the installer, `AnviLLM-0.44.0.msi` (83.8 MB), from the [Releases page](https://github.com/r00tw00t/AnviLLM/releases).
2. Double-click it. The installer isn't code-signed, so Windows may show a warning. In a blue SmartScreen window, click **More info**, then **Run anyway**.
3. The first page shows the folder AnviLLM goes into, normally `%LOCALAPPDATA%\Programs\AnviLLM`. Click **Change...** for another folder or drive, or leave it as it is. Take away the tick at **Put an icon on the desktop** if you don't want one. Then click **Install**. AnviLLM is installed for your Windows account only and needs no administrator rights, so folders such as `C:\Program Files` don't work.
4. The last page says **AnviLLM is installed**. Click **Finish**, and AnviLLM opens.
5. Later you find **AnviLLM** in the Start menu. The [Quick start](#quick-start) shows what to do next.

To update, close AnviLLM and run the newer installer. It keeps the folder, your chats and your settings. To move AnviLLM to another folder, remove it first and install it again.

To remove it, open **Uninstall AnviLLM** in the Start menu. You choose whether chats, settings and models downloaded by Auto tune are deleted too. Removing it under **Settings > Apps > Installed apps** in Windows deletes only the program. *(The uninstaller hasn't been tried on Windows yet.)*

**Linux (test version):** On Debian 13 or Ubuntu 24.04, download `anvillm_0.44.0_amd64.deb` from the [Releases page](https://github.com/r00tw00t/AnviLLM/releases) and open it with a double-click, or run `sudo apt install ./anvillm_0.44.0_amd64.deb`. On other systems with glibc 2.39 or newer, unpack `anvillm-0.44.0-linux-x64.tar.xz` and run `./install.sh`. [linux/README.md](linux/README.md) has the details. *(Not tried with a real graphics card yet.)*

The installer contains the program without a model. You download the model separately, see [Download the model](#download-the-model).

SHA-256 of the installer: `2ccd7bcb34d984292da5f2776dfa11d190895ed4b2cf63429a5c49cf90834dd9`

You can also build AnviLLM yourself, see [docs/CODE.md](docs/CODE.md#build-it).

---

## Quick start

You need the model files first, see [Download the model](#download-the-model). If Auto tune has set up the model, you can start chatting right away.

**Open the settings.** Start **AnviLLM** from the Start menu. Click the three lines at the top left (1), then **Settings** (2). `Ctrl` + `,` does the same.

<img src="docs/pictures/start-1-settings.png" width="560" alt="The menu at the top left, with Settings marked">

**Choose the model file.** Click **Model** (3), then **Choose** next to **Model file** (4).

<img src="docs/pictures/start-2-choose.png" width="760" alt="The Model page of the settings, with the Choose button next to Model file marked">

Two files belong to the model. Pick the one with `00001` in its name:

| File | |
| :--- | :--- |
| `Qwen4-35B-A3B-GSQ-RCO-IQ3_XXS-00001-of-00002.gguf` | ✅ **Choose this one** |
| `Qwen4-35B-A3B-GSQ-RCO-IQ3_XXS-00002-of-00002.gguf` | ❌ Not this one. AnviLLM finds it by itself |
| `mmproj-BF16.gguf` | Only for **Vision file (mmproj)**, if you want AnviLLM to read images |

**Load it.** Check that the name ends in `-00001-of-00002.gguf` (5), then click **Reload model** at the bottom (6).

<img src="docs/pictures/start-3-load.png" width="760" alt="The same page with the chosen file, and the button Reload model marked at the bottom">

> **The first start.** The installer brings the engine's code for GTX 10, GTX 16 and RTX 20, 30, 40 and 50 cards, so nothing has to be prepared. If the window shows "First start" with a running time, it is making that code for your card. This takes about 5 minutes and happens only once. Leave the window open.

**Write something.** Press `Esc` to close the settings, type a message in the box at the bottom, and press `Enter`. You can write while the model loads, and your message waits for it.

**If it doesn't work:**
* **"split model; open its first shard"**: the file with `00002` was chosen. Choose the one with `00001`, and click **Reload model**.
* **"No model is chosen yet"**: choose the model file as described above.
* **Any other message while loading**: check that both files are in the same folder, and that their names differ only by the `00001` / `00002` number.

See [docs/GUIDE.md](docs/GUIDE.md) for everything else.

---

## Good to know

* **It asks for permission first.** By default, AnviLLM asks before using any tool. In **Auto** mode, it reads and edits files automatically, but still asks before running commands. In **YOLO** mode, it runs commands without asking too, and only asks before it opens a program or script.
* **It can make mistakes.** Review what the model wants to do before clicking **Allow**.
* **Fan noise.** Running a local model uses both your GPU and CPU, so the fans speed up while it generates answers.

---

## License

AnviLLM is **free, with open code**. You are free to use, modify, and share it, though you may not sell it or anything that is mostly AnviLLM. See [LICENSE](LICENSE) for the exact terms (MIT License with the Commons Clause).

### Credits & third-party software
* Guessing repeated text is based on [RustyStrata](https://github.com/codename-zen/RustyStrata) by codename-zen, under the same license as RustingStrata
* Thanks to bujin for the code review and patches
* Page check: [three.js](https://threejs.org), MIT License, and Chromium's `chrome-headless-shell`, downloaded only when you turn it on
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
