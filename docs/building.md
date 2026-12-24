# Building from source

[Back to the README](../README.md)

Building nativeMons yourself, the Rust launcher, and the check run before every stable release.

## Everything

Open `launcher\build.bat` (or run `launcher\build-all.ps1`) to build everything into `build\nativeMons`, ready to run,
with the Rust launcher as `NativeMonsLauncher.exe`, as releases ship it.
- **It needs** Git, the [.NET 10 SDK](https://dotnet.microsoft.com/download/dotnet/10.0) (for mon-bridge), and what
  [the Rust launcher](#the-rust-launcher) needs.
- **It downloads** LÖVE, the published Windows builds of Fulldex, the Platinum PC port, nativeplat and
  3DSrecomp+Zakuro, and mGBA's libretro core (for romhacks' title screens; without it they show their base game's).
- **With CMake, Ninja and MinGW GCC** (MSYS2 UCRT64, with SDL2) installed too, it builds the GBA player. Without them,
  it's skipped and GBA games play in Fulldex.
- **With Node, Corepack and Rust** installed too, it builds the OpenHome converter. Without them, moves between
  generations use a simpler copy.
- **To build somewhere else,** put that folder's path in a `build-output.txt` at the repo root.
- **Rebuilding** keeps your settings, saves and `games\` folder.

The Linux package is built in CI only, by `.github/workflows/linux-package.yml` on Ubuntu 22.04: the Rust launcher,
mon-bridge, the OpenHome converter and the GBA player built for Linux, and each engine's own Linux build, in the
Windows package's layout. It checks that every program finds its libraries, and packs the same package as
`nativeMons-linux-x64.AppImage` too (with `launcher-rs/tools/appimage`; appimagetool and its runtime are pinned by
SHA-256), then checks the AppImage copies itself out and starts the launcher. Both release workflows publish the zip
and the AppImage beside the Windows zip; the launcher's own updates use the zip.

The macOS package (very early, Apple Silicon) is built in CI only too, by `.github/workflows/macos-package.yml` on
macOS 15: the launcher, mon-bridge, the OpenHome converter and LÖVE for macOS, Fulldex's own Mac build taken out of
its app, and the GBA player when it builds. It checks each program is Apple Silicon code, signed and finds its
libraries, then starts the launcher without a window. Only Bleeding Edge publishes it so far.

## Only the launcher

[The Rust launcher](#the-rust-launcher) can be built on its own. It can't run games without the engines, so point it
at them: beside the exe, `state\nativemons.cfg` can set these paths, one `name=path` a line:

`love`, `gen1recomp`, `fulldex`, `gbawide`, `mgbacore`, `pokeplatinum`, `nativeplat`, `zakuro`, `infinitefusion`,
`infinitefusion2`, `games`, `openhome`, `node`, `monbridge`, `patcher` and `emulators` (where
3DS emulators are installed).

Each game version's colors and finishes live in `launcher\games.json`.

## The Rust launcher

`launcher-rs/` is a Cargo workspace with the Rust rebuild of the launcher, the one packages ship from version
0.0.9. [notes/rust-launcher.md](../notes/rust-launcher.md) explains its parts and how it was checked against the
earlier C# launcher, which is kept on the `archive/csharp-launcher` branch.
- **It needs** [Rust](https://rustup.rs) (stable) and a C compiler: on Windows, the MSVC Build Tools (with the
  `x86_64-pc-windows-msvc` toolchain). The windowed build also needs [CMake](https://cmake.org), because it builds
  SDL3 from source and links it in. If CMake isn't on your `PATH`, set `CMAKE` to its `cmake.exe` (Visual Studio
  includes one), or build from a Developer prompt.
- **Build output:** set `CARGO_TARGET_DIR` to a folder outside the repo, so the build doesn't land in your checkout.
- **Builds:**
  - `cargo build --release -p nativemons` builds it without a window: the command-line modes and `--snapshot`.
  - `cargo build --release -p nativemons --features window` builds the launcher with its window.
  - `cargo build --release -p nativemons --features shipped` is the build a package ships: the window, the C#
    launcher's icon, and no console window (so its command-line modes print nothing, as the C# exe's don't).
  - `cargo build -p golden-diff` builds the picture comparer the parity scripts use.
- **In a package:** `launcher\build-all.ps1` and the build-package action put it in the package as
  `NativeMonsLauncher.exe`, with its fonts and `licenses\rust-crates.txt` (the crates' licenses, from
  `launcher-rs\tools\crate-licenses.ps1`).
- **To run it,** put `nativemons.exe` in a folder with `launcher\games.json` beside it and a `fonts` folder holding
  `launcher\fonts` and `launcher-rs\fonts` (or point `NATIVEMONS_FONTS_DIR` at such a folder). It
  needs a built nativeMons folder's engines to run games.
- **Tests:** `cargo test --workspace` (CI runs it on every push to `dev` that touches the launcher, with the window
  build), with `NATIVEMONS_FONTS_DIR` set for the drawing tests. The parity scripts are in `launcher-rs\tools` (see
  the notes).

It ships for Windows and Linux, and very early for macOS. CI builds it on all three, window included, with its tests
and clippy (`.github/workflows/rust-launcher.yml`).

## The pre-release check

Before a stable release, `tests/stable-check/stable-check.ps1` tests a release package on copies of your ROMs and
saves. It runs in groups, so a failed part can be retested on its own with `-Retest`. Its header explains the
options.
