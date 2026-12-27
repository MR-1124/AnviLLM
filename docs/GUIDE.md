# Guide

What everything in AnviLLM's window does. How to build it is in [CODE.md](CODE.md).

## Run it

Start `anvillm-gui.exe`. Windows may warn about an unknown publisher, because the file is not signed.

| Key | What it does |
|---|---|
| Enter, Shift+Enter | Send, new line |
| `/` | Commands |
| Ctrl+B | Open or close the brain |
| Up, Down (brain open, empty box) | Step through the experts of the last step |
| Ctrl+K | Search in chats. Enter opens the first one |
| Ctrl+N, Ctrl+T | New chat (closes an open menu), show or hide thoughts |
| Ctrl+C, Ctrl+A | Copy the selection, select the chat |
| Ctrl+V, Alt+V | Paste text or a copied picture, paste the picture when there is text too |
| Ctrl+, | Settings |
| Shift+Tab | Switch how tools get permission: Default, Auto, YOLO. A click on the shield opens a menu with all three |
| Ctrl+Enter, Ctrl+Shift+Enter, Esc (while a tool asks) | Allow it, allow it for this chat, deny it |
| Esc | Stop the reply, leave a message you are editing as it was, clear the selection, close the brain |

## Text size and font

Both are under Appearance in the settings and change at once. The size has four steps. Everything grows
together, so nothing is cut off, and the smallest size of the window grows too.

The fonts are Segoe UI from Windows, Inter, Geist, and Source Serif, which is only used for the answers.
The last three are in the program, so they work without internet, and are only read once they are picked.
A sign that a font lacks comes from another font of the computer. An unknown name in the saved settings
counts as Segoe UI.

## Words about buttons

Rest the mouse for half a second on a button that is only a picture, or whose word doesn't say enough, and a
few words say what it does, with the shortcut if there is one. They go away with a click, a key, the wheel or
when the mouse leaves. "Explain buttons" under Appearance in the settings turns them off. For a new button: put a
`Tip` from `ui/tip.slint` into it, or fill in `tip` and `keys` of an `IconButton`.

## The forge

An empty chat shows a small forge with a fire, an anvil and a cat, and a greeting. Both follow the clock:
morning from 6, day from 10, evening from 17 and night from 22. It goes away with the first message. The fire
only moves while the window is in front, and the picture is only in memory while it can be seen. "Appearance"
in the settings turns it off.

## Tools

Default asks before every tool. Auto asks before every command, checks and changes to build files. YOLO asks
only before it opens a program or a script.

"Allow for this chat" on a question about reading covers all reading, listing and searching in the project's
folder. For a check or a program it covers only that one. It is not offered for changes to files and for
cargo and rustc, and not in a chat with an added file, picture or long pasted text, because words in those could try to steer the model.
There every tool asks each time, and the line beside the buttons says so. A question shows the whole path of its file.

Compilers only get paths inside the project's folder, also when a link in it leads out. A path right behind an
option that AnviLLM doesn't know is refused, and the model is told to write it as an argument of its own.

A second AnviLLM with the same chats doesn't open and says so, because two would write over each other's files. After
closing a window, the next one waits up to 5 seconds for it.

After 16 rounds of tools for one question the model pauses, and "Continue" below the answer lets it go on for as
many again. The button is still there after a restart. Writing something else instead works too.

"Rounds of tools for one question" in the settings, under Advanced, changes that to 50, 100 or no limit, for models on
this computer and in the cloud. A change counts at once, also for an answer that is being written.

- With no limit the model works until it is done, something fails, or you press Stop. AnviLLM doesn't notice when it goes in
  circles. With a cloud model every round can cost money.
- The mode still decides what asks. Nobody is asked only in YOLO, except before a program or script is opened: then
  the work waits for your answer.
