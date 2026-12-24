// mon-bridge: reads cartridge saves and moves Pokemon between them, using PKHeX.Core (GPL-3.0-or-later).
// Licensed under the GNU GPL v3 or later. Commands and exit codes: notes/mon-bridge.md.
using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Threading.Tasks;
using PKHeX.Core;

static class Program
{
    static int Main(string[] args)
    {
        Console.OutputEncoding = System.Text.Encoding.UTF8;
        try
        {
            if (args.Length == 2 && args[0] == "list") return List(args[1]);
            if (args.Length == 2 && args[0] == "layout") return Layout(args[1]);
            if (args.Length == 7 && args[0] == "relocate") return Relocate(args[1], int.Parse(args[2]), int.Parse(args[3]), int.Parse(args[4]), int.Parse(args[5]), args[6]);
            if (args.Length == 2 && args[0] == "info") { var i = Open(args[1]); Console.WriteLine(i.GetType().Name + "\t" + i.Version + "\t" + i.Generation + "\t" + Clean(i.OT)); return 0; }
            if (args.Length >= 6 && args[0] == "move") return Move(args[1], int.Parse(args[2]), int.Parse(args[3]), args[4], args[5], args.Skip(6).ToArray());
            if (args.Length == 5 && args[0] == "plan") return Plan(args[1], int.Parse(args[2]), int.Parse(args[3]), args[4]);
            if (args.Length == 2 && args[0] == "moves") return Moves(args[1]);
            if (args.Length == 1 && args[0] == "families") return Families();
            if (args.Length == 2 && args[0] == "check") return Check(args[1]);
            if (args.Length == 2 && args[0] == "summary") return Summary(args[1]);
            if (args.Length == 2 && args[0] == "overlay") return Overlay(args[1]);
            if (args.Length == 3 && args[0] == "compare") return Compare(args[1], args[2]);
            if (args.Length == 3 && args[0] == "repair") return Repair(args[1], args[2]);
            if (args.Length == 3 && args[0] == "rescue") return Rescue(args[1], args[2]);
            if (args.Length == 2 && args[0] == "caught") return Caught(args[1]);
            if (args.Length == 2 && args[0] == "dex") return Dex(args[1]);
            if (args.Length == 1 && args[0] == "names") return Names();
            if (args.Length == 1 && args[0] == "stats") return Stats();
            if (args.Length >= 3 && args[0] == "options") return GameOptions(args[1], args.Skip(2).ToArray());
            if (args.Length == 4 && args[0] == "fixture") return Fixture(args[1], args[2], args[3]);
        }
        catch (Exception e)
        {
            Console.Error.WriteLine(e.Message);
            return 1;
        }
        Console.Error.WriteLine("usage: mon-bridge list <save> | move <from save> <box> <slot> <to save> <backup folder>");
        return 1;
    }

    static SaveFile Open(string path) =>
        Read(path) ?? throw new InvalidDataException("Not a save this tool can read: " + Path.GetFileName(path));

    static SaveFile? Read(string path)
    {
        var sav = SaveUtil.GetSaveFile(path);
        if (sav is not SAV3E) return sav;
        var data = File.ReadAllBytes(path);
        return HasFireRedLayout(data) ? new SAV3FRLG(data) : sav;
    }

    // Tells FireRed from Emerald where PKHeX's header value can't (notes/mon-bridge.md, FireRed saves).
    static bool HasFireRedLayout(byte[] data)
    {
        const int sectionSize = 0x1000, sectionsPerSlot = 14, signature = 0x08012025;
        bool seen = false;
        foreach (int slot in new[] { 0, 0xE000 })
            for (int i = 0; i < sectionsPerSlot; i++)
            {
                int start = slot + i * sectionSize;
                if (start + sectionSize > data.Length) return false;
                if (BitConverter.ToInt32(data, start + 0xFF8) != signature || BitConverter.ToUInt16(data, start + 0xFF4) != 1) continue;
                int fireRedCount = data[start + 0x34], emeraldCount = data[start + 0x234];
                if (fireRedCount is < 1 or > 6 || emeraldCount <= 6) return false;
                seen = true;
            }
        return seen;
    }

    static string Clean(string s) => s.Replace('\t', ' ').Replace('\n', ' ').Replace('\r', ' ');

    static int List(string path)
    {
        var sav = Open(path);
        var names = GameInfo.Strings.Species;
        for (int box = 0; box < sav.BoxCount; box++)
        {
            for (int slot = 0; slot < sav.BoxSlotCount; slot++)
            {
                var pk = sav.GetBoxSlotAtIndex(box, slot);
                if (pk.Species == 0) continue;
                // An egg shows as Egg, dex 0, as the games show it (Gen 2 marks it 0xFD in the box's species list).
                if (pk.IsEgg) { Console.WriteLine(string.Join('\t', box, slot, "Egg", "", pk.CurrentLevel, Clean(pk.OriginalTrainerName), 0, "normal")); continue; }
                Console.WriteLine(string.Join('\t', box, slot, names[pk.Species], Clean(pk.Nickname), pk.CurrentLevel, Clean(pk.OriginalTrainerName), pk.Species, pk.IsShiny ? "shiny" : "normal"));
            }
        }
        return 0;
    }

    // The boxes as the game shows them, for the launcher's box screen.
    static int Layout(string path)
    {
        var sav = Open(path);
        Console.WriteLine(string.Join('\t', "boxes", sav.BoxCount, sav.BoxSlotCount));
        for (int box = 0; box < sav.BoxCount; box++)
        {
            string name;
            try { name = sav is IBoxDetailNameRead named ? named.GetBoxName(box) : ""; } catch { name = ""; }
            if (string.IsNullOrWhiteSpace(name)) name = "Box " + (box + 1);
            Console.WriteLine(string.Join('\t', "box", box, Clean(name)));
        }
        return 0;
    }

    // Where a move goes: the empty slot asked for, else the first free one. -1 full, -2 no such slot, -3 taken.
    static int Target(SaveFile to, string[] options)
    {
        foreach (var o in options)
        {
            var p = o.Split(':');
            if (p.Length != 3 || p[0] != "at") continue;
            int b = int.Parse(p[1]), s = int.Parse(p[2]);
            if (b < 0 || b >= to.BoxCount || s < 0 || s >= to.BoxSlotCount) return -2;
            return to.GetBoxSlotAtIndex(b, s).Species == 0 ? b * to.BoxSlotCount + s : -3;
        }
        return to.NextOpenBoxSlot();
    }

    static int Unplaced(int open, SaveFile to) => Refuse(open == -3 ? "That slot isn't empty any more." : open == -2 ? "That box slot doesn't exist in " + to.Version + "." : "The boxes in " + to.Version + " are full.");

    // Within one save: no conversion, one read and one write. Into an empty slot it moves; onto another Pokemon they swap.
    static int Relocate(string path, int box, int slot, int toBox, int toSlot, string backups)
    {
        var sav = Open(path);
        if (box < 0 || box >= sav.BoxCount || toBox < 0 || toBox >= sav.BoxCount || slot < 0 || slot >= sav.BoxSlotCount || toSlot < 0 || toSlot >= sav.BoxSlotCount)
            return Refuse("That box slot doesn't exist.");
        if (box == toBox && slot == toSlot) { Console.WriteLine("ok\tsame"); return 0; }
        var a = sav.GetBoxSlotAtIndex(box, slot);
        if (a.Species == 0) return Refuse("That box slot is empty.");
        var b = sav.GetBoxSlotAtIndex(toBox, toSlot);
        Directory.CreateDirectory(backups);
        File.Copy(path, Path.Combine(backups, DateTime.Now.ToString("yyyyMMdd-HHmmss") + "-boxes-" + Path.GetFileName(path)), true);
        sav.SetBoxSlotAtIndex(a, toBox, toSlot);
        sav.SetBoxSlotAtIndex(b.Species == 0 ? sav.BlankPKM : b, box, slot);
        WriteSafely(path, sav);
        Console.WriteLine("ok\t" + GameInfo.Strings.Species[a.Species] + "\t" + (b.Species == 0 ? "moved" : "swapped"));
        return 0;
    }

    static int Refuse(string why)
    {
        Console.WriteLine("nope\t" + why);
        return 2;
    }

    // PKHeX has no route between these eras, and its converter never returns if asked. They are copied field by field.
    static bool NeedsForce(SaveFile from, SaveFile to)
    {
        bool oldFrom = from.Generation <= 2, oldTo = to.Generation <= 2;
        return oldFrom != oldTo || (!oldFrom && to.Generation < from.Generation);
    }

