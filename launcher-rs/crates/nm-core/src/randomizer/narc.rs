//! NARC: the DS games' archive of numbered files ("NARC" header, then BTAF offsets, BTNF names and GMIF data).
//! Edits of the same size change the bytes in place; `with_files` builds a new archive when sizes change.

fn u16_at(d: &[u8], at: usize) -> Option<u16> { d.get(at..at + 2).map(|b| u16::from_le_bytes([b[0], b[1]])) }
fn u32_at(d: &[u8], at: usize) -> Option<u32> { d.get(at..at + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]])) }

#[derive(Clone, Debug)]
pub struct Narc {
    pub data: Vec<u8>,
    /// Each file's (start, end) in `data`.
    spans: Vec<(usize, usize)>,
    names: (usize, usize),
}

impl Narc {
    pub fn parse(data: Vec<u8>) -> Result<Narc, String> {
        let bad = |w: &str| Err(format!("Not a NARC archive ({}).", w));
        if data.get(..4) != Some(b"NARC") || u16_at(&data, 4) != Some(0xFFFE) { return bad("header"); }
        let mut at = u16_at(&data, 12).unwrap_or(0) as usize;
        let sections = u16_at(&data, 14).unwrap_or(0);
        let (mut fat, mut names, mut img) = (None, None, None);
        for _ in 0..sections {
            let (Some(magic), Some(size)) = (data.get(at..at + 4), u32_at(&data, at + 4)) else { return bad("sections") };
            let size = size as usize;
            if size < 8 || at + size > data.len() { return bad("section size"); }
            match magic { b"BTAF" => fat = Some((at + 8, at + size)), b"BTNF" => names = Some((at + 8, at + size)), b"GMIF" => img = Some((at + 8, at + size)), _ => {} }
            at += size;
        }
        let (Some(fat), Some(names), Some(img)) = (fat, names, img) else { return bad("missing section") };
        let count = u16_at(&data, fat.0).unwrap_or(0) as usize;
        if fat.0 + 4 + count * 8 > fat.1 { return bad("file table"); }
        let mut spans = Vec::with_capacity(count);
        for i in 0..count {
            let (s, e) = (u32_at(&data, fat.0 + 4 + i * 8).unwrap() as usize, u32_at(&data, fat.0 + 8 + i * 8).unwrap() as usize);
            if e < s || img.0 + e > img.1 { return bad("file outside the archive"); }
            spans.push((img.0 + s, img.0 + e));
        }
        Ok(Narc { data, spans, names })
    }
    pub fn len(&self) -> usize { self.spans.len() }
    pub fn is_empty(&self) -> bool { self.spans.is_empty() }
    pub fn file(&self, i: usize) -> Option<&[u8]> { self.spans.get(i).map(|&(s, e)| &self.data[s..e]) }
    pub fn file_mut(&mut self, i: usize) -> Option<&mut [u8]> { self.spans.get(i).map(|&(s, e)| (s, e)).map(move |(s, e)| &mut self.data[s..e]) }
    /// Where file i sits in `data`.
    pub fn span(&self, i: usize) -> Option<(usize, usize)> { self.spans.get(i).copied() }
    pub fn lengths(&self) -> Vec<usize> { self.spans.iter().map(|x| x.1 - x.0).collect() }
    /// A new archive with these files and this one's name table.
    pub fn with_files(&self, files: &[Vec<u8>]) -> Vec<u8> { build(files, &self.data[self.names.0..self.names.1]) }
}

/// An archive of `files`, each padded to 4 bytes with 0xFF, and the given name table (BTNF body).
pub fn build(files: &[Vec<u8>], names: &[u8]) -> Vec<u8> {
    let mut fat = Vec::new();
    fat.extend_from_slice(&(files.len() as u16).to_le_bytes());
    fat.extend_from_slice(&[0, 0]);
    let mut img: Vec<u8> = Vec::new();
    for f in files {
        fat.extend_from_slice(&(img.len() as u32).to_le_bytes());
        fat.extend_from_slice(&((img.len() + f.len()) as u32).to_le_bytes());
        img.extend_from_slice(f);
        while !img.len().is_multiple_of(4) { img.push(0xFF); }
    }
    let mut names = names.to_vec();
    while !names.len().is_multiple_of(4) { names.push(0xFF); }
    let section = |magic: &[u8], body: &[u8]| { let mut s = magic.to_vec(); s.extend_from_slice(&((body.len() + 8) as u32).to_le_bytes()); s.extend_from_slice(body); s };
    let body = [section(b"BTAF", &fat), section(b"BTNF", &names), section(b"GMIF", &img)].concat();
    let mut out = b"NARC".to_vec();
    out.extend_from_slice(&0xFFFEu16.to_le_bytes());
    out.extend_from_slice(&0x0100u16.to_le_bytes());
    out.extend_from_slice(&((body.len() + 16) as u32).to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(&3u16.to_le_bytes());
    out.extend(body);
    out
}

/// The name table of an archive without names: one root folder holding the files.
pub const NO_NAMES: [u8; 8] = [4, 0, 0, 0, 0, 0, 1, 0];

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn round_trip() {
        let files = vec![vec![1u8, 2, 3], vec![], vec![9u8; 8], vec![7u8; 5]];
        let a = build(&files, &NO_NAMES);
        let n = Narc::parse(a.clone()).unwrap();
        assert_eq!(n.len(), 4);
        for (i, f) in files.iter().enumerate() { assert_eq!(n.file(i).unwrap(), &f[..]); }
        assert_eq!(n.lengths(), [3, 0, 8, 5]);
        // Rebuilt with the same files: byte for byte the same.
        assert_eq!(n.with_files(&files), a);
        // Sizes change: still reads, names kept.
        let more = vec![vec![1u8; 30], vec![2u8], vec![], vec![4u8; 4]];
        let b = Narc::parse(n.with_files(&more)).unwrap();
        for (i, f) in more.iter().enumerate() { assert_eq!(b.file(i).unwrap(), &f[..]); }
        assert_eq!(&b.data[b.names.0..b.names.1], &NO_NAMES);
    }
    #[test]
    fn edits_in_place() {
        let mut n = Narc::parse(build(&[vec![0u8; 4], vec![5u8; 4]], &NO_NAMES)).unwrap();
        let before = n.data.clone();
        n.file_mut(1).unwrap()[2] = 6;
        assert_eq!(n.file(1).unwrap(), &[5, 5, 6, 5]);
        assert_eq!(n.data.iter().zip(&before).filter(|(a, b)| a != b).count(), 1);
    }
    #[test]
    fn refuses_broken_archives() {
        let a = build(&[vec![1u8; 4]], &NO_NAMES);
        assert!(Narc::parse(a[..a.len() - 2].to_vec()).is_err());
        let mut b = a.clone();
        b[0] = b'X';
        assert!(Narc::parse(b).is_err());
        assert!(Narc::parse(Vec::new()).is_err());
    }
}
