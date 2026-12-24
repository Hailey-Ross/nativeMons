//! A DS ROM's file system: the header, the file name table and the file allocation table. Reads files by path, and
//! plans the writes that put changed files back: in place when they fit, at the end when they grow.

use std::collections::{BTreeMap, HashMap};
use std::io::{Read, Seek, SeekFrom, Write};

fn u16_at(d: &[u8], at: usize) -> u16 { d.get(at..at + 2).map_or(0, |b| u16::from_le_bytes([b[0], b[1]])) }
fn u32_at(d: &[u8], at: usize) -> u32 { d.get(at..at + 4).map_or(0, |b| u32::from_le_bytes([b[0], b[1], b[2], b[3]])) }
fn align(v: u64, a: u64) -> u64 { v.div_ceil(a) * a }

/// The header's checksum: CRC-16 (reflected 0xA001, start 0xFFFF) over its first 0x15E bytes.
pub fn crc16(d: &[u8]) -> u16 {
    let mut c: u16 = 0xFFFF;
    for &b in d {
        c ^= b as u16;
        for _ in 0..8 { c = if c & 1 != 0 { (c >> 1) ^ 0xA001 } else { c >> 1 }; }
    }
    c
}
pub fn header_ok(h: &[u8]) -> bool { h.len() >= 0x160 && crc16(&h[..0x15E]) == u16_at(h, 0x15E) }

pub struct Rom {
    /// The first 0x1000 bytes (the DSi part of the header included).
    pub header: Vec<u8>,
    /// Each file's (start, end) in the ROM, by file id.
    pub fat: Vec<(u32, u32)>,
    paths: HashMap<String, u16>,
    /// Everything that isn't a file (header, code, tables, banner, the DSi parts): (start, end).
    regions: Vec<(u64, u64)>,
    pub len: u64,
}

fn read_at<R: Read + Seek>(r: &mut R, at: u64, n: usize) -> Result<Vec<u8>, String> {
    let mut b = vec![0u8; n];
    r.seek(SeekFrom::Start(at)).map_err(|e| e.to_string())?;
    r.read_exact(&mut b).map_err(|_| "The ROM looks cut short.".to_string())?;
    Ok(b)
}

