# Changes

Each notable stable release raises the version, and its section here becomes its release notes. Minor updates, such as engine updates, keep the number. Dev builds never change it.

## 0.1.0e

- Typing with a controller: naming a save, renaming, a Nuzlocke area and everything else you type now opens a keyboard in the launcher when you're using a controller, and always on a Steam Deck. With a mouse or a real keyboard you still get the usual text box.
- Choosing files and folders with a controller: importing a save, adding a mod or a PC game, exporting and the rest open the launcher's own file browser when you're using a controller, and always on a Steam Deck. The likeliest files come first. On Linux it lists memory cards and USB drives too.
- nativeMons is in winget, and the README says how to install it that way. winget deletes a program's whole folder when it updates or uninstalls it, so a launcher installed by winget now sets itself up in a folder of its own, where your saves stay, and updates itself. If winget gave you 0.1.0c, copy its folder somewhere else before you upgrade or uninstall.
- Mods: **Enter a download link** takes the whole link. Before, it stopped at 40 characters.
- Discord status shows even if you open or restart Discord after starting a game, and the timer still counts from when the game started. On Linux, the launcher now also looks for the Flatpak and Snap versions of Discord.
- If a session was cut off (a crash, a power loss) and you then switch to another save or start a new one, that session's progress now goes to the save you played it on. Before, it could end up in the new save.
- 3DS games: when a cut-off session's save or save states replace older ones, the older ones go to the backups first.
- A Nuzlocke run now pauses save sharing with Gen1Recomp only for the save it's on. The game's other saves keep sharing.
- After a crash or power cut, progress you saved in one engine is brought in before you play that game on another, so you don't reopen an older save.
- Black and White on eidos: if eidos can't read your save, it starts a new game. That new game no longer replaces your save; it goes to the backups and you're told.
- PC games: removing a game the launcher holds a copy of now asks whether to keep its folder. Before, the folder was deleted at once, with any saves the game keeps in it.
- Infinite Fusion: importing the installation you play brings its saves in even if the launcher already had some; the older ones are backed up first. Installing it again keeps the old copy until the new one is in place.
- Importing another copy's Gen1Recomp save works the first time, also for a game that has to be prepared first.
- Settings: Screenshots lists Infinite Fusion again, and Updates names the version that's ready. Mod and Pokedex downloads show how far they are.
- Restoring a backup works when the game's ROM isn't found.
- 3DS: when an emulator has an update, the buttons on the question before Play work again. Before, they did nothing and the game couldn't start until you updated under Emu.
- 3DS: saves from an emulator you ran by hand, set aside by the launcher, stay when it's updated or removed.
- Streamer overlay: FireRed, LeafGreen and Emerald on Gen1Recomp (and Ruby and Sapphire) show the save as you play instead of the one from before the session. A new game on nativeplat or an emulator shows up from its first save.
- When a game's ROM folder can't be reached (its drive is unplugged, say), the launcher says so and names the folder. A shortcut to a game that can't start says why.
- Your own wallpaper stays until the picture replacing it has been copied.
- Exporting to a 3DS matched to a backup: canceling the backup question stops there, instead of going on without the check.
- The launcher's file browser shows linked folders, and one unreadable file no longer hides the rest of its folder.
- Setup says why a ROM you added can't be used, and that zips inside a folder aren't opened.
- Nuzlocke: a run started on a new game now asks about your first catches too. FireRed, LeafGreen and Emerald runs on Gen1Recomp read the save you play there. Finishing with unanswered catches or deaths tells you first, and deleting a run's save ends the run.
- Deleting one of a 3DS game's saves keeps a last copy in its backups, as promised. Deleting a randomized run also clears its other saves (copied to the backups first), so the same seed starts clean.
- Move Pokemon checks again that no game is running when you confirm, and if the other game can't take the Pokemon in, the save it left gets it back.
- Import saves: a damaged save is refused, and your save stays as it was. With several saves or a Nuzlocke run, you're told which save would be replaced.
- Restoring a game's oldest backup works when it already has 30. Before, that backup was deleted instead.
- Installing a newer version of a mod from a zip with another name updates it instead of adding it twice. Adding a zip with a new version of a ROM hack now replaces the old one even when both are the same size.
- Import saves: the save you replace now goes to the game's own **Save backups**, so you can restore it from there. Before, its copy was only in the state folder.
- Updates unpack everything before they change anything. A full disk or a file in use now leaves your copy as it was, instead of partly updated.
- If the download of the compiler for 3DS games is cut off while it unpacks, the launcher now gets it again instead of failing every build.
- macOS: fixed the launcher looking only for Linux's window systems, which kept its window from opening on a Mac.
- Linux: naming a save works on KDE systems without zenity, and a game that crashes now leaves a crash log for the launcher to ask about, as on Windows.

