//! A decrypted 3DS cartridge dump's RomFS, read in place: its file tree and any file's bytes. Never written.

use std::io::{Read, Seek, SeekFrom};

const NONE: u32 = 0xFFFF_FFFF;

pub(crate) fn u16_at(b: &[u8], at: usize) -> Option<u16> { b.get(at..at + 2).map(|s| u16::from_le_bytes([s[0], s[1]])) }
pub(crate) fn u32_at(b: &[u8], at: usize) -> Option<u32> { b.get(at..at + 4).map(|s| u32::from_le_bytes([s[0], s[1], s[2], s[3]])) }
fn u64_at(b: &[u8], at: usize) -> Option<u64> { b.get(at..at + 8).map(|s| u64::from_le_bytes(s.try_into().unwrap())) }

pub struct RomFs<R: Read + Seek> {
    src: R,
    data_at: u64,
    dirs: Vec<u8>,
    files: Vec<u8>,
}

fn read_at<R: Read + Seek>(src: &mut R, at: u64, len: usize) -> Result<Vec<u8>, String> {
    let mut b = vec![0u8; len];
    src.seek(SeekFrom::Start(at)).map_err(|e| e.to_string())?;
    src.read_exact(&mut b).map_err(|_| "The dump ended too soon: it may be cut short.".to_string())?;
    Ok(b)
}

fn name(meta: &[u8], at: usize, len: usize) -> Option<String> {
    let b = meta.get(at..at + len)?;
    Some(String::from_utf16_lossy(&b.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).collect::<Vec<_>>()))
}

impl<R: Read + Seek> RomFs<R> {
    /// The cartridge's first partition (the game itself): NCSD, then NCCH, then the IVFC tree's level 3.
    pub fn open(mut src: R) -> Result<Self, String> {
        let h = read_at(&mut src, 0, 0x200)?;
        if &h[0x100..0x104] != b"NCSD" { return Err("This isn't a 3DS cartridge dump.".into()); }
        let part = u32_at(&h, 0x120).unwrap() as u64 * 0x200;
        let n = read_at(&mut src, part, 0x200)?;
        if &n[0x100..0x104] != b"NCCH" { return Err("The dump's game partition can't be read.".into()); }
        let romfs = part + u32_at(&n, 0x1B0).unwrap() as u64 * 0x200;
        if u32_at(&n, 0x1B4).unwrap() == 0 { return Err("The dump has no RomFS.".into()); }
        let ivfc = read_at(&mut src, romfs, 0x60)?;
        if &ivfc[0..4] != b"IVFC" { return Err("The dump's RomFS is encrypted: a decrypted dump is needed.".into()); }
        let master = u32_at(&ivfc, 0x08).unwrap() as u64;
        let log2 = u32_at(&ivfc, 0x0C + 2 * 0x18 + 0x10).unwrap();
        if log2 > 31 { return Err("The dump's RomFS header doesn't read.".into()); }
        let block = 1u64 << log2;
        let l3 = romfs + (0x60 + master).div_ceil(block) * block;
        let hd = read_at(&mut src, l3, 0x28)?;
        if u32_at(&hd, 0) != Some(0x28) { return Err("The dump's RomFS file table doesn't read.".into()); }
        let field = |at| u32_at(&hd, at).unwrap() as u64;
        let dirs = read_at(&mut src, l3 + field(0x0C), field(0x10) as usize)?;
        let files = read_at(&mut src, l3 + field(0x1C), field(0x20) as usize)?;
        Ok(RomFs { src, data_at: l3 + field(0x24), dirs, files })
    }