impl Rom {
    pub fn open<R: Read + Seek>(r: &mut R) -> Result<Rom, String> {
        let len = r.seek(SeekFrom::End(0)).map_err(|e| e.to_string())?;
        if len < 0x4000 { return Err("That isn't a DS ROM.".into()); }
        let header = read_at(r, 0, 0x1000)?;
        if !header_ok(&header) { return Err("The ROM's header doesn't pass its checksum.".into()); }
        let h = |at: usize| u32_at(&header, at) as u64;
        let (fnt, fnt_size, fat_at, fat_size) = (h(0x40), h(0x44), h(0x48), h(0x4C));
        if fat_size % 8 != 0 || fat_at + fat_size > len || fnt + fnt_size > len || fnt_size < 8 { return Err("The ROM's file tables don't read.".into()); }
        let ft = read_at(r, fat_at, fat_size as usize)?;
        let fat: Vec<(u32, u32)> = (0..fat_size as usize / 8).map(|i| (u32_at(&ft, i * 8), u32_at(&ft, i * 8 + 4))).collect();
        if fat.iter().any(|&(s, e)| e < s || e as u64 > len) { return Err("The ROM's file table points outside it.".into()); }
        let names = read_at(r, fnt, fnt_size as usize)?;
        let mut paths = HashMap::new();
        dir(&names, 0, "", fat.len(), &mut paths, 0)?;
        let banner = h(0x68);
        let banner_size = if banner == 0 { 0 } else {
            match u16_at(&read_at(r, banner, 2)?, 0) { 2 => 0x940, 3 => 0xA40, 0x103 => 0x23C0, _ => 0x840 }
        };
        let mut regions = vec![(0, h(0x84).max(0x200)), (h(0x20), h(0x20) + h(0x2C) + 12), (h(0x30), h(0x30) + h(0x3C)), (h(0x50), h(0x50) + h(0x54)),
            (h(0x58), h(0x58) + h(0x5C)), (fnt, fnt + fnt_size), (fat_at, fat_at + fat_size), (banner, banner + banner_size)];
        if header[0x12] & 2 != 0 {
            for (o, s) in [(0x1C0, 0x1CC), (0x1D0, 0x1DC), (0x1E8, 0x1EC), (0x1F0, 0x1F4), (0x1F8, 0x1FC)] { regions.push((h(o), h(o) + h(s))); }
        }
        regions.retain(|&(s, e)| e > s);
        Ok(Rom { header, fat, paths, regions, len })
    }
    pub fn code(&self) -> String { self.header[0x0C..0x10].iter().map(|&b| if b.is_ascii_alphanumeric() { b as char } else { '?' }).collect() }
    /// DSi-enhanced: the ROM carries DSi code and hash tables past its DS part.
    pub fn dsi(&self) -> bool { self.header[0x12] & 2 != 0 }
    pub fn id_of(&self, path: &str) -> Option<u16> { self.paths.get(path).copied() }
    pub fn file_count(&self) -> usize { self.fat.len() }
    pub fn path_of(&self, id: u16) -> Option<&str> { self.paths.iter().find(|x| *x.1 == id).map(|x| x.0.as_str()) }
    pub fn read_id<R: Read + Seek>(&self, r: &mut R, id: u16) -> Result<Vec<u8>, String> {
        let &(s, e) = self.fat.get(id as usize).ok_or("No such file in the ROM.")?;
        read_at(r, s as u64, (e - s) as usize)
    }
    pub fn read<R: Read + Seek>(&self, r: &mut R, path: &str) -> Result<Vec<u8>, String> {
        let id = self.id_of(path).ok_or_else(|| format!("The ROM has no {}.", path))?;
        self.read_id(r, id)
    }
    /// The non-file parts the randomizer never changes: (start, end), header excluded.
    pub fn fixed_parts(&self) -> Vec<(u64, u64)> { self.regions.iter().copied().filter(|r| r.0 != 0).collect() }
    fn ntr_end(&self) -> u64 { u32_at(&self.header, 0x80) as u64 }

    /// The writes that put `changes` (file id -> new bytes) into a copy of this ROM, and the copy's new length.
    /// A file that fits where it was stays there; one that grows moves past the end of the DS part. A DSi-enhanced
    /// ROM keeps its DSi parts right after its DS part, so there a file can only stay the same size or shrink.
    pub fn plan(&self, changes: &BTreeMap<u16, Vec<u8>>) -> Result<(Vec<(u64, Vec<u8>)>, u64), String> {
        let mut fat = self.fat.clone();
        let mut writes: Vec<(u64, Vec<u8>)> = Vec::new();
        let mut starts: Vec<u64> = self.fat.iter().filter(|x| x.1 > x.0).map(|x| x.0 as u64).chain(self.regions.iter().map(|r| r.0)).collect();
        starts.push(self.ntr_end());
        starts.push(self.len);
        starts.sort_unstable();
        let mut end = self.ntr_end().max(self.fat.iter().map(|x| x.1 as u64).max().unwrap_or(0));
        let mut len = self.len;
        for (&id, data) in changes {
            let &(s, e) = self.fat.get(id as usize).ok_or("A changed file isn't in the ROM.")?;
            let (s, e) = (s as u64, e as u64);
            let room = starts.iter().copied().find(|&x| x >= e.max(s + 1)).unwrap_or(self.len).max(e) - s;
            let n = data.len() as u64;
            if n <= room {
                writes.push((s, data.clone()));
                if n < e - s { writes.push((s + n, vec![0xFF; (e - s - n) as usize])); }
                fat[id as usize] = (s as u32, (s + n) as u32);
                continue;
            }
            if self.dsi() { return Err("A file grew in a DSi-enhanced ROM, which has no room after its DS part.".into()); }
            let at = align(end, 0x200);
            if at + n > u32::MAX as u64 { return Err("The ROM would grow past 4 GB.".into()); }
            writes.push((s, vec![0xFF; (e - s) as usize]));
            if at > end && at > len { writes.push((end.max(len), vec![0xFF; (at - end.max(len)) as usize])); }
            writes.push((at, data.clone()));
            fat[id as usize] = (at as u32, (at + n) as u32);
            end = at + n;
            len = len.max(end);
        }
        let mut t = Vec::with_capacity(fat.len() * 8);
        for (s, e) in &fat { t.extend_from_slice(&s.to_le_bytes()); t.extend_from_slice(&e.to_le_bytes()); }
        if fat != self.fat { writes.push((u32_at(&self.header, 0x48) as u64, t)); }
        let mut head = self.header[..0x160].to_vec();
        if end > self.ntr_end() {
            head[0x80..0x84].copy_from_slice(&(end as u32).to_le_bytes());
            let mut cap = head[0x14];
            while cap < 15 && (0x20000u64 << cap) < len { cap += 1; }
            head[0x14] = cap;
        }
        let crc = crc16(&head[..0x15E]);
        head[0x15E..0x160].copy_from_slice(&crc.to_le_bytes());
        if head != self.header[..0x160] { writes.push((0, head)); }
        Ok((writes, len))
    }
}

