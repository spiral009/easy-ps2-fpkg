# ps2fpkg desktop app (Windows)

A small window over `ps2fpkg`, for people who would rather not use a terminal. The converter is embedded, so users download one `.exe`.

- Pick a game (`.iso`, `.chd`, `.7z`, `.zip`, `.rar`) or drop it on the window, then press **Convert**.
- Optional per-game images: **square icon** (`icon0.png`), **background** (`pic1.png`) and **loading screen** (`pic0.png`). Any PNG, JPG, BMP or WebP is resized to the console's size; nothing is cropped.
- Name on the console, emulator core, native resolution, cover download and an external converter.
- English, Português (Brasil), Español, Deutsch, Türkçe, Русский, 中文 and العربية. It starts in the Windows language and remembers your choice.
- Light and dark theme.

It never overwrites an existing `.pkg`, and cancelling leaves no temporary files.

## Build

Needs [Rust](https://rustup.rs) (stable, MSVC) and, for the converter, the .NET SDK used by the rest of the repository.

```bash
bash build-releases.sh win-x64     # at the repository root: produces dist/ps2fpkg-win-x64.exe
cd gui
cargo build --release              # target/release/ps2fpkg-gui.exe
```

To embed a converter from somewhere else, set `PS2FPKG_EXE` to its path. Releases older than the `--loading` option work, except for the loading screen image.

## Test

```bash
cargo test --release               # unit tests
cargo test --release -- --ignored  # runs the real converter on a synthetic disc
```

## Notes

- `pic1.png` as background and `pic0.png` as loading screen follows what `--bg` already writes. Community sources disagree on which file each console screen uses; if yours shows them swapped, swap the two images.
- Arabic is shaped and right-aligned. egui has no bidirectional layout yet, so words are ordered by the app; widgets such as checkboxes are not mirrored.
- Chinese and Arabic use the fonts that ship with Windows.
