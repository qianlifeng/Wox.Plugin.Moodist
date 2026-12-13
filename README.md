# Wox.Plugin.Moodist

Sandboxed Rust/WASM ambient sound mixer for focus and calm on macOS, Windows, and Linux. Inspired by https://github.com/remvze/moodist.

![](snipaste.png)

## Features

- 75 built-in ambient sounds across 9 categories (`rain`, `nature`, `places`, `animals`, `urban`, `transport`, `noise`, `binaural`, `things`)
- Mix and loop multiple ambient sounds concurrently via Wox's native `PlayAudio` (`ambient`) API without interrupting music/radio playback
- Per-track volume adjustment (`+20%` / `-20%`), `moodist stop` command, and fuzzy/pinyin search
- Zero external runtime dependencies or child processes

## Build & Package

```bash
rustup target add wasm32-wasip1
make test
make package
```

## Homepage widget

**Saved mixes** lists your saved sound mixes. Double-click a mix to play it at its saved volumes. Double-click it again to pause, or double-click another mix to switch. Find it in Wox Settings under **UI → Widgets → Manage widgets**.

Building this version requires a sibling Wox checkout with the homepage widget SDK in `../Wox/wox.plugin.rust`.
