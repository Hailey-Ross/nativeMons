# Engines and what nativeMons is built from

[Back to the README](../README.md)

The decompilation ports in more detail, and every project nativeMons is built from.

## nativeplat

[nativeplat](https://github.com/sohamb117/gen4recomp) by sohamb117 runs Diamond, Pearl, Platinum, HeartGold,
SoulSilver, Ruby, Sapphire and Emerald natively, ported from the pret decompilations. It's the only engine for Diamond
and Pearl, and an option for the others under **Engine** on the game's page. Ruby and Sapphire need the original
release (Rev 0) or Rev 2, each with a build of its own: nativeplat reads the game's data from your ROM where that
release keeps it. Rev 1 isn't supported.
- Packages carry a Windows or Linux build of the program only, made by [our fork's public workflow](https://github.com/Hailey-Ross/gen4recomp).
  Your ROM stays on your PC.
- Our fork adds quick start (Diamond, Pearl and Platinum) and builds the GBA games.
- A GBA game's save is the game's 128 KB; a clock an emulator keeps after it stays with the shared save.
- It shares one save with the other engines, checked every time it comes back.
- It's experimental, so keep a backup. nativeMons isn't affiliated with nativeplat, so please report problems here
  first.

## eidos

[eidos](https://github.com/Project-Holon/eidos) by Oukil Ilias and Project Holon runs Black and White natively, built
from the [aletheia](https://github.com/Project-Holon/aletheia) decompilation. Fulldex stays the default; choose eidos
under **Engine** on the game's page.
- Packages carry its own published standalone build (v0.3.0, MIT), checked against its SHA-256. It holds no game data.
- It only takes a clean English dump (the SHA-1s in [Games and ROMs](games-and-roms.md)). The first start makes its
  game data from your ROM into `engines/eidos/userdata/home`, once per game and again after an eidos update; your ROM isn't changed.
- It shares one save with Fulldex: your save goes into eidos's own profile before it starts and comes back after it
  closes, checked and backed up as every shared save. Play in its first save slot: other slots stay in eidos.
- Started by the launcher, its update check, mod manager and save import and export are off.
- It's experimental, so keep a backup. nativeMons isn't affiliated with eidos, so please report problems here first.

## The Platinum PC port, removed

nativeMons no longer includes the Platinum PC port. Platinum plays on nativeplat or Fulldex; if you had chosen the
port, Platinum now starts on nativeplat (or on Fulldex, if nativeplat can't run your dump).
- If the save the port left in `engines/pokeplatinum` is newer than your Platinum save, it is brought home once, through
  the same checks as every shared save: your save is backed up first, and a save that fails the check only goes to your
  backups. If your Platinum save is newer, it stays in use and nothing is copied. The port's file itself stays either way.
- The rest of that folder is no longer used, and you can delete it once your Platinum save looks right.

## What it's built from

| Part | What it adds | Source |
|---|---|---|
| `engines/gen1recomp` | Red to Crystal, Ruby, Sapphire, FireRed, LeafGreen, Emerald, and mods, including the one the launcher makes for a randomized run's save. Its own launcher is removed, as its license requires of forks; our fork adds quick start and keeps the launcher's background jobs out of sight | [bryanthaboi/gen1recomp](https://github.com/bryanthaboi/gen1recomp) |
| `engines/fulldex` | DS and GBA games in widescreen at 60 fps, and randomized runs of them as changed copies. Packages use its published Windows, Linux and macOS builds | [mamesj/fulldex](https://github.com/mamesj/fulldex), a fork of [ClickingMaster/ssrecomp](https://github.com/ClickingMaster/ssrecomp), using melonDS and mGBA |
| GBA player (`engines/fulldex/gba-wide`) | GBA games and hacks: FireRed, LeafGreen and Emerald in widescreen by our patches; Ruby, Sapphire, other languages and the romhacks PokeDaisy's EXPAND knows (Unbound, Radical Red, Rocket Edition, ..., plus BugLime and Adventure Red, which we added) widened by EXPAND; everything else at 3:2. Ours, in our Fulldex fork; packages build it | [Hailey-Ross/pokemon-fulldex](https://github.com/Hailey-Ross/pokemon-fulldex/tree/hails-additions/gba-wide), after Pokemon GBA Widescreen by mamesj |
| nativeplat [![nativeplat build](https://img.shields.io/github/actions/workflow/status/Hailey-Ross/gen4recomp/windows-release.yml?branch=hails-additions&label=build&style=flat-square&labelColor=6A3FC8)](https://github.com/Hailey-Ross/gen4recomp/releases) | Native Diamond, Pearl, Platinum, HeartGold, SoulSilver, Ruby, Sapphire and Emerald. Packages carry a build from our fork, program only | [sohamb117/gen4recomp](https://github.com/sohamb117/gen4recomp) |
| eidos | Native Black and White. Packages carry its published Windows build (the Linux AppImage, unpacked, on Linux) | [Project-Holon/eidos](https://github.com/Project-Holon/eidos/tree/v0.3.0) (MIT), from [Project-Holon/aletheia](https://github.com/Project-Holon/aletheia) |
| 3DSrecomp+Zakuro [![3DSrecomp+Zakuro build](https://img.shields.io/github/actions/workflow/status/Hailey-Ross/zakuro/nativemons-windows-release.yml?branch=hails-additions&label=build&style=flat-square&labelColor=6A3FC8)](https://github.com/Hailey-Ross/zakuro/releases) | Native X, Y, Omega Ruby, Alpha Sapphire, Sun, Moon, Ultra Sun and Ultra Moon. Packages carry Zakuro and our build tool from our fork; each game's code is built on the player's PC | [fearkov/zakuro](https://github.com/fearkov/zakuro) ([ours](https://github.com/Hailey-Ross/zakuro)) and [fearkov/3dsrecomp](https://github.com/fearkov/3dsrecomp) |
| 3DS emulators<br>AzaharPlus [![AzaharPlus build](https://img.shields.io/github/actions/workflow/status/Hailey-Ross/AzaharPlus/nativemons-windows-release.yml?branch=hails-additions&label=build&style=flat-square&labelColor=6A3FC8)](https://github.com/Hailey-Ross/AzaharPlus/releases)<br>Azahar [![Azahar build](https://img.shields.io/github/actions/workflow/status/Hailey-Ross/azahar/nativemons-windows-release.yml?branch=hails-additions&label=build&style=flat-square&labelColor=6A3FC8)](https://github.com/Hailey-Ross/azahar/releases) | X to Ultra Moon. Optional: installed from the launcher, from the Windows and Linux (AppImage) releases of our forks (not in the package) | [AzaharPlus/AzaharPlus](https://github.com/AzaharPlus/AzaharPlus) ([ours](https://github.com/Hailey-Ross/AzaharPlus)) and [azahar-emu/azahar](https://github.com/azahar-emu/azahar) ([ours](https://github.com/Hailey-Ross/azahar)) |
| `tools/nds-patcher` | Decrypts `.nds` secure areas | [hails.nds-Patcher](https://github.com/Hailey-Ross/hails.nds-Patcher) |
| `tools/mon-bridge` | Reads saves and moves Pokémon | [PKHeX.Core](https://github.com/kwsch/PKHeX) by Kaphotics and contributors |
| `tools/openhome-bridge` | Converts Pokémon between games that have no real transfer | [OpenHome](https://github.com/andrewbenington/OpenHome) by Andrew Benington, run on Node.js |
| `launcher` | `games.json` (each game's engines, colors and finishes), the fonts, the icon, and `nativemons.sh`, the old Proton/Wine start script for the C# menu (no longer shipped). The earlier C# menu, replaced by `launcher-rs` in 0.0.9, is on the `archive/csharp-launcher` branch | Window and input code from the steam launcher of [the Skate 3 Rust Engine's hails-additions branch](https://github.com/Hailey-Ross/rusty-trucks/tree/hails-additions) (SK8-ENGINE) |
| `launcher-rs` | The same menu rebuilt in Rust for Windows and Linux, shipped from 0.0.9 ([how it works](../notes/rust-launcher.md)) | Ours, drawn with [tiny-skia](https://github.com/linebender/tiny-skia) and [cosmic-text](https://github.com/pop-os/cosmic-text), in an [SDL3](https://www.libsdl.org) window |

Pokémon Infinite Fusion isn't part of a package: you import it, or add your own installation.
