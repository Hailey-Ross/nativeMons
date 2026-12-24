//! Checks the DS randomizer on a real dump, read only:
//!   rando_ds_check <dump.nds> <out folder> [seed]   randomize twice into <out folder>, read both back, then delete it
use nm_core::randomizer::{self, ds, narc::Narc, nds, Options, Wild};
use sha1::{Digest, Sha1};
use std::io::Read;

fn all_on() -> Options { Options { wild: Wild::PerArea, trainers: true, starters: false, statics: false, types: true, abilities: true, evolutions: true, similar: true, legends: false } }
fn sha1(p: &std::path::Path) -> String {
    let mut f = std::fs::File::open(p).expect("open");
    let mut h = Sha1::new();
    let mut buf = vec![0u8; 1 << 20];
    loop { let n = f.read(&mut buf).unwrap(); if n == 0 { break; } h.update(&buf[..n]); }
    h.finalize().iter().map(|b| format!("{:02x}", b)).collect()
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let (dump, out) = (std::path::PathBuf::from(&a[0]), std::path::PathBuf::from(&a[1]));
    let seed = a.get(2).and_then(|s| randomizer::parse_seed(s)).unwrap_or(12345);
    let before = sha1(&dump);
    let mut f = std::fs::File::open(&dump).expect("open dump");
    let rom = nds::Rom::open(&mut f).expect("rom");
    let game = ds::game_for(&rom.code()).expect("not a supported game");
    println!("{} {:?} dsi {} files {} header ok {}", rom.code(), game.kind, rom.dsi(), rom.file_count(), nds::header_ok(&rom.header));
    for p in game.paths() {
        let raw = rom.read(&mut f, p).expect("read archive");
        let n = Narc::parse(raw.clone()).expect("narc");
        let files: Vec<Vec<u8>> = (0..n.len()).map(|i| n.file(i).unwrap().to_vec()).collect();
        println!("{}: {} files, {} bytes, rebuilt byte for byte: {}", p, n.len(), raw.len(), n.with_files(&files) == raw);
    }
    std::fs::create_dir_all(&out).unwrap();
    let mut made = Vec::new();
    for (name, opts) in [("one.nds", all_on()), ("two.nds", all_on()), ("global.nds", Options { wild: Wild::Global, legends: true, similar: false, ..all_on() })] {
        let to = out.join(name);
        let t = std::time::Instant::now();
        match ds::make(&dump, &to, game, &opts, seed) {
            Ok((summary, lines)) => {
                println!("{} made and checked in {:.1}s", name, t.elapsed().as_secs_f32());
                for l in summary.iter().chain(&lines) { println!("  {}", l); }
            }
            Err(e) => { println!("{} FAILED: {}", name, e); std::process::exit(2); }
        }
        let mut head = vec![0u8; 0x200];
        std::fs::File::open(&to).unwrap().read_exact(&mut head).unwrap();
        println!("  header checksum ok {}, size {} (dump {})", nds::header_ok(&head), std::fs::metadata(&to).unwrap().len(), std::fs::metadata(&dump).unwrap().len());
        made.push(sha1(&to));
    }
    println!("same seed, same ROM: {}", made[0] == made[1]);
    println!("other options differ: {}", made[0] != made[2]);
    println!("dump unchanged: {}", sha1(&dump) == before);
    std::fs::remove_dir_all(&out).unwrap();
    println!("deleted {}", out.display());
}