## 0.1.0d

- Black and White can now play natively on eidos (v0.3.0), chosen under Engine on the game's page; Fulldex stays the default. It takes clean English dumps, makes its game data from your ROM once, and shares one save with Fulldex through the usual checks and backups.
- The Platinum PC port is removed, as its project ships files taken from the retail game. Platinum plays on nativeplat or Fulldex, and a Platinum set to the port now starts on nativeplat (or on Fulldex, if nativeplat can't run your dump). A save the port left behind, if it's newer than your Platinum save, is brought back once, through the usual checks: your save is backed up first, a save that fails its check only goes to your backups, and the port's own file is never deleted.
- Shared 3DS findings are cleaner: Zakuro no longer writes them down while a game runs with an update or a mod that changes its code, even if the mod is removed while it runs or a save state brings it back, and the launcher drops any that point at data instead of code before sharing. Findings from before this version, or from another dump of the game, still help your own builds but are no longer shared.
- The streamer overlay follows your in-game saves while you play on nativeplat, instead of updating only after the game closes.
- A save left by a session that was cut off (a crash, a power loss) no longer replaces a newer one. If your save changed since, it stays in use, the leftover goes to that game's backups, and the launcher tells you after your next game. This covers nativeplat, eidos and the 3DS games.
- Gen1Recomp is updated: a **Colors** option with palettes for Ruby, Sapphire, FireRed, LeafGreen and Emerald, and on a touch screen you can tap to walk and interact in all of its games (**Tap to move** in the game's options turns it off).
- 3DSrecomp+Zakuro is updated: **Card read speed** in Zakuro's settings can shorten loading (Console, the default and the safest, Fast or Instant).

## 0.1.0c

- RecompLauncher and Quiver can install nativeMons: each release carries a `recomplauncher.json` beside the launcher. They install and update it from its releases, start it, and back up its saves. Started by them, or installed by winget, nativeMons leaves updates to them.
- Linux: the AppImage's files sit at its top, as in the zips. Unpacked into a folder you can write to, it runs from there and copies nothing to `~/.local/share`.

## 0.1.0b

- Streamer overlay: a much larger preview on the overlay pages, with a small description box that scrolls slowly when its text is long.
- Streamer overlay: each shown panel is also written on its own to the `panels` folder (`party.png` and `party.html`, `badges.png`, ...), so each can be its own OBS source, placed and sized separately. Each panel's page gives its size.

## 0.1.0a

- Platinum PC port v0.3.1: mods (LayeredFS) and shader packs, better shadows and transparency, and the edges of backgrounds fixed at high resolutions. Your save carries over: a DS save continues on it, and the save it writes passes the launcher's check.
- Preparing a Game Boy game for Gen1Recomp now checks that Gen1Recomp really finished. If its window was closed partway, the launcher used to call the game prepared and then quietly stop sharing its save; now it says the game couldn't be prepared, and your ROM isn't changed.
- New previews in the guides: Settings, Nuzlocke and randomized runs, and a Pokémon's entry in the Pokédex.

## 0.1.0

- Randomized runs of the games Gen1Recomp plays (a game's page, Randomize; Red, Blue, Yellow, Gold, Silver, Crystal, Ruby, Sapphire, FireRed, LeafGreen and Emerald): new wild Pokémon (each area its own, or one swap everywhere, fishing included), trainers' teams, starters and gift Pokémon, types and evolutions, picked from a seed you can type or share, legendaries kept out unless you let them in. A run is a new save of the game with a Gen1Recomp save slot of its own; your ROM and your other saves aren't changed, and you switch between them on the Saves page. Nothing in the game is rewritten: the launcher makes a small Gen1Recomp mod for the run and puts it in only while that save plays. Pokémon you meet once, TMs and abilities stay as they are, and so do Gold, Silver and Crystal's Pokémon in trees, under rocks and the roaming ones, and Ruby, Sapphire and Emerald's starter. Move Pokémon, Open in OpenHome and save sharing between engines are off for the run until you mark it finished, and the run plays only on Gen1Recomp.
- A randomized .3ds dump in your ROM folders is now a randomized run of its own, beside its base game, with its own saves and its own 3DSrecomp+Zakuro build, instead of another dump of the clean game. The launcher tells it apart by its wild Pokémon, trainers, types, abilities, evolutions and gifts against the clean game's, read once per file. What Zakuro finds while a randomized run plays is never offered for sharing. A dump of a cartridge revision the launcher has no clean fingerprint for stays with its game.
- Randomized runs: Move Pokémon, Open in OpenHome and save sharing between engines are off for a run's game until you mark the run finished on its page (Mark this run finished), and come back on then; it can be marked as still going again.
- Randomized runs of the 3DS games (a game's page, Randomize; X, Y, Omega Ruby, Alpha Sapphire, Sun, Moon, Ultra Sun and Ultra Moon on 3DSrecomp+Zakuro): new wild Pokémon (each area its own, or one swap everywhere), trainers' teams, types, abilities and evolutions, and in Sun, Moon, Ultra Sun and Ultra Moon the starters and gift Pokémon too, picked from a seed you can type or share. Picks keep a similar strength unless you turn that off, and legendaries stay out unless you let them in. A run is a game of its own, listed beside its base game with saves of its own; your dump and your other saves aren't changed. Only the game's data files change, never its code, so it plays with the same build. In X, Y, Omega Ruby and Alpha Sapphire the starters and gifts live in the game's code and stay as they are. Sun, Moon, Ultra Sun and Ultra Moon keep all their wild Pokémon in one big file, so a run that changes them takes about 350 MB of disk (480 MB in Ultra Sun and Ultra Moon).
- Randomized runs of the DS games on Fulldex (a game's page, Randomize; Platinum, HeartGold, SoulSilver, Black, White, Black 2 and White 2): new wild Pokémon (each area its own, or one swap everywhere), trainers' teams with moves that fit their level, types, abilities and evolutions, with the same seed, similar-strength and legendary choices as the 3DS runs. Only the game's data files change, never its code. A run is a changed copy of the game with its own save, listed beside its base game; your dump and your saves aren't changed. Starters and gift Pokémon stay as they are: these games set them in their code and event scripts. Diamond and Pearl play only on nativeplat, which takes clean dumps only, so they can't be randomized.
- Randomized runs of FireRed, LeafGreen and Emerald on Fulldex too (from a clean English dump: FireRed and LeafGreen 1.0 or 1.1, Emerald): wild Pokémon, trainers' teams (with moves fitting their level where a trainer picks moves), types and abilities (kept through each evolution family), evolutions, the starters, and gift and static Pokémon such as the legendaries, fossils and the Game Corner prizes, from the same seed and choices. The run is a randomized copy of the game (16 MB) beside your dump, with its own save; your dump and your saves aren't changed. In FireRed and LeafGreen, evolutions and starters stay in Kanto so they can evolve before the National Pokédex, Unown isn't handed out (met outside the Tanoby Ruins, it stops the game), and Professor Oak still names the usual three starters. Mew and Deoxys are never handed out, as they wouldn't obey. These three games can now be randomized on either engine: their Randomize page asks first whether the run plays on Fulldex (a changed copy of the ROM) or on Gen1Recomp (a mod, as a save of its own).
- Nuzlocke runs (a game's page, Nuzlocke): start a Classic run (first encounter per area, fainted means dead, nicknames, dupes and shiny clauses) or a Hardcore one (plus level caps, no items in battle and Set battle style), and change any rule. After each session the launcher reads a copy of your save, never the save itself, and asks about new catches (which area?) and Pokémon at 0 HP (dead?); it lists your encounters and graveyard, and shows rule breaks it can see: a second catch in an area, a dead Pokémon still in the party, a catch without a nickname, a Pokémon over the cap. Rules are advice; turn on blocking and Play for that game waits until a break is settled. Move Pokémon, Open in OpenHome and save sharing between engines are off for the game until you mark the run won or lost. With the streamer overlay on, nuzlocke.txt, nuzlocke-deaths.txt and nuzlocke-encounters.txt follow the run.
- Black, White, Black 2 and White 2: a changed or randomized copy is now its own game with its own save, as hacks of other games already were. Only the clean No-Intro dumps play on the game's own save.
- Pokédex: a game's row under By game opens that game's Pokédex, and an entry opened from one of your games shows that game's weaknesses and resistances, its evolutions and where to catch it, from PokeAPI's data built into the launcher. Omega Ruby, Alpha Sapphire, Ultra Sun and Ultra Moon entries now show their own Pokédex text.
- Pokédex while you play (Settings, off to start): F3, or both stick clicks (L3 + R3), opens the running game's Pokédex over it, with each Pokémon's weaknesses, evolutions and where to catch it in that game. It is also a row in the guide button's menu. The game keeps running underneath.
- Pokédex hints (Settings, off to start, for a legit run): Pokémon you haven't met yet show their names and where to catch them, in both Pokédexes.
- Nidoran♀ and Nidoran♂ show their signs again: DejaVu Sans is bundled for the characters the Noto fonts lack.
- Linux and Steam Deck: the Pokédex while you play works there too, and the guide menu takes the keyboard when it opens.
- Linux and Steam Deck: games open as X11 windows when the desktop has XWayland (as in the Deck's Game Mode), so the launcher can cover, close and read keys over them.
- Steam Deck: starting a game no longer opens Steam's on-screen keyboard over it, or starts Steam when it isn't running.
- Guide menu: opening it with the mouse resting over a row no longer picks that row; only moving the mouse does.
- Import saves finds emulators' saves by itself: mGBA, melonDS, DeSmuME and RetroArch, plus Azahar, Lime3DS and Citra's 3DS saves (on Linux, the Azahar and Citra Flatpaks too). DeSmuME's .dsv and RetroArch's .srm import too.
- A damaged backup can be rescued: the save tools try fixes on a copy (an emulator's footer, a cut-off file, the game's own second copy), and a copy that passes the check is kept as a new backup to use. The damaged file isn't changed.
- Controller buttons per game (a game's page, Controller buttons): pick which button on your controller does each console button, with Xbox, PlayStation or Nintendo names. Works for the DS games on Fulldex, the games on nativeplat, and the 3DS games on Zakuro or Azahar; Use the engine's own buttons puts each engine's settings back.
- Button layouts (Settings, Button layout): each engine's own to start, or Nintendo, Xbox, or Nintendo with A and B swapped, for every game whose buttons can be changed, with the button names to match; buttons you change for a game still win. The guide button's menu has a Settings row beside the Pokédex for the button layout and Pokédex hints: hints change at once, a new layout at the game's next start.
- Streamer overlay (Settings, off to start): while a game runs, the launcher writes files for OBS, as a ready overlay (overlay.html or overlay.png) or as text and image files for your own design. Three layouts to start from: Bottom bar, Side column, and Dual screen for DS and 3DS games, each with see-through boxes for the game screen and webcam, sized to the console's screen. Party cards show each Pokémon's nickname, species, level, HP, status, held item and shininess; a badge case shows every badge, earned ones in color; and Pokédex, play time and this session show as pills, with catches, badges and level ups as a short ticker. Pick the running game's colors and patterns, or a plain dark look, and move or resize every panel. Nothing is sent anywhere.
- Crash logs and usage counts (Settings): when the launcher closes because of a problem, the next start shows the crash log it would send, with passwords, tokens and keys taken out, and asks first; you can choose Always or Never instead. Usage counts are off to start: switched on, they send once a day how often things were used (games started per engine, minutes played, the Pokédex opened), numbers only. Both go only to nativeMons' own submit.hails.app, and builds you make yourself never send anything.
- Companion (Settings, off to start): a Pokémon egg on the home screen that hatches after 30 minutes of play and evolves at 3 and 8 hours, counted by the launcher's own clock while a game it started runs. At 12 hours it graduates to a list on the Companion page, with your play time per game, and a new egg comes. Eggs are evolution lines from Kanto to Unova, the easier to catch the more often, and 1 in 64 is shiny. Just for fun: it never touches your saves.
- Linux and Steam Deck: the releases also have an AppImage of the Linux package, one file to download and add to Steam as a non-Steam game. It runs from a copy in `~/.local/share/nativeMons`, where its settings and saves are kept. See [Linux and Steam Deck](https://github.com/Hailey-Ross/nativeMons/blob/main/docs/linux.md#steam-deck).
- Pokédex filters: each list can show all, caught, seen but not caught, not caught yet, or shiny Pokémon, and the Pokédex can count a shiny dex (a shiny held of each Pokémon) instead of what's caught.
- Pokédex entries read better on narrow screens, and rooms in a place sort by number (Room 2 before Room 10).
- Move Pokémon refuses to move between a Japanese and an international Red, Blue, Yellow, Gold, Silver or Crystal save: they store Pokémon differently, and mixing them can damage the save.
- Move Pokémon shows what a Pokémon loses or changes in the other game before it moves: nature, ability, gender, shininess, held item, ball, form, names, IVs, EVs and ribbons. Whenever it loses something, its original is kept, and moving it back restores it. A Pokémon from Red, Blue, Yellow, Gold, Silver or Crystal gets the same nature and gender in a newer game every time, so the move matches what was shown.
- Move Pokémon into Red, Blue, Yellow, Gold, Silver or Crystal refuses a nickname or trainer name the game can't hold or show, instead of cutting it. Gold, Silver and Crystal Eggs show as Eggs in the boxes, move between those games still Eggs, and can't leave for another generation. Every move now reads the written saves back, and puts both saves back if anything didn't come through as written.

## 0.0.9l

- 3DSrecomp+Zakuro: closing a new 3DS game before its first save no longer warns that the save is damaged. The save it wrote by then can't be read yet, so it still goes to the backups instead of into use; the warning is only for when an earlier save was protected.
- 3DSrecomp+Zakuro: the launcher checks Zakuro's findings against your own dump before it asks to share them or rebuilds a game in the background. Places inside code the build already has can't change a build, so they're no longer sent, and no longer trigger a 15-minute rebuild that comes out the same.

## 0.0.9k

- Platinum PC port v0.2.9: a crash report file when the game crashes, the Pokemon, item, settings and cheat menus usable with a gamepad, and fixes for fog, particles in the intro and battles, and see-through 3D objects. Your save carries over as it is.

## 0.0.9j

- The launcher uses far less CPU while it sits on the menu: about 9% of one core instead of 75% on Windows, and 38% instead of 98% on SteamOS.
- Faster drawing of the wide layout, about 2.4 times quicker per frame at the Steam Deck's 1280x800.
- Romhack title screens on the home screen again (the Rust launcher had lost them).
- Title screens now appear for games found after the first start: a ROM folder added during setup or later, or ROMs dropped on the window.
- Setup: adding a folder goes back to the setup step with what it found; the welcome page fits wide windows.
- Linux and Steam Deck: a Gen1Recomp game kept ready for Play no longer shows its window over the launcher.
- Linux and Steam Deck: building 3DS games with 3DSrecomp+Zakuro works; the launcher downloaded Windows' Zig compiler and stopped with "The download was missing zig.exe" (#36).

## 0.0.9i

- Fulldex 1.9.3. It only fixes Fulldex's own native DS builder, which nativeMons doesn't use, so the DS games play as in 1.9.2.

## 0.0.9h

- Fulldex 1.9.2 for the DS games: sharp 3D in 4:3, overworld zoom stops at 1.5x, battle cries kept with Speed Up Waits, HeartGold and SoulSilver cheats fixed, the Dowsing Machine moved where it stays visible in Black 2 and White 2, and romhack saves can no longer overwrite clean game saves.
- Platinum PC port v0.2.8: fixes for 3D objects disappearing (such as the lake), lighting colors true to a real DS, fewer texture glitches in the field, a setting for the game clock, and a key to swap the screens. Your save carries over as it is.

## 0.0.9g

- Linux and Steam Deck (early): a native Linux download beside the Windows one, with every engine built for Linux. Azahar and AzaharPlus install as Linux builds, and Infinite Fusion starts through Wine. See docs/linux.md.
- Fulldex 1.9.1 for the DS games: undo turn and retry last battle, battle info, shiny hunt, a Pokemon Center anywhere, a move reminder, a game clock, and many fixes.

## 0.0.9f

- Platinum PC port v0.2.6: support for the DS's GBA slot, and its graphics code reworked. Your save carries over as it is.

## 0.0.9e

- Ruby and Sapphire Rev 2 run on nativeplat, which has its own cores for them.
- The Gen 5 games (Black, White, Black 2, White 2) get game options: text speed, sound, battle style and battle scene.
- Move Pokemon into Red, Blue, Yellow, Gold, Silver and Crystal works through OpenHome, as it does for the other games.
- The Pokedex counts Pokemon left at the Day Care as caught.
- Town wallpapers: a picture is skipped if the player walked through a door or a text box opened while it was taken.
- Gen1Recomp mods: a mod you haven't switched on or off shows as on only for the games it runs on, as Gen1Recomp itself now decides, and an experimental one starts off.
- Gen1Recomp, and AzaharPlus for the backup 3DS emulator, brought up to date with upstream. PKHeX.Core 26.12.2 for Move Pokemon and the save checks.

## 0.0.9d

- Gold, Silver and Crystal get the **Text frame** game option (types 1 to 8), set on their page like the other games' options.
- Importing a Gen1Recomp save file you've already imported now says which save holds it, instead of making a second copy.
- A Gen1Recomp save imported from another install brings its mods' stored data along with it.
- Town wallpapers: pictures that caught a sign's or a cutscene's text box, a blank screen, or a building's inside are skipped, and FireRed and LeafGreen's Four Island is captured without the rival's scene. Already-captured towns pick a good picture instead.

## 0.0.9c

- HeartGold and SoulSilver can now run natively on nativeplat: choose it under **Engine** on the game's page. Fulldex stays the default, and both share the same save.
- Ruby, Sapphire and Emerald can run natively on nativeplat too, sharing their save with Gen1Recomp and Fulldex. Ruby and Sapphire need the original release (Rev 0) of the ROM.

## 0.0.9b

- Gen1Recomp fixes from upstream: trading between FireRed and Emerald, Strength in Emerald, the Seagallop ferry and elevator menus in FireRed and LeafGreen, missing FireRed move animations and lag during Flamethrower, Substitute in Gen 3 battles, stat gains showing after a Rare Candy, wrong abilities on some trainers' Pokémon, the PokéNav crosshair, Red's battle AI, and cut trees in Gold, Silver and Crystal coming back after a soft reset.
- Azahar 2127.1 for the backup 3DS emulator.
- 3DSrecomp+Zakuro: the shared lists of code spots your PC fills in for the 3DS games are trimmed to the few still needed, so each 3DS game you've set up rebuilds once in the background (about 6 minutes).

## 0.0.9a

- The guide button's menu now comes to the front over the Platinum PC port, so its choices work without leaving the game first.

## 0.0.9

- The new launcher, rebuilt in Rust, replaces the old one through this update, with the same folders, saves and settings. It looks the same, with smoother page changes, Move Pokémon opening from its icon, the launcher opening in your last game's colors, and a Light mode for low-end PCs and handhelds (Settings). It's the base for running natively on Linux and the Steam Deck later.
- Fulldex 1.8.0 for the DS games: Free Flight in every DS game, DexNav and level caps in the Companion, a Repel prompt, damage ranges in Battle Info, Memory Link for Black 2 and White 2 without a second DS, HG-Engine hacks such as Heartfelt Gold fully read by the Companion, and smoother fast forward with music at its normal speed.
- Platinum PC port v0.2.5: smoother 60 fps animations, a Mystery Gift crash fixed, and double-battle button fixes. Your save carries over as it is.

## 0.0.8d

- Importing a Red, Blue or Yellow save from an emulator that added extra bytes after the game's 32 KB: the launcher now asks, then imports it without them. Until now the import failed. Your file isn't changed.
- Azahar 2127.0 for the 3DS games: lower input lag, MSAA anti-aliasing, more accurate graphics and audio, and many Vulkan fixes.
- 3DSrecomp+Zakuro brought up to date with upstream: smoother frame interpolation, sharper scaled-up textures, and texture copies done on the GPU.

## 0.0.8c

- Move Pokemon: a Game Boy Pokemon moved to a newer game and back comes home again as it was. Until now the trip home was refused ("The original copy couldn't be read").
- Move Pokemon: names with an apostrophe, such as FireRed's traded Farfetch'd "CH'DING", arrive whole in Gold, Silver and Crystal instead of cut off at the apostrophe.

## 0.0.8b

- Fulldex 1.7.0 for the DS games. The Hub shows your current boxes, party and Pokédex again. A full-size DS game from another region (such as a Spanish HeartGold) is the game itself, not a ROM hack. Also new: a much bigger Guide for Black, HeartGold, SoulSilver and Platinum, the pause menu and Pokédex in seven languages, each Pokémon's evolution family, Nintendo WFC through a community server, and Auto Save State (both off to start). Settings work with taps, clicks and the mouse wheel. In HeartGold and SoulSilver battles, the Yes and No buttons no longer cover your HP box.
- Engines brought up to date with upstream: Gen1Recomp, Fulldex's source for our GBA player, nativeplat, 3DSrecomp+Zakuro and both 3DS emulators.
- Platinum PC port v0.2.3: a gamepad that disconnects can be reconnected, the left stick works as the D-pad, and the overlay menu can be opened and used entirely from a gamepad.
- Move Pokemon: OpenHome's converter v1.19.2. Gen 1 and 2 Pokemon are no longer given the same personality value (which made them look like clones), and nicknames and trainer names are cut to fit games with shorter limits.
- Move Pokemon: a Gen 1 or 2 Pokemon moved to a newer game keeps its trainer name and nickname, instead of arriving as trainer "TRAINER".

## 0.0.8a

- Fulldex 15 November for the DS games: FullDex Nav, a watch menu on L3 (or N) with Fly, Party, Open PC, Repel and an encounter counter; a fuller Pokédex in its pause menu; Fly from its own menu; and the right stick to zoom out and look around. Its new tidy folders don't change anything for nativeMons: your saves stay where they were.
- Engines brought up to date with upstream: Gen1Recomp, Fulldex's source for our GBA player, nativeplat, 3DSrecomp+Zakuro, and both 3DS emulators.
- My Collection looks more like the games: a Poké Ball by each Pokémon you've caught, dashes for names you haven't seen yet, and the shiny picture for one caught shiny. Each region has its own colors and pattern, with a bar of how much of it you've caught.
- A caught Pokémon shows a badge for each game you have it in, in that game's colors, with a star where it's shiny.
- Pokémon you got by trading, or moved in with Move Pokemon, count as caught even where the game's Pokédex never recorded them.
- Wide layout, for landscape screens: the menu as a column on the left, with the chosen option shown large beside it (a game's title screen plays there). It turns on by itself on short screens, such as a Steam Deck's, and has a switch in Settings where it fits.
- Menu options are separate rounded buttons, and the volume sliders are easier to read and use.
- Links in Credits open in your browser.
- Linux and Steam Deck, early and not ready for everyone: `nativemons.sh` runs the launcher under Proton or Wine. See `docs/linux.md`.

## 0.0.8

- Share Zakuro findings sends your list straight to nativeMons' own submission service, submit.hails.app: no account needed, signed by your launcher, and checked before anything uses it. Sharing through a GitHub form is still there as the other way, with the list on your clipboard to paste.
- The shared Zakuro lists now cover the start of every game, not only its title screen: about four times as many places for each of the eight games, so first builds run smoother from the start.
- The README is shorter, with each topic (3DS games, saves, mods, settings and more) on a page of its own in `docs`, which now comes with the download.

## 0.0.7a

- Quick start for 3DSrecomp+Zakuro: a 3DS game starts from a snapshot of its title screen, made in the background from a copy of your save and used only while your save is exactly the one it was made from.
- Shared Zakuro findings now download on their own, at start-up and every few hours, from their own branch of our Zakuro fork; a built game whose shared list grew is rebuilt quietly to cover it. Shared lists no longer wait for a Zakuro update.

## 0.0.7

- 3DSrecomp+Zakuro, a native engine for X, Y, Omega Ruby, Alpha Sapphire, Sun, Moon, Ultra Sun and Ultra Moon: each game's code is recompiled once on your PC from your own decrypted dump, then runs in Zakuro. The launcher asks before each build (about 10 to 20 minutes per game, at the lowest priority, Fast or Quiet in Settings), and saves move freely between it and the emulators.
- 3DSrecomp+Zakuro: Fulldex's controls and a controller by its letters, the launcher's volume, fullscreen and smooth scaling, save states in each save slot, a 60 fps switch and a mods folder on the game's page, and its own Controls sheet. It opens on the launcher's screen with the big top screen, fast-forwards (up to 4x) on the right trigger, and ignores the controller behind the guide overlay. After a session that found code its build missed, the game is rebuilt quietly in the background, with a progress banner, and the launcher asks whether to share those findings for everyone's builds (yes, no, or never ask again).
- Move Pokemon: OpenHome's converter v1.19.1. A Pokemon moved back to Gen 3 from Gen 4 or 5 now shows as met in a trade, not at an unrelated place.
- New 3DS games found at start-up are set up together: their headers fixed if needed (asked first) and built one by one in the background, with a progress banner, while you use the launcher.
- Fix 3DS header: a decrypted 3DS dump whose header still says encrypted can be fixed from its page (2 bytes, with a backup and Undo), so 3DSrecomp+Zakuro takes it.
- Gen1Recomp: the latest upstream updates, with story script, battle and Gen 2 fixes, plus mail and Quest Log fixes for FireRed and LeafGreen. Red, Blue, Yellow, Gold, Silver and Crystal are prepared again from your ROM the next time they start.
- An encrypted 3DS dump always plays with AzaharPlus, even when Azahar is the emulator picked: Azahar only opens decrypted dumps. A decrypted dump of the same game is still used with Azahar.

## 0.0.6

- Fulldex 12 November: the nickname question after a catch no longer covers your Pokémon, HeartGold and SoulSilver radio text stays in view in widescreen, DS music keeps its normal tempo and pitch during fast forward, and many smaller fixes.
- Gen1Recomp: the latest upstream updates, including Crystal sound fixes and, in the Gen 3 games, trainer party and Continue fixes, the Bag working in Battle Pyramid battles, the gift Castform holding its Mystic Water, and one controller press no longer skipping two menu options.
- Wallpapers: a random town each start, from every town and city of the game, for every game family.
- Closing the launcher also closes the games it started in the background, and nothing new starts while it closes.
- 3DS games, optional and in progress: X, Y, Omega Ruby, Alpha Sapphire, Sun, Moon, Ultra Sun and Ultra Moon through AzaharPlus (recommended) or Azahar as a backup, installed from Emu on the home screen with its own install animation. Saves stay with the launcher, backed up before and after each play, with save slots and per-slot save states.
- A new Collection icon: a phone Pokédex.
- A guided first-time setup: welcome, your games, 3DS games, wallpapers and done, sliding from step to step.
- The launcher's own folder and file browser, with its own little icons, in place of Windows' dialogs for ROM folders, ROM files and pictures.
- Wallpapers: drawn scenes or pictures from your own play, asked once and changeable in Settings, plus a picture of your own for any game, picked from your PC or found online (fan art from wallhaven.cc, free-license art from Openverse). Sun and Moon now differ, and the Ultra versions glow in a complementary color.
- The mouse only picks a row when it really moves, so a still cursor no longer takes the selection from the keys.
- GBA games whose ROM path has an accent (such as "Pokémon - LeafGreen Version") start again: the player gets a plain path.
- Platinum PC port v0.2.2: importing ROMs from other regions. Its saves were checked: Continue loads a DS save, and the save it writes passes the checks.
- A game's Engine opens a list of its engines, with the one in use marked, instead of switching to the next one.
- Volume, music and sound effects are sliders in Game options: left and right change them by 5.
- The guide button (Xbox, or PlayStation's PS button) opens an overlay while a game runs: resume, its controls, or close the game.
- 3DS emulators control like Fulldex: a controller by the letters on its buttons, and Fulldex's keys as a second profile, "Keyboard (Fulldex keys)".

## 0.0.5

- First numbered release. From here the version goes up only with a notable stable release; minor ones, such as engine updates, keep the number.
- The launcher and updater show a stable build as "version X, build N" and a dev build as "build N, after version X".
- Fulldex 8 November: a Manage Saves page for each game (save states, backups, export and import), ROM hacks with saves of their own, patch files put on your own clean ROM, and fast forward that stays on.
- Platinum PC port v0.2.1: fixes a crash in the Battle Hall. Its saves stay in the DS format.
- Gen1Recomp: the latest upstream updates.
