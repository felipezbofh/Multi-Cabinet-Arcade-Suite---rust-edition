# Rust Arcade 16 — Standalone Native Rust Arcade Suite with Hardware GPU Offload

A unified native Rust multi-cabinet arcade frontend (`eframe` / `wgpu`) integrating **all 16 standalone native Rust arcade games** with **Hardware GPU Offload enabled across every single game**, **Free Play enabled by default**, **CRT scanlines defaulted OFF**, clean Title/Attract screens (without company names, copyright symbols, or years), 44.1 kHz real-time synthesized audio, persistent Top-10 High Score leaderboards, and native PS5 DualSense, Xbox, and Generic controller profiles.

## Hardware GPU Support Across All 16 Games

Every single game in this suite includes hardware GPU acceleration with automatic CPU software fallback when running headless or without a GPU:

1. **Frontend Presentation (`eframe` + `wgpu`)**: Renders the cabinet library, live title thumbnails, and active game textures at 60/120 Hz over `wgpu` (Apple Metal on macOS, Vulkan/DX12 elsewhere) with linear filtering for vector monitors and crisp nearest-neighbor scaling for raster cabinets.
2. **Per-Cabinet GPU Compute Offload (Cross-Platform)**:
   - **macOS:** Native Apple Metal compute shaders (`MTLCreateSystemDefaultDevice`, inline MSL) via `crates/arcade-games/src/gpu_shared.rs` with unified-memory support where available.
   - **Windows & Linux:** Native `wgpu` WGSL `@compute` pipelines (`wgpu_compute` in `gpu_shared.rs`) over DirectX 12, Vulkan, or OpenGL.
   - **Fallback:** Automatic CPU software fallback when headless or when only a software rasterizer is available.


## Key Features

- **Zero External ROM Dependency**: All sprites, tiles, mazes, 3D/2D vector wireframes, palettes, Votrax speech formants, Namco WSG waveforms, POKEY/FM synths, and PCM sound effects are compiled directly into Rust source.
- **Default Free Play**: Every cabinet boots into its authentic Attract mode in **Free Play** — press `Enter` / `1` (or gamepad `Options` / `Menu` / `Start`) to play immediately with zero coin insertion required.
- **Default CRT Scanlines OFF**: Crisp, clean pixel and vector output out of the box (optional scanlines can be toggled anytime in **Display & Audio** settings).
- **Clean Title / Attract Screens**: All company names, copyright symbols, and release years have been removed from every game's Title/Attract screen.
- **Full Game Controller Support**: Automatic hardware detection and customizable button mappings for **PS5 DualSense** (including rumble & LED lightbar support), **Xbox Series/One**, and **Generic USB/Bluetooth HID** gamepads, plus full keyboard & mouse/trackball support.

## Controls

| Action | Keyboard / Mouse (1P) | Keyboard (2P) | PS5 DualSense | Xbox | Generic Gamepad |
| :--- | :--- | :--- | :--- | :--- | :--- |
| Navigate / Move / Aim | Arrow Keys / `WASD` / Mouse | `IJKL` | Left Stick / D-Pad | Left Stick / D-Pad | Stick / D-Pad |
| Action 1 (Fire / Jump / Attack) | `Space` / `Z` / Left Click | `,` | `✕` Cross | `A` | Button 1 (South) |
| Action 2 (Bomb / Jump / Torpedo / Zap) | `X` / `LShift` / Right Click | `.` | `○` Circle | `B` | Button 2 (East) |
| Action 3 (Special / Reverse) | `C` | — | `□` Square | `X` | Button 3 (West) |
| Action 4 (Hyperspace / Super) | `V` / `U` / `;` | — | `△` Triangle | `Y` | Button 4 (North) |
| Alt Buttons (Reverse / Boost) | `Q` / `E` | — | L1 / R1 | LB / RB | L1 / R1 |
| Free-Play Start (1P / Launch) | `Enter` / `1` | `/` | `Options` | `Menu` | `Start` |
| Pause / In-Game Menu / Back | `Escape` | — | `PS` / Touchpad | `View` | `Select` |

> `IJKL` (with `,` `.` `/`) are exclusively the Player-2 cluster — `J`/`K`/`L` are not also mapped to Player-1 actions. `Q`, `E`, and `U` are extra 1P bindings not shared with Player 2.

## Build, Test & Run

```bash
# Run the full 16-cabinet automated test suite (Free Play, Attract -> Gameplay, PCM audio, cornering)
cargo test --offline

# Build optimized release binary
cargo build --release --offline

# Launch the 16-cabinet Rust Arcade frontend
cargo run --release --offline
```

## Downloads

Prebuilt binaries for **Rust Arcade 16** are published on [GitHub Releases](https://github.com/felipezbofh/Multi-Cabinet-Arcade-Suite---rust-edition/releases) 

| Platform | Architecture | Archive | comment |
| :--- | :--- | :--- |:--- |
| macOS | Apple Silicon (`aarch64`) | `rust-arcade-macos-arm64.dmg` | run 'xattr -dr com.apple.quarantine /Applications/rust-arcade.app' once moved to Application folder |
| Linux | `x86_64` | `rust-arcade-linux-x64.tar.gz` | :--- |
| Linux | `x86_64` | `rust-arcade-linux-x64.flatpak` | :--- |
| Linux | `x86_64` | `rust-arcade-1.0.5-1.x86_64.rpm` | :--- |
| Linux | `x86_64` | `rust-arcade_1.0.5_amd64.deb` | :--- |
| Windows | `x86_64` | `rust-arcade-windows-x64.zip` | :--- |
| Windows | `x86_64` | `rust-arcade-windows-x64-setup.exe` | :--- |

### Quick Start from a Release
1. Download the installer for your OS from the (https://github.com/felipezbofh/Multi-Cabinet-Arcade-Suite---rust-edition/releases/).
2. Install according to your OS.
