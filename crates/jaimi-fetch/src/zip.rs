//! Reading files out of a zip, in place: the entries stored as they are (what `torch.save` writes) and the ones
//! compressed with deflate (what release archives use). Zip64 included; no encryption, no other methods.

use std::io::{Read, Seek, SeekFrom};

struct Entry {
    name: String,
    /// where its local header starts
    local: u64,
    size: u64,
    packed: u64,
    deflated: bool,
}

pub struct Zip<R> {
    r: R,
    entries: Vec<Entry>,
}

impl<R: Read + Seek> Zip<R> {
    pub fn open(mut r: R) -> Result<Self, String> {
        let io = |e: std::io::Error| e.to_string();
        let len = r.seek(SeekFrom::End(0)).map_err(io)?;
        let tail_len = len.min(65_557);
        let mut tail = vec![0u8; tail_len as usize];
        r.seek(SeekFrom::Start(len - tail_len)).map_err(io)?;
        r.read_exact(&mut tail).map_err(io)?;
        let eocd = (0..tail.len().saturating_sub(21))
            .rev()
            .find(|&i| tail[i..i + 4] == [0x50, 0x4b, 0x05, 0x06])
            .ok_or("not a zip file")?;
        let e = &tail[eocd..];
        let mut count = le16(e, 10);
        let mut cd_size = le32(e, 12);
        let mut cd_at = le32(e, 16);
        if count == 0xffff || cd_size == 0xffff_ffff || cd_at == 0xffff_ffff {
            // zip64: the locator sits just before the end record
            let loc = eocd.checked_sub(20).ok_or("bad zip64")?;
            if tail[loc..loc + 4] != [0x50, 0x4b, 0x06, 0x07] {
                return Err("bad zip64 locator".into());
            }
            let rec_at = le64(&tail, loc + 8);
            let mut rec = [0u8; 56];
            r.seek(SeekFrom::Start(rec_at)).map_err(io)?;
            r.read_exact(&mut rec).map_err(io)?;
            count = le64(&rec, 32);
            cd_size = le64(&rec, 40);
            cd_at = le64(&rec, 48);
        }
        if cd_size > len {
            return Err("bad zip directory".into());
        }
        let mut cd = vec![0u8; cd_size as usize];
        r.seek(SeekFrom::Start(cd_at)).map_err(io)?;
        r.read_exact(&mut cd).map_err(io)?;
        let mut entries = Vec::new();
        let mut i = 0usize;
        for _ in 0..count {
            if cd.get(i..i + 46).is_none_or(|h| h[..4] != [0x50, 0x4b, 0x01, 0x02]) {
                return Err("bad zip directory".into());
            }
            let method = le16(&cd, i + 10);
            let mut packed = le32(&cd, i + 20);
            let mut size = le32(&cd, i + 24);
            let name_len = le16(&cd, i + 28) as usize;
            let extra_len = le16(&cd, i + 30) as usize;
            let comment_len = le16(&cd, i + 32) as usize;
            let mut local = le32(&cd, i + 42);
            let x_end = i + 46 + name_len + extra_len;
            if x_end > cd.len() {
                return Err("bad zip directory".into());
            }
            let name = String::from_utf8_lossy(&cd[i + 46..i + 46 + name_len]).to_string();
            // zip64 sizes and offset in the extra field, in this order, for each one that didn't fit
            let mut x = i + 46 + name_len;
            while x + 4 <= x_end {
                let id = le16(&cd, x);
                let n = le16(&cd, x + 2) as usize;
                if id == 1 {
                    let mut p = x + 4;
                    let mut next = || {
                        let v = if p + 8 <= x_end { le64(&cd, p) } else { 0 };
                        p += 8;
                        v
                    };
                    if size == 0xffff_ffff {
                        size = next();
                    }
                    if packed == 0xffff_ffff {
                        packed = next();
                    }
                    if local == 0xffff_ffff {
                        local = next();
                    }
                }
                x += 4 + n;
            }
            let deflated = match method {
                0 => false,
                8 => true,
                m => return Err(format!("{name} is packed in a way this can't read ({m})")),
            };
            entries.push(Entry { name, local, size, packed, deflated });
            i += 46 + name_len + extra_len + comment_len;
        }
        Ok(Zip { r, entries })
    }

    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.entries.iter().map(|e| e.name.as_str())
    }

    /// The bytes of `name`, unpacked.
    pub fn read(&mut self, name: &str) -> Result<Vec<u8>, String> {
        let io = |e: std::io::Error| e.to_string();
        let e = self.entries.iter().find(|e| e.name == name).ok_or(format!("no {name} in the zip"))?;
        let mut h = [0u8; 30];
        self.r.seek(SeekFrom::Start(e.local)).map_err(io)?;
        self.r.read_exact(&mut h).map_err(io)?;
        if h[..4] != [0x50, 0x4b, 0x03, 0x04] {
            return Err("bad zip entry".into());
        }
        let skip = le16(&h, 26) + le16(&h, 28);
        self.r.seek(SeekFrom::Start(e.local + 30 + skip)).map_err(io)?;
        let mut raw = vec![0u8; if e.deflated { e.packed } else { e.size } as usize];
        self.r.read_exact(&mut raw).map_err(io)?;
        if !e.deflated {
            return Ok(raw);
        }
        let out = miniz_oxide::inflate::decompress_to_vec_with_limit(&raw, e.size as usize)
            .map_err(|err| format!("{name}: {err:?}"))?;
        if out.len() as u64 != e.size {
            return Err(format!("{name} came out the wrong size"));
        }
        Ok(out)
    }
}

