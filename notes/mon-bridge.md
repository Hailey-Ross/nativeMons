# mon-bridge

`tools/mon-bridge`: lets the launcher read cartridge saves and move Pokemon between them, using PKHeX.Core (https://github.com/kwsch/PKHeX, GPL-3.0-or-later).

## Commands

| Command | Output |
| --- | --- |
| `list <save>` | One tab-separated row per Pokemon in the boxes: box, slot, species, nickname, level, trainer, dex number, shiny/normal. An egg is `Egg`, no nickname, dex 0, normal. |
| `info <save>` | Save type, game, generation, trainer. |
| `plan <from> <box> <slot> <to>` | What stands in the way: `forced`, `conflict`/`ok <n> <move>`, `item <name>`. Then what changes there, from a dry run of the move: `change <what> <now> <there>` (`none`: the game can't hold it), and `kept` when the original will be kept. Going home: `home`, then what the kept original brings back. |
| `overlay <save>` | For the streamer overlay. First row: trainer, hours, minutes, badge bits (-1 when the game keeps none PKHeX reads), badges the game has (8, 16 for Gold, Silver, Crystal, HeartGold and SoulSilver, 0 for Sun, Moon, Ultra Sun and Ultra Moon), caught count. Then a row per party Pokemon: dex number (0 for an egg), species, nickname (empty when not nicknamed), level, shiny (1/0), held item (empty for none), HP, max HP, status (SLP, PSN, BRN, FRZ, PAR or empty); the last three are empty where the save keeps no party stats. |
| `caught <save>` | Dex numbers marked caught, comma separated, counting the party, boxes and Day Care. |
| `check <save>` | Corruption check: `ok` or `bad`, with why. |
| `compare <a> <b>` | Same trainer, Pokemon, Pokedex and items? |
| `repair <save> <new file>` | Rewrites a copy with correct checksums. |
| `families` | Evolution families: comma-separated dex numbers. |
| `moves <save>` | The moves that game has: id, name. |
| `move <from> <box> <slot> <to> <backup folder> [move:<1-4>:<id, 0 deletes>]... [dropitem] [at:<box>:<slot>]` | Moves one Pokemon, into that empty slot if given. |
| `layout <save>` | Boxes, slots per box, then a row per box: index, name. |
| `relocate <save> <box> <slot> <to box> <to slot> <backup folder>` | Within one save: moves it, or swaps it with what's there. |
| `fixture <new file> <version> jp\|intl` | Tests only: a made-up save (PKHeX writes ones it reads back for Gen 1, 2 and 5, e.g. `YW`, `C`, `B`): a nicknamed Pikachu in the party and box 1 slot 0, a Togepi Egg in Gen 2's slot 1, then a Rattata. Prints `check`'s line. |

Exit codes: 0 done, 1 usage or unreadable save, 2 the move isn't possible (saves untouched, or put back from the backups).

## Moves

- The destination is written first, so if anything fails after that, the Pokemon is duplicated, never lost.
- Each written save is read back from the file: the destination's slot must hold the moved record field for field
  (species, egg flag, names, IDs, personality, experience, level, item, moves, PP Ups, IVs, EVs, form), and the
  source's other boxed Pokemon must read as before with the moved one gone. On any difference both saves are copied back
  from the backups the move made and it exits 2 (`wasn't moved: ...`). `NATIVEMONS_TEST_SPOIL_MOVE=1` changes the
  written record before the read-back, for the stable check.
- PKHeX doesn't write an emptied box 1 in a Gen 1 save whose boxes were never switched (`BoxesInitialized` false), so
  mon-bridge marks such a save's boxes set up before writing (what the game does on the first box switch); every box
  is then written. The read-back still checks it.
- Japanese and international Gen 1/2 saves never trade (refused). Into Gen 1/2, a nickname or trainer name longer than
  the game holds (10/7 letters, Japanese 5/5) or with letters it can't show is refused, never cut.
- Eggs: Gen 2 marks one 0xFD in the box's species list; PKHeX reads that as `IsEgg`, and a move between Gen 2 saves
  keeps it an egg. An egg never moves to another generation (Gen 1 has none, and the hand copy would hatch it).
- PKHeX has no route between some eras, and its converter never returns if asked, so those moves are copied field by field. The OpenHome converter (`tools/openhome-bridge`) keeps more when it's there. A hand copy loses what the older game can't hold, so the Pokemon's full data is kept for the trip back. Any other move that loses something (a value in `plan`'s change rows, or a move the game lacks) keeps it too, as Gen 2 to Gen 1 does for the held item and gender. A hand copy from Gen 1/2 into a newer game picks its personality value from its DVs and trainer ID, so `plan` and `move` agree on its nature and gender.
- Gen 1/2 and OpenHome: PKHeX's Gen 1/2 record carries no names, so OpenHome would call the trainer "TRAINER"; after
  converting from Gen 1/2, mon-bridge writes the real trainer name and nickname back (`KeepNames`). Into Gen 1/2,
  OpenHome writes the bare Game Boy record (a 44-byte Gen 1 party record, a 32-byte Gen 2 box record), which PKHeX's
  file reader misreads, so `FromOpenHome` reads it as that record: Crystal's caught data is cleared, Gen 1 types come
  from the species, and the names are written back as above. Test: `tests/nickname-move/nickname-move.ps1`.
- Game Boy text has only the curly apostrophe (’): names going to Gen 1/2 swap the straight one, or Gen 2 stops writing
  there ("CH'DING" became "CH").
- A kept Game Boy original (`pokemon-originals\*.pk1|pk2`) is the 44/48-byte record, then the trainer name and nickname
  buffers of equal length. Files kept before 2026-11-23 are the bare record, which couldn't be read back (the move home
  was refused); they're read now, with the names of the Pokemon coming home.

## FireRed saves

PKHeX tells Gen 3 games apart by one value in the save's header, and calls anything but 0 or 1 Emerald. Some real FireRed saves hold FFFFFFFF there. The party count settles it: it sits at a different place in each layout, and a real Emerald save always has 0 to 6 at Emerald's place. Stricter readers, Gen1Recomp's among them, only look at the header value, so a repaired copy gets the value FireRed normally has.

## Game options

`options <save> text=slow|mid|fast scene=on|off style=shift|set sound=mono|stereo button=normal|alt|lequalsa frame=1..20`

Settings a generation doesn't have are skipped. PKHeX has the locations for Gen 1 and 2. For Gen 3 and 4 they come from the decompilations, and a value that can't be real means the location is wrong, so nothing is written. Only a handful of bytes may change. It prints `ok` or `same`, or exits 2 with no change.

| Generation | Where | Layout |
| --- | --- | --- |
| 1 | 0x2601, in the block whose one-byte checksum (0x3523) is the inverted sum from the trainer name (0x2598) | text 3 bits, sound 2 (stereo = 2), style (set = 1), scene (off = 1); bit 3 kept |
| 2 | 0x2000, ahead of the area its checksums cover | same bits as Gen 1 |
| 3 | 0x13 button mode; 0x14 the rest | text 3 bits, frame 5, sound 1 (stereo = 1), style 1 (set = 1), scene 1 (off = 1) |
| 4 | directly before the trainer block | text 4 bits, sound 2 (stereo = 0), style 1, scene 1, button 2, frame 5 |
| 5 | 0x19400 (found by an in-game save diff) | the Gen 4 layout without button mode or frame |
