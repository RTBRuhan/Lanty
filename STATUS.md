# Lanty status

Portable Handy fork (from upstream `da0efb5e`, v0.10.3). Published at https://github.com/RTBRuhan/Lanty (a fork of cjpais/Handy; its `main` branch is Lanty; locally that is the `lanty` branch). Pushing to `upstream` (Handy) is disabled on purpose.

## Decisions

- Name is **Lanty** (spelled out L-A-N-T-Y). App id `com.nullstation.lanty`, version 1.0.0.
- Handy's name, logo, icon and mascot are not open source (see upstream README), so all of them are replaced.
- Internal names (`handy_app_lib`, `HANDY_*` variables, `handy-keys`) stay, to keep upstream merges easy.
- Default model: Parakeet Unified English 0.6B, Q8_0 (Ruhan's model; also ranked first in the catalog).
- Updater is off for good: Handy's update server would install Handy over Lanty.
- Accent `#84cc16` light / `#a3e635` dark, set in `src/styles/theme.css`. Text on solid lime uses `--color-on-accent`.

## Where things are

- Smart Paste: `src-tauri/src/paste_target.rs`, called from `actions.rs` (start) and `clipboard.rs` (paste).
- Did the paste land: `wait_for_delivery` in `src-tauri/src/paste_tx/mod.rs`.
- Learning from corrections: `correction_watch.rs` (reads the text box after a paste) and `learned_words.rs` (rules, storage in `Data/learned_words.json`, applying). Everyday words are told apart with Windows' spell checker; words the user added to their own Windows dictionary count as names.
- Mouse shake: `mouse_shake.rs`, one watcher thread, two slots (`shake_after_paste`, `shake_anytime`). Runs only while a slot is in use.
- Smart Spacing: rules in `smart_spacing.rs` (pure, unit tested); `paste_target.rs` reads the text around the cursor.
- Settings → Pasting (`src/components/settings/pasting/`) holds everything about how text lands.
- Accent colour: `src/lib/utils/accent.ts` derives the palette from one colour; `bun src/lib/utils/accent.test.ts` checks readability.
- Build tools: the folder in `LANTY_TOOLS` (not on PATH; see `scripts/lanty/build.cmd`).
- Install with `scripts/lanty/deploy.ps1`; it never touches an existing `Data` folder.
- Icons: `py -3 scripts/lanty/make_icons.py`, then `bun run tauri icon src-tauri/icons/logo.png`.

## Testing

- Live paste tests: build with `--features test-transcript` AND a different identity, or the test copy hands its commands to the real Lanty: `set TAURI_CONFIG={"identifier":"com.nullstation.lanty.test"}`.
- Builds use a lot of memory: run one at a time, with `-j 4` to `-j 8`.

## Open

- (done) Ruhan's website: https://rtbruhan.github.io/

## Known limits

- Apps run as administrator can't be pasted into unless Lanty is too (Windows rule).
- New interface texts (Smart Paste, Dictionary, Pasting) are in English in the other languages.