/// Lays planned writes onto a copy of the ROM.
pub fn apply<W: Write + Seek>(w: &mut W, writes: &[(u64, Vec<u8>)]) -> std::io::Result<()> {
    for (at, d) in writes {
        w.seek(SeekFrom::Start(*at))?;
        w.write_all(d)?;
    }
    w.flush()
}

/// One directory of the name table, its files and folders by path.
fn dir(fnt: &[u8], id: usize, prefix: &str, files: usize, out: &mut HashMap<String, u16>, depth: usize) -> Result<(), String> {
    let bad = || "The ROM's file names don't read.".to_string();
    let count = u16_at(fnt, 6) as usize;
    if depth > 32 || id >= count || id * 8 + 8 > fnt.len() { return Err(bad()); }
    let mut at = u32_at(fnt, id * 8) as usize;
    let mut file = u16_at(fnt, id * 8 + 4) as usize;
    loop {
        let head = *fnt.get(at).ok_or_else(bad)?;
        at += 1;
        if head == 0 { return Ok(()); }
        let n = (head & 0x7F) as usize;
        let name = std::str::from_utf8(fnt.get(at..at + n).ok_or_else(bad)?).map_err(|_| bad())?;
        at += n;
        let path = if prefix.is_empty() { name.to_string() } else { format!("{}/{}", prefix, name) };
        if head & 0x80 != 0 {
            let child = u16_at(fnt, at) as usize;
            at += 2;
            if child & 0xF000 != 0xF000 { return Err(bad()); }
            dir(fnt, child & 0xFFF, &path, files, out, depth + 1)?;
        } else {
            if file >= files { return Err(bad()); }
            out.insert(path, file as u16);
            file += 1;
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::io::Cursor;

    /// A small DS-like ROM: header, a code blob, the name and allocation tables, then the files (folder "a" holds
    /// all but the first), each at a 0x200 boundary, ending at the DS part's end.
    pub fn image(files: &[(&str, Vec<u8>)], dsi: bool) -> Vec<u8> {
        let mut rom = vec![0u8; 0x4000];
        rom[0x0C..0x10].copy_from_slice(b"TEST");
        rom.extend(vec![0xAAu8; 0x400]);
        rom[0x20..0x24].copy_from_slice(&0x4000u32.to_le_bytes());
        rom[0x2C..0x30].copy_from_slice(&0x3F4u32.to_le_bytes());
        // Name table: root (file 0, folder "a" = 0xF001), then "a" with the rest.
        let mut fnt = vec![0u8; 16];
        let mut root = Vec::new();
        root.push(files[0].0.len() as u8);
        root.extend_from_slice(files[0].0.as_bytes());
        root.extend_from_slice(&[0x81, b'a', 0x01, 0xF0, 0]);
        let mut sub = Vec::new();
        for (n, _) in &files[1..] { sub.push(n.len() as u8); sub.extend_from_slice(n.as_bytes()); }
        sub.push(0);
        fnt[0..4].copy_from_slice(&16u32.to_le_bytes());
        fnt[6..8].copy_from_slice(&2u16.to_le_bytes());
        fnt[8..12].copy_from_slice(&(16 + root.len() as u32).to_le_bytes());
        fnt[12..14].copy_from_slice(&1u16.to_le_bytes());
        fnt[14..16].copy_from_slice(&0xF000u16.to_le_bytes());
        fnt.extend(root);
        fnt.extend(sub);
        let fnt_at = rom.len() as u32;
        rom[0x40..0x44].copy_from_slice(&fnt_at.to_le_bytes());
        rom[0x44..0x48].copy_from_slice(&(fnt.len() as u32).to_le_bytes());
        rom.extend(fnt);
        let fat_at = rom.len() as u32;
        rom[0x48..0x4C].copy_from_slice(&fat_at.to_le_bytes());
        rom[0x4C..0x50].copy_from_slice(&(files.len() as u32 * 8).to_le_bytes());
        rom.extend(vec![0u8; files.len() * 8]);
        for (i, (_, d)) in files.iter().enumerate() {
            let at = align(rom.len() as u64, 0x200) as usize;
            rom.resize(at, 0xFF);
            rom[fat_at as usize + i * 8..fat_at as usize + i * 8 + 4].copy_from_slice(&(at as u32).to_le_bytes());
            rom[fat_at as usize + i * 8 + 4..fat_at as usize + i * 8 + 8].copy_from_slice(&((at + d.len()) as u32).to_le_bytes());
            rom.extend_from_slice(d);
        }
        let end = rom.len() as u32;
        rom[0x80..0x84].copy_from_slice(&end.to_le_bytes());
        rom[0x84..0x88].copy_from_slice(&0x4000u32.to_le_bytes());
        if dsi {
            rom[0x12] = 2;
            let at = align(end as u64, 0x1000) as u32;
            rom.resize(at as usize, 0xFF);
            rom[0x1C0..0x1C4].copy_from_slice(&at.to_le_bytes());
            rom[0x1CC..0x1D0].copy_from_slice(&0x100u32.to_le_bytes());
            rom.extend(vec![0xBBu8; 0x100]);
        } else {
            rom.resize(0x20000.max(rom.len()), 0xFF);
        }
        let crc = crc16(&rom[..0x15E]);
        rom[0x15E..0x160].copy_from_slice(&crc.to_le_bytes());
        rom
    }
    pub fn patched(rom: &[u8], changes: &BTreeMap<u16, Vec<u8>>) -> Result<Vec<u8>, String> {
        let r = Rom::open(&mut Cursor::new(rom))?;
        let (writes, len) = r.plan(changes)?;
        let mut out = Cursor::new(rom.to_vec());
        apply(&mut out, &writes).unwrap();
        let mut v = out.into_inner();
        v.resize(len as usize, 0xFF);
        Ok(v)
    }
    fn files() -> Vec<(&'static str, Vec<u8>)> { vec![("top.bin", vec![1; 10]), ("x.narc", vec![2; 0x300]), ("y.narc", vec![3; 0x10]), ("z.narc", vec![4; 0x80])] }

    #[test]
    fn paths_and_checksum() {
        let rom = image(&files(), false);
        assert_eq!(crc16(b"123456789"), 0x4B37, "CRC-16/MODBUS check value");
        let r = Rom::open(&mut Cursor::new(&rom)).unwrap();
        assert_eq!(r.code(), "TEST");
        assert_eq!(r.id_of("top.bin"), Some(0));
        assert_eq!(r.id_of("a/y.narc"), Some(2));
        assert_eq!(r.read(&mut Cursor::new(&rom), "a/z.narc").unwrap(), vec![4; 0x80]);
        assert_eq!(r.path_of(1), Some("a/x.narc"));
        let mut bad = rom.clone();
        bad[0x20] ^= 1;
        assert!(Rom::open(&mut Cursor::new(&bad)).is_err());
    }
    #[test]
    fn nothing_changed_is_the_same_rom() {
        let rom = image(&files(), false);
        assert_eq!(patched(&rom, &BTreeMap::new()).unwrap(), rom);
        let same: BTreeMap<u16, Vec<u8>> = [(1, vec![2; 0x300])].into();
        assert_eq!(patched(&rom, &same).unwrap(), rom);
    }
    #[test]
    fn same_size_and_smaller_stay_in_place() {
        let rom = image(&files(), false);
        let ch: BTreeMap<u16, Vec<u8>> = [(1, vec![9; 0x300]), (2, vec![8; 0x08])].into();
        let out = patched(&rom, &ch).unwrap();
        assert_eq!(out.len(), rom.len());
        let (a, b) = (Rom::open(&mut Cursor::new(&rom)).unwrap(), Rom::open(&mut Cursor::new(&out)).unwrap());
        assert_eq!(a.fat[1], b.fat[1]);
        assert_eq!(b.fat[2].1 - b.fat[2].0, 8);
        assert_eq!(b.read_id(&mut Cursor::new(&out), 1).unwrap(), vec![9; 0x300]);
        assert_eq!(b.read_id(&mut Cursor::new(&out), 2).unwrap(), vec![8; 8]);
        for id in [0, 3] { assert_eq!(b.read_id(&mut Cursor::new(&out), id).unwrap(), a.read_id(&mut Cursor::new(&rom), id).unwrap()); }
        assert!(header_ok(&out));
    }
    #[test]
    fn a_grown_file_moves_to_the_end() {
        for dsi in [false, true] {
            let rom = image(&files(), dsi);
            // y.narc sits between x and z: a 0x400-byte one can't stay.
            let ch: BTreeMap<u16, Vec<u8>> = [(2, vec![7; 0x400])].into();
            let r = patched(&rom, &ch);
            if dsi { assert!(r.is_err()); continue; }
            let out = r.unwrap();
            let b = Rom::open(&mut Cursor::new(&out)).unwrap();
            let a = Rom::open(&mut Cursor::new(&rom)).unwrap();
            assert_eq!(b.read_id(&mut Cursor::new(&out), 2).unwrap(), vec![7; 0x400]);
            assert!(b.fat[2].0 as u64 >= a.ntr_end() && b.fat[2].0.is_multiple_of(0x200));
            assert_eq!(b.ntr_end(), b.fat[2].1 as u64);
            for id in [0, 1, 3] { assert_eq!(b.read_id(&mut Cursor::new(&out), id).unwrap(), a.read_id(&mut Cursor::new(&rom), id).unwrap()); }
            assert!(header_ok(&out));
            // A file that grows within its 0x200 boundary stays.
            let ch: BTreeMap<u16, Vec<u8>> = [(2, vec![6; 0x1F0])].into();
            let out = patched(&rom, &ch).unwrap();
            assert_eq!(Rom::open(&mut Cursor::new(&out)).unwrap().fat[2].0, a.fat[2].0);
        }
    }
    #[test]
    fn grows_past_the_rom_and_raises_its_capacity() {
        let mut f = files();
        f[3].1 = vec![4; 0x1B000];
        let rom = image(&f, false);
        let ch: BTreeMap<u16, Vec<u8>> = [(3, vec![5; 0x1C000])].into();
        let out = patched(&rom, &ch).unwrap();
        assert!(out.len() > 0x20000);
        let b = Rom::open(&mut Cursor::new(&out)).unwrap();
        assert!((0x20000u64 << b.header[0x14]) >= out.len() as u64);
        assert_eq!(b.read_id(&mut Cursor::new(&out), 3).unwrap(), vec![5; 0x1C000]);
    }
}