fn le16(b: &[u8], i: usize) -> u64 {
    u64::from(u16::from_le_bytes([b[i], b[i + 1]]))
}

fn le32(b: &[u8], i: usize) -> u64 {
    u64::from(u32::from_le_bytes(b[i..i + 4].try_into().expect("4 bytes")))
}

fn le64(b: &[u8], i: usize) -> u64 {
    u64::from_le_bytes(b[i..i + 8].try_into().expect("8 bytes"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    /// A zip with one stored and one deflated file, laid out by hand.
    fn sample() -> Vec<u8> {
        let files: [(&str, &[u8], bool); 2] =
            [("a.txt", b"hello hello hello", false), ("dir/b.dll", &[7u8; 3000], true)];
        let mut out = vec![];
        let mut dir = vec![];
        for (name, data, deflate) in files {
            let body = if deflate { miniz_oxide::deflate::compress_to_vec(data, 6) } else { data.to_vec() };
            let local = out.len() as u32;
            let method: u16 = if deflate { 8 } else { 0 };
            let common = |v: &mut Vec<u8>| {
                v.extend(20u16.to_le_bytes()); // version needed
                v.extend(0u16.to_le_bytes()); // flags
                v.extend(method.to_le_bytes());
                v.extend([0u8; 8]); // time, date, crc (not checked here)
                v.extend((body.len() as u32).to_le_bytes());
                v.extend((data.len() as u32).to_le_bytes());
                v.extend((name.len() as u16).to_le_bytes());
            };
            out.extend([0x50, 0x4b, 0x03, 0x04]);
            common(&mut out);
            out.extend(0u16.to_le_bytes());
            out.extend(name.as_bytes());
            out.extend(&body);
            dir.extend([0x50, 0x4b, 0x01, 0x02]);
            dir.extend(20u16.to_le_bytes()); // made by
            common(&mut dir);
            dir.extend([0u8; 12]); // extra, comment, disk, attributes
            dir.extend(local.to_le_bytes());
            dir.extend(name.as_bytes());
        }
        let at = out.len() as u32;
        out.extend(&dir);
        out.extend([0x50, 0x4b, 0x05, 0x06, 0, 0, 0, 0, 2, 0, 2, 0]);
        out.extend((dir.len() as u32).to_le_bytes());
        out.extend(at.to_le_bytes());
        out.extend([0, 0]);
        out
    }

    #[test]
    fn stored_and_deflated_entries() {
        let mut z = Zip::open(Cursor::new(sample())).unwrap();
        assert_eq!(z.names().collect::<Vec<_>>(), ["a.txt", "dir/b.dll"]);
        assert_eq!(z.read("a.txt").unwrap(), b"hello hello hello");
        assert_eq!(z.read("dir/b.dll").unwrap(), vec![7u8; 3000]);
        assert!(z.read("missing").is_err());
    }

    #[test]
    fn not_a_zip() {
        assert!(Zip::open(Cursor::new(b"just some text, no zip at all".to_vec())).is_err());
    }
}