    static bool SpeciesFits(ushort species, SaveFile to) => species <= to.MaxSpeciesID && to.Personal.IsSpeciesInGame(species);

    // What stands in the way, for the player to resolve: moves the destination doesn't have, and a held item.
    // Then what it loses or changes there (change rows, from a dry run of the move), and kept when its original is kept.
    static int Plan(string fromPath, int box, int slot, string toPath)
    {
        var from = Open(fromPath);
        var to = Open(toPath);
        var pk = from.GetBoxSlotAtIndex(box, slot);
        if (pk.Species == 0) return Refuse("That box slot is empty.");
        string name = pk.IsEgg ? "Egg" : GameInfo.Strings.Species[pk.Species];
        if (EggProblem(pk, from, to) is { } egg) return Refuse(egg);
        if (!SpeciesFits(pk.Species, to)) return Refuse(name + " doesn't exist in " + to.Version + ", so it can't go there.");
        if (GbJapanese(from) is bool fj && GbJapanese(to) is bool tj && fj != tj)
            return Refuse("Japanese and international Game Boy saves store Pokemon differently, so " + name + " can't move between them.");
        // Going home to its original format: nothing to resolve, since its own moves and item come back with it.
        if (FindOriginal(pk, to, PlanOriginals(toPath)) is { } file)
        {
            var back = Restore(pk, to, file);
            if (back is null) return Refuse("The original copy of " + name + " couldn't be read.");
            Console.WriteLine("home");
            PrintChanges(Changes(pk, back));
            return 0;
        }
        bool force = NeedsForce(from, to);
        if (force) Console.WriteLine("forced");
        var moves = new[] { pk.Move1, pk.Move2, pk.Move3, pk.Move4 };
        for (int i = 0; i < 4; i++)
            if (moves[i] != 0)
                Console.WriteLine((moves[i] > to.MaxMoveID ? "conflict" : "ok") + "\t" + (i + 1) + "\t" + GameInfo.Strings.Move[moves[i]]);
        if (force && pk.HeldItem != 0) Console.WriteLine("item\t" + ItemName(pk));
        var known = moves.Where(m => m != 0 && m <= to.MaxMoveID).Distinct().ToArray();
        var made = Timed(() => Converted(pk, from, to, known), name + " can't go from " + from.Version + " to " + to.Version + ": PKHeX could not finish converting it.");
        if (made is null) return Refuse(name + " can't go from " + from.Version + " to " + to.Version + ": PKHeX has no conversion between those games.");
        if (NameProblem(pk, made, to) is { } badName) return Refuse(name + " can't go to " + to.Version + ": " + badName);
        var changes = Changes(pk, made);
        PrintChanges(changes);
        if (KeepsOriginal(force, pk, to, changes)) Console.WriteLine("kept");
        return 0;
    }

    const string None = "none";

    static void PrintChanges(List<(string What, string Now, string There)> changes)
    {
        foreach (var (what, now, there) in changes) Console.WriteLine(string.Join('\t', "change", what, Clean(now), Clean(there)));
    }

    // What differs between a Pokemon and its copy in another game. "none" is a value the game can't hold.
    static List<(string What, string Now, string There)> Changes(PKM a, PKM b)
    {
        var s = GameInfo.Strings;
        var list = new List<(string, string, string)>();
        void Add(string what, string now, string there) { if (now != there) list.Add((what, now, there)); }
        if (a.Form != b.Form) Add("Form", FormName(a), FormName(b));
        Add("Nature", a.Format >= 3 ? s.natures[(int)a.Nature] : None, b.Format >= 3 ? s.natures[(int)b.Nature] : None);
        Add("Ability", a.Format >= 3 ? s.Ability[a.Ability] : None, b.Format >= 3 ? s.Ability[b.Ability] : None);
        Add("Gender", GenderName(a), GenderName(b));
        Add("Shininess", a.Format == 1 ? None : a.IsShiny ? "yes" : "no", b.Format == 1 ? None : b.IsShiny ? "yes" : "no");
        Add("Held item", ItemName(a), ItemName(b));
        Add("Ball", a.Format >= 3 ? s.balllist[a.Ball] : None, b.Format >= 3 ? s.balllist[b.Ball] : None);
        Add("Origin game", a.Format >= 3 ? GameName(a) : None, b.Format >= 3 ? GameName(b) : None);
        if (a.IsNicknamed) Add("Nickname", a.Nickname, b.IsNicknamed ? b.Nickname : None);
        Add("Trainer", a.OriginalTrainerName, b.OriginalTrainerName);
        Add("Level", a.CurrentLevel.ToString(), b.CurrentLevel.ToString());
        Add("IVs", Stats6(a.IV_HP, a.IV_ATK, a.IV_DEF, a.IV_SPA, a.IV_SPD, a.IV_SPE), Stats6(b.IV_HP, b.IV_ATK, b.IV_DEF, b.IV_SPA, b.IV_SPD, b.IV_SPE));
        Add("EVs", Stats6(a.EV_HP, a.EV_ATK, a.EV_DEF, a.EV_SPA, a.EV_SPD, a.EV_SPE), Stats6(b.EV_HP, b.EV_ATK, b.EV_DEF, b.EV_SPA, b.EV_SPD, b.EV_SPE));
        Add("Ribbons", Ribbons(a).ToString(), Ribbons(b).ToString());
        return list;
    }

    static string Stats6(params int[] v) => string.Join('/', v);

    static string GenderName(PKM p) => p.Format == 1 ? None : p.Gender switch { 0 => "male", 1 => "female", _ => "genderless" };

    static string ItemName(PKM p)
    {
        if (p.Format == 1 || p.HeldItem == 0) return None;
        var names = GameInfo.Strings.GetItemStrings(p.Context, p.Version);
        return p.HeldItem < names.Length && names[p.HeldItem].Length > 0 ? names[p.HeldItem] : "item " + p.HeldItem;
    }

    static string GameName(PKM p)
    {
        var games = GameInfo.Strings.gamelist;
        int v = (int)p.Version;
        return v > 0 && v < games.Length && games[v].Length > 0 ? games[v] : None;
    }

    static string FormName(PKM p)
    {
        var s = GameInfo.Strings;
        var forms = FormConverter.GetFormList(p.Species, s.types, s.forms, GameInfo.GenderSymbolASCII, p.Context);
        return p.Form < forms.Length && forms[p.Form].Length > 0 ? forms[p.Form] : "form " + p.Form;
    }

    static int Ribbons(PKM p)
    {
        try { return RibbonInfo.GetRibbonInfo(p).Count(r => r.HasRibbon || r.RibbonCount > 0); } catch { return 0; }
    }

    // Kept for the trip back whenever it loses anything: a forced copy, a move it can't take, or a value that changes.
    static bool KeepsOriginal(bool force, PKM pk, SaveFile to, List<(string What, string Now, string There)> changes) =>
        force || new[] { pk.Move1, pk.Move2, pk.Move3, pk.Move4 }.Any(m => m > to.MaxMoveID) || changes.Any(c => c.Now != None);

    const int MaxDex = 1025;

    // Every evolution family, to the end of the National Dex: one comma-separated row each, lowest dex number first.
    static int Families()
    {
        const int max = MaxDex;
        var parent = Enumerable.Range(0, max + 1).ToArray();
        int Find(int x) { while (parent[x] != x) x = parent[x] = parent[parent[x]]; return x; }
        foreach (var tree in new[] { EvolutionTree.Evolves5, EvolutionTree.Evolves7, EvolutionTree.Evolves8, EvolutionTree.Evolves9 })
            for (ushort species = 1; species <= max; species++)
                foreach (var (next, _) in tree.Forward.GetEvolutions(species, 0))
                    if (next is > 0 and <= max) parent[Find(next)] = Find(species);
        foreach (var family in Enumerable.Range(1, max).GroupBy(Find))
            Console.WriteLine(string.Join(',', family.OrderBy(x => x)));
        return 0;
    }

    // The dex numbers this save's Pokedex marks as caught, comma separated.
    static int Caught(string path)
    {
        var sav = Open(path);
        var caught = sav.HasPokeDex ? Enumerable.Range(1, sav.MaxSpeciesID).Where(i => sav.GetCaught((ushort)i)) : Enumerable.Empty<int>();
        Console.WriteLine(string.Join(',', caught));
        return 0;
    }

