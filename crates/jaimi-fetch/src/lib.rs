//! Jaimi's downloads. Every file is pinned by its size and SHA-256, so what runs is exactly what was checked when
//! Jaimi was released; a changed file upstream is an error, not a surprise. Nothing is downloaded until the user asks.

pub mod zip;

use std::fs;
use std::io::{Read, Write};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

/// One file to download.
pub struct File {
    pub name: &'static str,
    pub url: &'static str,
    pub sha256: &'static str,
    pub size: u64,
}

/// Fetch `f` into `path`, checking its size and SHA-256 on the way; `progress` gets the bytes so far. Setting
/// `cancel` stops it. Until the check passes the bytes live in `<path>.download`, so `path` is never half a file.
pub fn download(f: &File, path: &Path, progress: &mut dyn FnMut(u64), cancel: &AtomicBool) -> Result<(), String> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_connect(Some(Duration::from_secs(20)))
        .timeout_recv_response(Some(Duration::from_secs(30)))
        .timeout_per_read(Some(Duration::from_secs(30)))
        .user_agent("jaimi")
        .build()
        .into();
    let resp = agent.get(f.url).call().map_err(|e| format!("{}: {e}", f.name))?;
    let mut body = resp.into_body().into_with_config().limit(f.size + 1).reader();
    let tmp = partial(path);
    let mut out = fs::File::create(&tmp).map_err(|e| e.to_string())?;
    let mut hash = ring::digest::Context::new(&ring::digest::SHA256);
    let mut buf = vec![0u8; 64 * 1024];
    let mut got = 0u64;
    let result = loop {
        if cancel.load(Ordering::Relaxed) {
            break Err("cancelled".to_string());
        }
        let n = match body.read(&mut buf) {
            Ok(0) => break Ok(()),
            Ok(n) => n,
            Err(e) => break Err(format!("{}: {e}", f.name)),
        };
        hash.update(&buf[..n]);
        if let Err(e) = out.write_all(&buf[..n]) {
            break Err(e.to_string());
        }
        got += n as u64;
        progress(got);
    };
    drop(out);
    let checked = result.and_then(|()| {
        let sum = hex(hash.finish().as_ref());
        if got != f.size || sum != f.sha256 {
            Err(format!("{} didn't match what was expected (size {got}, sha256 {sum})", f.name))
        } else {
            Ok(())
        }
    });
    match checked {
        Ok(()) => fs::rename(&tmp, path).map_err(|e| e.to_string()),
        Err(e) => {
            let _ = fs::remove_file(&tmp);
            Err(e)
        }
    }
}

/// Where `download` keeps a file until it has been checked.
pub fn partial(path: &Path) -> std::path::PathBuf {
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(".download");
    path.with_file_name(name)
}

pub fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sha256_in_hex() {
        let d = ring::digest::digest(&ring::digest::SHA256, b"abc");
        assert_eq!(hex(d.as_ref()), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
    }

    #[test]
    fn the_partial_file_sits_beside_the_real_one() {
        assert_eq!(partial(Path::new("a/model.gguf")), Path::new("a/model.gguf.download"));
        assert_eq!(partial(Path::new("config.json")), Path::new("config.json.download"));
    }
}
