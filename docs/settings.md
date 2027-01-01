# Settings

[Back to the README](../README.md)

Game options, quick start, Discord status, updates, controls and button layout, the Pokédex while you play, the
streamer overlay, the companion, crash reports, and everything else on the Settings page.

<p align="center"><img src="../assets/settings-preview.gif" alt="The Settings page scrolling from the engines down to light mode, Discord status, the streamer overlay, the companion, the Pokédex while you play and crash logs." width="360"></p>


## Game options

**Game options** set volume, music, sound effects, fullscreen, widescreen, smooth scaling, text speed, battle scene,
battle style and sound for every game, and a game's own page can override any of them.
- Each option is left alone until you choose it, and applies when a game starts.
- Volumes go in steps of 5%, chosen from a list. An engine with coarser steps uses its nearest one (Fulldex and the
  GBA player go in tens).
- Not every engine has every setting, and the page says which do. Options kept in the save (text speed, battle
  scene, battle style, sound) cover Generations 1 to 5, not the 3DS games yet. Black, White, Black 2 and White 2 have
  no button mode or text frame.

Each engine also has its own page of options (**Fulldex**, **Gen1Recomp**), stored where its own menus keep them, so
a change shows up in both places.

## Quick start

**Quick start** opens games straight at their title screen, past the copyright and intro. Turn it off to see the
intro again.
- **Gen1Recomp** (Game Boy, Game Boy Color and GBA games) and **nativeplat** (Diamond, Pearl, Platinum): while the
  menu is open, the last game you played waits at its title out of sight, silent and paused, so Play shows it at
  once. It's only used if its save and options are still what it read.
- **DS games on Fulldex** and **3DS games on 3DSrecomp+Zakuro**: the game starts from a snapshot of its title screen,
  made in the background from a copy of your save. It's only used while your save is exactly the one it was made
  from, and the game's clock is set to now.
- Either one is thrown away and made again whenever something it loaded could have changed.
- GBA games on Fulldex, Black and White on eidos, HeartGold, SoulSilver and the GBA games on nativeplat, and Infinite
  Fusion start as usual.

## Updates

**Updates** checks for new releases when the launcher starts and every 6 hours while it's open. When a new build is
ready, a banner shows for a few seconds and Settings gets a badge, with the new version named on **Updates**. Nothing downloads until you choose to.
- **Stable or Dev:** the same page switches between them, and names what you have: a stable build as "version 0.1.0,
  build N", a dev build as "build N, after version 0.1.0".