    // What this save's Pokedex says, and which species it holds a shiny of. A save keeps no record of a shiny that's gone.
    static int Dex(string path)
    {
        var sav = Open(path);
        var ids = Enumerable.Range(1, sav.MaxSpeciesID);
        // Caught: the Pokedex's own flags, and anything held in the party or boxes (traded or moved in, even where
        // the Pokedex never recorded it).
        var caught = new HashSet<int>(sav.HasPokeDex ? ids.Where(i => sav.GetCaught((ushort)i)) : Enumerable.Empty<int>());
        var held = sav.BoxData.Concat(sav.PartyData).Concat(Daycare(sav)).ToList();
        foreach (var mon in held)
            if (mon.Species != 0 && !mon.IsEgg && mon.Species <= sav.MaxSpeciesID) caught.Add(mon.Species);
        Console.WriteLine("caught:" + string.Join(',', caught.OrderBy(x => x)));
        Console.WriteLine("seen:" + (sav.HasPokeDex ? string.Join(',', ids.Where(i => sav.GetSeen((ushort)i))) : ""));
        var shiny = new HashSet<int>();
        foreach (var mon in held)
            if (mon.Species != 0 && !mon.IsEgg && mon.IsShiny) shiny.Add(mon.Species);
        Console.WriteLine("shiny:" + string.Join(',', shiny.OrderBy(x => x)));
        return 0;
    }

    // Pokemon left at the Day Care (both Day Cares in HeartGold, SoulSilver and later). A slot that won't read is skipped.
    static IEnumerable<PKM> Daycare(SaveFile sav)
    {
        var cares = sav switch
        {
            IDaycareMulti m => Enumerable.Range(0, m.DaycareCount).Select(i => m[i]),
            IDaycareStorage d => [d],
            _ => [],
        };
        foreach (var care in cares)
            for (int i = 0; i < care.DaycareSlotCount; i++)
            {
                PKM? mon = null;
                try { if (care.IsDaycareOccupied(i)) mon = sav.GetStoredSlot(care.GetDaycareSlot(i).Span); } catch { }
                if (mon is not null && mon.Species != 0 && mon.ChecksumValid) yield return mon;
            }
    }

    // Each Pokemon as each generation's games had it: generation, dex number, types, the six base stats
    // (Generation 1's one Special in both), and abilities (none before Generation 3), tab separated.
    static int Stats()
    {
        var tables = new (int Gen, IPersonalTable Table)[] {
            (1, PersonalTable.Y), (2, PersonalTable.C), (3, PersonalTable.E), (4, PersonalTable.HGSS), (5, PersonalTable.B2W2),
            (6, PersonalTable.AO), (7, PersonalTable.USUM), (8, PersonalTable.SWSH), (9, PersonalTable.SV) };
        var strings = GameInfo.Strings;
        foreach (var (gen, table) in tables)
            for (ushort i = 1; i <= Math.Min(MaxDex, (int)table.MaxSpeciesID); i++)
            {
                var p = table[i];
                if (p is PersonalInfo8SWSH sw && !sw.IsPresentInGame) continue;
                if (p is PersonalInfo9SV sv && !sv.IsPresentInGame) continue;
                var types = (p.Type1 == p.Type2 ? new[] { p.Type1 } : new[] { p.Type1, p.Type2 }).Select(t => gen <= 2 ? OldType(t) : t);
                var abilities = new List<int>();
                if (p is IPersonalAbility12 a) { abilities.Add(a.Ability1); abilities.Add(a.Ability2); }
                if (p is IPersonalAbility12H h) abilities.Add(h.AbilityH);
                Console.WriteLine(string.Join('\t', gen, i, string.Join(',', types.Select(t => strings.Types[t].ToLowerInvariant())),
                    string.Join(',', new[] { p.HP, p.ATK, p.DEF, p.SPA, p.SPD, p.SPE }),
                    string.Join(',', abilities.Where(x => x > 0).Distinct().Select(x => strings.Ability[x]))));
            }
        return 0;
    }

    // Generations 1 and 2 number types their own way (Bug 7, Fire 20, Dark 27).
    static int OldType(int t) => t < 7 ? t : t <= 9 ? t - 1 : t >= 20 ? t - 11 : t;

    static int Names()
    {
        for (int i = 1; i <= MaxDex; i++) Console.WriteLine(i + "\t" + GameInfo.Strings.Species[i]);
        return 0;
    }

    // For telling saves apart: trainer, hours, minutes, badges (-1 when unknown), caught, party.
    static int Summary(string path)
    {
        var sav = Open(path);
        int badges = -1;
        var property = sav.GetType().GetProperty("Badges");
        if (property?.GetValue(sav) is { } value)
        {
            try { badges = System.Numerics.BitOperations.PopCount(Convert.ToUInt64(value)); } catch { badges = -1; }
        }
        int caught = sav.HasPokeDex ? Enumerable.Range(1, sav.MaxSpeciesID).Count(i => sav.GetCaught((ushort)i)) : -1;
        var party = new List<string>();
        for (int i = 0; i < sav.PartyCount; i++)
        {
            var mon = sav.GetPartySlotAtIndex(i);
            if (mon.Species != 0) party.Add(GameInfo.Strings.Species[mon.Species] + " " + mon.CurrentLevel);
        }
        Console.WriteLine(string.Join('\t', Clean(sav.OT), sav.PlayedHours, sav.PlayedMinutes, badges, caught, string.Join(", ", party)));
        return 0;
    }

    // For the streamer overlay: trainer, hours, minutes, badge bits (-1 unknown), badges in the game (0: none), caught.
    // Then a row per party Pokemon: dex (0 for an egg), species, nickname (empty when not nicknamed), level, shiny,
    // held item, HP, max HP, status (the last three empty where the save keeps no party stats).
    static int Overlay(string path)
    {
        var sav = Open(path);
        var (mask, slots) = BadgeBits(sav);
        int caught = sav.HasPokeDex ? Enumerable.Range(1, sav.MaxSpeciesID).Count(i => sav.GetCaught((ushort)i)) : -1;
        Console.WriteLine(string.Join('\t', Clean(sav.OT), sav.PlayedHours, sav.PlayedMinutes, mask, slots, caught));
        for (int i = 0; i < sav.PartyCount; i++)
        {
            var p = sav.GetPartySlotAtIndex(i);
            if (p.Species == 0) continue;
            if (p.IsEgg) { Console.WriteLine(string.Join('\t', 0, "Egg", "", 0, 0, "", "", "", "")); continue; }
            bool stats = p.PartyStatsPresent;
            string item = ItemName(p);
            Console.WriteLine(string.Join('\t', p.Species, Clean(GameInfo.Strings.Species[p.Species]), p.IsNicknamed ? Clean(p.Nickname) : "", p.CurrentLevel,
                p.IsShiny ? 1 : 0, item == None ? "" : Clean(item), stats ? p.Stat_HPCurrent.ToString() : "", stats ? p.Stat_HPMax.ToString() : "", stats ? StatusName(p.Status_Condition) : ""));
        }
        return 0;
    }

    static (long Mask, int Slots) BadgeBits(SaveFile sav) => sav switch
    {
        SAV2 s => (s.Badges & 0xFFFF, 16),
        SAV4HGSS s => (s.Badges16 & 0xFFFF, 16),
        SAV5 s => (s.Misc.Badges & 0xFF, 8),
        SAV7 => (-1, 0),
        _ => sav.GetType().GetProperty("Badges")?.GetValue(sav) is { } v ? (Convert.ToInt64(v) & 0xFF, 8) : (-1, 8),
    };

    // Sleep counts down in the low three bits; poison, burn, freeze, paralysis and bad poison are the bits above.
    static string StatusName(int s) =>
        (s & 7) != 0 ? "SLP" : (s & 0x88) != 0 ? "PSN" : (s & 0x10) != 0 ? "BRN" : (s & 0x20) != 0 ? "FRZ" : (s & 0x40) != 0 ? "PAR" : "";

    // Corruption check: readable, and every checksum in it right.
    static int Check(string path)
    {
        var sav = Read(path);
        if (sav is null) { Console.WriteLine("bad\tThis isn't a save that can be read: it may be damaged."); return 3; }
        if (!sav.ChecksumsValid) { Console.WriteLine("bad\tIts checksums are wrong: " + Clean(sav.ChecksumInfo)); return 3; }
        Console.WriteLine(string.Join('\t', "ok", sav.Version, Clean(sav.OT), Facts(sav).Count));
        return 0;
    }

