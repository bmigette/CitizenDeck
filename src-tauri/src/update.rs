//! Checks GitHub Releases for a newer version of SC Companion.
//!
//! Privacy: sends a single anonymous GET request to GitHub's public releases API
//! with only the app name and version in the User-Agent header.

use std::time::Duration;

use serde::{Deserialize, Serialize};

const RELEASES_API: &str = "https://api.github.com/repos/bmigette/SCCompanion/releases/latest";
const ALLOWED_URL_PREFIX: &str = "https://github.com/bmigette/SCCompanion/releases/";
pub const CHECK_INTERVAL: Duration = Duration::from_secs(6 * 60 * 60);
const MAX_NOTES_CHARS: usize = 1200;

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct UpdateInfo {
    /// Semver without a leading `v`, e.g. `0.1.2`.
    pub version: String,
    /// Raw GitHub release tag, e.g. `v0.1.2`.
    pub tag: String,
    pub name: String,
    pub url: String,
    pub notes: String,
    pub published_at: Option<String>,
}

#[derive(Deserialize)]
struct GithubRelease {
    tag_name: String,
    #[serde(default)]
    name: Option<String>,
    html_url: String,
    #[serde(default)]
    body: Option<String>,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
    #[serde(default)]
    published_at: Option<String>,
}

fn parse_version(raw: &str) -> Option<(u64, u64, u64, bool)> {
    let trimmed = raw.trim().trim_start_matches(['v', 'V']);
    let without_build = trimmed.split('+').next()?;
    let (core, pre) = match without_build.split_once('-') {
        Some((c, p)) => (c, Some(p)),
        None => (without_build, None),
    };
    let mut parts = core.split('.');
    let major = parts.next()?.parse().ok()?;
    let minor = parts.next()?.parse().ok()?;
    let patch = parts.next().unwrap_or("0").parse().ok()?;
    if parts.next().is_some() {
        return None;
    }
    Some((major, minor, patch, pre.is_none()))
}

/// Returns `true` when `latest` is strictly newer than `current`.
pub fn is_newer(latest: &str, current: &str) -> bool {
    match (parse_version(latest), parse_version(current)) {
        (Some(l), Some(c)) => l > c,
        _ => false,
    }
}

fn truncate_notes(raw: &str) -> String {
    let trimmed = raw.trim();
    let mut chars = trimmed.chars();
    let head: String = chars.by_ref().take(MAX_NOTES_CHARS).collect();
    if chars.next().is_some() {
        format!("{}…", head.trim_end())
    } else {
        head
    }
}

pub async fn fetch_latest(current: &str) -> anyhow::Result<Option<UpdateInfo>> {
    let http = reqwest::Client::builder()
        .timeout(Duration::from_secs(10))
        .user_agent(format!("SC-Companion/{current}"))
        .build()?;

    let resp = http
        .get(RELEASES_API)
        .header("Accept", "application/vnd.github+json")
        .send()
        .await?;

    if resp.status() == reqwest::StatusCode::NOT_FOUND {
        return Ok(None);
    }
    let resp = resp.error_for_status()?;
    let rel: GithubRelease = resp.json().await?;

    if rel.draft || rel.prerelease {
        return Ok(None);
    }
    if !rel.html_url.starts_with(ALLOWED_URL_PREFIX) {
        return Ok(None);
    }
    if !is_newer(&rel.tag_name, current) {
        return Ok(None);
    }

    let version = rel.tag_name.trim().trim_start_matches(['v', 'V']).to_owned();
    let name = rel
        .name
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .unwrap_or_else(|| format!("SC Companion {}", rel.tag_name));
    let notes = rel.body.as_deref().map(truncate_notes).unwrap_or_default();

    Ok(Some(UpdateInfo {
        version,
        tag: rel.tag_name,
        name,
        url: rel.html_url,
        notes,
        published_at: rel.published_at,
    }))
}

/// Opens a verified GitHub release URL in the system default browser without invoking a shell.
pub fn open_release_url(url: &str) -> anyhow::Result<()> {
    if !url.starts_with(ALLOWED_URL_PREFIX) || url.chars().any(|c| c.is_control() || c.is_whitespace()) {
        anyhow::bail!("unexpected release url");
    }

    #[cfg(target_os = "windows")]
    {
        std::process::Command::new("rundll32")
            .args(["url.dll,FileProtocolHandler", url])
            .spawn()?;
        return Ok(());
    }
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open").arg(url).spawn()?;
        return Ok(());
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        std::process::Command::new("xdg-open").arg(url).spawn()?;
        return Ok(());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compares_semver_tags() {
        assert!(is_newer("v0.1.2", "0.1.1"));
        assert!(is_newer("0.2.0", "0.1.9"));
        assert!(is_newer("v0.10.0", "0.2.0"));
        assert!(is_newer("v1.0.0", "0.9.9"));
        assert!(is_newer("v0.2.0", "0.2.0-rc.1"));

        assert!(!is_newer("v0.1.1", "0.1.1"));
        assert!(!is_newer("v0.1.0", "0.1.1"));
        assert!(!is_newer("v0.2.0-beta.1", "0.2.0"));
        assert!(!is_newer("not-a-version", "0.1.1"));
    }
}