- When a long job fills the chat, room is made as under "Long chats". Once its own calls fill it too, the model on this
  computer no longer reads the oldest rounds and goes on, but reads the chat again in every round, which is slow. A cloud
  model gets the whole chat, and the answer ends with an error when the service finds it too long.

While it asks, a long change shows its first 8 lines and how many are hidden. "Show all 394 lines" opens the
rest, and Allow and Deny stay in view while you read. After your answer it is one line again. A command is
always shown whole.

## Projects

The plus beside "Projects" makes a project of a folder on your computer. The folder is shown by the
message box, and a click there picks another one. Tools can't leave it. Chats without a project use
`AnviLLM\sandbox` in your user folder.

The gear on a project, or a right click, opens its settings: name, folder, and instructions for the model.
The model reads those at the start of every chat in the project, from your next message on. They take room in
each chat, so the window says about how many tokens. They can't change which tools ask, or let tools leave
the folder. "Remove project" takes it out of AnviLLM. Its folder is never touched, and its chats move to
Recents unless you choose to delete them.

The three dots on a chat, or a right click, rename or delete it. F2 and a double click rename as well. A name you have chosen is never replaced.

## Messages

With the mouse on a message, its buttons and the time show: above your own messages, and after the last
line of an answer ("Done · 18 tokens"). They let you:

- reply: the selected text, or the start of the message, goes into the message box as a quote;
- copy it, as Markdown and without thoughts;
- edit your own message. It goes back into the box, and sending it replaces the old one and everything
  after it. Until then nothing changes;
- try the last answer again;
- delete a question with its answer, behind the three dots. It asks once more.

None of this takes back what tools have done: files that were changed stay changed.

"Thought for 12 seconds" above an answer opens the thoughts of that answer. Ctrl+T opens or closes all.

## Pictures

Add up to four files to a message: with the plus, `/file` or Ctrl+U, by pasting a screenshot, or by dropping files
on the window. PNG, JPEG, WebP and BMP work, and text files of any kind. The model gets
the first 24,000 letters of a long file. Once a chat has a file or picture, Auto asks before every tool
too, because text in it could try to steer the model.

A long text that you paste, more than 8 lines or 800 letters, becomes a small card as well, so it doesn't fill
the message box. The model reads all of it. A click on the card puts the text into the box.

A click on a picture, in the chat or in the message box, shows it as large as the window allows. Esc or a
click beside it closes it. PNG and JPEG files are kept as they were.

If the model can't look at pictures, because its file for pictures is not chosen or not there, the line below
the message box says so as soon as you add one, and the line below the answer says that the picture was not seen.
Pictures of long ago make room for the chat, and that line says how many the model no longer sees.

## Long chats

The small ring in the message box shows how full the model's context is, and the mouse on it gives the
percent and the tokens. A click shows more: about what fills the chat, the speed of the last answer, and a
button that makes room now. The model counts after each answer; in between it says "about". From 75% the
window makes room after an answer: the model no longer reads old tool results, then old thoughts. A
line in the chat says what is gone. You still see everything, and your own messages always stay.
The model on this computer then reads the shorter chat right away, so your next question doesn't have to wait
for that. The laptop keeps working for up to half a minute after such an answer.

One long job with many tools can fill the chat by itself. Then old results of that job go a little earlier and
many at once, so the model reads the chat again less often and still knows every step it took. "Make room early
in long jobs" in the settings, under Advanced, turns this off.

Below an answer of the model on this computer stands how fast it wrote (decode) and read (prefill). Prefill
counts only tokens that were really read, over all rounds of tools, not what the model still knew. Prompts below
500 tokens, those with a new picture and cloud models have none, because the number would mislead.

## When you do something else

When the window is not in front, its button in the taskbar lights up as soon as an answer that took 10 seconds
or longer is ready, or a tool waits for your permission. A Windows notification comes with it. A click on it
opens the window. The sign beside the clock is only there until you are back: closing the window ends the
program and leaves nothing behind. "Notifications" under View, in the menu at the
top left, turns the notification off.