- **One checked download** replaces the launcher and every engine together, changing only the files that differ.
  Your saves, ROM copies, wallpapers, Pokédex data, settings and anything in `games\` stay as they are.
- If RecompLauncher or Quiver installed nativeMons, that program updates it, and the launcher doesn't check.
- If winget installed it, the launcher runs from a folder of its own (`%LOCALAPPDATA%\Programs\nativeMons`) and updates
  itself there.
- A copy built from source shows as a local build, and any release counts as newer until you build again.

## Discord status

While a game runs, your Discord status shows "Playing nativeMons", the game and a timer, with a button others can use
to find nativeMons on GitHub. It works through the Discord app on your PC and clears when the game closes. If you open
or restart Discord while you play, it shows within about 15 seconds. Gen1Recomp's own Discord status is switched off for games the launcher starts, so
only one shows. Turn it off in Settings.

## Controls and screenshots

- **Controls** lists the keys each engine uses while you play (Fulldex, Gen1Recomp, nativeplat, eidos,
  3DSrecomp+Zakuro and Infinite Fusion): saving, fast forward, snapshots, screenshots, and where to change them.
- **The guide button** (Xbox, or the PS button on a DualShock 4 or DualSense) opens a menu over a running game:
  **Resume**, **Pokedex** (when [Pokédex while you play](#pokédex-while-you-play) is on), **Settings** (the button
  layout and Pokédex hints), **Controls** (that game's keys) and **Close game** (asked twice). DS games on Fulldex
  have a menu of their own on that button instead.
- **Screenshots** opens the folders where nativeplat (F12) and Infinite Fusion (F8) put your screenshots, for the ones
  you have installed. Fulldex and Gen1Recomp have no screenshot key, but Windows + Shift + S works in any game.

## Button layout

**Button layout** sets which controller button does what in the games whose buttons the launcher can change: DS games
on Fulldex, nativeplat, eidos, 3DSrecomp+Zakuro and the 3DS emulators.
- **Each engine's own** (to start) leaves each engine's buttons as they are, **Nintendo** puts A, B, X and Y where a
  Nintendo console has them, **Xbox** as printed on an Xbox controller, and **Nintendo, A and B swapped** swaps A and B.
- **Controller buttons** on a game's page sets that game's own buttons, which stay as you set them whatever the layout.
- A game picks a new layout up the next time it starts.

## Pokédex while you play

**Pokedex while you play** (off to start): press F3, or both stick clicks (L3 + R3) on a controller, during a game to
look up a Pokémon for that game: its weaknesses, evolutions and where to catch it there. The game keeps running
underneath. Press it again to go back to the game. It works on DS games on Fulldex too, but not for romhacks,
modified dumps or PC games.
- **Pokedex hints** (off to start, for a legit run) shows the names of Pokémon you haven't met yet, and where to catch
  them, in this Pokédex and in [My Collection](pokemon.md).

## Streamer overlay

**Streamer overlay** (off to start): while you play, the launcher writes your game, party, badges, Pokédex and play
time to files in `state\overlay` for OBS to show. Files only: nothing is sent anywhere.
- **Streamer overlay layout** picks which parts show, where, how big, the theme, colors and the picture's size, with a
  large preview and a short description of the chosen row. Keep several layouts and switch between them.
- **How to show it in OBS** has the steps: the whole layout as one source (`overlay.html` as a Browser source, or
  `overlay.png` as an Image source); or each panel as its own source from the `panels` folder (`party.html`,
  `badges.html` and so on), placed and sized as you like, with each panel's size on its page; or build your own design
  from the text files (`game.txt`, `party.txt`, `badges.txt` and others) and `party-1.png` to `party-6.png`.
- During a [Nuzlocke run](runs.md#nuzlocke-runs) the folder also gets the run's counts, graveyard and encounters.

## Companion

**Companion** (off to start) puts a Pokémon egg on the home screen that grows with the time you play games started
from the launcher. It hatches after 30 minutes of play, can evolve at 3 and 8 hours, and after 12 hours graduates to the
**Companion** page, and a new egg comes. It's for fun only and never touches your saves.

## Crash logs and usage counts

Both go only to nativeMons' own submission service, submit.hails.app, and only from published releases: a copy you
build yourself never sends anything.
- **Send crash logs:** when nativeMons or a game it started crashes, **Ask** (to start) shows the crash log at the next
  start and asks before sending it, **Always** sends it without asking, and **Never** deletes it unsent. Passwords, tokens and
  keys are taken out first.
- **Send usage counts** (off to start): once a day, numbers only: games started (in total, and on most engines), minutes played, the
  Pokédex opened, Pokémon moved. No game names, saves or anything about you.

## Also here

- **Emu** (also under **3DS games**): turns 3DS games on, and installs, updates or removes the 3DS emulators.
- **Import saves** and **Export saves** (see [Saves](saves.md)).
- **Download Pokedex**, for offline pictures and entries (see [My Collection](pokemon.md#pokémon-pictures)).
- **Wide layout**, on landscape screens at least 1000 pixels across: the menu as a column on the left, with the
  chosen option shown large beside it. It changes the window right away. Left alone, the launcher picks the wide layout
  on short screens, such as a Steam Deck's 1280x800.
- **Light mode**, for low-end PCs and handhelds: the same look with animations at 30 frames a second, and a 3DS
  game's background build paused while you play. Left alone, it turns on by itself where it helps.
- **Wallpapers:** drawn scenes or pictures from your own play, and a picture of your own for any game.
- **Ask to share Zakuro findings** and **3DS build speed** (see [3DS games](3ds.md#3dsrecompzakuro)).
- **Credits**, with links that open in your browser, and **Last session**: how the last game ended.
