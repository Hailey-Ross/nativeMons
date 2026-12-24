//! LZ11, the compression many 3DS game files use: 0x11, a 24-bit size, then groups of eight items, each a literal
//! byte or a copy of earlier output.

pub fn is_packed(d: &[u8]) -> bool { d.len() >= 4 && d[0] == 0x11 }

pub fn unpack(d: &[u8]) -> Result<Vec<u8>, String> {
    let bad = || "A packed file doesn't unpack.".to_string();
    if !is_packed(d) { return Err(bad()); }
    let (mut size, mut at) = (u32::from_le_bytes([d[1], d[2], d[3], 0]) as usize, 4);
    if size == 0 {
        size = u32::from_le_bytes(d.get(4..8).ok_or_else(bad)?.try_into().unwrap()) as usize;
        at = 8;
    }
    if size > 64 << 20 { return Err(bad()); }
    let mut out = Vec::with_capacity(size);
    let byte = |at: &mut usize| -> Result<u8, String> { let b = *d.get(*at).ok_or_else(bad)?; *at += 1; Ok(b) };
    while out.len() < size {
        let flags = byte(&mut at)?;
        for bit in (0..8).rev() {
            if out.len() >= size { break; }
            if flags & (1 << bit) == 0 { out.push(byte(&mut at)?); continue; }
            let b0 = byte(&mut at)? as usize;
            let (len, disp) = match b0 >> 4 {
                0 => { let (b1, b2) = (byte(&mut at)? as usize, byte(&mut at)? as usize); (((b0 & 0xF) << 4 | b1 >> 4) + 0x11, ((b1 & 0xF) << 8 | b2) + 1) }
                1 => {
                    let (b1, b2, b3) = (byte(&mut at)? as usize, byte(&mut at)? as usize, byte(&mut at)? as usize);
                    (((b0 & 0xF) << 12 | b1 << 4 | b2 >> 4) + 0x111, ((b2 & 0xF) << 8 | b3) + 1)
                }
                n => { let b1 = byte(&mut at)? as usize; (n + 1, ((b0 & 0xF) << 8 | b1) + 1) }
            };
            if disp > out.len() || out.len() + len > size { return Err(bad()); }
            for _ in 0..len { out.push(out[out.len() - disp]); }
        }
    }
    Ok(out)
}

/// Greedy compression with a hash chain over the 4 KB window.
pub fn pack(d: &[u8]) -> Vec<u8> {
    const WINDOW: usize = 0x1000;
    const MAX: usize = 0x10110;
    let mut out = vec![0x11];
    if !d.is_empty() && d.len() < 1 << 24 { out.extend_from_slice(&(d.len() as u32).to_le_bytes()[..3]); } else { out.extend_from_slice(&[0, 0, 0]); out.extend_from_slice(&(d.len() as u32).to_le_bytes()); }
    let key = |i: usize| (d[i] as usize) << 16 | (d[i + 1] as usize) << 8 | d[i + 2] as usize;
    let mut head = vec![usize::MAX; 1 << 16];
    let mut prev = vec![usize::MAX; d.len()];
    let hash = |k: usize| (k.wrapping_mul(2654435761) >> 8) & 0xFFFF;
    let insert = |i: usize, head: &mut [usize], prev: &mut [usize]| { if i + 3 <= d.len() { let h = hash(key(i)); prev[i] = head[h]; head[h] = i; } };
    let (mut i, mut flag_at, mut bit) = (0, 0, 8);
    while i < d.len() {
        if bit == 8 { flag_at = out.len(); out.push(0); bit = 0; }
        let (mut best, mut best_at) = (0, 0);
        if i + 3 <= d.len() {
            let mut c = head[hash(key(i))];
            let mut tries = 0;
            while c != usize::MAX && i - c <= WINDOW && tries < 128 {
                let limit = (d.len() - i).min(MAX);
                let mut n = 0;
                while n < limit && d[c + n] == d[i + n] { n += 1; }
                if n > best { best = n; best_at = c; if n == limit { break; } }
                c = prev[c];
                tries += 1;
            }
        }
        if best >= 3 {
            out[flag_at] |= 0x80 >> bit;
            let disp = i - best_at - 1;
            if best <= 0x10 { out.extend_from_slice(&[((best - 1) << 4 | disp >> 8) as u8, disp as u8]); }
            else if best <= 0x110 { let l = best - 0x11; out.extend_from_slice(&[(l >> 4) as u8, ((l & 0xF) << 4 | disp >> 8) as u8, disp as u8]); }
            else { let l = best - 0x111; out.extend_from_slice(&[(0x10 | l >> 12) as u8, (l >> 4) as u8, ((l & 0xF) << 4 | disp >> 8) as u8, disp as u8]); }
            for k in i..i + best { insert(k, &mut head, &mut prev); }
            i += best;
        } else {
            out.push(d[i]);
            insert(i, &mut head, &mut prev);
            i += 1;
        }
        bit += 1;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reads_every_kind_of_copy() {
        // "ab", then a 2-byte copy of length 4, a 3-byte copy of length 0x11 and a 4-byte copy of length 0x111.
        let mut s = vec![0x11, 0, 0, 0, 0b0011_1000, b'a', b'b', 0x30, 0x01, 0x00, 0x00, 0x01, 0x10, 0x00, 0x00, 0x01];
        let size = 2 + 4 + 0x11 + 0x111;
        s[1..4].copy_from_slice(&(size as u32).to_le_bytes()[..3]);
        let out = unpack(&s).unwrap();
        assert_eq!(out.len(), size);
        assert!(out.chunks(2).all(|c| c == b"ab" || c == b"a"));
        assert!(unpack(&s[..10]).is_err());
        assert!(unpack(&[0x10, 1, 0, 0, 0]).is_err());
    }
    #[test]
    fn packs_and_unpacks_back() {
        let mut rng = super::super::Rng::new(9);
        let mut d: Vec<u8> = (0..6000).map(|_| (rng.below(6) * 40) as u8).collect();
        d.extend(std::iter::repeat_n(7u8, 70000));
        d.extend((0..300u32).map(|x| x as u8));
        let p = pack(&d);
        assert!(p.len() < d.len() / 4);
        assert_eq!(unpack(&p).unwrap(), d);
        assert_eq!(unpack(&pack(&[])).unwrap(), Vec::<u8>::new());
        assert_eq!(unpack(&pack(&[1, 2])).unwrap(), vec![1, 2]);
    }
}