## The model checks its own pages

"Check its own pages" in the settings, under Results. It is off until you turn it on, and works only on Windows so far. When an answer has made or changed a web
page, a hidden browser opens that page before the answer is finished. A line in the chat says what it found, and a click on it
shows the errors or the picture.

- **Errors** in the page's scripts, missing files and scripts that never end go to the model as text, with their line.
- **Without errors** a model that can see gets one picture, 768 x 480 pixels, about 360 tokens. It is asked to change only what is
  clearly broken. A model that can't see gets nothing, and the line says that there were no errors.
- The model hears it at most twice in one answer. After the last repair the page is looked at once more, only for the line in the chat.
- Stop ends it at any time. "Open results" waits until the check is over.

**The browser** is a small Chromium without a window (`chrome-headless-shell`), which the button below the switch loads: 130 MB, once,
253 MB on the disk. It comes from Google's server for Chromium's test versions and from one fixed address. The program knows its SHA-256 and
throws away anything else. A broken download goes on where it stopped. It is in the folder `hidden-browser` beside your chats, and
"Remove" deletes it. AnviLLM never looks for a newer one by itself: a new version of AnviLLM knows a new one, and the button says "Update".
Your own browser isn't used, because Edge calls Microsoft by itself. Chromium's licenses are in the folder, in `LICENSE.headless_shell`.

It starts with an empty profile that is deleted afterwards. A page takes 4 to 5 seconds, one that hangs about 13. 3D is calculated by the
processor, because the model fills the graphics card, and the browser may use at most 2 GB of memory (`src/windows_job.rs`).

**Nothing goes to the internet.** The page gets files of its own project and nothing else (`guard.rs`). For three.js, which most 3D pages load
from the internet, a copy is in the program: 0.188 for modules, 0.128 for older pages. Pages that need anything else from the internet are not
judged, and the line says so. On Windows the whole browser also runs in an app container that has no right to use the network
(`container.rs`), and it can't read your files. When Windows can't make that container, nothing is checked. The browser's own sandbox
doesn't work inside that container and is off, so the container is the lock.
With a cloud model the picture goes to its service, like the rest of the chat.

`tools/page-check` tries all this alone, without AnviLLM and without a model.

## The model opens what it has made

With `open_file` the model shows a finished page, picture, PDF or text in the program that the computer uses for
such files, like a double click. Which program that is, is the system's choice, on Windows under Settings, Apps,
Default apps. "Open results" in the settings, under Results, has three choices:

- **Auto**: it opens by itself, once, when the whole answer is done. After a stop, a failure or a pause nothing opens. While
  the window is minimized the notification comes first, and the file opens when the window is back.
- **Ask**, from the start: the model asks, and the file opens as soon as you allow it. "Allow for this chat" covers all such files.
- **Off**: the model isn't told that it could.

Programs, scripts and everything else that isn't in the list in `src/tools/opening.rs` ask every time, also in YOLO. In a chat with
an added file or picture everything asks, except in YOLO. A page in the browser can go online, unlike AnviLLM. After a change to or
from Off, the open chat is read again from its start with the next message.

When a file opens while AnviLLM is in front, no notification says that the answer is ready, because AnviLLM is only behind
the file it opened itself. That holds until you are back at the window, and for an answer that ends within a minute after the file.
When the result opens by itself on Auto, none comes at all, because the file says it already: if you were in another program,
only the taskbar lights up. On Ask, a user who was in another program gets the notification as always.

"Open" beside a written page, picture or text in the chat opens it again, with every choice. It is there once for each file of
an answer, on the line that changed it last, as soon as the answer is done.

## Undo a change to a file

Below an answer that wrote or edited files stands one line, such as "8 files changed", with "Undo" beside it. That takes
back all the answer did to them. A click on the words shows the files, each with an "Undo" of its own. A file that the
model made goes away. "Redo" puts the changes back. Both still work after a restart.