    // What must survive a conversion, one fact per line.
    static List<string> Facts(SaveFile sav)
    {
        var facts = new List<string> { "trainer " + sav.OT + " " + sav.TID16 + " money " + sav.Money };
        string Mon(PKM p) => string.Join(' ', p.Species, p.CurrentLevel, p.EXP, p.Nickname, p.OriginalTrainerName, p.TID16, p.HeldItem, p.Move1, p.Move2, p.Move3, p.Move4, p.IV_HP, p.IV_ATK, p.IV_DEF, p.IV_SPA, p.IV_SPD, p.IV_SPE, p.EV_HP, p.EV_ATK, p.EV_DEF, p.EV_SPA, p.EV_SPD, p.EV_SPE, p.IsShiny);
        for (int i = 0; i < sav.PartyCount; i++) facts.Add("party " + (i + 1) + ": " + Mon(sav.GetPartySlotAtIndex(i)));
        for (int box = 0; box < sav.BoxCount; box++)
            for (int slot = 0; slot < sav.BoxSlotCount; slot++)
            {
                var p = sav.GetBoxSlotAtIndex(box, slot);
                if (p.Species != 0) facts.Add("box " + (box + 1) + " slot " + (slot + 1) + ": " + Mon(p));
            }
        if (sav.HasPokeDex)
            facts.Add("caught " + string.Join(',', Enumerable.Range(1, sav.MaxSpeciesID).Where(i => sav.GetCaught((ushort)i))));
        foreach (var pouch in sav.Inventory.Pouches)
            foreach (var item in pouch.Items.Where(x => x.Index != 0 && x.Count != 0).OrderBy(x => x.Index))
                facts.Add("item " + pouch.Type + " " + item.Index + " x" + item.Count);
        return facts;
    }

    // Exit 0 when two saves hold the same trainer, Pokemon, Pokedex and items; otherwise prints what differs.
    static int Compare(string a, string b)
    {
        var x = Facts(Open(a)); var y = Facts(Open(b));
        var gone = x.Except(y).ToList(); var added = y.Except(x).ToList();
        if (gone.Count == 0 && added.Count == 0) { Console.WriteLine("same\t" + x.Count); return 0; }
        Console.WriteLine("different\t" + gone.Count + " lost, " + added.Count + " new");
        foreach (var f in gone.Take(8)) Console.WriteLine("lost\t" + Clean(f));
        foreach (var f in added.Take(8)) Console.WriteLine("new\t" + Clean(f));
        return 4;
    }

    // Rewrites a save through PKHeX, which recalculates its checksums. Only ever writes the new file.
    static int Repair(string from, string to)
    {
        var sav = Open(from);
        var data = sav.Write().ToArray();
        if (sav is SAV3FRLG) MarkAsFireRed(data);
        File.WriteAllBytes(to, data);
        return Check(to);
    }

    // Rescue: fixes tried on copies of a save that won't read or whose checksums are wrong; the first copy PKHeX
    // reads with every checksum right is written to <to>. The original is never changed, and nothing is written when no
    // fix works. Prints "fine", "rescued\t<what was fixed>" then Check's line, or "unrescued\t<why>" (exit 3).
    static int Rescue(string from, string to)
    {
        var raw = File.ReadAllBytes(from);
        if (Read(from) is { ChecksumsValid: true }) { Console.WriteLine("fine\tThis save isn't damaged."); return 0; }
        var tries = new List<(string What, byte[] Data)>();
        void Add(string what, byte[] d) { if (!tries.Any(x => x.Data.AsSpan().SequenceEqual(d))) tries.Add((what, d)); }
        var plain = WithoutFooter(raw);
        var bases = new List<(string What, byte[] Data)> { ("", plain) };
        if (plain.Length != raw.Length) Add("an emulator's footer taken off", plain);
        foreach (var size in new[] { 0x2000, 0x8000, 0x10000, 0x20000, 0x40000, 0x80000, 0x100000 })
        {
            if (plain.Length == size || Math.Abs(plain.Length - size) > 0x2000) continue;
            var d = new byte[size];
            Array.Fill(d, (byte)0xFF);
            Array.Copy(plain, d, Math.Min(size, plain.Length));
            var what = (plain.Length > size ? "cut to " : "filled out to ") + size.ToString("N0") + " bytes, a save's real size";
            Add(what, d);
            bases.Add((what, d));
        }
        foreach (var (what, d) in bases)
            foreach (var (copy, data) in OtherCopies(d))
                Add(what.Length == 0 ? copy : what + "; " + copy, data);
        var temp = Path.Combine(Path.GetTempPath(), "mon-bridge-rescue-" + Guid.NewGuid().ToString("N") + ".sav");
        try
        {
            foreach (var (what, data) in tries)
            {
                File.WriteAllBytes(temp, data);
                if (Read(temp) is not { ChecksumsValid: true }) continue;
                File.WriteAllBytes(to, data);
                Console.WriteLine("rescued\t" + what);
                return Check(to);
            }
        }
        finally { File.Delete(temp); }
        Console.WriteLine("unrescued\tNone of " + tries.Count + " fixes made it readable with every checksum right.");
        return 3;
    }

    static byte[] WithoutFooter(byte[] data)
    {
        var mark = "|<--Snip"u8;
        int at = data.AsSpan().IndexOf(mark);
        return at < 0 ? data : data[..at];
    }

    // A game that keeps two copies of its save: each copy written over both places, so the readable one can be used.
    // Gen 3: two 57,344-byte slots (14 sectors of 4 KB), the save index in each sector's last 4 bytes.
    // Gen 4: two 256 KB halves.
    static IEnumerable<(string What, byte[] Data)> OtherCopies(byte[] d)
    {
        if (d.Length == 0x20000)
        {
            uint a = BitConverter.ToUInt32(d, 0x0FFC), b = BitConverter.ToUInt32(d, 0xEFFC);
            foreach (var (from, index, other) in new[] { (0, a, b), (0xE000, b, a) }.OrderByDescending(x => x.Item2))
            {
                var c = (byte[])d.Clone();
                Array.Copy(d, from, c, 0, 0xE000);
                Array.Copy(d, from, c, 0xE000, 0xE000);
                yield return (index >= other ? "its newest copy, with the other copy's damage left out" : "the game's older copy: what was done after the save before the last one is lost", c);
            }
        }
        if (d.Length == 0x80000)
            foreach (var from in new[] { 0, 0x40000 })
            {
                var c = (byte[])d.Clone();
                Array.Copy(d, from, c, 0, 0x40000);
                Array.Copy(d, from, c, 0x40000, 0x40000);
                yield return ("only the game's " + (from == 0 ? "first" : "second") + " copy kept: the other may hold the newer save", c);
            }
    }

    // Gives a repaired copy FireRed's usual header value, for stricter readers. Only the new file.
    static void MarkAsFireRed(byte[] data)
    {
        const int sectionSize = 0x1000, sectionsPerSlot = 14, trainerLength = 3884;
        foreach (int slot in new[] { 0, 0xE000 })
            for (int i = 0; i < sectionsPerSlot; i++)
            {
                int start = slot + i * sectionSize;
                if (start + sectionSize > data.Length || BitConverter.ToUInt16(data, start + 0xFF4) != 0) continue;
                if (BitConverter.ToInt32(data, start + 0xFF8) != 0x08012025) continue;
                BitConverter.TryWriteBytes(data.AsSpan(start + 0xAC), 1);
                uint sum = 0;
                for (int at = 0; at < trainerLength; at += 4) sum += BitConverter.ToUInt32(data, start + at);
                BitConverter.TryWriteBytes(data.AsSpan(start + 0xFF6), (ushort)((sum >> 16) + sum));
            }
    }

    static int Moves(string path)
    {
        var sav = Open(path);
        for (int id = 1; id <= sav.MaxMoveID; id++) Console.WriteLine(id + "\t" + GameInfo.Strings.Move[id]);
        return 0;
    }

