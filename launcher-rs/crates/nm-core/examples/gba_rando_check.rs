//! Checks the GBA randomizer on real dumps, read only:
//!   gba_rando_check <out folder> <dump.gba>... [--seed S]   randomize each, write to <out folder>, read back, check, delete
//!   gba_rando_check --make-variant <game id> [seed]          make a run in NATIVEMONS_STATE's library (for snapshots)
use nm_core::randomizer::{self, gba, Options, Wild};

fn all_on() -> Options { Options { wild: Wild::PerArea, trainers: true, starters: true, statics: true, types: true, abilities: true, evolutions: true, similar: true, legends: false } }
fn none() -> Options { Options { wild: Wild::Off, trainers: false, starters: false, statics: false, types: false, abilities: false, evolutions: false, similar: true, legends: false } }
fn u16_at(d: &[u8], at: usize) -> u16 { u16::from_le_bytes([d[at], d[at + 1]]) }
fn name(d: &[u8], s: u16) -> String {
    let p = u32::from_le_bytes(d[0x144..0x148].try_into().unwrap()) as usize - 0x0800_0000 + s as usize * 11;
    d[p..p + 11].iter().take_while(|&&c| c != 0xFF).map(|&c| match c { 0xBB..=0xD4 => (c - 0xBB + b'A') as char, 0xD5..=0xEE => (c - 0xD5 + b'a') as char, 0x00 => ' ', _ => '-' }).collect()
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    if a.first().map(String::as_str) == Some("--make-variant") {
        nm_core::config::load();
        let lib = nm_core::library::Library::scan(&|_: &str| None).expect("scan");
        let g = lib.games.iter().find(|g| g.id == a[1]).expect("no such game");
        let seed = a.get(2).and_then(|s| randomizer::parse_seed(s)).unwrap_or(0x4E4D_2026);
        match nm_core::variants::create(g, &all_on(), seed) { Ok(v) => println!("made {}\n{}", v.id, v.summary.join("\n")), Err(e) => { eprintln!("{}", e); std::process::exit(1) } }
        return;
    }
    let out = std::path::PathBuf::from(&a[0]);
    let seed = a.iter().position(|x| x == "--seed").and_then(|i| a.get(i + 1)).and_then(|s| randomizer::parse_seed(s)).unwrap_or(12345);
    let dumps: Vec<&String> = a[1..].iter().take_while(|x| *x != "--seed").collect();
    std::fs::create_dir_all(&out).unwrap();
    let mut failed = false;
    for dump in dumps {
        let before = nm_core::library::sha1_of(dump).expect("hash");
        let original = std::fs::read(dump).expect("read dump");
        let rom = match gba::identify(&original) { Ok(r) => r, Err(e) => { println!("{}: refused: {}", dump, e); continue; } };
        println!("== {} {} rev {} (CRC-32 {:08X})", dump, rom.code, rom.rev, rom.crc);
        let t = gba::read_tables(&original, rom, true).expect("tables");
        println!("tables: {} wild areas ({} slots), {} teams ({} Pokemon, {} with own moves), {} evolutions, {} starter offsets, {} gift/static", t.wild.len(), t.wild.iter().map(Vec::len).sum::<usize>(),
            t.teams.len(), t.teams.iter().map(Vec::len).sum::<usize>(), t.teams.iter().flatten().filter(|m| m.moves.is_some()).count(), t.evos.len(), t.starters.len(), t.statics.len());
        let time = std::time::Instant::now();
        let made = gba::randomize(&original, &all_on(), seed).expect("randomize");
        println!("randomized in {:.2}s", time.elapsed().as_secs_f32());
        for l in &made.summary { println!("  {}", l); }
        let again = gba::randomize(&original, &all_on(), seed).expect("again");
        println!("same seed, same bytes: {}", again.rom == made.rom);
        println!("other seed differs: {}", gba::randomize(&original, &all_on(), seed + 1).expect("other").rom != made.rom);
        let global = gba::randomize(&original, &Options { wild: Wild::Global, legends: true, similar: false, ..all_on() }, seed).expect("global");
        println!("global wild, legends, any strength: {}", global.summary.last().unwrap());
        for (what, o) in [("wild", Options { wild: Wild::PerArea, ..none() }), ("trainers", Options { trainers: true, ..none() }), ("starters", Options { starters: true, ..none() }), ("statics", Options { statics: true, ..none() }),
            ("types", Options { types: true, ..none() }), ("abilities", Options { abilities: true, ..none() }), ("evolutions", Options { evolutions: true, ..none() })] {
            match gba::randomize(&original, &o, seed) { Ok(m) => println!("  only {}: {}", what, m.summary.last().unwrap()), Err(e) => { println!("  only {}: FAILED {}", what, e); failed = true; } }
        }
        let file = out.join(format!("check-{}-{}.gba", rom.code, rom.rev));
        std::fs::write(&file, &made.rom).unwrap();
        let back = std::fs::read(&file).unwrap();
        match gba::verify(&original, &back) { Ok(l) => println!("read back and verify: OK ({})", l), Err(e) => { println!("verify: FAILED {}", e); failed = true; } }
        let now = gba::read_tables(&back, rom, false).expect("tables of the randomized copy");
        let header_ok = back[0xBD] == gba::complement(&back) && gba::code_of(&back) == gba::code_of(&original);
        let species_ok = now.wild.iter().flatten().chain(now.starters.iter()).chain(now.teams.iter().flatten().map(|m| &m.species)).all(|&at| gba::real(u16_at(&back, at)));
        println!("re-read: {} areas, {} teams, header ok {}, every species real {}, size {} = {}", now.wild.len(), now.teams.len(), header_ok, species_ok, back.len(), original.len());
        let st: Vec<String> = now.starters.iter().map(|&at| name(&back, u16_at(&back, at))).collect();
        println!("starters now: {:?}", st);
        let gifts: Vec<String> = now.statics.iter().take(6).map(|(o, was)| format!("{} -> {}", name(&original, *was), name(&back, u16_at(&back, o[0])))).collect();
        println!("first gifts: {:?}", gifts);
        let area: Vec<String> = now.wild[0].iter().map(|&at| format!("{}->{}", name(&original, u16_at(&original, at)), name(&back, u16_at(&back, at)))).collect();
        println!("first wild area: {:?}", area);
        std::fs::remove_file(&file).unwrap();
        let after = nm_core::library::sha1_of(dump).expect("hash");
        println!("dump unchanged: {} ({})", before == after, before);
        failed |= !header_ok || !species_ok || again.rom != made.rom || before != after;
    }
    std::fs::remove_dir_all(&out).unwrap();
    println!("deleted {}", out.display());
    if failed { std::process::exit(2); }
}