- With several answers that changed the same file, undo the newest first.
- A file that you or another program has changed since then is left alone, and the window says so. The others are undone.
- With your next message the model hears what was undone or put back.
- What a command changed can't be undone.
- The old versions are in the folder `undo` beside the chats, for 30 days and at most 100 MB. They go when their
  chat or answer is deleted, and also with "Try again".

## How the brain works

Ctrl+B opens the brain. It works with the model in AnviLLM's own engine.

**The dots.** Qwen4 35B-A3B has 40 layers, and 256 small parts in each layer that are called experts. That makes
10,240 dots, one for each expert. The first layer is at the back of the brain and the last at the front.

**The flashes.** For each step of an answer the model picks a few experts in every layer. Those flash, and
nothing else does. A flash fades in about a second. While the model reads your message, no dots flash.

**The colors.** Blue: the expert was on the graphics card. Pale purple: it was not, so the processor did the work. The
bars below the brain show the same for each layer.

**The lit lines.** About every 0.4 seconds, one step gets three lines. Each goes from the first layers to the last,
through experts that were used in that step, one in every fourth layer. They prefer the experts that counted most.
A real step takes about 25 thousandths of a second, so the spark is slowed down to about one second.

**What is only for the eye.** The faint threads are always there and mean nothing. The shape is a scan of a real human
brain. Where an expert sits in its layer's part of the brain says nothing about what it does.

**The outline** gets brighter from the bottom up as the chat fills the model's context. The brain turns faster while the
model reads or writes.

A click on a dot shows its layer, its number and how often it was used. Up and Down, with an empty message box, go
through the experts of the last step. "Neuron paths in the brain" in the settings, under Appearance, turns the lines and
threads off. With the brain closed, nothing of this is collected or drawn.

## Settings

Ctrl+, or `/settings`, or Settings in the menu at the top left. The sections are Model, Other models,
Appearance, Notifications, Results and Advanced. In Model, each change is saved at once. Those under "Answers" are used from the next answer
on. All others wait until the model is loaded again, and a button at the bottom does that. The words beside
a changed setting take it back to its default.

Everything in Model can also be given at the start of the program, with llama.cpp's own names, or written
into `anvillm-model.json` beside the program:

    anvillm-gui.exe --model D:\models\qwen.gguf --ctx-size 16384 --temp 0.4

    { "model": "D:\\models\\qwen.gguf", "ctx-size": 16384, "temp": 0.4 }

- A flag wins over the file, and the file over the default. The settings show which values come from a flag;
  those can't be changed there until the program is started without it.
- `--help` lists all flags with their defaults. An unknown name or a wrong value is not skipped: the window
  opens and says what is wrong in place of loading the model.
- The older names in the file still work (`context_tokens`, `expert_cache_mib`, `ram_expert_layers`,
  `micro_batch`, `name`, `pictures`, `pictures_on_card`). The file gets the new ones with the first change in
  the settings.
- Each model keeps its own settings. When you choose another model file, those of the old one go to
  `anvillm-other-models.json` beside the program, and they are back when you choose it again. A model that is new
  starts with the defaults, and only takes over the number of threads. Its file for pictures is found when it lies
  in the same folder and it is clear that it belongs to the model. This happens when the file is chosen in the
  settings, not when `model` is changed by hand or with a flag.
- A path in the file starts in the folder of the file, a path after a flag where the program was started.
- How much of the model lies on the graphics card is chosen at the start, by what is free there. `expert-room-mib`
  sets a fixed size instead. Too much makes prefill several times slower.
- `run-on` says where the model runs: `auto` (the default), `card` or `processor`. `auto` takes the graphics card. Without
  one that can be used, a model of up to 10 GB runs on the processor, and a larger one is refused.

## Small models

Qwen3.5 2B and 4B are for computers that Qwen4 35B-A3B doesn't fit. They have the same tools, look at pictures and can
think. Until you choose a thinking level they answer without thinking, as their maker intended.