    static PKM ForceCopy(PKM pk, SaveFile to)
    {
        var e = to.BlankPKM;
        e.Species = pk.Species;
        e.Form = 0;
        e.CurrentLevel = pk.CurrentLevel;
        e.Language = pk.Language == 0 ? 2 : pk.Language;
        e.OriginalTrainerName = Fit(pk.OriginalTrainerName, e.MaxStringLengthTrainer, e);
        e.OriginalTrainerGender = pk.OriginalTrainerGender;
        e.TID16 = pk.TID16;
        if (to.Generation >= 3) e.SID16 = pk.SID16;
        // Not nicknamed: the species name as the new game writes it (Gen 1/2 store it in capitals).
        if (pk.IsNicknamed) { e.Nickname = Fit(pk.Nickname, e.MaxStringLengthNickname, e); e.IsNicknamed = true; }
        else e.ClearNickname();
        // A 3DS game checks a Pokemon's console region and country: the save's own.
        if (e is IRegionOrigin r && to is IRegionOrigin s) { r.ConsoleRegion = s.ConsoleRegion; r.Country = s.Country; r.Region = s.Region; }
        // Each era has its own range for these, and the DV and IV scales differ by 2 either way.
        int Iv(int v) => from2(pk) == from2(e) ? Math.Min(v, e.MaxIV) : from2(pk) ? Math.Min(v * 2 + 1, e.MaxIV) : Math.Min(v / 2, e.MaxIV);
        e.IV_HP = Iv(pk.IV_HP); e.IV_ATK = Iv(pk.IV_ATK); e.IV_DEF = Iv(pk.IV_DEF);
        e.IV_SPA = Iv(pk.IV_SPA); e.IV_SPD = Iv(pk.IV_SPD); e.IV_SPE = Iv(pk.IV_SPE);
        if (from2(pk) == from2(e))
        {
            e.EV_HP = Math.Min(pk.EV_HP, e.MaxEV); e.EV_ATK = Math.Min(pk.EV_ATK, e.MaxEV); e.EV_DEF = Math.Min(pk.EV_DEF, e.MaxEV);
            e.EV_SPA = Math.Min(pk.EV_SPA, e.MaxEV); e.EV_SPD = Math.Min(pk.EV_SPD, e.MaxEV); e.EV_SPE = Math.Min(pk.EV_SPE, e.MaxEV);
        }
        if (to.Generation >= 3)
        {
            if (pk.Format >= 3) { e.PID = pk.PID; e.Gender = pk.Gender; }
            // Seeded from who it is, so the move gives the nature and gender its preview showed.
            else { e.PID = (uint)new Random(pk.IV_ATK | pk.IV_DEF << 4 | pk.IV_SPE << 8 | pk.IV_SPA << 12 | pk.TID16 << 16).NextInt64(1L << 32); e.SetPIDGender(pk.Gender); }
            e.Nature = pk.Format >= 3 ? pk.Nature : (Nature)(e.PID % 25);
            e.RefreshAbility(0);
            e.Ball = 4;
            e.MetLevel = pk.CurrentLevel;
            e.Version = to.Version;
        }
        return e;
    }
    static bool from2(PKM p) => p.Format <= 2;

    // Cut to the game's length. Game Boy text has only the curly apostrophe: Gen 2 stops writing at a straight one.
    static string Fit(string s, int max, PKM e)
    {
        if (e.Format <= 2) s = s.Replace('\'', '’');
        return s.Length > max ? s[..max] : s;
    }

    static void KeepNames(PKM pk, PKM e)
    {
        if (e.Language == 0) e.Language = pk.Language == 0 ? 2 : pk.Language;
        // Gen 3 games pad the unused name bytes with 0xFF.
        if (e is PK3) e.OriginalTrainerTrash.Fill(0xFF);
        e.OriginalTrainerName = Fit(pk.OriginalTrainerName, e.MaxStringLengthTrainer, e);
        e.OriginalTrainerGender = pk.OriginalTrainerGender;
        if (pk.IsNicknamed)
        {
            if (e is PK3) e.NicknameTrash.Fill(0xFF);
            e.Nickname = Fit(pk.Nickname, e.MaxStringLengthNickname, e);
            e.IsNicknamed = true;
        }
        else e.ClearNickname();
    }

    // OpenHome's converter, when present. Null makes the caller fall back to ForceCopy.
    static PKM? OpenHomeCopy(PKM pk, SaveFile to)
    {
        string? node = Environment.GetEnvironmentVariable("NATIVEMONS_NODE"), tool = Environment.GetEnvironmentVariable("NATIVEMONS_OPENHOME");
        if (string.IsNullOrEmpty(node) || string.IsNullOrEmpty(tool) || !File.Exists(node) || !File.Exists(tool)) return null;
        string input = Path.GetTempFileName(), output = Path.GetTempFileName();
        try
        {
            File.WriteAllBytes(input, pk.Data.ToArray());
            var start = new System.Diagnostics.ProcessStartInfo(node) { UseShellExecute = false, CreateNoWindow = true, RedirectStandardError = true, RedirectStandardOutput = true };
            foreach (var a in new[] { tool, pk.Extension, input, to.BlankPKM.Extension, output }) start.ArgumentList.Add(a);
            using var p = System.Diagnostics.Process.Start(start)!;
            var quiet = p.StandardError.ReadToEndAsync(); var quieter = p.StandardOutput.ReadToEndAsync();
            if (!p.WaitForExit(15000)) { try { p.Kill(); } catch { } return null; }
            if (p.ExitCode != 0) return null;
            var made = FromOpenHome(File.ReadAllBytes(output), to);
            if (made is null || made.GetType() != to.PKMType || made.Species != pk.Species) return null;
            // PKHeX's Gen 1/2 bytes carry no names, so OpenHome made them up ("TRAINER"): put the real ones back.
            if (from2(pk) || to.Generation <= 2) KeepNames(pk, made);
            return made;
        }
        catch { return null; }
        finally { try { File.Delete(input); File.Delete(output); } catch { } }
    }

    // OpenHome writes Game Boy records bare (Gen 1 party record, Gen 2 box record), which PKHeX's file reader misreads.
    static PKM? FromOpenHome(byte[] raw, SaveFile to)
    {
        if (to.Generation > 2 || to.BlankPKM.Japanese) return EntityFormat.GetFromBytes(raw, to.Context);
        int size = to.Generation == 1 ? 44 : 32;
        if (raw.Length < size) return null;
        var data = new byte[to.BlankPKM.Data.Length];
        raw.AsSpan(0, Math.Min(size, data.Length)).CopyTo(data);
        PKM made = to.Generation == 1 ? new PK1(data) : new PK2(data);
        // Crystal's caught data (place, time) can't exist on a Pokemon that came from another game.
        if (made is PK2 c) c.CaughtData = 0;
        // Gen 1 records carry the species' types; OpenHome gets a one-type species' second type wrong.
        if (made is PK1 g1) g1.SetTypes(PersonalTable.RB[g1.Species]);
        made.ResetPartyStats();
        return made;
    }

    // Japanese Gen 1/2 saves use a different layout; null for any other save.
    static bool? GbJapanese(SaveFile s) => s switch { SAV1 g1 => g1.Japanese, SAV2 g2 => g2.Japanese, _ => null };

    static int Move(string fromPath, int box, int slot, string toPath, string backups, string[] options)
    {
        var from = Open(fromPath);
        var to = Open(toPath);
        var pk = from.GetBoxSlotAtIndex(box, slot);
        if (pk.Species == 0) return Refuse("That box slot is empty.");
        string name = pk.IsEgg ? "Egg" : GameInfo.Strings.Species[pk.Species];
        if (EggProblem(pk, from, to) is { } egg) return Refuse(egg);
        if (!SpeciesFits(pk.Species, to)) return Refuse(name + " doesn't exist in " + to.Version + ", so it can't go there.");
        if (GbJapanese(from) is bool fj && GbJapanese(to) is bool tj && fj != tj)
            return Refuse("Japanese and international Game Boy saves store Pokemon differently, so " + name + " can't move between them.");
        string originals = Path.Combine(Path.GetDirectoryName(Path.GetFullPath(backups))!, "pokemon-originals");
        string? home = FindOriginal(pk, to, originals);
        if (home is not null) return MoveHome(from, to, pk, box, slot, fromPath, toPath, backups, home, name, options);

        // The player's answers: move:<1-4>:<new id, 0 deletes>. dropitem agrees to losing a held item.
        var moves = new[] { pk.Move1, pk.Move2, pk.Move3, pk.Move4 };
        bool dropItem = false;
        foreach (var o in options)
        {
            if (o == "dropitem") { dropItem = true; continue; }
            var p = o.Split(':');
            if (p.Length == 3 && p[0] == "move") moves[int.Parse(p[1]) - 1] = ushort.Parse(p[2]);
        }
        if (moves.Any(m => m > to.MaxMoveID)) return Refuse("Some of its moves don't exist in " + to.Version + ". Delete or change them first.");
        var known = moves.Where(m => m != 0).Distinct().ToArray();
        if (known.Length == 0) return Refuse("It needs at least one move.");
        bool force = NeedsForce(from, to);
        if (force && pk.HeldItem != 0 && !dropItem) return Refuse("Its held item can't go with it. Agree to remove it first.");

        var (moved, legal, why) = Timed(() =>
        {
            var converted = Converted(pk, from, to, known);
            if (converted is null) return ((PKM?)null, false, "");
            var la = new LegalityAnalysis(converted);
            return ((PKM?)converted, la.Valid, la.Valid ? "" : Why(la));
        }, name + " can't go from " + from.Version + " to " + to.Version + ": PKHeX could not finish converting it.");
        if (moved is null)
            return Refuse(name + " can't go from " + from.Version + " to " + to.Version + ": PKHeX has no conversion between those games.");
        if (NameProblem(pk, moved, to) is { } badName) return Refuse(name + " can't go to " + to.Version + ": " + badName);

        int open = Target(to, options);
        if (open < 0) return Unplaced(open, to);

        var (fromBackup, toBackup) = Backups(fromPath, toPath, backups);
        // Whatever the new game can't hold comes back from the kept original on the trip home.
        bool keep = KeepsOriginal(force, pk, to, Changes(pk, moved));
        var left = Left(from, pk);
        to.SetBoxSlotAtIndex(moved, open);
        from.SetBoxSlotAtIndex(from.BlankPKM, box, slot);

        // The destination first: if anything fails after this, the Pokemon is duplicated, never lost. Each written
        // save is read back; on any difference both go back to their backups.
        string? bad = WriteChecked(toPath, to, Holds(open, moved), open), keptFile = null;
        if (bad is null && keep) keptFile = KeepOriginal(pk, moved, originals);
        bad ??= WriteChecked(fromPath, from, left);
        if (bad is not null)
        {
            PutBack(fromPath, fromBackup, toPath, toBackup);
            if (keptFile is not null) File.Delete(keptFile);
            return Refuse(name + " wasn't moved: " + bad + " Both saves were put back as they were.");
        }
        // ok, name, legal or not, (restored), and what PKHeX's legality check found
        Console.WriteLine("ok\t" + name + "\t" + (legal ? "legal" : "not-legal") + "\t\t" + why);
        return 0;
    }

