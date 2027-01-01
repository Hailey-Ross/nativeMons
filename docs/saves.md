# Saves

[Back to the README](../README.md)

Save slots, bringing saves in and sending them back out, one save across engines, and backups.

## Save slots

**Saves** on a game's page keeps as many saves as you like, each with a name of your choice. Switch between them,
start a new one, or copy or delete one. Switching keeps your current save exactly as it is, and every engine follows
the switch.

A [randomized run](runs.md#randomized-runs) on Gen1Recomp is a save slot of its own. A randomized run of a 3DS, DS or
GBA game is a game of its own, with saves of its own.

## Bringing your saves in

**Settings > Import saves** finds saves in your ROM folders, the save folders of mGBA, melonDS, DeSmuME, RetroArch,
Azahar, Lime3DS and Citra (and the Azahar and Citra Flatpaks on Linux), and any other folders you add, and works out
which game each one is by reading it. It reads `.sav`, DeSmuME's `.dsv` and RetroArch's `.srm`, and a 3DS game's save
from the 3DS emulators. **Choose a file** takes one save from anywhere. Your originals aren't changed, and any save
that gets replaced is backed up first: it's under the game's **Save backups**. An import replaces the save in use, and with
several saves or a Nuzlocke run you're told which one that is before you choose.

## One save across engines

FireRed and LeafGreen can run on Gen1Recomp or Fulldex; Emerald on Gen1Recomp, Fulldex or nativeplat; Ruby and
Sapphire on Gen1Recomp or nativeplat; HeartGold and SoulSilver on Fulldex or nativeplat; Platinum on Fulldex or nativeplat;
and Black and White on Fulldex or eidos. When your ROM works with those engines, the game shares one save across them. Before and after each session, the
launcher brings the engines' copies level:
- **A verified backup comes first.** Every save about to change is copied, and the copy is checked byte for byte.
- **The result has to prove itself.** Its trainer, party, boxes, Pokédex and bag must match the source, or it's
  thrown away.
- **If that fails,** both saves stay as they were, the game still starts, and the launcher tries again next time.
- **If both saves changed** in a game Gen1Recomp shares, you choose which to keep, and the other goes to your backups.
  nativeplat's and eidos's saves come back after each session, with the save they replace backed up first.
- **If eidos can't read your save**, it starts a new game. Your save stays in use, the new game goes to your backups, and
  you're told. Play that save on Fulldex.
- **If a session was cut off** (a crash, a power loss), its save comes back the next time you start the game on any engine, or
  when you switch to another save, always into the save you played it on. If your save changed in the meantime, yours stays in use and the leftover goes to your backups.

Sharing with Gen1Recomp is off for a save with a [Nuzlocke or randomized run](runs.md) until you mark the run finished. The
game's other saves keep sharing during a Nuzlocke run.

## Backups

A game's page lists its **Save backups** to go back to. After each session, the save is checked for corruption, and
if it fails, you're offered a healthy backup. **Try to rescue it** tries fixes on a copy of the damaged save (taking
off an emulator's footer, putting it back to a save's real size, using the game's second copy). A copy that reads
with every checksum right is kept as a new backup for you to use, and the damaged file isn't changed.

## Sending saves back out

**Settings > Export saves**, or a game's page, gives you:
- **A plain `.sav`** for emulators, flash carts and PKHeX.
- **3DS Virtual Console** (Game Boy and Game Boy Color games): a Checkpoint folder holding `sav.dat`, copied byte for
  byte. Matching it to a Checkpoint backup of the game checks the size and copies its `SecureValue`.
- **DS games on a 3DS:** needs a Checkpoint backup of the game, for the exact file name and size.

Only some of this has been tried on a real 3DS, so back up your 3DS save first.

## Where everything lives

Saves, settings, mods and prepared games all live beside `NativeMonsLauncher.exe` (in `state` and in each engine's
folder), so you can move the whole folder to another drive or PC.
- **Gen1Recomp** used to keep its saves in `%APPDATA%\LOVE\nativemons`. The first start of a newer launcher copies
  them into `state\gen1recomp`, checks every file, and leaves the old folder as it was, as a backup you can delete.
  If the copy can't finish, Gen1Recomp keeps using the old folder, and the launcher tries again next time.
- **Pokémon Infinite Fusion**, when you add an existing installation, keeps its saves where the game puts them.
