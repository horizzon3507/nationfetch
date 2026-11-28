//! Local cache under the platform cache dir (`~/.cache/nationfetch`
//! on Linux).

use std::fs;
use std::io::{ErrorKind, IsTerminal, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use anyhow::{Context, Result};

use crate::ascii::FlagSize;
use crate::{api, country::Country};

pub const COUNTRIES_FILE: &str = "countries.json";

/// `<cache>/nationfetch` — e.g. `~/.cache/nationfetch`.
///
/// `NATIONFETCH_CACHE_DIR` overrides the location entirely, which
/// scripts and tests can use to isolate a cache. Migrates the old
/// `countryfetch` cache directory on first run so a previous
/// `--sync` isn't wasted.
pub fn dir() -> Result<PathBuf> {
    if let Some(custom) = std::env::var_os("NATIONFETCH_CACHE_DIR") {
        if !custom.is_empty() {
            return Ok(PathBuf::from(custom));
        }
    }
    let base = dirs::cache_dir().context("could not determine the user cache directory")?;
    let new = base.join("nationfetch");
    let old = base.join("countryfetch");
    if !new.exists() && old.is_dir() {
        let _ = fs::rename(&old, &new);
    }
    Ok(new)
}

/// Persist the raw upstream dataset verbatim.
///
/// Writes a temp file and renames it over the target, so an
/// interrupted sync never leaves a truncated dataset behind.
pub fn save_dataset(raw: &[u8], dir: &Path) -> Result<()> {
    fs::create_dir_all(dir).with_context(|| format!("could not create {}", dir.display()))?;
    let path = dir.join(COUNTRIES_FILE);
    let tmp = dir.join(".countries.json.tmp");
    fs::write(&tmp, raw).with_context(|| format!("could not write {}", tmp.display()))?;
    fs::rename(&tmp, &path).with_context(|| format!("could not replace {}", path.display()))?;
    Ok(())
}

/// Load and parse the cached dataset; tells the user to `--sync` when
/// missing.
pub fn read_countries(dir: &Path) -> Result<Vec<Country>> {
    let path = dir.join(COUNTRIES_FILE);
    // Read bytes and let serde_json validate UTF-8 during parsing,
    // instead of paying for a separate read_to_string pass first.
    let raw = match fs::read(&path) {
        Ok(raw) => raw,
        Err(e) if e.kind() == ErrorKind::NotFound => {
            anyhow::bail!(
                "cache not found at {} — run `nationfetch --sync` first",
                path.display()
            )
        }
        Err(e) => return Err(e).with_context(|| format!("could not read {}", path.display())),
    };
    serde_json::from_slice(&raw).with_context(|| format!("could not parse {}", path.display()))
}

fn flags_dir(dir: &Path) -> PathBuf {
    dir.join("flags")
}

/// Render every country's flag from its remote PNG and store the art
/// under `<cache>/flags`. Failures are reported but don't abort the run.
pub fn cache_flags(countries: &[Country], dir: &Path, size: &FlagSize) -> Result<()> {
    let flags_dir = flags_dir(dir);
    fs::create_dir_all(&flags_dir)
        .with_context(|| format!("could not create {}", flags_dir.display()))?;

    let agent = api::agent();
    let tty = std::io::stdout().is_terminal();
    let next = AtomicUsize::new(0);
    let failed = AtomicUsize::new(0);
    let workers = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(4)
        .min(8)
        .min(countries.len().max(1));

    std::thread::scope(|scope| {
        for _ in 0..workers {
            scope.spawn(|| {
                let total = countries.len();
                loop {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    let Some(country) = countries.get(i) else {
                        return;
                    };
                    let label = format!("({}/{}) {}", i + 1, total, country.name.common);
                    if tty {
                        let mut out = std::io::stdout().lock();
                        let _ = write!(out, "\r{label:<60}");
                        let _ = out.flush();
                    } else {
                        println!("{label}");
                    }
                    let art = api::fetch_flag_png(&agent, country)
                        .and_then(|png| crate::ascii::png_to_ascii(&png, size))
                        .and_then(|art| {
                            fs::write(flags_dir.join(country.flag_file_name()), &art)
                                .map_err(anyhow::Error::new)
                        });
                    if let Err(e) = art {
                        eprintln!("\nwarning: {}: {e}", country.name.common);
                        failed.fetch_add(1, Ordering::Relaxed);
                    }
                }
            });
        }
    });

    if tty {
        println!("\r{:<60}\r", "");
    }
    let failed = failed.load(Ordering::Relaxed);
    if failed > 0 {
        eprintln!("warning: {failed} flag(s) could not be generated");
    }
    Ok(())
}

/// Read a country's cached flag art.
pub fn read_flag(country: &Country, dir: &Path) -> Result<String> {
    let path = flags_dir(dir).join(country.flag_file_name());
    fs::read_to_string(&path).map_err(|e| {
        if e.kind() == ErrorKind::NotFound {
            anyhow::anyhow!(
                "flag not found at {} — run `nationfetch --sync --flag` first",
                path.display()
            )
        } else {
            anyhow::Error::new(e).context(format!("could not read {}", path.display()))
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    static NEXT: AtomicUsize = AtomicUsize::new(0);

    fn scratch() -> PathBuf {
        let id = NEXT.fetch_add(1, Ordering::Relaxed);
        let dir =
            std::env::temp_dir().join(format!("nationfetch-test-{}-{id}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn save_dataset_replaces_the_previous_file_without_temp_leftovers() {
        let dir = scratch();
        save_dataset(br#"[{"a":1}]"#, &dir).unwrap();
        save_dataset(br#"[{"a":2}]"#, &dir).unwrap();
        let raw = fs::read_to_string(dir.join(COUNTRIES_FILE)).unwrap();
        assert_eq!(raw, r#"[{"a":2}]"#);
        assert!(!dir.join(".countries.json.tmp").exists());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn read_countries_points_to_sync_when_the_cache_is_missing() {
        let dir = scratch();
        let err = read_countries(&dir).unwrap_err().to_string();
        assert!(err.contains("--sync"), "got: {err}");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn read_countries_rejects_a_corrupt_dataset() {
        let dir = scratch();
        save_dataset(b"not json", &dir).unwrap();
        assert!(read_countries(&dir).is_err());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn dir_honors_the_env_override() {
        let custom = scratch();
        // Only this test touches NATIONFETCH_CACHE_DIR, so the shared
        // process environment is not racy here.
        unsafe {
            std::env::set_var("NATIONFETCH_CACHE_DIR", &custom);
        }
        assert_eq!(dir().unwrap(), custom.clone());
        unsafe {
            std::env::remove_var("NATIONFETCH_CACHE_DIR");
        }
        let _ = fs::remove_dir_all(&custom);
    }
}
