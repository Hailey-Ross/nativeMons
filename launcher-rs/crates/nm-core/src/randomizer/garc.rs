//! GARC, Game Freak's 3DS archive: a list of entries, each one or more files. Changed in place, or rebuilt when a
//! file's length changes.

use std::collections::HashMap;

use super::romfs::{u16_at, u32_at};

#[derive(Clone, Debug)]
pub struct Garc {
    pub data: Vec<u8>,
    /// Per entry, its files as (start, length) in `data`.
    entries: Vec<Vec<(usize, usize)>>,
    /// Per entry, where each file's (start, end, length) record sits.
    records: Vec<Vec<usize>>,
}

impl Garc {
    pub fn parse(data: Vec<u8>) -> Result<Garc, String> {
        let bad = |what: &str| format!("The archive doesn't read ({}).", what);
        if data.get(0..4) != Some(b"CRAG") { return Err(bad("no GARC mark")); }
        let head = u32_at(&data, 4).ok_or_else(|| bad("header"))? as usize;
        if u16_at(&data, 8) != Some(0xFEFF) { return Err(bad("byte order")); }
        let version = u16_at(&data, 0x0A).ok_or_else(|| bad("version"))?;
        if version != 0x0400 && version != 0x0600 { return Err(bad("version")); }
        let data_at = u32_at(&data, 0x10).ok_or_else(|| bad("data offset"))? as usize;
        if data.get(head..head + 4) != Some(b"OTAF") { return Err(bad("no FATO")); }
        let fato_len = u32_at(&data, head + 4).ok_or_else(|| bad("FATO"))? as usize;
        let count = u16_at(&data, head + 8).ok_or_else(|| bad("FATO"))? as usize;
        let fatb = head + fato_len;
        if data.get(fatb..fatb + 4) != Some(b"BTAF") { return Err(bad("no FATB")); }
        let mut entries = Vec::with_capacity(count);
        let mut records = Vec::with_capacity(count);
        for i in 0..count {
            let rel = u32_at(&data, head + 0x0C + i * 4).ok_or_else(|| bad("FATO entry"))? as usize;
            let mut at = fatb + 0x0C + rel;
            let vector = u32_at(&data, at).ok_or_else(|| bad("FATB entry"))?;
            at += 4;
            let mut files = Vec::new();
            let mut recs = Vec::new();
            for bit in 0..32 {
                if vector & (1 << bit) == 0 { continue; }
                let start = u32_at(&data, at).ok_or_else(|| bad("FATB entry"))? as usize;
                let len = u32_at(&data, at + 8).ok_or_else(|| bad("FATB entry"))? as usize;
                at += 12;
                let from = data_at.checked_add(start).ok_or_else(|| bad("file offset"))?;
                if from.checked_add(len).is_none_or(|end| end > data.len()) { return Err(bad("a file runs past its end")); }
                files.push((from, len));
                recs.push(at - 12);
            }
            entries.push(files);
            records.push(recs);
        }
        if data_at.checked_sub(0x0C).and_then(|x| data.get(x..x + 4)) != Some(b"BMIF") { return Err(bad("no FIMB")); }
        Ok(Garc { data, entries, records })
    }
    /// Replaces some entries' first files: in place when each keeps its length, else by a rebuild.
    pub fn replace(&mut self, new: HashMap<usize, Vec<u8>>) -> Result<(), String> {
        if new.iter().all(|(&i, b)| self.span(i).is_some_and(|s| s.1 == b.len())) {
            for (i, b) in new { self.file_mut(i).unwrap().copy_from_slice(&b); }
            return Ok(());
        }
        *self = self.rebuild(&new)?;
        Ok(())
    }
    /// The same archive with some entries' first files replaced: every file is laid out again, in order, padded as
    /// the archive pads, with its records, the data size and the largest-file fields set to match.
    pub fn rebuild(&self, new: &HashMap<usize, Vec<u8>>) -> Result<Garc, String> {
        let d = &self.data;
        let data_at = u32_at(d, 0x10).unwrap_or(0) as usize;
        let v6 = u16_at(d, 0x0A) == Some(0x0600);
        let pad = if v6 { u32_at(d, 0x20).unwrap_or(4).max(1) as usize } else { 4 };
        let mut head = d[..data_at].to_vec();
        let mut blob: Vec<u8> = Vec::with_capacity(d.len() - data_at);
        let (mut largest, mut largest_padded) = (0, 0);
        for (i, files) in self.entries.iter().enumerate() {
            for (k, &(a, n)) in files.iter().enumerate() {
                let bytes = match new.get(&i) { Some(b) if k == 0 => &b[..], _ => &d[a..a + n] };
                let start = blob.len();
                blob.extend_from_slice(bytes);
                while !blob.len().is_multiple_of(pad) { blob.push(0xFF); }
                let r = self.records[i][k];
                for (o, v) in [(0, start), (4, blob.len()), (8, bytes.len())] { head[r + o..r + o + 4].copy_from_slice(&(v as u32).to_le_bytes()); }
                largest = largest.max(bytes.len());
                largest_padded = largest_padded.max(blob.len() - start);
            }
        }
        let put = |h: &mut Vec<u8>, at: usize, v: usize| h[at..at + 4].copy_from_slice(&(v as u32).to_le_bytes());
        put(&mut head, data_at - 4, blob.len());
        put(&mut head, 0x14, data_at + blob.len());
        if v6 { put(&mut head, 0x18, largest_padded); put(&mut head, 0x1C, largest); } else { put(&mut head, 0x18, largest); }
        head.extend(blob);
        Garc::parse(head)
    }
    pub fn len(&self) -> usize { self.entries.len() }
    pub fn is_empty(&self) -> bool { self.entries.is_empty() }
    /// An entry's first file.
    pub fn file(&self, i: usize) -> Option<&[u8]> { self.entries.get(i)?.first().map(|&(a, n)| &self.data[a..a + n]) }
    pub fn file_mut(&mut self, i: usize) -> Option<&mut [u8]> { let &(a, n) = self.entries.get(i)?.first()?; Some(&mut self.data[a..a + n]) }
    /// All of an entry's files.
    pub fn all(&self, i: usize) -> Vec<&[u8]> { self.entries.get(i).map_or(Vec::new(), |e| e.iter().map(|&(a, n)| &self.data[a..a + n]).collect()) }
    /// An entry's first file as (start in `data`, length).
    pub fn span(&self, i: usize) -> Option<(usize, usize)> { self.entries.get(i)?.first().copied() }
    pub fn lengths(&self) -> Vec<Vec<usize>> { self.entries.iter().map(|e| e.iter().map(|x| x.1).collect()).collect() }
    /// Entries holding more than one file are left alone by every randomizer.
    pub fn single(&self, i: usize) -> bool { self.entries.get(i).is_some_and(|e| e.len() == 1) }
}