    static (string From, string To) Backups(string fromPath, string toPath, string backups)
    {
        Directory.CreateDirectory(backups);
        string stamp = DateTime.Now.ToString("yyyyMMdd-HHmmss");
        string from = Path.Combine(backups, stamp + "-from-" + Path.GetFileName(fromPath)), to = Path.Combine(backups, stamp + "-to-" + Path.GetFileName(toPath));
        File.Copy(fromPath, from, true);
        File.Copy(toPath, to, true);
        return (from, to);
    }

    static void PutBack(string fromPath, string fromBackup, string toPath, string toBackup)
    {
        File.Copy(fromBackup, fromPath, true);
        File.Copy(toBackup, toPath, true);
    }

    // Writes the save, then reads it back from the file for check. Returns what went wrong, or null.
    static string? WriteChecked(string path, SaveFile sav, Func<SaveFile, string?> check, int spoil = -1)
    {
        try
        {
            WriteSafely(path, sav);
            if (spoil >= 0 && Environment.GetEnvironmentVariable("NATIVEMONS_TEST_SPOIL_MOVE") == "1") Spoil(path, spoil);
            var back = Read(path);
            if (back is null || !back.ChecksumsValid) return "the written save didn't read back with its checksums right.";
            return check(back);
        }
        catch (Exception e) { return "writing failed: " + Clean(e.Message); }
    }

    // The destination: the slot holds the moved record field for field.
    static Func<SaveFile, string?> Holds(int index, PKM want) => back =>
    {
        foreach (var ((what, a), (_, b)) in RecordFields(want).Zip(RecordFields(back.GetBoxSlotAtIndex(index))))
            if (a != b) return "its " + what + " read back as " + Clean(b) + ", not " + Clean(a) + ".";
        return null;
    };

    // The source: every other boxed Pokemon as it was, and the moved one gone. Gen 1 and 2 boxes close up the gap.
    static Func<SaveFile, string?> Left(SaveFile from, PKM moved)
    {
        var want = BoxRecords(from);
        want.Remove(Record(moved));
        return back =>
        {
            var got = BoxRecords(back);
            if (got.SequenceEqual(want)) return null;
            return got.Count == want.Count + 1 && got.Contains(Record(moved)) ? "it was still in " + from.Version + " after writing." : "the other Pokemon in " + from.Version + " didn't read back as they were.";
        };
    }

    static string Record(PKM p) => string.Join('|', RecordFields(p).Select(f => f.Value));

    static List<string> BoxRecords(SaveFile s) => s.BoxData.Where(p => p.Species != 0).Select(Record).Order().ToList();

    // For the stable check: changes the written record behind the read-back's back.
    static void Spoil(string path, int index)
    {
        var s = Open(path);
        var p = s.GetBoxSlotAtIndex(index);
        p.EXP += 1;
        s.SetBoxSlotAtIndex(p, index);
        File.WriteAllBytes(path, s.Write().ToArray());
    }

    // What a moved record must still hold once it's in the written save.
    static List<(string What, string Value)> RecordFields(PKM p) =>
    [
        ("species", p.Species.ToString()), ("egg flag", p.IsEgg.ToString()), ("nickname", p.Nickname), ("trainer name", p.OriginalTrainerName),
        ("trainer ID", p.TID16 + "/" + p.SID16), ("personality", p.PID.ToString("x8")), ("experience", p.EXP.ToString()), ("level", p.CurrentLevel.ToString()),
        ("held item", p.HeldItem.ToString()), ("moves", string.Join('/', p.Move1, p.Move2, p.Move3, p.Move4)),
        ("PP Ups", string.Join('/', p.Move1_PPUps, p.Move2_PPUps, p.Move3_PPUps, p.Move4_PPUps)),
        ("IVs", Stats6(p.IV_HP, p.IV_ATK, p.IV_DEF, p.IV_SPA, p.IV_SPD, p.IV_SPE)), ("EVs", Stats6(p.EV_HP, p.EV_ATK, p.EV_DEF, p.EV_SPA, p.EV_SPD, p.EV_SPE)),
        ("form", p.Form.ToString()),
    ];

    // The games never move an Egg between generations (Gen 1 has none), and a hand copy would hatch it.
    static string? EggProblem(PKM pk, SaveFile from, SaveFile to) =>
        !pk.IsEgg || from.Generation == to.Generation ? null
        : to.Generation == 1 ? to.Version + " has no Eggs. Hatch it first."
        : "An Egg can only move to a game of its own generation. Hatch it first.";

    // Into a Game Boy game, names must fit and use only letters it can show: refused, never cut or garbled.
    static string? NameProblem(PKM pk, PKM made, SaveFile to)
    {
        if (to.Generation > 2 || pk.IsEgg) return null;
        var names = new List<(string What, string Want, string Got, int Max)> { ("trainer name", pk.OriginalTrainerName, made.OriginalTrainerName, made.MaxStringLengthTrainer) };
        if (pk.IsNicknamed) names.Add(("nickname", pk.Nickname, made.Nickname, made.MaxStringLengthNickname));
        foreach (var (what, want, _, max) in names)
            if (want.Length > max) return "its " + what + " " + Clean(want) + " has " + want.Length + " letters, and " + to.Version + " holds " + max + ".";
        foreach (var (what, want, got, _) in names)
            if (got != want.Replace('\'', '’')) return "its " + what + " " + Clean(want) + " has letters " + to.Version + " can't show.";
        return null;
    }

    // The copy for the destination with these moves, or null when PKHeX has no route. Plan's dry run and Move share it.
    static PKM? Converted(PKM pk, SaveFile from, SaveFile to, ushort[] known)
    {
        PKM? converted;
        if (NeedsForce(from, to))
        {
            converted = OpenHomeCopy(pk, to);
            Console.Error.WriteLine(converted is null ? "converter: hand copy" : "converter: OpenHome");
            // (OpenHome writes an impossible egg date for one that never hatched: none, as the games have it.)
            if (converted is not null && converted.EggLocation == 0) converted.EggMetDate = null;
            converted ??= ForceCopy(pk, to);
        }
        else
        {
            converted = EntityConverter.ConvertToType(pk, to.PKMType, out var result);
            if (converted is null || result is not (EntityConverterResult.Success or EntityConverterResult.None)) return null;
        }
        converted.Move1 = known.Length > 0 ? known[0] : (ushort)0;
        converted.Move2 = known.Length > 1 ? known[1] : (ushort)0;
        converted.Move3 = known.Length > 2 ? known[2] : (ushort)0;
        converted.Move4 = known.Length > 3 ? known[3] : (ushort)0;
        converted.HealPP();
        to.AdaptToSaveFile(converted);
        converted.RefreshChecksum();
        return converted;
    }

