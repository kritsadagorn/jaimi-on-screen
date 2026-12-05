//! Builds the Slint UI (with its translations) and the same translations for text made in Rust, and gives the
//! Windows program its icon.

use std::{
    env, fs,
    path::{Path, PathBuf},
};

fn main() {
    let manifest = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let translations = manifest.join("translations");

    // the UI, with every catalog built in (`@tr("…")` in ui/*.slint)
    let config = slint_build::CompilerConfiguration::new()
        .with_bundled_translations(&translations)
        .with_default_translation_context(slint_build::DefaultTranslationContext::None);
    slint_build::compile_with_config("ui/app.slint", config).expect("ui/app.slint");

    // the same catalogs for `tr!("…")` in Rust (src/i18n.rs)
    catalogs(&translations);

    // Windows: give jaimi.exe its icon (Explorer, tray). Checked on the target, not the host, so a cross build
    // from Linux gets it too (windres with mingw-w64; rc.exe with MSVC). Resource id 1 is what the tray loads.
    if env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let ico = manifest.join("../../assets/mascot/icon/jaimi.ico");
        let ico = ico.canonicalize().expect("assets/mascot/icon/jaimi.ico");
        println!("cargo:rerun-if-changed={}", ico.display());
        let rc = PathBuf::from(env::var("OUT_DIR").unwrap()).join("jaimi.rc");
        // forward slashes: both windres and rc.exe accept them, and they need no escaping in an .rc string
        fs::write(&rc, format!("1 ICON \"{}\"\n", ico.display().to_string().replace('\\', "/"))).unwrap();
        embed_resource::compile(&rc, embed_resource::NONE).manifest_optional().expect("embedding icon");
    }
}

/// Writes `OUT_DIR/catalogs.rs`: for each `translations/<lang>/LC_MESSAGES/jaimi.po`, its (English, translation)
/// pairs sorted by the English text, for a binary search at run time.
fn catalogs(dir: &Path) {
    println!("cargo:rerun-if-changed={}", dir.display());
    let mut langs: Vec<(String, Vec<(String, String)>)> = vec![];
    for entry in fs::read_dir(dir).expect("translations/") {
        let path = entry.expect("translations/").path();
        let po = path.join("LC_MESSAGES").join("jaimi.po");
        if !po.is_file() {
            continue;
        }
        println!("cargo:rerun-if-changed={}", po.display());
        let lang = path.file_name().unwrap().to_string_lossy().into_owned();
        let mut pairs: Vec<(String, String)> = parse_po(&fs::read_to_string(&po).expect("reading a .po file"))
            .into_iter()
            .filter(|(_, s)| !s.is_empty())
            .collect();
        pairs.sort();
        pairs.dedup_by(|a, b| a.0 == b.0);
        langs.push((lang, pairs));
    }
    langs.sort();
    let mut out = String::from(
        "/// (language code, [(English, translation)] sorted by English), from translations/*/LC_MESSAGES/jaimi.po\n\
         pub static CATALOGS: &[(&str, &[(&str, &str)])] = &[\n",
    );
    for (lang, pairs) in &langs {
        out += &format!("    ({lang:?}, &[\n");
        for (id, s) in pairs {
            out += &format!("        ({id:?}, {s:?}),\n");
        }
        out += "    ]),\n";
    }
    out += "];\n";
    fs::write(PathBuf::from(env::var("OUT_DIR").unwrap()).join("catalogs.rs"), out).unwrap();
}

/// The msgid/msgstr pairs of a gettext catalog. Jaimi uses no contexts or plural forms; fuzzy entries (not
/// checked by a translator yet) and the header are left out.
fn parse_po(text: &str) -> Vec<(String, String)> {
    #[derive(PartialEq)]
    enum Part {
        None,
        Id,
        Str,
    }
    let mut out = vec![];
    let (mut id, mut s, mut part) = (String::new(), String::new(), Part::None);
    // "#, fuzzy" comes before the msgid it is about
    let (mut fuzzy_next, mut fuzzy) = (false, false);
    for line in text.lines().map(str::trim) {
        if let Some(r) = line.strip_prefix("msgid ") {
            if !id.is_empty() && !fuzzy {
                out.push((std::mem::take(&mut id), std::mem::take(&mut s)));
            }
            (id, s, part) = (unquote(r), String::new(), Part::Id);
            (fuzzy, fuzzy_next) = (fuzzy_next, false);
        } else if let Some(r) = line.strip_prefix("msgstr ") {
            s = unquote(r);
            part = Part::Str;
        } else if line.starts_with('"') {
            match part {
                Part::Id => id += &unquote(line),
                Part::Str => s += &unquote(line),
                Part::None => {}
            }
        } else {
            fuzzy_next |= line.starts_with("#,") && line.contains("fuzzy");
            part = Part::None;
        }
    }
    if !id.is_empty() && !fuzzy {
        out.push((id, s));
    }
    out
}

/// A quoted .po string without its quotes, escapes resolved.
fn unquote(q: &str) -> String {
    let q = q.trim();
    let inner = q.strip_prefix('"').and_then(|q| q.strip_suffix('"')).unwrap_or(q);
    let mut out = String::new();
    let mut chars = inner.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('n') => out.push('\n'),
            Some('t') => out.push('\t'),
            Some(o) => out.push(o),
            None => {}
        }
    }
    out
}
