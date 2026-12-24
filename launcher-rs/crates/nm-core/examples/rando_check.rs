//! Checks the 3DS randomizer on a real decrypted dump, read only:
//!   rando_check <dump.3ds> <out folder> [seed]   randomize, write to <out folder>, read back, verify, then delete it
//!   rando_check --make-variant <game id> [seed]  make a variant in NATIVEMONS_STATE's library (for snapshots)
use nm_core::randomizer::{self, garc::Garc, romfs::RomFs, Options, Wild};
use std::io::BufReader;

fn all_on() -> Options { Options { wild: Wild::PerArea, trainers: true, starters: true, statics: true, types: true, abilities: true, evolutions: true, similar: true, legends: false } }
fn open(p: &str) -> BufReader<std::fs::File> { BufReader::new(std::fs::File::open(p).expect("open dump")) }

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    if a.first().map(String::as_str) == Some("--make-variant") {
        nm_core::config::load();
        let lib = nm_core::library::Library::scan(&|_: &str| None).expect("scan");
        let g = lib.games.iter().find(|g| g.id == a[1]).expect("no such game");
        let seed = a.get(2).and_then(|s| randomizer::parse_seed(s)).unwrap_or(0x4E4D_2026);
        match nm_core::variants::create(g, &Options::default(), seed) { Ok(v) => println!("made {}\n{}", v.id, v.summary.join("\n")), Err(e) => { eprintln!("{}", e); std::process::exit(1) } }
        return;
    }
    if a.first().map(String::as_str) == Some("--identity") {
        // --identity <dump>...: each dump's identity, how long it took, and what it is against the clean list.
        for d in &a[1..] {
            let ctr = nm_core::library::read_ctr(d).expect("read").expect("not a 3DS dump");
            let Some(game) = randomizer::game_for(&ctr.title_id) else { println!("{} not supported", ctr.title_id); continue };
            let t = std::time::Instant::now();
            let id = randomizer::identity(open(d), game).expect("identity");
            println!("{} {:.1}s {:?}\n    (\"{}\", {}, \"{}\"),", ctr.title_id, t.elapsed().as_secs_f32(), randomizer::classify(&ctr.title_id, ctr.title_version, &id), ctr.title_id, ctr.title_version, id);
        }
        return;
    }
    if a.first().map(String::as_str) == Some("--make-dump") {
        // --make-dump <clean dump> <out.3ds> [seed]: a copy of the dump with trainers, types and abilities randomized,
        // written over the archives in place (those keep their length), as a tool that patches a dump would.
        use std::io::{Seek, SeekFrom, Write};
        let (dump, out) = (&a[1], &a[2]);
        let seed = a.get(3).and_then(|s| randomizer::parse_seed(s)).unwrap_or(0x4E4D_2026);
        let ctr = nm_core::library::read_ctr(dump).expect("read").expect("not a 3DS dump");
        let game = randomizer::game_for(&ctr.title_id).expect("not a supported title");
        let opts = Options { wild: Wild::Off, trainers: true, starters: false, statics: false, types: true, abilities: true, evolutions: false, similar: true, legends: false };
        let made = randomizer::randomize(open(dump), game, &opts, seed).expect("randomize");
        let fs = RomFs::open(open(dump)).expect("romfs");
        std::fs::copy(dump, out).expect("copy");
        let mut f = std::fs::OpenOptions::new().write(true).open(out).expect("open copy");
        for m in &made.files {
            let (at, len) = fs.place(&m.path).expect("place");
            assert_eq!(len as usize, m.data.len(), "{} changed length", m.path);
            f.seek(SeekFrom::Start(at)).unwrap();
            f.write_all(&m.data).unwrap();
            println!("wrote {} ({} bytes) at {:#x}", m.path, len, at);
        }
        for l in &made.summary { println!("  {}", l); }
        return;
    }
    if a.first().map(String::as_str) == Some("--probe") {
        // --probe <dump> <romfs path> [entries]: an archive's size, then each listed entry's file lengths and first bytes.
        let mut fs = RomFs::open(open(&a[1])).expect("romfs");
        let (at, len) = fs.find(&a[2]).expect("no such file");
        println!("{} at {:#x}, {} bytes", a[2], at, len);
        if len > 768 << 20 { return; }
        let g = Garc::parse(fs.read(&a[2]).unwrap()).expect("garc");
        let lens = g.lengths();
        let multi = lens.iter().filter(|l| l.len() != 1).count();
        println!("{} entries, {} with other than one file", lens.len(), multi);
        let packed: Vec<usize> = (0..g.len()).filter(|&i| g.file(i).is_some_and(randomizer::lz11::is_packed)).collect();
        let plain: Vec<usize> = (0..g.len()).filter(|i| !packed.contains(i) && g.file(*i).is_some_and(|f| !f.is_empty())).collect();
        println!("packed {} entries; plain non-empty: {:?}", packed.len(), if plain.len() > 40 { plain[..40].to_vec() } else { plain });
        for i in a[3..].iter().filter_map(|x| x.parse::<usize>().ok()) {
            let head: Vec<String> = g.file(i).unwrap_or(&[]).iter().take(48).map(|b| format!("{:02x}", b)).collect();
            println!("entry {} files {:?}: {}", i, lens.get(i), head.join(" "));
            if let Some(f) = g.file(i).filter(|f| randomizer::lz11::is_packed(f)) {
                let u = randomizer::lz11::unpack(f).map(|u| u.iter().take(32).map(|b| format!("{:02x}", b)).collect::<Vec<_>>().join(" "));
                println!("  unpacked: {:?}", u);
            }
        }
        return;
    }
    let (dump, out) = (&a[0], std::path::PathBuf::from(&a[1]));
    let seed = a.get(2).and_then(|s| randomizer::parse_seed(s)).unwrap_or(12345);
    let ctr = nm_core::library::read_ctr(dump).expect("read").expect("not a 3DS dump");
    let game = randomizer::game_for(&ctr.title_id).expect("not a supported title");
    println!("title {} kind {:?} decrypted {}", ctr.title_id, game.kind, ctr.decrypted);
    let mut fs = RomFs::open(open(dump)).expect("romfs");
    let mut paths = vec![game.personal, game.levelup, game.evolution, game.trdata, game.trpoke, game.encdata];
    paths.extend(game.statics);
    for p in &paths {
        let raw = fs.read(p).expect("read archive");
        let g = Garc::parse(raw.clone()).expect("garc");
        println!("{} GARC v{:x}: {} entries, {} bytes, entry 1 {} bytes", p, u16::from_le_bytes([raw[10], raw[11]]), g.len(), raw.len(), g.file(1).map_or(0, |f| f.len()));
    }
    let personal = Garc::parse(fs.read(game.personal).unwrap()).unwrap();
    // Abilities of the Pokemon whose forms hang on them, and the banned ones: the ids FORM_ABILITIES and NOT_GIVEN use.
    for (s, what) in [(351, "Castform"), (493, "Arceus"), (555, "Darmanitan"), (681, "Aegislash"), (774, "Minior"), (746, "Wishiwashi"), (778, "Mimikyu"), (775, "Komala"), (773, "Silvally"), (658, "Greninja"), (718, "Zygarde"), (202, "Wobbuffet"), (292, "Shedinja"), (328, "Trapinch"), (25, "Pikachu")] {
        if s > game.max_species as usize { continue; }
        let e = personal.file(s).unwrap();
        let forms = (e[0x20], u16::from_le_bytes([e[0x1C], e[0x1D]]));
        let mut line = format!("{:>3} {:<10} types {}/{} abilities {:?} forms {:?}", s, what, e[6], e[7], &e[0x18..0x1B], forms);
        if forms.0 > 1 && forms.1 > 0 { for j in 0..forms.0 as usize - 1 { if let Some(f) = personal.file(forms.1 as usize + j) { line += &format!(" | form{} {:?}", j + 1, &f[0x18..0x1B]); } } }
        println!("{}", line);
    }
    let t = std::time::Instant::now();
    let made = randomizer::randomize(open(dump), game, &all_on(), seed).expect("randomize");
    println!("randomized in {:.1}s", t.elapsed().as_secs_f32());
    for l in &made.summary { println!("  {}", l); }
    let again = randomizer::randomize(open(dump), game, &all_on(), seed).expect("randomize again");
    let same = made.files.len() == again.files.len() && made.files.iter().zip(&again.files).all(|(x, y)| x.path == y.path && x.data == y.data);
    println!("same seed, same files: {}", same);
    let other = randomizer::randomize(open(dump), game, &all_on(), seed + 1).expect("randomize other");
    println!("other seed differs: {}", made.files.iter().zip(&other.files).any(|(x, y)| x.data != y.data));
    let global = randomizer::randomize(open(dump), game, &Options { wild: Wild::Global, ..all_on() }, seed).expect("global");
    println!("global wild: {}", global.summary.iter().find(|l| l.starts_with("Wild")).cloned().unwrap_or_default());
    let mut back = Vec::new();
    for f in &made.files {
        let to = f.path.split('/').fold(out.join("romfs"), |p, x| p.join(x));
        std::fs::create_dir_all(to.parent().unwrap()).unwrap();
        std::fs::write(&to, &f.data).unwrap();
        back.push((f.path.clone(), std::fs::read(&to).unwrap()));
    }
    match randomizer::verify(open(dump), game, &back) {
        Ok(lines) => { println!("verify: OK"); for l in lines { println!("  {}", l); } }
        Err(e) => { println!("verify: FAILED {}", e); std::process::exit(2); }
    }
    let size: u64 = back.iter().map(|b| b.1.len() as u64).sum();
    println!("written {} files, {:.1} MB", back.len(), size as f64 / 1048576.0);
    std::fs::remove_dir_all(&out).unwrap();
    println!("deleted {}", out.display());
}
