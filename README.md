# Lanty

**Offline speech-to-text that puts your words in the right text box.** Press a shortcut, talk, and the text appears where you were typing. Nothing leaves your computer.

Lanty is a Windows-focused, always-portable fork of [Handy](https://github.com/cjpais/Handy) by CJ Pais. It is not made or endorsed by the Handy project.

## What's different from Handy

- **Smart Paste.** Lanty remembers the text box you were in when you started talking.
  - Focus lost while you talked? It goes back to that text box, then pastes.
  - Clicked into another text box? That one wins.
  - No text box anywhere? It tries the one under the mouse pointer. If there is none, the text stays on the clipboard and Lanty says so.
  - Shortcut keys still held? It waits for you to let go, so Ctrl+V doesn't turn into Ctrl+Alt+V.
- **Learns your spelling.** Fix a word it got wrong and it writes it your way next time (Dictionary page). Only the corrected word is stored, in `Data/learned_words.json`.
- **Shake to undo.** Optional: shake the mouse right after a paste to take it back, or delete just the part you selected.
- **Your colour.** Pick an accent colour, or any colour, in General → Appearance.
- **Always portable.** Settings, models and recordings live in `Data`, next to `lanty.exe`.
- **Its own look.** Lime theme, new icon and mascot.
- **No updater.** Lanty never checks Handy's update server.

## Build (Windows)

```bat
scripts\lanty\build.cmd
```

The script expects its tools (Rust, Bun, CMake, Ninja, Vulkan headers and `glslc`) in the folder named by `LANTY_TOOLS`, and Visual Studio with the C++ tools. Put the result in a portable folder with:

```powershell
scripts\lanty\deploy.ps1 -Destination "D:\Apps\Lanty"
```

[BUILD.md](BUILD.md) has Handy's original build notes.

## Tests

- `scripts\lanty\build.cmd cargo test --release --lib --manifest-path src-tauri\Cargo.toml`
- `scripts/lanty/paste-tests/run.py`: live paste tests in real windows. Needs a build with `--features test-transcript`; it takes over the keyboard and mouse for about a minute.

## License and credits

Lanty is made by [RTB Ruhan](https://rtbruhan.github.io/).

MIT, see [LICENSE](LICENSE). Built on Handy (© CJ Pais), transcribe.cpp and ggml, Silero VAD and Tauri. The Handy name, logo and mascot belong to the Handy project and are not used here. The wordmark is drawn from Bricolage Grotesque (SIL Open Font License).