/// A two-letter pack inside some GARC files ("EA", "WD"...): its files' (start, length) within the pack.
pub fn mini(pack: &[u8], id: &[u8; 2]) -> Option<Vec<(usize, usize)>> {
    if pack.get(0..2)? != id { return None; }
    let count = u16_at(pack, 2)? as usize;
    let mut out = Vec::with_capacity(count);
    for i in 0..count {
        let (a, b) = (u32_at(pack, 4 + i * 4)? as usize, u32_at(pack, 8 + i * 4)? as usize);
        if b < a || b > pack.len() { return None; }
        out.push((a, b - a));
    }
    Some(out)
}

/// An archive of the given single files, for tests (version 4, files padded to 4 bytes with 0xFF).
#[cfg(test)]
pub(crate) fn build(files: &[Vec<u8>]) -> Vec<u8> {
    let n = files.len();
    let mut fato = Vec::new();
    fato.extend_from_slice(b"OTAF");
    fato.extend_from_slice(&((0x0C + n * 4) as u32).to_le_bytes());
    fato.extend_from_slice(&(n as u16).to_le_bytes());
    fato.extend_from_slice(&0xFFFFu16.to_le_bytes());
    let mut fatb = Vec::new();
    let mut blob = Vec::new();
    for (i, f) in files.iter().enumerate() {
        fato.extend_from_slice(&((i * 16) as u32).to_le_bytes());
        let start = blob.len() as u32;
        blob.extend_from_slice(f);
        while !blob.len().is_multiple_of(4) { blob.push(0xFF); }
        for v in [1u32, start, blob.len() as u32, f.len() as u32] { fatb.extend_from_slice(&v.to_le_bytes()); }
    }
    let mut out = Vec::new();
    out.extend_from_slice(b"CRAG");
    out.extend_from_slice(&0x1Cu32.to_le_bytes());
    out.extend_from_slice(&0xFEFFu16.to_le_bytes());
    out.extend_from_slice(&0x0400u16.to_le_bytes());
    out.extend_from_slice(&4u32.to_le_bytes());
    let data_at = 0x1C + fato.len() + 0x0C + fatb.len() + 0x0C;
    out.extend_from_slice(&(data_at as u32).to_le_bytes());
    out.extend_from_slice(&((data_at + blob.len()) as u32).to_le_bytes());
    out.extend_from_slice(&(files.iter().map(|f| f.len()).max().unwrap_or(0) as u32).to_le_bytes());
    out.extend(fato);
    out.extend_from_slice(b"BTAF");
    out.extend_from_slice(&((0x0C + fatb.len()) as u32).to_le_bytes());
    out.extend_from_slice(&(n as u32).to_le_bytes());
    out.extend(fatb);
    out.extend_from_slice(b"BMIF");
    out.extend_from_slice(&0x0Cu32.to_le_bytes());
    out.extend_from_slice(&(blob.len() as u32).to_le_bytes());
    out.extend(blob);
    out
}

