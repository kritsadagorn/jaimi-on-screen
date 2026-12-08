//! A NeMo checkpoint (`.nemo`) into the `model.safetensors` the speech engine loads, in Rust, on the user's
//! computer: the same as the engine's `tools/export_weights.py` does for the weights (every tensor of the state dict
//! as f32, under its own name; the integer step counters left out), without Python.
//!
//! A `.nemo` is a tar file; its `model_weights.ckpt` is what `torch.save` writes: a zip of a pickle
//! (`<name>/data.pkl`, see `pickle.rs`) and one raw file per storage (`<name>/data/<key>`), stored uncompressed.
//! Nothing is unpacked to disk: both are read in place.

use crate::pickle::{self, TensorRef, Val};
use jaimi_fetch::zip::Zip;
use std::collections::BTreeMap;
use std::fs::File;
use std::io::{BufWriter, Read, Seek, SeekFrom, Write};
use std::path::Path;

/// Convert `nemo` into `out` (a `model.safetensors`). Returns the number of tensors written.
pub fn export_weights(nemo: &Path, out: &Path) -> Result<usize, String> {
    let mut f = File::open(nemo).map_err(|e| format!("{}: {e}", nemo.display()))?;
    let (start, len) = tar_member(&mut f, "model_weights.ckpt")?;
    let mut zip = Zip::open(Window { f, start, len, at: 0 })?;
    let pkl_name = zip.names().find(|n| n.ends_with("/data.pkl") || *n == "data.pkl").ok_or("no data.pkl")?.to_string();
    let prefix = pkl_name.trim_end_matches("data.pkl").to_string();
    let pkl = zip.read(&pkl_name)?;
    let Val::Dict(items) = pickle::load(&pkl)? else { return Err("the checkpoint is not a state dict".into()) };

    // sorted by name, like the safetensors files Python writes (any order loads)
    let mut tensors: BTreeMap<String, TensorRef> = BTreeMap::new();
    for (k, v) in items {
        let (Val::Str(name), Val::Tensor(t)) = (k, v) else { continue };
        if matches!(
            t.kind.as_str(),
            "LongStorage" | "IntStorage" | "ShortStorage" | "CharStorage" | "ByteStorage" | "BoolStorage"
        ) {
            continue; // num_batches_tracked and the like
        }
        tensors.insert(name, t);
    }
    if tensors.is_empty() {
        return Err("no tensors in the checkpoint".into());
    }

    // header first: names, shapes and where each one's numbers go
    let mut header = String::from("{\"__metadata__\":{\"source\":");
    header.push_str(&json_string(&nemo.file_name().map(|n| n.to_string_lossy()).unwrap_or_default()));
    header.push('}');
    let mut offset = 0usize;
    for (name, t) in &tensors {
        let n: usize = t.shape.iter().product();
        let shape = t.shape.iter().map(|d| d.to_string()).collect::<Vec<_>>().join(",");
        header.push_str(&format!(
            ",{}:{{\"dtype\":\"F32\",\"shape\":[{shape}],\"data_offsets\":[{offset},{}]}}",
            json_string(name),
            offset + 4 * n
        ));
        offset += 4 * n;
    }
    header.push('}');
    while header.len() % 8 != 0 {
        header.push(' ');
    }

    let tmp = out.with_extension("part");
    let mut w = BufWriter::new(File::create(&tmp).map_err(|e| format!("{}: {e}", tmp.display()))?);
    let io = |e: std::io::Error| e.to_string();
    w.write_all(&(header.len() as u64).to_le_bytes()).map_err(io)?;
    w.write_all(header.as_bytes()).map_err(io)?;
    for t in tensors.values() {
        let raw = zip.read(&format!("{prefix}data/{}", t.key))?;
        for x in elements(&raw, t)? {
            w.write_all(&x.to_le_bytes()).map_err(io)?;
        }
    }
    w.flush().map_err(io)?;
    drop(w);
    std::fs::rename(&tmp, out).map_err(io)?;
    Ok(tensors.len())
}

/// The tensor's numbers in row-major order, as f32, from its storage.
fn elements(raw: &[u8], t: &TensorRef) -> Result<Vec<f32>, String> {
    let (size, read): (usize, fn(&[u8]) -> f32) = match t.kind.as_str() {
        "FloatStorage" => (4, |b| f32::from_le_bytes([b[0], b[1], b[2], b[3]])),
        "DoubleStorage" => (8, |b| f64::from_le_bytes(b[..8].try_into().expect("8 bytes")) as f32),
        "HalfStorage" => (2, |b| f16_to_f32(u16::from_le_bytes([b[0], b[1]]))),
        "BFloat16Storage" => (2, |b| f32::from_bits(u32::from(u16::from_le_bytes([b[0], b[1]])) << 16)),
        k => return Err(format!("tensors of {k} aren't supported")),
    };
    let n: usize = t.shape.iter().product();
    let mut out = Vec::with_capacity(n);
    let mut idx = vec![0usize; t.shape.len()];
    for _ in 0..n {
        let at = t.offset + idx.iter().zip(&t.stride).map(|(i, s)| i * s).sum::<usize>();
        let b = raw.get(at * size..(at + 1) * size).ok_or("a tensor reaches past its storage")?;
        out.push(read(b));
        // next index, last dimension fastest
        for d in (0..idx.len()).rev() {
            idx[d] += 1;
            if idx[d] < t.shape[d] {
                break;
            }
            idx[d] = 0;
        }
    }
    Ok(out)
}

