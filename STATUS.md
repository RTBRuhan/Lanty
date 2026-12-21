# Lanty status

Portable Handy fork (from upstream `da0efb5e`, v0.10.3). Branch `lanty`. **Not published.** Pushing to `upstream` is disabled on purpose; Ruhan tests first.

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
- Build tools: `F:\My_Lab\Toolchains\lanty` (not on PATH; safe to delete, needed to rebuild).
- Installed app: `F:\Program Files\Portable\Lanty`.
- Icons: `py -3 scripts/lanty/make_icons.py`, then `bun run tauri icon src-tauri/icons/logo.png`.

## Known limits

- Apps run as administrator can't be pasted into unless Lanty is too (Windows rule).
- New interface texts (Smart Paste) are in English in the other languages.
