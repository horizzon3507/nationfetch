//! End-to-end checks driving the compiled binary against a fixture
//! cache, the way a user would.

use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

static NEXT: AtomicUsize = AtomicUsize::new(0);

fn scratch_cache() -> PathBuf {
    let id = NEXT.fetch_add(1, Ordering::Relaxed);
    let dir =
        std::env::temp_dir().join(format!("nationfetch-cli-test-{}-{id}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    // One minimal country: every field not marked #[serde(default)]
    // must be present (name, currencies, flags).
    std::fs::write(
        dir.join("countries.json"),
        r#"[{"name":{"common":"Testland","official":"The Testland Republic"},"capital":["Test City"],"region":"Test Region","population":1234567,"currencies":{},"flags":{"png":"https://example.com/t.png"}}]"#,
    )
    .unwrap();
    dir
}

fn nationfetch(cache: &PathBuf, args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_nationfetch"))
        .args(args)
        .env("NATIONFETCH_CACHE_DIR", cache)
        .output()
        .unwrap()
}

#[test]
fn prints_its_own_version() {
    let cache = scratch_cache();
    let out = nationfetch(&cache, &["--version"]);
    assert!(out.status.success());
    let stdout = String::from_utf8(out.stdout).unwrap();
    assert!(stdout.starts_with("nationfetch 0.4.0"), "got: {stdout}");
    let _ = std::fs::remove_dir_all(&cache);
}

#[test]
fn looks_up_a_country_from_the_cache() {
    let cache = scratch_cache();
    let out = nationfetch(&cache, &["testland"]);
    assert!(out.status.success());
    let stdout = String::from_utf8(out.stdout).unwrap();
    assert!(stdout.contains("Testland"), "got: {stdout}");
    assert!(stdout.contains("The Testland Republic"), "got: {stdout}");
    assert!(stdout.contains("1,234,567"), "got: {stdout}");
    let _ = std::fs::remove_dir_all(&cache);
}

#[test]
fn field_and_list_print_raw_values() {
    let cache = scratch_cache();
    let out = nationfetch(&cache, &["testland", "--field", "capital"]);
    assert!(out.status.success());
    assert_eq!(String::from_utf8(out.stdout).unwrap().trim(), "Test City");

    let out = nationfetch(&cache, &["--list"]);
    assert!(out.status.success());
    assert_eq!(String::from_utf8(out.stdout).unwrap().trim(), "Testland");
    let _ = std::fs::remove_dir_all(&cache);
}

#[test]
fn json_and_field_conflict_at_parse_time() {
    let cache = scratch_cache();
    let out = nationfetch(&cache, &["testland", "--json", "--field", "name"]);
    assert!(!out.status.success());
    let stderr = String::from_utf8(out.stderr).unwrap();
    assert!(stderr.contains("cannot be used with"), "got: {stderr}");
    let _ = std::fs::remove_dir_all(&cache);
}

#[test]
fn flagonly_without_a_name_is_a_parse_error() {
    let cache = scratch_cache();
    let out = nationfetch(&cache, &["--flagonly"]);
    assert!(!out.status.success());
    let _ = std::fs::remove_dir_all(&cache);
}

#[test]
fn a_missing_cache_points_to_sync() {
    let cache = std::env::temp_dir().join("nationfetch-cli-test-empty");
    let _ = std::fs::remove_dir_all(&cache);
    let out = nationfetch(&cache, &["brazil"]);
    assert!(!out.status.success());
    let stderr = String::from_utf8(out.stderr).unwrap();
    assert!(stderr.contains("--sync"), "got: {stderr}");
}