fn f16_to_f32(h: u16) -> f32 {
    let sign = u32::from(h >> 15) << 31;
    let exp = u32::from((h >> 10) & 0x1f);
    let frac = u32::from(h & 0x3ff);
    let bits = match (exp, frac) {
        (0, 0) => sign,
        (0, f) => {
            // subnormal: normalise
            let mut e = 127 - 15 + 1;
            let mut f = f;
            while f & 0x400 == 0 {
                f <<= 1;
                e -= 1;
            }
            sign | (e << 23) | ((f & 0x3ff) << 13)
        }
        (0x1f, f) => sign | 0x7f80_0000 | (f << 13),
        (e, f) => sign | ((e + 127 - 15) << 23) | (f << 13),
    };
    f32::from_bits(bits)
}

fn json_string(s: &str) -> String {
    let mut o = String::with_capacity(s.len() + 2);
    o.push('"');
    for c in s.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            c if (c as u32) < 0x20 => o.push_str(&format!("\\u{:04x}", c as u32)),
            c => o.push(c),
        }
    }
    o.push('"');
    o
}

/// Where a file is inside a tar: (offset of its first byte, its length). Understands ustar names and PAX headers.
fn tar_member(f: &mut File, wanted: &str) -> Result<(u64, u64), String> {
    let io = |e: std::io::Error| e.to_string();
    let mut at = 0u64;
    let mut pax_path: Option<String> = None;
    let mut pax_size: Option<u64> = None;
    let mut h = [0u8; 512];
    loop {
        f.seek(SeekFrom::Start(at)).map_err(io)?;
        if f.read_exact(&mut h).is_err() || h.iter().all(|&b| b == 0) {
            return Err(format!("{wanted} isn't in the archive"));
        }
        let field = |a: usize, b: usize| {
            let s = &h[a..b];
            let end = s.iter().position(|&c| c == 0).unwrap_or(s.len());
            String::from_utf8_lossy(&s[..end]).to_string()
        };
        let octal = |a: usize, b: usize| u64::from_str_radix(field(a, b).trim(), 8).ok();
        let kind = h[156];
        let mut size = octal(124, 136).ok_or("bad tar header")?;
        let mut name = field(0, 100);
        let prefix = field(345, 500);
        if &h[257..262] == b"ustar" && !prefix.is_empty() {
            name = format!("{prefix}/{name}");
        }
        if let Some(s) = pax_size.take() {
            size = s;
        }
        if let Some(p) = pax_path.take() {
            name = p;
        }
        let data = at + 512;
        match kind {
            b'x' => {
                // PAX records for the next member: "<len> key=value\n"
                let mut rec = vec![0u8; size as usize];
                f.read_exact(&mut rec).map_err(io)?;
                for line in String::from_utf8_lossy(&rec).lines() {
                    let Some((_, kv)) = line.split_once(' ') else { continue };
                    match kv.split_once('=') {
                        Some(("path", v)) => pax_path = Some(v.to_string()),
                        Some(("size", v)) => pax_size = v.parse().ok(),
                        _ => {}
                    }
                }
            }
            b'0' | 0 if name.trim_start_matches("./") == wanted => return Ok((data, size)),
            _ => {}
        }
        at = data + size.div_ceil(512) * 512;
    }
}

/// A slice of a file, read as a file of its own.
struct Window {
    f: File,
    start: u64,
    len: u64,
    at: u64,
}

impl Read for Window {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        let left = self.len.saturating_sub(self.at);
        let n = (buf.len() as u64).min(left) as usize;
        if n == 0 {
            return Ok(0);
        }
        self.f.seek(SeekFrom::Start(self.start + self.at))?;
        let got = self.f.read(&mut buf[..n])?;
        self.at += got as u64;
        Ok(got)
    }
}

impl Seek for Window {
    fn seek(&mut self, pos: SeekFrom) -> std::io::Result<u64> {
        let to = match pos {
            SeekFrom::Start(p) => p as i128,
            SeekFrom::End(d) => self.len as i128 + d as i128,
            SeekFrom::Current(d) => self.at as i128 + d as i128,
        };
        if to < 0 {
            return Err(std::io::Error::new(std::io::ErrorKind::InvalidInput, "seek before start"));
        }
        self.at = to as u64;
        Ok(self.at)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strided_tensors_come_out_row_major() {
        // storage 0..6 as f32; a transposed 3x2 view of a 2x3 matrix
        let raw: Vec<u8> = (0..6).flat_map(|i| (i as f32).to_le_bytes()).collect();
        let t = TensorRef {
            kind: "FloatStorage".into(),
            key: "0".into(),
            offset: 0,
            shape: vec![3, 2],
            stride: vec![1, 3],
        };
        assert_eq!(elements(&raw, &t).unwrap(), [0.0, 3.0, 1.0, 4.0, 2.0, 5.0]);
        let t = TensorRef { kind: "FloatStorage".into(), key: "0".into(), offset: 4, shape: vec![2], stride: vec![1] };
        assert_eq!(elements(&raw, &t).unwrap(), [4.0, 5.0]);
        let t = TensorRef { kind: "FloatStorage".into(), key: "0".into(), offset: 5, shape: vec![2], stride: vec![1] };
        assert!(elements(&raw, &t).is_err());
    }

    #[test]
    fn half_floats() {
        for (h, f) in
            [(0x3c00u16, 1.0f32), (0xc000, -2.0), (0x0000, 0.0), (0x3555, 0.333_251_95), (0x0001, 5.960_464_5e-8)]
        {
            assert_eq!(f16_to_f32(h), f, "{h:#x}");
        }
        assert!(f16_to_f32(0x7c00).is_infinite());
    }

    #[test]
    fn names_are_escaped_in_the_header() {
        assert_eq!(json_string("a\"b\\c"), "\"a\\\"b\\\\c\"");
    }
}