/// A two-letter pack of the given files, for tests.
#[cfg(test)]
pub(crate) fn build_mini(id: &[u8; 2], files: &[Vec<u8>]) -> Vec<u8> {
    let mut out = id.to_vec();
    out.extend_from_slice(&(files.len() as u16).to_le_bytes());
    let mut at = 4 + 4 * (files.len() + 1);
    for f in files { out.extend_from_slice(&(at as u32).to_le_bytes()); at += f.len().div_ceil(4) * 4; }
    out.extend_from_slice(&(at as u32).to_le_bytes());
    for f in files { out.extend_from_slice(f); while !out.len().is_multiple_of(4) { out.push(0); } }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reads_and_changes_in_place() {
        let raw = build(&[vec![1, 2, 3], vec![4; 8], vec![]]);
        let mut g = Garc::parse(raw.clone()).unwrap();
        assert_eq!(g.len(), 3);
        assert_eq!(g.file(0), Some(&[1u8, 2, 3][..]));
        assert_eq!(g.file(1), Some(&[4u8; 8][..]));
        assert_eq!(g.file(2), Some(&[][..]));
        assert!(g.file(3).is_none());
        g.file_mut(1).unwrap()[0] = 9;
        assert_eq!(g.data.len(), raw.len());
        let again = Garc::parse(g.data.clone()).unwrap();
        assert_eq!(again.file(1).unwrap()[0], 9);
        assert_eq!(again.file(0), Some(&[1u8, 2, 3][..]));
    }
    #[test]
    fn rebuilds_with_new_lengths() {
        let raw = build(&[vec![1, 2, 3], vec![4; 8], vec![5; 5]]);
        let g = Garc::parse(raw.clone()).unwrap();
        let same = g.rebuild(&HashMap::new()).unwrap();
        assert_eq!(same.data, raw);
        let new = g.rebuild(&[(1, vec![6; 13])].into()).unwrap();
        assert_eq!(new.lengths(), vec![vec![3], vec![13], vec![5]]);
        assert_eq!((new.file(0).unwrap(), new.file(1).unwrap(), new.file(2).unwrap()), (&[1u8, 2, 3][..], &[6u8; 13][..], &[5u8; 5][..]));
        assert_eq!(u32_at(&new.data, 0x14), Some(new.data.len() as u32));
        assert_eq!(u32_at(&new.data, 0x18), Some(13));
        let data_at = u32_at(&new.data, 0x10).unwrap() as usize;
        assert_eq!(u32_at(&new.data, data_at - 4), Some((new.data.len() - data_at) as u32));
        assert_eq!(new.span(2).unwrap().0 % 4, 0);
    }
    #[test]
    fn refuses_broken_archives() {
        assert!(Garc::parse(vec![0; 64]).is_err());
        let mut raw = build(&[vec![1; 4]]);
        let at = raw.len() - 4;
        raw.truncate(at);
        assert!(Garc::parse(raw).is_err());
    }
    #[test]
    fn mini_packs() {
        let p = build_mini(b"EA", &[vec![1, 2], vec![3; 5]]);
        let m = mini(&p, b"EA").unwrap();
        assert_eq!(m.len(), 2);
        // A pack's files are padded to 4 bytes, and read with their padding.
        assert_eq!(&p[m[1].0..m[1].0 + m[1].1], &[3, 3, 3, 3, 3, 0, 0, 0]);
        assert!(mini(&p, b"WD").is_none());
    }
}