    fn child_dir(&self, dir: u32, want: &str) -> Option<u32> {
        let mut at = u32_at(&self.dirs, dir as usize + 0x08)?;
        let mut guard = 0;
        while at != NONE && guard < 100_000 {
            let len = u32_at(&self.dirs, at as usize + 0x14)? as usize;
            if name(&self.dirs, at as usize + 0x18, len)? == want { return Some(at); }
            at = u32_at(&self.dirs, at as usize + 0x04)?;
            guard += 1;
        }
        None
    }
    fn file_in(&self, dir: u32, want: &str) -> Option<(u64, u64)> {
        let mut at = u32_at(&self.dirs, dir as usize + 0x0C)?;
        let mut guard = 0;
        while at != NONE && guard < 1_000_000 {
            let len = u32_at(&self.files, at as usize + 0x1C)? as usize;
            if name(&self.files, at as usize + 0x20, len)? == want { return Some((u64_at(&self.files, at as usize + 0x08)?, u64_at(&self.files, at as usize + 0x10)?)); }
            at = u32_at(&self.files, at as usize + 0x04)?;
            guard += 1;
        }
        None
    }
    /// Where a file such as "a/0/1/2" sits: (offset in the file data, size).
    pub fn find(&self, path: &str) -> Option<(u64, u64)> {
        let parts: Vec<&str> = path.split('/').filter(|p| !p.is_empty()).collect();
        let (last, dirs) = parts.split_last()?;
        let mut dir = 0u32;
        for d in dirs { dir = self.child_dir(dir, d)?; }
        self.file_in(dir, last)
    }
    /// Where a file's bytes sit in the dump itself: (offset, size).
    pub fn place(&self, path: &str) -> Option<(u64, u64)> { self.find(path).map(|(at, len)| (self.data_at + at, len)) }
    pub fn read(&mut self, path: &str) -> Result<Vec<u8>, String> {
        let (at, len) = self.find(path).ok_or_else(|| format!("The dump has no {}.", path))?;
        if len > 768 << 20 { return Err(format!("{} is too big to be game data.", path)); }
        read_at(&mut self.src, self.data_at + at, len as usize)
    }
}