- 2B: 8 GB of RAM, no graphics card needed. 1.9 GB to download.
- 4B: 8 GB of RAM and an NVIDIA card with 4 GB. 3.1 GB to download.

The brain view stays empty with them, because they have no experts, and nothing is guessed ahead.

## Unload the model

The button to the right of the model's name takes the model out of RAM and off the graphics card. The window stays
open: chats, search and settings work without a model. The name then reads "Model unloaded". The same button loads
the model again, and so does a new message, which waits until the model is loaded. The model's menu has a line for
both.

- During an answer the button does nothing but say so. Stop the answer first.
- While the model loads, the button stops the loading. Only the preparation for the graphics card at the first start
  can't be stopped.
- The model comes back as at a start of the program: with the start text and the experts it used most. The first message
  in a long chat takes longer, because the model has to read the chat again.
- What you allowed for the chat is asked again. The mode (Default, Auto, YOLO) stays.
- The next start of AnviLLM loads the model as usual.

## Cloud models and other local engines

Every start begins with a new, empty chat and the model of the last time. Until another one was chosen, that is
AnviLLM's own. Starting with a cloud model sends nothing; that begins with your first message. A click on the
model's name beside the message box lists all models, and "Add a cloud model or local engine" takes the address
of a service, your key and a model.

An engine of your own, such as LM Studio, Ollama or llama-server, works the same way with an address on this
computer, for example `http://localhost:1234/v1`. It needs no key. It is listed under "On this computer", and
the window never says that it is in the cloud. Whether the engine itself passes a chat on is up to the engine.

The address starts empty for every new model, with an example in grey. Any service with OpenAI's kind of address
("chat completions") can be added. "Find models" asks the service what it has.

A new model is only added when the service has it. Without the list, "Add and use" asks for it first. When a
service has no list, the button works at the second press. A server on this computer is not asked.

- A small cloud, the model's name in blue and the line at the bottom show that a cloud model is in use. The
  chat, the files its tools read and the project's instructions are then sent to that service. Your notes and
  earlier chats (`/rag`) never are.
- A chat with something in it that the service has not seen is not sent before you say so. The first choice
  sends only the new message, in a new chat.
- The key is kept in Windows' own store for passwords (Credential Manager, `AnviLLM/https://…`), and nowhere
  else. "Delete" beside a model (Settings, Other models) asks once more, takes the model
  off the list and deletes its key, when no other model uses the same address.
- Tools, Allow and Deny work as with Qwen. There is no brain, because the service doesn't show its experts.
- While it thinks, the number of words goes up, and a file it writes shows its lines. When nothing has come
  for 15 seconds, the window says so, and after five minutes it gives up.
- Not every service can turn thinking off. When the model thinks although it is off, the line below its answer
  says that.
- After Stop, a new message such as "go on" sends along what the model had thought until then. Tokens and speed
  of a stopped answer are estimated from its letters.
- Qwen doesn't read the thoughts of a cloud model, because that would take it minutes. You can still open them.
- Qwen leaves the memory and the graphics card meanwhile, and is loaded again when you go back to it.
- At Command Code, "Only providers that keep nothing and don't train on it" is on. Some models have no such
  provider, and the price can differ.

## Notes

`/rag` switches your notes on and off. Before each question, up to four pieces that fit it are added
from the text files in `AnviLLM\notes` in your user folder, and from your earlier chats. The chat shows
which ones. `/rag C:\my notes` takes another folder. If nothing fits, nothing is added. Notes count as
added files, so Auto asks before every tool in that chat.

## Where chats are saved

In `%LOCALAPPDATA%\AnviLLM\window-strata`: a list, one file for each chat, and the pictures. These are the
window's own files. Delete the folder to start over.
Deleting a chat deletes its pictures as well. `start-text.bin` there is what the model has read before the
first question, without anything from your chats. It makes the start faster and is made again when it is missing.