    // Nothing has been written yet, so a conversion that never finishes can simply be abandoned (exit 2).
    static T Timed<T>(Func<T> work, string refusal)
    {
        var task = Task.Run(work);
        if (!task.Wait(TimeSpan.FromSeconds(20)))
        {
            Refuse(refusal);
            Console.Out.Flush();
            Environment.Exit(2);
        }
        return task.Result;
    }

    // PKHeX's legality report on one line: the problems it found, without its headings.
    static string Why(LegalityAnalysis la)
    {
        var lines = la.Report().Split('\n').Select(l => l.Trim()).Where(l => l.Length > 0 && !l.EndsWith(":") && !l.StartsWith("=")).Take(4);
        return string.Join("; ", lines).Replace('\t', ' ');
    }

    // Who a Pokemon is, whatever save it's in. Evolving doesn't change it. Game Boy formats have no personality value.
    static string Identity(PKM p) => p.Format >= 3
        ? "pid-" + p.PID.ToString("x8") + "-" + p.TID16
        : "dv-" + p.IV_ATK + "." + p.IV_DEF + "." + p.IV_SPE + "." + p.IV_SPA + "-" + p.TID16;

    static string PlanOriginals(string savePath) => Environment.GetEnvironmentVariable("NATIVEMONS_ORIGINALS") ?? "";

    // Returns the file when it's new, so an undone move can take it away again.
    static string? KeepOriginal(PKM original, PKM copy, string folder)
    {
        Directory.CreateDirectory(folder);
        string file = Path.Combine(folder, Identity(copy) + "." + original.Extension);
        bool existed = File.Exists(file);
        // Game Boy records hold no names, so theirs follow the record: trainer, then nickname.
        byte[] data = original is GBPKM gb ? [.. gb.Data, .. gb.OriginalTrainerTrash, .. gb.NicknameTrash] : original.Data.ToArray();
        File.WriteAllBytes(file + ".part", data);
        File.Move(file + ".part", file, true);
        return existed ? null : file;
    }

    // The kept file for this Pokemon, when it's in the format this save uses.
    static string? FindOriginal(PKM pk, SaveFile to, string folder)
    {
        if (folder == "" || !Directory.Exists(folder)) return null;
        string file = Path.Combine(folder, Identity(pk) + "." + to.BlankPKM.Extension);
        return File.Exists(file) ? file : null;
    }

    // Kept Game Boy files: the record, then trainer and nickname of equal length (none in files kept before 2026-11-23).
    static PKM? ReadOriginal(byte[] b, SaveFile to, PKM back)
    {
        if (to.Generation > 2) return EntityFormat.GetFromBytes(b, to.Context);
        int record = to.BlankPKM.Data.Length;
        int rest = b.Length - record;
        if (rest < 0 || rest % 2 != 0) return null;
        if (rest == 0)
        {
            PKM bare = to.Generation == 1 ? new PK1(b) : new PK2(b);
            KeepNames(back, bare);
            return bare;
        }
        var data = b.AsSpan(0, record); var ot = b.AsSpan(record, rest / 2); var nick = b.AsSpan(record + rest / 2, rest / 2);
        return to.Generation == 1 ? new PK1(data, ot, nick) : new PK2(data, ot, nick);
    }

    static int MoveHome(SaveFile from, SaveFile to, PKM pk, int box, int slot, string fromPath, string toPath, string backups, string file, string name, string[] options)
    {
        var original = Restore(pk, to, file);
        if (original is null) return Refuse("The original copy of " + name + " couldn't be read.");
        var restoredLa = new LegalityAnalysis(original);
        bool legal = restoredLa.Valid;
        int open = Target(to, options);
        if (open < 0) return Unplaced(open, to);
        var (fromBackup, toBackup) = Backups(fromPath, toPath, backups);
        var left = Left(from, pk);
        to.SetBoxSlotAtIndex(original, open);
        from.SetBoxSlotAtIndex(from.BlankPKM, box, slot);
        var bad = WriteChecked(toPath, to, Holds(open, original), open) ?? WriteChecked(fromPath, from, left);
        if (bad is not null)
        {
            PutBack(fromPath, fromBackup, toPath, toBackup);
            return Refuse(name + " wasn't moved: " + bad + " Both saves were put back as they were.");
        }
        File.Delete(file);
        Console.WriteLine("ok\t" + name + "\t" + (legal ? "legal" : "not-legal") + "\trestored\t" + (legal ? "" : Why(restoredLa)));
        return 0;
    }

    // The kept original, with what happened while it was away. Null when the file can't be read as this game's format.
    static PKM? Restore(PKM pk, SaveFile to, string file)
    {
        var original = ReadOriginal(File.ReadAllBytes(file), to, pk);
        if (original is null || original.GetType() != to.PKMType) return null;
        // What happened while it was away still counts: it may have evolved or gained levels.
        if (pk.Species != original.Species && SpeciesFits(pk.Species, to)) original.Species = pk.Species;
        if (pk.CurrentLevel > original.CurrentLevel) original.CurrentLevel = pk.CurrentLevel;
        // Moves learned while away come back with it, when the home game has them all.
        var now = new[] { pk.Move1, pk.Move2, pk.Move3, pk.Move4 };
        if (now.Any(m => m != 0) && now.All(m => m <= to.MaxMoveID)
            && !now.SequenceEqual(new[] { original.Move1, original.Move2, original.Move3, original.Move4 }))
        {
            original.Move1 = now[0]; original.Move2 = now[1]; original.Move3 = now[2]; original.Move4 = now[3];
            original.HealPP();
        }
        to.AdaptToSaveFile(original);
        original.RefreshChecksum();
        return original;
    }