/// A small cartridge image holding the given files, for tests.
#[cfg(test)]
pub(crate) fn test_image(files: &[(&str, Vec<u8>)]) -> Vec<u8> {
    // Directories by path, in order of first appearance; root is "".
    let mut dirs: Vec<String> = vec![String::new()];
    for (p, _) in files {
        let parts: Vec<&str> = p.split('/').collect();
        for i in 1..parts.len() {
            let d = parts[..i].join("/");
            if !dirs.contains(&d) { dirs.push(d); }
        }
    }
    let parent = |p: &str| p.rsplit_once('/').map(|x| x.0.to_string()).unwrap_or_default();
    let leaf = |p: &str| p.rsplit('/').next().unwrap_or("").to_string();
    let utf16 = |s: &str| { let mut v: Vec<u8> = s.encode_utf16().flat_map(|u| u.to_le_bytes()).collect(); while !v.len().is_multiple_of(4) { v.push(0); } v };
    let mut dir_off = Vec::new();
    let mut at = 0u32;
    for d in &dirs { dir_off.push(at); at += 0x18 + utf16(&leaf(d)).len() as u32; }
    let mut file_off = Vec::new();
    let mut at = 0u32;
    for (p, _) in files { file_off.push(at); at += 0x20 + utf16(&leaf(p)).len() as u32; }
    let first = |list: &[u32], idx: Vec<usize>| idx.first().map(|&i| list[i]).unwrap_or(NONE);
    let mut dmeta = Vec::new();
    for (i, d) in dirs.iter().enumerate() {
        let kids: Vec<usize> = (1..dirs.len()).filter(|&k| parent(&dirs[k]) == *d && k != i).collect();
        let my_files: Vec<usize> = (0..files.len()).filter(|&k| parent(files[k].0) == *d).collect();
        let sibs: Vec<usize> = (1..dirs.len()).filter(|&k| i > 0 && parent(&dirs[k]) == parent(d) && k > i).collect();
        let pidx = dirs.iter().position(|x| *x == parent(d)).unwrap_or(0);
        for v in [dir_off[pidx], first(&dir_off, sibs), first(&dir_off, kids), first(&file_off, my_files), NONE, (leaf(d).encode_utf16().count() * 2) as u32] { dmeta.extend_from_slice(&v.to_le_bytes()); }
        dmeta.extend(utf16(&leaf(d)));
    }
    let mut fmeta = Vec::new();
    let mut blob = Vec::new();
    for (i, (p, data)) in files.iter().enumerate() {
        let pidx = dirs.iter().position(|x| *x == parent(p)).unwrap();
        let sib = (i + 1..files.len()).find(|&k| parent(files[k].0) == parent(p)).map(|k| file_off[k]).unwrap_or(NONE);
        for v in [dir_off[pidx], sib] { fmeta.extend_from_slice(&v.to_le_bytes()); }
        fmeta.extend_from_slice(&(blob.len() as u64).to_le_bytes());
        fmeta.extend_from_slice(&(data.len() as u64).to_le_bytes());
        for v in [NONE, (leaf(p).encode_utf16().count() * 2) as u32] { fmeta.extend_from_slice(&v.to_le_bytes()); }
        fmeta.extend(utf16(&leaf(p)));
        blob.extend_from_slice(data);
        while !blob.len().is_multiple_of(16) { blob.push(0); }
    }
    let mut l3 = vec![0u8; 0x28];
    let dm_at = 0x28u32;
    let fm_at = dm_at + dmeta.len() as u32;
    let data_at = (fm_at + fmeta.len() as u32).div_ceil(16) * 16;
    for (o, v) in [(0, 0x28u32), (0x0C, dm_at), (0x10, dmeta.len() as u32), (0x1C, fm_at), (0x20, fmeta.len() as u32), (0x24, data_at)] { l3[o..o + 4].copy_from_slice(&v.to_le_bytes()); }
    l3.extend(dmeta);
    l3.extend(fmeta);
    l3.resize(data_at as usize, 0);
    l3.extend(blob);
    // IVFC with a 0x20-byte master hash and 0x1000-byte level 3 blocks: level 3 starts at 0x1000.
    let mut ivfc = vec![0u8; 0x1000];
    ivfc[0..4].copy_from_slice(b"IVFC");
    ivfc[4..8].copy_from_slice(&0x10000u32.to_le_bytes());
    ivfc[8..12].copy_from_slice(&0x20u32.to_le_bytes());
    ivfc[0x0C + 2 * 0x18 + 0x10..0x0C + 2 * 0x18 + 0x14].copy_from_slice(&12u32.to_le_bytes());
    ivfc.extend(l3);
    while !ivfc.len().is_multiple_of(0x200) { ivfc.push(0); }
    let mut img = vec![0u8; 0x200];
    img[0x100..0x104].copy_from_slice(b"NCSD");
    img[0x120..0x124].copy_from_slice(&1u32.to_le_bytes());
    let mut ncch = vec![0u8; 0x200];
    ncch[0x100..0x104].copy_from_slice(b"NCCH");
    ncch[0x1B0..0x1B4].copy_from_slice(&1u32.to_le_bytes());
    ncch[0x1B4..0x1B8].copy_from_slice(&((ivfc.len() / 0x200) as u32).to_le_bytes());
    img.extend(ncch);
    img.extend(ivfc);
    img
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn finds_files_by_path() {
        let img = test_image(&[("a/0/1/2", vec![1, 2, 3]), ("a/0/1/7", vec![9; 40]), ("a/1/0/5", vec![5]), ("top.bin", vec![7, 7])]);
        let mut fs = RomFs::open(std::io::Cursor::new(img)).unwrap();
        assert_eq!(fs.read("a/0/1/2").unwrap(), vec![1, 2, 3]);
        assert_eq!(fs.read("a/0/1/7").unwrap(), vec![9; 40]);
        assert_eq!(fs.read("a/1/0/5").unwrap(), vec![5]);
        assert_eq!(fs.read("top.bin").unwrap(), vec![7, 7]);
        assert!(fs.read("a/0/1/3").is_err());
        assert!(fs.read("b/0").is_err());
    }
    #[test]
    fn refuses_encrypted_and_other_files() {
        assert!(RomFs::open(std::io::Cursor::new(vec![0u8; 0x400])).is_err());
        let mut img = test_image(&[("x", vec![1])]);
        img[0x400] = b'X';
        assert!(RomFs::open(std::io::Cursor::new(img)).err().unwrap_or_default().contains("encrypted"));
    }
}
