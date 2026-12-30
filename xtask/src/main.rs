//! Repo tasks. `cargo xtask i18n-check` verifies translations (plan §3.6).

mod brand;
mod guides;
mod package;
mod sample;

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use ksched_i18n::{Strings, parse, placeholders};

fn main() -> Result<()> {
    match std::env::args().nth(1).as_deref() {
        Some("i18n-check") => i18n_check(),
        Some("icons") => {
            let dir = root().join("assets/brand/generated");
            brand::write_iconset(
                include_str!("../../assets/brand/kscheduling-icon.svg"),
                &dir.join("KScheduling.iconset"),
            )?;
            println!("wrote {}", dir.join("KScheduling.iconset").display());
            Ok(())
        }
        Some("sample") => {
            sample::write(&root().join("samples"))?;
            sample::write_dracula(&root().join("samples/dracula"))?;
            println!("wrote samples/night-train.* and samples/dracula");
            Ok(())
        }
        Some("guides") => {
            guides::write(&root(), &root().join("target/guides"))?;
            println!("wrote target/guides");
            Ok(())
        }
        Some("package-macos") => {
            let has = |flag: &str| std::env::args().any(|a| a == flag);
            let options = package::Options {
                skip_build: has("--skip-build"),
                native: has("--native"),
            };
            package::package_macos(&root(), &options).map(|_| ())
        }
        _ => {
            bail!(
                "usage: cargo xtask <i18n-check | icons | sample | guides | package-macos [--native] [--skip-build]>"
            )
        }
    }
}

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("xtask lives in the workspace root")
        .to_path_buf()
}

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for e in entries.flatten() {
        let p = e.path();
        if p.is_dir() {
            rust_files(&p, out);
        } else if p.extension().is_some_and(|x| x == "rs") {
            out.push(p);
        }
    }
}

/// Keys used as `t!("key"...)` in `source`.
fn used_keys(source: &str) -> Vec<String> {
    let mut keys = Vec::new();
    let mut rest = source;
    while let Some(i) = rest.find("t!(\"") {
        let before_ok = rest[..i]
            .chars()
            .next_back()
            .is_none_or(|c| !(c.is_alphanumeric() || c == '_'));
        let after = &rest[i + 4..];
        if let Some(end) = after.find('"') {
            if before_ok {
                keys.push(after[..end].to_string());
            }
            rest = &after[end..];
        } else {
            break;
        }
    }
    keys
}

fn base_key(key: &str) -> &str {
    ["_zero", "_one", "_few", "_many", "_other"]
        .iter()
        .find_map(|s| key.strip_suffix(s))
        .unwrap_or(key)
}

fn i18n_check() -> Result<()> {
    let root = root();
    let en = parse(&fs::read_to_string(root.join("locales/en.toml"))?)
        .context("locales/en.toml is not valid TOML")?;
    let mut errors = Vec::new();

    let mut files = Vec::new();
    for d in ["crates", "apps"] {
        rust_files(&root.join(d), &mut files);
    }
    let mut used = BTreeSet::new();
    for f in &files {
        let src = fs::read_to_string(f)?;
        for key in used_keys(&src) {
            let exists = en.contains_key(&key)
                || en.contains_key(&format!("{key}_one"))
                    && en.contains_key(&format!("{key}_other"));
            if !exists {
                errors.push(format!(
                    "{}: unknown key `{key}`",
                    f.strip_prefix(&root)?.display()
                ));
            }
            used.insert(key);
        }
    }

    let used_bases: BTreeSet<&str> = used.iter().map(|k| base_key(k)).collect();
    let unused = en
        .keys()
        .filter(|k| !k.starts_with("meta.") && !used_bases.contains(base_key(k)))
        .count();

    let mut locales = 0;
    for entry in fs::read_dir(root.join("locales"))?.flatten() {
        let path = entry.path();
        if path.extension().is_none_or(|x| x != "toml")
            || path.file_stem().is_some_and(|s| s == "en")
        {
            continue;
        }
        locales += 1;
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        let strings: Strings = parse(&fs::read_to_string(&path)?)
            .with_context(|| format!("{name} is not valid TOML"))?;
        for (key, text) in &strings {
            match en.get(key) {
                None => errors.push(format!("{name}: key `{key}` is not in en.toml")),
                Some(english) if placeholders(english) != placeholders(text) => {
                    errors.push(format!("{name}: `{key}` placeholders differ from English"))
                }
                _ => {}
            }
        }
        let missing: Vec<_> = en.keys().filter(|k| !strings.contains_key(*k)).collect();
        println!(
            "{name}: {} untranslated key(s) (English fallback)",
            missing.len()
        );
        // We keep Spanish complete. Other translations may be partial.
        if name == "es.toml" {
            errors.extend(missing.iter().map(|k| format!("{name}: no `{k}`")));
        }
    }

    println!(
        "i18n-check: {} keys, {} used in code, {unused} not used yet, {locales} other locale(s)",
        en.len(),
        used.len()
    );
    if errors.is_empty() {
        Ok(())
    } else {
        for e in &errors {
            eprintln!("error: {e}");
        }
        bail!("{} i18n error(s)", errors.len())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_keys_but_not_other_macros() {
        let src =
            r#"let a = t!("tabs.board"); let b = format!("x"); let c = t!("files.n", count = 1);"#;
        assert_eq!(used_keys(src), ["tabs.board", "files.n"]);
    }
}
