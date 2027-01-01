# Nuzlocke and randomized runs

[Back to the README](../README.md)

Tracking a Nuzlocke run, and playing a game randomized from a seed.

<p align="center"><img src="../assets/runs-preview.gif" alt="Platinum's page in the launcher, its Nuzlocke page with the Classic and Hardcore presets, and its Randomize page with a seed and the wild Pokémon, trainers, types, abilities and evolutions options." width="360"></p>


## Nuzlocke runs

**Nuzlocke** on a game's page tracks a run with rules you keep: catch only the first Pokémon in each area, and a
Pokémon that faints is gone. Start one of two presets, then change any rule under **Rules**:
- **Classic:** First encounter only, Fainted means dead, Nicknames, Dupes clause and Shiny clause.
- **Hardcore:** Classic, plus Level caps, No items in battle and Set battle style. **Level cap** sets the highest
  level allowed.

**After each session,** the launcher reads a copy of your save, never the save itself, and asks you about what's new:
where each new catch was caught (an area you type, or one the run already has), or that it wasn't a catch (a gift, a
trade, an egg or one from before the run), and whether a party Pokémon at 0 HP is dead. What's in the save when the
run starts doesn't count as a catch. **Add an encounter** files one the save can't show: one that got away, or a dupe
you skipped. **Encounters** and **Graveyard** list them.

- **Advice to start:** a rule break is shown, and nothing is stopped. The launcher checks First encounter only,
  Fainted means dead, Nicknames and Level caps from your save; the other rules are yours to keep.
- **Block Play on a rule break**, in the run's rules, refuses Play for that game while a break the launcher saw in your
  save is open: a dead Pokémon in the party, a catch without a nickname, a Pokémon over the cap, a second catch in an
  area. **Settle it** on the break to play again. It can't stop the game started some other way, and it never touches
  your save.
- **While the run is going,** Move Pokemon and Open in OpenHome are off for that game, and sharing with Gen1Recomp
  is off for the run's save; the game's other saves keep sharing. Where a game has more than one engine, keep playing with the one the run started on: only its save is read.
- **Finish the run**, won or lost, turns them back on. Catches and deaths you haven't answered yet won't count, and you're told
  first. Deleting the save a run is on ends the run as lost. Runs are kept in `state\runs`, and a new one can start.
- **Streamer overlay:** while it's on, the overlay folder also gets `nuzlocke.txt` (encounters, alive and dead),
  `nuzlocke-deaths.txt` and `nuzlocke-encounters.txt`, for OBS text sources (see
  [Settings](settings.md#streamer-overlay)).

## Randomized runs

**Randomize** on a game's page starts a run from a seed: new wild Pokémon, trainers and more. Your dump and your saves
of the game aren't changed. The same seed and choices on the same game make the same run, so a friend can play yours:
**Seed** takes any word or number, and **New seed** rolls another.

Its page chooses what changes: **Wild Pokemon** (each area its own, or the same swap everywhere), **Trainers'
Pokemon**, **Types**, **Evolutions** and **Legendaries in the mix**, plus **Abilities** and **Similar strength** on the
3DS, DS and GBA runs. Starters and gifts can change where the page offers them.

| Game | Plays on | The run |
|---|---|---|
| X, Y, Omega Ruby, Alpha Sapphire, Sun, Moon, Ultra Sun, Ultra Moon | 3DSrecomp+Zakuro | A game of its own |
| Platinum, HeartGold, SoulSilver, Black, White, Black 2, White 2 | Fulldex | A game of its own |
| FireRed, LeafGreen, Emerald | Fulldex or Gen1Recomp | A game of its own, or a save of its own |
| Red, Blue, Yellow, Gold, Silver, Crystal, Ruby, Sapphire | Gen1Recomp | A save of its own |

- **3DS games** need a decrypted dump. The run is listed as a game of its own ("Pokemon Y Randomized") with its own
  saves, and plays on 3DSrecomp+Zakuro with its base game's build: only the game's data files change, laid into
  Zakuro's mods folder only while the run plays. It doesn't play on the 3DS emulators. Starters and gift Pokémon can
  change in Sun, Moon, Ultra Sun and Ultra Moon. Their wild Pokémon are all in one big file, so a run that changes them
  takes about 350 MB of disk (480 MB in Ultra Sun and Ultra Moon). What Zakuro finds while a run plays is never shared.
- **DS games** need a clean dump, with its secure area patched for Fulldex. The run is a changed copy of the
  cartridge, played on Fulldex as a game of its own. Starters and gifts stay as they are.
- **FireRed, LeafGreen and Emerald on Fulldex** need a clean dump (FireRed and LeafGreen 1.0 or 1.1, or Emerald). The
  run is a changed copy of the cartridge (16 MB), a game of its own. In FireRed and LeafGreen, evolutions and starters
  stay among Kanto Pokémon, as these games hold evolutions outside Kanto until the National Pokédex.
- **Games on Gen1Recomp:** the run is a new save of the game, in a save slot of its own, and is put in use: switch
  between it and your other saves on the game's **Saves** page. It plays randomized through a mod the launcher makes,
  laid into Gen1Recomp's mods folder only while the run plays. Pokémon you meet once, TMs and abilities stay as they
  are.
- **FireRed, LeafGreen and Emerald** can have either kind, so **Randomize** asks first which engine the run plays on.
- **Diamond and Pearl** can't be randomized: they play only on nativeplat, which takes clean dumps only.

**While a run is going,** Move Pokemon, Open in OpenHome and sharing its save with other engines are off for it, so its
Pokémon stay in the run. **Mark this run finished** on its page turns them back on. A run the launcher made as a game
of its own also has **Delete this randomized run**: its saves go to the backups first, and the base game isn't
touched.

**A randomized 3DS dump of your own** in a ROM folder becomes a game of its own, "(randomized dump)", with its own saves
and its own 3DSrecomp+Zakuro build. The launcher knows it by comparing the dump's data with the game's clean dumps;
a revision it has no clean dump for stays with its game. A DS or GBA dump that isn't clean is treated as a
[ROM hack](games-and-roms.md#rom-hacks).