    // Sets options stored in a save (notes/mon-bridge.md, Game options). Prints ok or same, or exits 2 unchanged.
    static int GameOptions(string path, string[] settings)
    {
        var want = settings.Select(x => x.Split('=')).ToDictionary(x => x[0], x => x[1]);
        string? Get(string key) => want.TryGetValue(key, out var v) ? v : null;
        int? text = Get("text") switch { "slow" => 0, "mid" => 1, "fast" => 2, null => null, _ => throw new ArgumentException("text") };
        bool? sceneOn = Get("scene") switch { "on" => true, "off" => false, null => null, _ => throw new ArgumentException("scene") };
        bool? styleSet = Get("style") switch { "set" => true, "shift" => false, null => null, _ => throw new ArgumentException("style") };
        bool? stereo = Get("sound") switch { "stereo" => true, "mono" => false, null => null, _ => throw new ArgumentException("sound") };
        int? button = Get("button") switch { "normal" => 0, "alt" => 1, "lequalsa" => 2, null => null, _ => throw new ArgumentException("button") };
        int? frame = Get("frame") is { } f ? int.Parse(f) - 1 : null;
        if (frame is < 0 or > 19) throw new ArgumentException("frame");

        var sav = Open(path);
        byte[] original = File.ReadAllBytes(path), result = (byte[])original.Clone();
        switch (sav)
        {
            case SAV1 { Japanese: false }:
            {
                // Inside the block whose checksum is one byte, the inverted sum from the trainer name up to itself.
                const int options = 0x2601, start = 0x2598, sum = 0x3523;
                if (Rby(original, start, sum) != original[sum]) return NoOptions(sav);
                result[options] = OptionByte(original[options], text, sceneOn, styleSet, null);
                result[sum] = Rby(result, start, sum);
                break;
            }
            case SAV2:
                // 0x2000 in every Gen 2 save, and ahead of the area its checksums cover.
                result[0x2000] = OptionByte(original[0x2000], text, sceneOn, styleSet, stereo);
                break;
            case SAV3 s:
            {
                // 0x13 button mode. 0x14: text 3 bits, frame 5, sound 1 (stereo = 1), style 1 (set = 1), scene 1 (off = 1).
                int size = s is SAV3E ? 0xF2C : s is SAV3FRLG ? 0xF24 : 0x890;
                int section = ActiveGen3Trainer(original);
                if (section < 0 || Gen3Sum(original, section, size) != BitConverter.ToUInt16(original, section + 0xFF6)) return NoOptions(sav);
                int word = original[section + 0x14] | original[section + 0x15] << 8, mode = original[section + 0x13];
                if ((word & 7) > 2 || (word >> 3 & 31) > 19 || mode > 2) return NoOptions(sav);
                int next = word;
                if (text is { } t) next = next & ~7 | t;
                if (frame is { } fr) next = next & ~(31 << 3) | fr << 3;
                if (stereo is { } st) next = next & ~(1 << 8) | (st ? 1 << 8 : 0);
                if (styleSet is { } set) next = next & ~(1 << 9) | (set ? 1 << 9 : 0);
                if (sceneOn is { } on) next = next & ~(1 << 10) | (on ? 0 : 1 << 10);
                result[section + 0x14] = (byte)next; result[section + 0x15] = (byte)(next >> 8);
                result[section + 0x13] = (byte)(button ?? mode);
                ushort total = Gen3Sum(result, section, size);
                result[section + 0xFF6] = (byte)total; result[section + 0xFF7] = (byte)(total >> 8);
                break;
            }
            case SAV4 s:
            {
                // Directly before the trainer block. The 16-byte limit below holds PKHeX to it and its checksum.
                var block = s.General;
                int at = s is SAV4Pt ? 0x64 : 0x60;
                int word = block[at] | block[at + 1] << 8;
                if ((word & 15) > 2 || (word >> 4 & 3) > 1 || (word >> 8 & 3) > 2 || (word >> 10 & 31) > 19) return NoOptions(sav);
                int next = word;
                if (text is { } t) next = next & ~15 | t;
                if (stereo is { } st) next = next & ~(3 << 4) | (st ? 0 : 1 << 4);
                if (styleSet is { } set) next = next & ~(1 << 6) | (set ? 1 << 6 : 0);
                if (sceneOn is { } on) next = next & ~(1 << 7) | (on ? 0 : 1 << 7);
                if (button is { } b) next = next & ~(3 << 8) | b << 8;
                if (frame is { } fr) next = next & ~(31 << 10) | fr << 10;
                if (next != word) { block[at] = (byte)next; block[at + 1] = (byte)(next >> 8); result = sav.Write().ToArray(); }
                break;
            }
            case SAV5 s:
            {
                // 0x19400, the Gen 4 layout without button mode or frame (found by an in-game save diff, 2026-12-04).
                const int at = 0x19400;
                var data = s.Data;
                int word = data[at] | data[at + 1] << 8;
                if ((word & 15) > 2 || (word >> 4 & 3) > 1) return NoOptions(sav);
                int next = word;
                if (text is { } t) next = next & ~15 | t;
                if (stereo is { } st) next = next & ~(3 << 4) | (st ? 0 : 1 << 4);
                if (styleSet is { } set) next = next & ~(1 << 6) | (set ? 1 << 6 : 0);
                if (sceneOn is { } on) next = next & ~(1 << 7) | (on ? 0 : 1 << 7);
                if (next != word) { data[at] = (byte)next; data[at + 1] = (byte)(next >> 8); result = sav.Write().ToArray(); }
                break;
            }
            default:
                return NoOptions(sav);
        }
        if (result.SequenceEqual(original)) { Console.WriteLine("same"); return 0; }
        // Only a handful of bytes should ever differ. Anything more isn't what was asked for, whatever caused it.
        if (result.Length != original.Length || result.Zip(original, (a, b) => a != b).Count(x => x) > 16) return NoOptions(sav);
        string temp = path + ".options";
        File.WriteAllBytes(temp, result);
        var check = Read(temp);
        if (check == null || !check.ChecksumsValid || check.GetType() != sav.GetType()) { File.Delete(temp); return NoOptions(sav); }
        File.Move(temp, path, true);
        Console.WriteLine("ok");
        return 0;
    }

    // Gen 1 and 2 share these bits: text 3, sound 2 (stereo = 2), style (set = 1), scene (off = 1). Bit 3 stays as it is.
    static byte OptionByte(byte value, int? text, bool? sceneOn, bool? styleSet, bool? stereo)
    {
        int v = value;
        if (text is { } t) v = v & ~7 | (t == 0 ? 5 : t == 1 ? 3 : 1);
        if (stereo is { } st) v = v & ~0x30 | (st ? 0x20 : 0);
        if (styleSet is { } set) v = v & ~0x40 | (set ? 0x40 : 0);
        if (sceneOn is { } on) v = v & ~0x80 | (on ? 0 : 0x80);
        return (byte)v;
    }

    static byte Rby(byte[] data, int start, int end)
    {
        byte total = 0;
        for (int i = start; i < end; i++) total += data[i];
        return (byte)~total;
    }

    // The trainer section (id 0) of whichever of the two save slots was written last, or -1.
    static int ActiveGen3Trainer(byte[] data)
    {
        const int sectionSize = 0x1000, sections = 14, signature = 0x08012025;
        int best = -1; uint newest = 0;
        foreach (int slot in new[] { 0, 0xE000 })
            for (int i = 0; i < sections; i++)
            {
                int at = slot + i * sectionSize;
                if (at + sectionSize > data.Length || BitConverter.ToInt32(data, at + 0xFF8) != signature || BitConverter.ToUInt16(data, at + 0xFF4) != 0) continue;
                uint counter = BitConverter.ToUInt32(data, at + 0xFFC);
                if (best < 0 || counter > newest) { best = at; newest = counter; }
            }
        return best;
    }

    static ushort Gen3Sum(byte[] data, int section, int size)
    {
        uint total = 0;
        for (int i = 0; i < size; i += 4) total += BitConverter.ToUInt32(data, section + i);
        return (ushort)(total + (total >> 16));
    }

    static int NoOptions(SaveFile sav)
    {
        Console.Error.WriteLine("Options can't be set on this save: " + sav.GetType().Name);
        return 2;
    }

    // A made-up save for tests, never the player's: a nicknamed Pikachu in the party and box 1 slot 0, in Gen 2 a
    // Togepi Egg in slot 1. Japanese names in a Japanese save. PKHeX writes blank saves it reads back for Gen 1, 2 and 5.
    static int Fixture(string path, string version, string region)
    {
        bool jp = region switch { "jp" => true, "intl" => false, _ => throw new ArgumentException("region: jp or intl") };
        var game = Enum.Parse<GameVersion>(version);
        var sav = BlankSaveFile.Get(game, jp ? "サトシ" : "ASH", jp ? LanguageID.Japanese : LanguageID.English);
        sav.TID16 = 12345;
        PKM Mon(ushort species, byte level, string? nick)
        {
            var pk = sav.BlankPKM;
            pk.Species = species;
            pk.Language = jp ? (int)LanguageID.Japanese : (int)LanguageID.English;
            pk.CurrentLevel = level;
            pk.OriginalTrainerName = sav.OT;
            pk.TID16 = sav.TID16;
            pk.IV_ATK = 10; pk.IV_DEF = 9; pk.IV_SPE = 8; pk.IV_SPA = 7;
            if (sav.Generation >= 3)
            {
                pk.SID16 = sav.SID16;
                pk.PID = 0x12345678;
                pk.Nature = (Nature)(pk.PID % 25);
                pk.RefreshAbility(0);
                pk.Ball = 4;
                pk.MetLevel = level;
                pk.Version = sav.Version;
            }
            if (nick is null) pk.ClearNickname();
            else { pk.Nickname = nick; pk.IsNicknamed = true; }
            pk.Move1 = 33; pk.Move2 = 45;
            pk.HealPP();
            sav.AdaptToSaveFile(pk);
            pk.RefreshChecksum();
            return pk;
        }
        string nick = jp ? "ピカ" : "SPARKY";
        // Gen 1 and 2 saves are only recognized with a party.
        sav.SetPartySlotAtIndex(Mon(25, 10, nick), 0);
        sav.SetBoxSlotAtIndex(Mon(25, 10, nick), 0, 0);
        if (sav.Generation == 2)
        {
            var egg = Mon(175, 5, jp ? "タマゴ" : "EGG");
            egg.IsEgg = true;
            sav.SetBoxSlotAtIndex(egg, 0, 1);
        }
        // A Rattata after them, with no nickname.
        sav.SetBoxSlotAtIndex(Mon(19, 5, null), sav.NextOpenBoxSlot());
        File.WriteAllBytes(path, sav.Write().ToArray());
        return Check(path);
    }

    static void WriteSafely(string path, SaveFile sav)
    {
        // A Gen 1 save whose boxes were never switched: PKHeX skips writing an emptied box 1 then, so mark the boxes
        // set up (as the game does on the first switch) and every box is written.
        if (sav is SAV1 { BoxesInitialized: false } s1) s1.BoxesInitialized = true;
        string temp = path + ".moving";
        File.WriteAllBytes(temp, sav.Write().ToArray());
        File.Move(temp, path, true);
    }
}
