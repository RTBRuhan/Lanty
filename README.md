<p align="center">
  <img src="docs/lanty/icon.png" width="96" alt="Lanty icon" />
</p>

<h1 align="center">Lanty</h1>

<p align="center">
  <b>Offline speech-to-text that puts your words in the right text box.</b><br />
  Press a shortcut, talk, and the text lands where you were typing. Nothing leaves your computer.
</p>

<p align="center">
  Built on <a href="https://github.com/cjpais/Handy"><b>Handy</b></a> by <a href="https://github.com/cjpais">CJ Pais</a> ·
  Made by <a href="https://rtbruhan.github.io/"><b>RTB Ruhan</b></a> ·
  MIT licensed
</p>

> [!NOTE]
> **Lanty is a fork of [Handy](https://github.com/cjpais/Handy).** All the speech recognition, models and most of the app come from Handy and its contributors. Lanty adds the features below on top. It is not made, endorsed or supported by the Handy project, so please don't report Lanty issues there. If you like what Handy does, [support its creator](https://handy.computer/donate).

<p align="center">
  <img src="docs/lanty/dictionary.png" width="49%" alt="The Dictionary page, with a word Lanty learned" />
  <img src="docs/lanty/pasting.png" width="49%" alt="The Pasting page, with Smart Paste, Smart Spacing and Mouse shake" />
</p>

## Download

**[Download the latest Lanty for Windows](https://github.com/RTBRuhan/Lanty/releases/latest)** (portable zip, 64-bit). Unzip it anywhere and run `lanty.exe`; on first launch it helps you pick and download a speech model. Lanty isn't code-signed yet, so Windows SmartScreen may ask you to confirm (More info → Run anyway).

## What makes Lanty different

|                              | Handy                                      | Lanty                                                        |
| ---------------------------- | ------------------------------------------ | ------------------------------------------------------------ |
| **Where the text goes**      | Pastes wherever the focus happens to be    | **Smart Paste** finds the right text box and goes back to it |
| **When a paste fails**       | Fails without telling you                  | Says so, and keeps your text on the clipboard                |
| **Shortcut keys still held** | `Alt` held down can make Ctrl+V do nothing | Waits for you to let go                                      |
| **Misheard names**           | Same mistake every time                    | **Learns your spelling** when you fix it                     |
| **Without the keyboard**     | –                                          | **Shake the mouse** to undo, paste or press any shortcut     |
| **Pasting mid-sentence**     | `helloHow are you.`                        | **Smart Spacing**: `hello how are you`                       |
| **Look**                     | Pink                                       | Lime, or **any colour you pick**                             |
| **Install**                  | Installer or portable                      | **Always portable**: everything in one folder                |

### Smart Paste

A paste is just a Ctrl+V, so it lands wherever the keyboard focus is when the text is ready. A stray click, a popup or a page redraw while you talk is enough to lose it. Lanty remembers the text box you were in when you started talking, and checks again before it pastes:

1. **A text box is focused now?** It pastes there. If you clicked into a different box on purpose, your choice wins.
2. **Focus moved to something that isn't a text box?** It goes back to your original box, even in another window or a minimised one, then pastes.
3. **Nothing to go back to?** It tries the text box under your mouse pointer.
4. **No text box at all?** Your text stays on the clipboard, and Lanty tells you so you can paste it yourself.

It also waits for you to let go of the shortcut keys (with `Alt` still down, Ctrl+V becomes Ctrl+Alt+V and pastes nothing), and checks that the app actually picked up the text.

### Learns your spelling

Fix a word Lanty got wrong, such as a name, and it writes it your way next time. Lanty watches the text box for a little while after each paste and learns only clear spelling fixes:

- **Learned:** `Rohan` → `Ruhan`, `land tea` → `Lanty`, `github` → `GitHub`, `whisper flow` → `Wispr Flow`.
- **Never learned:** rewording (`good` → `great`), everyday words (`their` → `there`), or anything that would change an ordinary word everywhere.

Everything learned is listed on the **Dictionary** page, where you can add or remove words yourself. Only the corrected word pairs are stored, in `Data/learned_words.json`. Password fields are never read. You can turn learning off.

### Mouse shake

Shake the mouse quickly left and right to do something without the keyboard. In **Settings → Pasting** you choose what it does **right after a paste** and, separately, **any other time**:

Undo · Backspace · Delete · Paste clipboard · Paste last dictation · **any shortcut you like**

For example: shake right after a paste to take it back, and any other time to paste your last dictation again, or to start talking. If part of the text is selected, Undo deletes just that part. You can set how hard you have to shake. Dragging, selecting and ordinary movement don't count, and shakes are ignored in full-screen games.

### Smart Spacing

Click into the middle of your text and talk. Lanty looks at what's around the cursor and adds the missing space before or after. When a sentence is already under way, it starts with a small letter and leaves out the period; names keep their capital. The surrounding text is only looked at, never stored.

### Your colour

Lime by default. Pick one of eight colours, or any colour at all, in **Settings → General → Appearance**. The window and the recording pill change straight away, in light and dark mode, and text stays readable whatever you choose.

<p align="center">
  <img src="docs/lanty/pill.png" width="380" alt="The recording pill, and the notice when there is no text box" />
</p>

### Always portable

Settings, models, recordings, learned words and logs all live in a `Data` folder next to `lanty.exe`, never in your user profile. Copy the folder to another PC or a USB stick and everything comes with it.

### Also

- A roomier settings window: page titles, short pages centred, wider rows.
- No automatic updates: Handy's updater would replace Lanty with Handy.
- Its own name, icon, wordmark and mascot, as Handy's brand asks of forks.

## What stays the same

Everything else is Handy: fully offline transcription with Parakeet, Whisper and many other models, GPU acceleration, voice activity detection, history, custom words, post-processing with your own AI provider, and the recording overlay. See [Handy's README](https://github.com/cjpais/Handy#readme) for the full picture.

## Platform

Lanty is built and tested on **Windows**. Smart Paste, Smart Spacing, learning from corrections and mouse shake use Windows UI Automation and are Windows only. The rest of the code still builds for macOS and Linux as in Handy, but those builds are untested.

## Build from source

You need Visual Studio with the C++ tools, Rust, Bun, CMake, Ninja, and the Vulkan headers with `glslc`. [BUILD.md](BUILD.md) has Handy's full build notes.

```bat
set LANTY_TOOLS=C:\path\to\your\tools
scripts\lanty\build.cmd
```

Then put the app in a portable folder:

```powershell
scripts\lanty\deploy.ps1 -Destination "D:\Apps\Lanty"
```

Add `-SeedFrom "<a portable Handy folder>"` to copy your Handy settings and downloaded models on the first deploy.

## Tests

- Rust: `scripts\lanty\build.cmd cargo test --lib --manifest-path src-tauri\Cargo.toml`
- Colours: `bun src/lib/utils/accent.test.ts`
- Live tests in real windows: `run.py` and `shake_and_space.py` in `scripts/lanty/paste-tests`. They need a build with `--features test-transcript` and its own app identity (see [STATUS.md](STATUS.md)), and they take over the keyboard and mouse for about a minute.

## Credits

- **[Handy](https://github.com/cjpais/Handy)** by **CJ Pais** and contributors: the app Lanty is built on. MIT licensed.
- **[transcribe.cpp](https://github.com/handy-computer)** and **[ggml](https://github.com/ggml-org/ggml)**: local speech recognition.
- **[Silero VAD](https://github.com/snakers4/silero-vad)**: voice activity detection.
- **[Tauri](https://tauri.app)**: the app framework.
- The wordmark is drawn from **[Bricolage Grotesque](https://fonts.google.com/specimen/Bricolage+Grotesque)** (SIL Open Font License).
- **Lanty** is made by **[RTB Ruhan](https://rtbruhan.github.io/)**.

<p align="center">
  <img src="docs/lanty/credits.png" width="560" alt="Credits in Lanty's About page" />
</p>

## License

MIT, see [LICENSE](LICENSE). Handy's copyright notice is kept in it, as the license requires.

The Handy name, logo, icon and brand assets belong to the Handy project and are not open source, so Lanty doesn't use them.
