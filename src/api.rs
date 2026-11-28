//! Country dataset access.

use std::time::Duration;

use anyhow::{Context, Result};

use crate::country::Country;

/// Largest response body accepted: the dataset is ~1.5 MB and flags a
/// few KB, so 64 MiB leaves generous headroom while stopping a broken
/// or hostile server from exhausting memory.
const MAX_BODY_BYTES: u64 = 64 * 1024 * 1024;

/// The frozen REST Countries v3.1 dataset, from the archived project
/// repository (the live API now requires an API key).
const ALL_URL: &str = "https://raw.githubusercontent.com/restcountries/restcountries/master/src/main/resources/countriesV3.1.json";

/// Shared HTTP agent.
pub fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(60)))
        .build()
        .into()
}

/// Fetch the full dataset verbatim (kept raw in the cache so fields
/// added later don't need a re-sync).
pub fn fetch_dataset(agent: &ureq::Agent) -> Result<Vec<u8>> {
    fetch_bytes(agent, ALL_URL).context("failed to fetch the country dataset")
}

/// Fetch raw bytes (flag PNGs).
pub fn fetch_bytes(agent: &ureq::Agent, url: &str) -> Result<Vec<u8>> {
    use std::io::Read;
    let mut response = agent
        .get(url)
        .call()
        .with_context(|| format!("failed to fetch {url}"))?;
    // Size the buffer from Content-Length when the server sends it,
    // so a known-size body lands in a single allocation.
    let mut bytes = response
        .headers()
        .get("content-length")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.parse::<usize>().ok())
        .map(Vec::with_capacity)
        .unwrap_or_default();
    // Read one byte past the cap to detect oversize bodies.
    let mut body = response.body_mut().as_reader().take(MAX_BODY_BYTES + 1);
    body
        .read_to_end(&mut bytes)
        .with_context(|| format!("failed to read response from {url}"))?;
    if bytes.len() as u64 > MAX_BODY_BYTES {
        anyhow::bail!("response from {url} exceeded the 64 MiB limit");
    }
    Ok(bytes)
}

/// Fetch a country's flag PNG, trying each candidate URL in order
/// (`flags.png`, then the flagcdn `cca2` URL).
pub fn fetch_flag_png(agent: &ureq::Agent, country: &Country) -> Result<Vec<u8>> {
    let mut last_err = anyhow::anyhow!("no flag URL available");
    for url in country.flag_urls() {
        match fetch_bytes(agent, &url) {
            Ok(png) => return Ok(png),
            Err(e) => last_err = e,
        }
    }
    Err(last_err.context(format!(
        "could not fetch a flag for {}",
        country.name.common
    )))
}
