# Rust Arcade 16 — Standalone Native Rust Arcade Suite with Hardware GPU Offload

A unified native Rust multi-cabinet arcade frontend (`eframe` / `wgpu`) integrating **all 16 standalone native Rust arcade games** with **Hardware GPU Offload enabled across every single game**, **Free Play enabled by default**, **CRT scanlines defaulted OFF**, clean Title/Attract screens (without company names, copyright symbols, or years), 44.1 kHz real-time synthesized audio, persistent Top-10 High Score leaderboards, and native PS5 DualSense, Xbox, and Generic controller profiles.

## Hardware GPU Support Across All 16 Games

Every single game in this suite includes hardware GPU acceleration with automatic CPU software fallback when running headless or without a GPU:

1. **Frontend Presentation (`eframe` + `wgpu`)**: Renders the cabinet library, live title thumbnails, and active game textures at 60/120 Hz over `wgpu` (Apple Metal on macOS, Vulkan/DX12 elsewhere) with linear filtering for vector monitors and crisp nearest-neighbor scaling for raster cabinets.
2. **Per-Cabinet Apple Metal Compute Offload**:
   - **Shared Metal Compute Pipeline (`crates/arcade-games/src/gpu_shared.rs`)**: Automatically detects the system GPU via `MTLCreateSystemDefaultDevice()` and compiles inline MSL compute kernels (`arcade_present_pass`, `vector_phosphor_decay_pass`, `vector_phosphor_tonemap_pass`) for RGBA framebuffer post-processing and P4 Quadrascan monochrome vector phosphor persistence & tonemapping.
   - **3D Color-Quadrascan & Amplifone Vector Compute Pipelines (`tempest_ref::gpu`, `starwars_ref::gpu`)**: Dedicated 2-pass Metal compute shaders offloading RGB phosphor trail persistence, multi-ring RGB bloom halos, white-hot electron-beam cores, and RGBA8 tonemapping.
   - **Dedicated Raster Compute Pipelines (`qbert_ref::gpu`, `tmnt_ref::gpu`)**: Dedicated Metal compute post-processors with unified-memory zero-copy buffer sharing and automatic CPU fallback.


## Key Features

- **Zero External ROM Dependency**: All sprites, tiles, mazes, 3D/2D vector wireframes, palettes, Votrax speech formants, Namco WSG waveforms, POKEY/FM synths, and PCM sound effects are compiled directly into Rust source.
- **Default Free Play**: Every cabinet boots into its authentic Attract mode in **Free Play** — press `Enter` / `1` (or gamepad `Options` / `Menu` / `Start`) to play immediately with zero coin insertion required.
- **Default CRT Scanlines OFF**: Crisp, clean pixel and vector output out of the box (optional scanlines can be toggled anytime in **Display & Audio** settings).
- **Clean Title / Attract Screens**: All company names, copyright symbols, and release years have been removed from every game's Title/Attract screen.
- **Full Game Controller Support**: Automatic hardware detection and customizable button mappings for **PS5 DualSense** (including rumble & LED lightbar support), **Xbox Series/One**, and **Generic USB/Bluetooth HID** gamepads, plus full keyboard & mouse/trackball support.

## Controls

| Action | Keyboard / Mouse | PS5 DualSense | Xbox | Generic Gamepad |
| :--- | :--- | :--- | :--- | :--- |
| Navigate / Move / Aim | Arrow Keys / `WASD` / Mouse | Left Stick / D-Pad | Left Stick / D-Pad | Stick / D-Pad |
| Action 1 (Fire / Jump / Attack) | `Space` / `Z` / `J` / Left Click | `✕` Cross | `A` | Button 1 (South) |
| Action 2 (Bomb / Jump / Torpedo / Zap) | `X` / `K` / `LShift` / Right Click | `○` Circle | `B` | Button 2 (East) |
| Action 3 (Special / Reverse) | `C` / `L` | `□` Square | `X` | Button 3 (West) |
| Action 4 (Hyperspace / Super) | `V` / `;` | `△` Triangle | `Y` | Button 4 (North) |
| Free-Play Start (1P / Launch) | `Enter` / `1` | `Options` | `Menu` | `Start` |
| Pause / In-Game Menu / Back | `Escape` | `PS` / Touchpad | `View` | `Select` |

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

Prebuilt binaries for **Rust Arcade 16** are published on [GitHub Releases](https://github.com/felipezbofh/Multi-Cabinet-Arcade-Suite---rust-edition/releases) (tagged `v0.1.2` from the `Release Binaries` workflow):

| Platform | Architecture | Archive |
| :--- | :--- | :--- |
| macOS | Apple Silicon (`aarch64`) | `rust-arcade-macos-arm64.tar.gz` |
| Linux | `x86_64` | `rust-arcade-linux-x64.tar.gz` |
| Windows | `x86_64` | `rust-arcade-windows-x64.zip` |

### Quick Start from a Release
1. Download the archive for your OS from the [v0.1.2 release](https://github.com/felipezbofh/Multi-Cabinet-Arcade-Suite---rust-edition/releases/tag/v0.1.2).
2. Extract it (`tar -xzf ...` on macOS/Linux, or extract the `.zip` on Windows).
3. Run `rust-arcade` (or `rust-arcade.exe` on Windows). 
