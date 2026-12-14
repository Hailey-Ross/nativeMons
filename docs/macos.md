# macOS (very early)

[Back to the README](../README.md)

> **Very early, and untested on a real Mac.** Nobody working on nativeMons has a Mac. The macOS build is made and
> checked on GitHub's Mac build machines only: there, the launcher starts, draws its screens and runs, and every
> program in the zip is an Apple Silicon program. No game has been played on it. Keep backups of your saves, and
> please report what works and what doesn't.

## Getting it

Only on [Bleeding Edge](https://github.com/Hailey-Ross/nativeMons/releases/tag/bleeding-edge) for now: click
**Download macOS ZIP**. It needs a Mac with Apple Silicon (M1 or newer) and macOS 11 or newer.

1. Unzip it into a folder of your own, such as `~/Applications/nativeMons`.
2. nativeMons isn't signed by Apple, so macOS blocks its programs at first. In Terminal, clear that once for the
   whole folder:

   ```sh
   xattr -dr com.apple.quarantine ~/Applications/nativeMons
   ```

3. Start it from Terminal in that folder: `./NativeMonsLauncher`.

## What's in it

- **Engines:** Gen1Recomp (on LÖVE) and Fulldex are macOS builds in the zip. Fulldex runs outside its app here, so
  its ROMs, saves and settings stay in the nativeMons folder, as on Windows. The GBA player is in it when it built
  for macOS (see the release's build log).
- **Not on macOS yet:** nativeplat, the Platinum PC port and 3DSrecomp+Zakuro have no macOS builds, and the 3DS
  emulators aren't offered. Infinite Fusion is a Windows game and isn't set up for Macs.
- **Tools:** mon-bridge, the OpenHome converter and mGBA's core (for romhack title screens) are macOS builds.
- **Updates:** the launcher's updater takes a release's macOS package. Only Bleeding Edge has one so far.

## Known gaps

- Bringing a game's window to the front and sending it keys use X11 on Linux, which a Mac doesn't have, so on a Mac
  they do nothing.
- Nothing is signed or notarized by Apple (hence the `xattr` step).
- Only Apple Silicon: no Intel Mac build.

## Reporting problems

Open an [issue](https://github.com/Hailey-Ross/nativeMons/issues) with your Mac's chip and macOS version, what you
did, and what happened.
