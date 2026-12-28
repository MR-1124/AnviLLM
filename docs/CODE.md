# The code

How to build AnviLLM, and where everything is.

## Build it

On Windows you need three things. The finished program doesn't need them.

- [Rust](https://rustup.rs) 1.95 or newer
- The [Visual Studio Build Tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/), with "Desktop development with C++" chosen
- NVIDIA's [CUDA toolkit](https://developer.nvidia.com/cuda-downloads)

Download the code (**Code**, **Download ZIP** on the project's page) and unpack it. Open the unpacked folder,
right-click an empty place in it and choose **Open in Terminal**. Then enter these lines, one at a time:

    .\build-strata.ps1 build --profile strata --features strata --target-dir target-strata
    .\build-strata.ps1 build --release --features strata --manifest-path tuner\Cargo.toml --target-dir target-tune
    .\package-strata.ps1 <folder> [<first GGUF file> [<mmproj file, for pictures>]]

The first line builds the window, the second one Auto tune (see [its page](../tuner/README.md)), and the third one puts
everything into a folder that can be started as it is. `<folder>` is any new folder, such as `C:\AnviLLM\program`.
`<first GGUF file>` is the model file that ends in `-00001-of-00002.gguf`, with its whole path. The model file
and the file for pictures can be left out and chosen in the settings later. If PowerShell says that running scripts is disabled, enter
`Set-ExecutionPolicy -Scope Process Bypass` first. That is only for this one window. Without the finished code for the graphics card (below), the first
start makes it, which takes about 5 minutes.

Without the model and without a graphics card, `cargo run --release` shows the window with prepared replies, on
Linux too. Its tools work on a few made-up files in memory. Tests: `cargo test`. With `--features strata`
two of them need the model file, named in `ANVILLM_TEST_MODEL`.

RustingStrata needs code made for the kind of graphics card. A package can bring it for GTX 10, GTX 16 and RTX 20, 30,
40 and 50. Build the maker once, and `package-strata.ps1` runs it (4 to 6 minutes, then again only when the code changes):

    .\build-strata.ps1 build --release --manifest-path engine-strata\Cargo.toml --example card_code --target-dir target-strata

Without it, for another card, or with another type of K/V than `q8`, AnviLLM builds the code itself at the first
start. That takes about 5 minutes on one processor core, happens once, and starts over when AnviLLM is closed
meanwhile. The window says so and shows the time.

GTX 10 cards (Pascal) can't build it themselves, because the compiler of CUDA 13 dropped them. They need the finished
code, and so K/V `q8`. `package-strata.ps1` makes it with the compiler of CUDA 12, which `get-nvrtc12.ps1` downloads from
NVIDIA's package on PyPI once (76 MB). That compiler isn't packed. AnviLLM hasn't been tried on a GTX 10 card yet.

An installer (.msi) for the build with RustingStrata, without a model in it:

    .\package-strata.ps1 <folder>
    .\make-installer.ps1 <folder> <new .msi file>

It installs for one user, normally in `%LOCALAPPDATA%\Programs\AnviLLM`, without administrator rights, and puts AnviLLM in
the Start menu. The script needs nothing but Windows. The installer isn't signed, so Windows may warn about an
unknown publisher. Its first page has the folder, lets people change it and asks for an icon on the desktop, and its
last page says that AnviLLM is installed and can open it. A newer version replaces the old one in the same folder and remembers
the answer about the icon. Uninstalling in the
settings of Windows leaves the chats (`%LOCALAPPDATA%\AnviLLM`), the settings and the models where they are.
**Uninstall AnviLLM** in the Start menu asks about each of the three first, with its size and place, and no box has a tick
at the start (`src/uninstalling/`, `installer/uninstall.ps1`). Only files with names that AnviLLM gives are deleted, and with the
settings the hidden browser that checks pages (`hidden-browser` beside the chats, 253 MB). Of the models only those go that
Auto tune has noted in `%LOCALAPPDATA%\AnviLLM\downloaded-models.json`. It does so since 0.42.0. A model without a note
stays, whoever put it there. The folder `AnviLLM` in the
user's own folder (sandbox and notes) and RustingStrata's `%LOCALAPPDATA%\rusting_strata` always stay.
`msiexec /i <.msi file> /qn INSTALLFOLDER=<folder> DESKTOPICON=0` installs without any page and without the icon. The pages are in `installer/pages.ps1`.
`msiexec /a <.msi file> /qn TARGETDIR=<empty folder>` unpacks it without installing anything.

### On Linux

`sh linux/package.sh <folder>` builds the window with RustingStrata and Auto tune, and makes two packages, without a graphics
card: a `.deb` for Debian and Ubuntu, and a `.tar.xz` with an `install.sh` for all others and for people without
administrator rights. Both have the finished code for GTX 10, GTX 16 and RTX 20, 30, 40 and 50 cards. `linux/README.md` goes along.

The code for the cards is made with the NVRTC of CUDA 12.9, which is packed too, for other cards and other types of K/V. Code
from CUDA 13 needs a driver from 580 on, and Debian 13 has 550 (`engine-strata/src/nvrtc_beside.rs`).

GitHub can do it too, and puts both packages into the release: `docs/LINUX-RELEASE.md`. The workflow is
`.github/workflows/linux-packages.yml`, and `linux/check-package.py` looks for private details in the finished packages.

`linux/try-https.sh` tries HTTPS against two servers on this computer. The test of the keyring says in
`src/cloud/key/keyring.rs` how to run it. Compared to Windows, these files do it on Linux:

| Feature | File | On Linux |
|---|---|---|
| Choosing files and folders | `src/dialogs.rs`, `src/dialogs/missing.rs` | The desktop's portal, or zenity. Says so when there is neither |
| Notifications | `src/notify/desktop.rs` | `notify-send` |
| Messages without a window | `src/problem/desktop_box.rs` | zenity, kdialog or xmessage, and the terminal |
| Pictures from the clipboard | `src/pictures/clipboard_linux.rs` | X11, and Wayland through XWayland |
| Cloud models | `src/cloud/http/secure.rs` | rustls, with the certificates of the system. A proxy comes from `HTTPS_PROXY` |
| Saved keys | `src/cloud/key/linux.rs`, `src/cloud/key/keyring.rs` | The desktop's keyring. Without one, only until AnviLLM closes |
| Model settings | `src/options/place.rs` | With the chats, because the program's folder can't be written |
| Auto tune | `tuner/src/computer/linux.rs`, `tuner/src/setup/disk/linux.rs`, `tuner/src/power.rs` | Card from the driver, the rest from `/proc` and `/sys` |
| NVIDIA's driver is missing | `engine-strata/src/no_driver.rs` | Says what to install |

## Measure it

`--state NAME` opens the window in a fixed state. Wait 10 seconds before reading the numbers.

| Command | State |
|---|---|
| `anvillm-gui.exe --state idle` | Example chat, nothing happening |
| `anvillm-gui.exe --state replying` | Writes the same reply over and over |
| `anvillm-gui.exe --state thinking` | Writes thoughts that are folded |
| `anvillm-gui.exe --state brain` | Brain open, no activity |
| `anvillm-gui.exe --state brain-replying` | Brain open while replying |
| `anvillm-gui.exe --state brain-replying-plain` | The same without the neuron paths |
| `anvillm-gui.exe --state long-chat` | A chat with 800 messages |
| `anvillm-gui.exe --state start` | The start screen with the forge |
| `anvillm-gui.exe --state start-plain` | The start screen without it |

Add `--report cpu.txt` to measure without watching: the window settles for 10 seconds, measures for
20, adds a line to that file and closes. Trust its "by cycles" number for the processor. Windows
tools count in ticks of 1/64 second and can charge this window a whole tick for a millisecond of
work, so three wake-ups a second can look like 5% of a core.

Do this for every version that draws something new, so that a rising cost is noticed:
`cargo test --release --test cost -- --ignored --nocapture`. It opens the window four times, prints the cost
and fails when the window is drawn too often. On Linux, the same thoughts and texts for each:

| Version | Thinking | Writing | Resting |
|---|---|---|---|
| 0.10.0 | 0.63 % | 1.6 % | 0.16 % |
| 0.12.0 | 1.24 % | 1.7 % | 0.16 % |
| 0.14.0 | 0.84 % | 1.7 % | 0.17 % |

Add `--chats 5000` to fill the sidebar. In Task Manager, compare the Memory column on the Details
tab ("active private working set"), and add the column "Dedicated GPU memory". Remember
that AnviLLM's process also holds the model.

## Where things are

| Path | What |
|---|---|
| `src/main.rs`, `app.rs`, `chat.rs`, `window.rs`, `connecting.rs` | Start, state, and what each button and key does |
| `src/finishing.rs`, `src/transcript/pause.rs` | The end of an answer, and the pause after many rounds of tools or after "Deny" |
| `src/conversation.rs`, `replying.rs`, `side_panel.rs`, `sidebar.rs`, `brain_panel.rs` | One file per area of the window |
| `src/options/` | The settings of the model on this computer. Each is described once, in `list/`, for the flags, the file, `--help` and the settings page |
| `src/options/per_model.rs` | Keeps the settings of each model apart |
| `engine-strata/src/families/` | How each kind of model is talked to, one folder for each. Qwen4 and Qwen3.5 |
| `engine-strata/src/runner/` | Where the model runs: `card.rs` on the graphics card, `processor/` without one, for small models |
| `src/settings/`, `ui/settings/` | The settings page: a frame, shared controls, and one file for each section |
| `src/forge/`, `ui/forge.slint`, `tools/forge_art.py` | The forge on the start screen. `mod.rs` says how to take it out |
| `src/project_settings.rs`, `instructions.rs`, `ui/project_settings.slint` | The settings of a project, and what the model is told about it |
| `src/notify.rs`, `src/notify/balloon.rs` | The sign in the taskbar and the notification |
| `src/notify/front.rs`, `src/notify/opened.rs` | Whether you are at the window, or at a file that AnviLLM has opened over it |
| `src/projects.rs`, `scrolling.rs` | Projects and their folders, where the chat is scrolled to |
| `src/transcript/` | Text layout, selection and drawing of a chat |
| `src/markdown.rs`, `formulas.rs` | Answers from Markdown, and simple LaTeX formulas as readable text |
| `src/markdown/table.rs`, `src/transcript/table.rs` | Tables: reading them, and columns, rows and lines. Every cell is a block of its own |
| `src/tools/` | Reading, approving and following tool calls. Knows nothing about the window |
| `src/tools/real/` | The tools that really read, change and run things. `open.rs` opens a file, `launch.rs` hands it to the system, `page.rs` finds the scripts of a page for `verify_file`, `rules.rs` says which commands may run, `inside.rs` keeps their paths in the folder, `parts.rs` holds long files that come in parts |
| `src/tools/real/edit.rs`, `src/tools/real/edit/` | `edit_file`: `loose.rs` finds a piece whose spaces are a little wrong, if only one place fits, `closest.rs` shows the model what the file really has |
| `src/tools/real/instead.rs` | Which tool does the work of `sed`, `grep` and the like |
| `src/tools/opening.rs`, `src/settings/results.rs`, `ui/settings/results.slint` | Auto, Ask or Off for opening files, and what counts as harmless |
| `src/tools/limit.rs`, `src/settings/tool_limit.rs`, `ui/settings/tool_limit.slint` | How many rounds of tools one question gets |
| `src/tools/quoted.rs`, `src/tools/value.rs` | Which calls are only an example in backticks, and where a value ends that has an example of a call in it |
| `src/tools/real/joined.rs` | Takes joined options such as `-OC` apart before a command is checked |
| `src/tools/behind_fence.rs` | Finds a call on the same line as the closing fence of a block of code |
| `src/tools/unreadable.rs` | What the model reads when its command isn't a JSON array |
| `src/tools/denied.rs` | After "Deny": when the answer pauses, and what the model reads once it goes on |
| `src/tools/early.rs` | Stops a `write_file` before its text when the file is there already and no mode says to replace it |
| `src/transcript/added.rs` | The cards of files and pasted texts. A click shows what is in them |
| `src/undoing/changed.rs`, `src/undoing.rs`, `src/tools/real/undo/`, `src/transcript/changed_files.rs` | Undo and Redo for files: which files and the click, what the model hears, the copies, the line below the answer |
| `src/page_check/`, `src/transcript/page_check.rs` | After an answer: which page is checked, what the model and the user read about it |
| `src/page_check/browser/` | The hidden browser's file: where it is from, loading, checking and unpacking it |
| `src/page_check/look/` | The hidden browser: start, lock, what a page may load, errors and pictures. Knows nothing of the window |
| `data/three/` | three.js for pages that are checked, 1.5 MB |
| `src/results.rs`, `src/transcript/open_button.rs` | Opens the result after an answer, and the Open button in the chat |
| `src/tooling.rs` | Connects the tools to the window |
| `src/demo.rs`, `script.rs` | The prepared replies |
| `src/brain/` | The brain: state, shapes and drawing |
| `src/engine/` | The connection to a model, on its own thread, and the simulated model |
| `src/experts.rs` | `ExpertBoard`: where a model reports its experts |
| `src/mcp/` | MCP servers: `protocol.rs` and `session.rs` speak with one, `program.rs` and `running.rs` start and end them, `saved.rs`, `secrets.rs` and `paste.rs` keep and read the list. Knows nothing about the window |
| `src/tools/added.rs` | The tools of other programs beside AnviLLM's own |
| `src/skills/`, `data/skills/` | Skills: `find.rs` looks through the folder, `front.rs` reads the head of a `SKILL.md`, `read.rs` its text, `offer.rs` tells the model, `example.rs` brings the one that comes along |
| `src/tools/skill.rs` | `read_skill`, whose description holds the list of skills |
| `src/settings/skills.rs`, `ui/settings/skills.slint`, `src/menus/skills.rs` | The section Skills in the settings, and `/skill` |
| `src/new_tools.rs` | Tells the model about tools that came while a chat was open |
| `src/settings/mcp/`, `ui/settings/mcp.slint`, `ui/mcp_form.slint` | The lines under Advanced, and the form for one server |
| `src/program_family.rs`, `src/windows_job.rs` | Ends a program together with everything it has started |
| `src/cloud/`, `ui/cloud_settings.slint` | Cloud models: address and key, the request, the streamed answer, tool calls in both formats, and their settings |
| `src/cloud/place.rs`, `remember.rs` | Whether a model answers on this computer or in the cloud and how the window says so; the model of the last time |
| `src/cloud/seen.rs`, `limits.rs` | Which service has seen a chat, so another one asks first; how much a service may send before it is cut off |
| `src/cloud/http/` | The connection, with WinHTTP on Windows. Elsewhere only to this computer, for the tests |
| `ui/form.slint` | Fields, buttons and switches of the windows with settings |
| `src/menus/`, `ui/menu.slint` | All menus and the slash commands |
| `src/menus/window.rs`, `ui/window_menu.slint` | The menu at the top left with its side menus |
| `src/notes/`, `search.rs`, `waiting.rs` | `/rag`, search in chats, the message that waits for a reply |
| `src/context.rs`, `tidy.rs`, `ui/context_ring.slint` | How full the chat is, the ring, and making room |
| `src/reading_ahead.rs`, `src/engine/connection/ahead.rs`, `src/engine/strata/ahead.rs` | Reads a chat that made room before the next question comes |
| `src/message_bar.rs`, `editing.rs`, `exchange.rs`, `clock.rs`, `ui/message_bar.slint` | The bar on a message, and what its buttons do |
| `src/thinking.rs`, `stats.rs`, `menus/context.rs` | How long the model thought, and the numbers behind the ring |
| `src/loading.rs` | What the window says while the model loads |
| `src/unloading.rs`, `ui/unload_button.slint`, `src/engine/connection/unloaded.rs` | The button that takes the model out of the memory, and what holds its place meanwhile |
| `src/pulse.rs`, `ui/pulse.slint` | The nine squares while you wait, and the words beside them. Text that is being written needs none |
| `src/menus/modes.rs` | The menu of the shield: when tools ask |
| `src/menus/leaving.rs` | Closes the menu when another chat comes on screen, because it belongs to the old one |
| `src/save_chat/` | "Save chat as...": the Markdown, the file's name, paths without the user's name, and writing it whole or not at all |
| `src/renaming.rs`, `menus/rows.rs` | New names for chats, and the menus in the sidebar |
| `src/viewer.rs`, `ui/viewer.slint` | One picture, large |
| `src/frame.rs`, `src/icon.rs`, `ui/window_buttons.slint` | What the top bar shares with Auto tune: moving the window, its icon and its three buttons |
| `src/tune/`, `ui/tune.slint` | Only the way to Auto tune: its button, its line in the settings, and starting it |
| `tuner/` | Auto tune, a program of its own. See [its README](../tuner/README.md) |
| `src/updates/`, `ui/settings/updates.slint` | The check for updates, only when its button is pressed |
| `src/about/`, `ui/about.slint` | About, in the menu under Help: version, licenses and donations |
| `src/documents/` | The text of PDF and Word files. `apart.rs` starts the reader in its own process. Knows nothing about the window |
| `src/files/document.rs`, `src/tools/lent.rs`, `src/tools/real/readable.rs` | Long documents: what the message takes, which ones the tools may read outside the folder, and the reading |
| `src/attaching.rs`, `files.rs`, `pasting.rs` | What is added to a message |
| `src/storage/`, `pictures/`, `effort/` | Saved chats, pictures in messages, how long the model thinks |
| `src/only_one.rs` | Keeps a second window away from the same chats |
| `src/ending.rs` | The way out when the model is still busy with something that can't be interrupted |
| `src/frame.rs`, `icon.rs`, `placement.rs`, `problem.rs` | Windows only: the top bar, the icon, where the window opens, error messages |
| `src/status.rs`, `memory.rs`, `measure.rs`, `cost.rs`, `wakeups.rs` | The line below the message box, and measuring |
| `src/palette.rs`, `fonts.rs`, `zoom.rs` | The colors of the window, in two sets, its fonts, and the text size |
| `ui/` | How each area looks |
| `assets/logo/` | `name.png`, the logo in the sidebar, and the icon, which `tools/make_icon.py` draws in every size that Windows shows |
| `tools/` | Scripts that made the files in `data/` |

## Connect a real model

Implement `Model` in `src/engine/`. It runs on its own thread, so it may take its time.
Cloud models are another
`Model`, in `src/cloud/model.rs`.

**Another kind of model in AnviLLM's own engine:** give it a folder in `engine-strata/src/families/` with a type that
implements `Family`, and a line in `ALL` there. RustingStrata has to know the model too. Qwen4 is the example.

A model with experts reports them on the `ExpertBoard`. Without reports the brain says "No data" and
stays dark. Only they can make a dot flash.

The threads between the neurons (`src/brain/paths/`) are always there and only for the eye. The paths
that light up are real: every 0.4 seconds one step of the model gets three of them. Each goes from the first
layers to the last, through one used expert in every fourth layer, and prefers short ways and the
experts with the most weight. A model that doesn't report the weight, such as the recording, gets the experts used most often
instead. The spark is slowed down to about a second; a real step takes about 25 ms. Settings, Appearance,
"Neural paths in the brain" turns them off.

## What the brain shows now

It is drawn for 40 layers of 256 experts. With a model of another size it does not open and says why.

With the model on this computer: the experts of every step of the answer, each once, right after the step. What is not on the card is calculated by the processor, so its legend has only those two colours.

Without a model: a recording of 200 steps from another chat with Qwen4 35B-A3B, two tokens per step. The expert numbers
are real. Whether each one was already on the GPU is reconstructed, so single dots can be wrong, but
the total (86.0%) is close to the measured one (85.9%). The playback speed is chosen. Layers 38 and
39 have no data, because they always stay on the GPU.
