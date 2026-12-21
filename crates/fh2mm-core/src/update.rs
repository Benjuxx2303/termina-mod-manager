//! Update check against the public GitHub Releases API.
//!
//! No download or replacement happens here: the core only asks GitHub for the
//! latest release tag and compares it with the version compiled into the
//! binary.

use std::cmp::Ordering;
use std::fmt;
use std::path::PathBuf;
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};

/// GitHub releases endpoint of the project (newest first).
pub const RELEASES_URL: &str =
    "https://api.github.com/repos/Benjuxx2303/termina-mod-manager/releases?per_page=30";

const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);
const TOTAL_TIMEOUT: Duration = Duration::from_secs(10);

/// Release channel to follow.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Channel {
    /// Latest stable release (published from `main`).
    #[default]
    Stable,
    /// Latest prerelease (published from `dev`).
    Nightly,
}

impl Channel {
    /// Catalog key describing the channel.
    pub fn i18n_key(self) -> &'static str {
        match self {
            Self::Stable => "update.channel.stable",
            Self::Nightly => "update.channel.nightly",
        }
    }
}

/// Semantic version `MAJOR.MINOR.PATCH` with an optional `-nightly.N` suffix.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Version {
    pub major: u64,
    pub minor: u64,
    pub patch: u64,
    /// Suffix number of a `-nightly.N` prerelease.
    pub nightly: Option<u64>,
}

impl Version {
    /// Parses `X.Y.Z` or `X.Y.Z-nightly.N`, accepting an optional leading `v`.
    pub fn parse(text: &str) -> Option<Self> {
        let trimmed = text.trim();
        let digits = trimmed
            .strip_prefix('v')
            .or_else(|| trimmed.strip_prefix('V'))
            .unwrap_or(trimmed);
        let (core, prerelease) = match digits.split_once('-') {
            Some((core, prerelease)) => (core, Some(prerelease)),
            None => (digits, None),
        };
        let mut parts = core.split('.');
        let major = parse_part(parts.next()?)?;
        let minor = parse_part(parts.next()?)?;
        let patch = parse_part(parts.next()?)?;
        if parts.next().is_some() {
            return None;
        }
        let nightly = match prerelease {
            None => None,
            Some(suffix) => Some(parse_part(suffix.strip_prefix("nightly.")?)?),
        };
        Some(Self {
            major,
            minor,
            patch,
            nightly,
        })
    }
}

impl Ord for Version {
    fn cmp(&self, other: &Self) -> Ordering {
        (self.major, self.minor, self.patch)
            .cmp(&(other.major, other.minor, other.patch))
            .then_with(|| match (self.nightly, other.nightly) {
                (None, None) => Ordering::Equal,
                // A prerelease comes before the stable version with the same core.
                (None, Some(_)) => Ordering::Greater,
                (Some(_), None) => Ordering::Less,
                (Some(a), Some(b)) => a.cmp(&b),
            })
    }
}

impl PartialOrd for Version {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl fmt::Display for Version {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}.{}.{}", self.major, self.minor, self.patch)?;
        if let Some(number) = self.nightly {
            write!(formatter, "-nightly.{number}")?;
        }
        Ok(())
    }
}

fn parse_part(part: &str) -> Option<u64> {
    if part.is_empty() || !part.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    part.parse().ok()
}

/// Result of comparing the latest published release with the local version.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpdateCheck {
    UpToDate {
        current: Version,
    },
    Available {
        current: Version,
        latest: Version,
        release_url: String,
    },
    /// No release matches the requested channel.
    NoRelease {
        channel: Channel,
    },
}

#[derive(Debug, Deserialize)]
struct ReleasePayload {
    tag_name: String,
    html_url: String,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
}

/// Checks the latest release of the default (stable) channel against the
/// compiled version.
pub fn check_latest() -> Result<UpdateCheck> {
    check(Channel::Stable)
}

/// Checks the latest release of `channel` against the compiled version.
pub fn check(channel: Channel) -> Result<UpdateCheck> {
    check_at(RELEASES_URL, env!("CARGO_PKG_VERSION"), channel)
}

/// Like [`check`], with an explicit endpoint and current version.
pub fn check_at(url: &str, current: &str, channel: Channel) -> Result<UpdateCheck> {
    let current = Version::parse(current).ok_or_else(|| Error::UpdateResponse {
        message: format!("invalid local version «{current}»"),
    })?;
    let text = fetch(url)?;
    parse_releases(&text, current, channel)
}

fn fetch(url: &str) -> Result<String> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_connect(Some(CONNECT_TIMEOUT))
        .timeout_global(Some(TOTAL_TIMEOUT))
        .build()
        .into();
    let user_agent = format!("TerminaModManager/{}", env!("CARGO_PKG_VERSION"));
    let mut response = agent
        .get(url)
        .header("User-Agent", &user_agent)
        .header("Accept", "application/vnd.github+json")
        .call()
        .map_err(|err| match err {
            ureq::Error::StatusCode(status) => Error::UpdateStatus { status },
            other => Error::UpdateRequest {
                message: other.to_string(),
            },
        })?;
    response
        .body_mut()
        .read_to_string()
        .map_err(|err| Error::UpdateResponse {
            message: err.to_string(),
        })
}

/// Compares a GitHub releases JSON list with `current` for `channel`.
pub fn parse_releases(text: &str, current: Version, channel: Channel) -> Result<UpdateCheck> {
    let payload: Vec<ReleasePayload> =
        serde_json::from_str(text).map_err(|err| Error::UpdateResponse {
            message: err.to_string(),
        })?;
    let mut best: Option<(Version, String)> = None;
    for release in payload {
        if release.draft {
            continue;
        }
        let matches = match channel {
            Channel::Stable => !release.prerelease,
            Channel::Nightly => release.prerelease,
        };
        if !matches {
            continue;
        }
        let Some(version) = Version::parse(&release.tag_name) else {
            continue;
        };
        if channel == Channel::Stable && version.nightly.is_some() {
            continue;
        }
        let release_url = release.html_url.trim().to_string();
        if release_url.is_empty() {
            continue;
        }
        if best
            .as_ref()
            .is_none_or(|(best_version, _)| version > *best_version)
        {
            best = Some((version, release_url));
        }
    }
    let Some((latest, release_url)) = best else {
        return Ok(UpdateCheck::NoRelease { channel });
    };
    if latest <= current {
        return Ok(UpdateCheck::UpToDate { current });
    }
    Ok(UpdateCheck::Available {
        current,
        latest,
        release_url,
    })
}

/// Opens a release page in the system browser.
pub fn open_release_page(url: &str) -> Result<()> {
    open::that_detached(url).map_err(|err| Error::Open {
        path: PathBuf::from(url),
        message: err.to_string(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn version(major: u64, minor: u64, patch: u64) -> Version {
        Version {
            major,
            minor,
            patch,
            nightly: None,
        }
    }

    fn nightly(major: u64, minor: u64, patch: u64, number: u64) -> Version {
        Version {
            major,
            minor,
            patch,
            nightly: Some(number),
        }
    }

    #[test]
    fn parses_versions_with_and_without_v() {
        assert_eq!(Version::parse("1.2.3"), Some(version(1, 2, 3)));
        assert_eq!(Version::parse("v0.2.0"), Some(version(0, 2, 0)));
        assert_eq!(Version::parse(" V10.0.1 "), Some(version(10, 0, 1)));
        assert_eq!(
            Version::parse("v0.3.0-nightly.4"),
            Some(nightly(0, 3, 0, 4))
        );
    }

    #[test]
    fn rejects_invalid_versions() {
        for text in [
            "",
            "v",
            "1.2",
            "1.2.3.4",
            "1.-2.3",
            "v1.2.x",
            "1.2.3-beta",
            "1.2.3-nightly",
            "1.2.3-nightly.x",
            "1.2.3-nightly.1.2",
        ] {
            assert_eq!(Version::parse(text), None, "{text}");
        }
    }

    #[test]
    fn orders_versions_by_component() {
        assert!(version(0, 2, 0) > version(0, 1, 9));
        assert!(version(1, 0, 0) > version(0, 99, 99));
        assert_eq!(version(0, 1, 0), version(0, 1, 0));
    }

    #[test]
    fn orders_nightly_versions_before_their_stable_release() {
        assert!(nightly(0, 3, 0, 2) > nightly(0, 3, 0, 1));
        assert!(nightly(0, 3, 0, 1) > version(0, 2, 9));
        assert!(version(0, 3, 0) > nightly(0, 3, 0, 99));
        assert_eq!(
            nightly(0, 3, 0, 1).to_string(),
            "0.3.0-nightly.1".to_string()
        );
    }

    const RELEASES: &str = r#"[
        {"tag_name":"v0.3.0","html_url":"https://example.test/stable","prerelease":false,"draft":false},
        {"tag_name":"v0.4.0-nightly.2","html_url":"https://example.test/nightly2","prerelease":true,"draft":false},
        {"tag_name":"v0.4.0-nightly.3","html_url":"https://example.test/nightly3","prerelease":true,"draft":true},
        {"tag_name":"v0.4.0-nightly.1","html_url":"https://example.test/nightly1","prerelease":true,"draft":false}
    ]"#;

    #[test]
    fn stable_reports_newer_non_prerelease_release() {
        let result = parse_releases(RELEASES, version(0, 2, 0), Channel::Stable).unwrap();

        assert_eq!(
            result,
            UpdateCheck::Available {
                current: version(0, 2, 0),
                latest: version(0, 3, 0),
                release_url: "https://example.test/stable".to_string(),
            }
        );
    }

    #[test]
    fn nightly_reports_newest_published_prerelease() {
        let result = parse_releases(RELEASES, version(0, 3, 0), Channel::Nightly).unwrap();

        assert_eq!(
            result,
            UpdateCheck::Available {
                current: version(0, 3, 0),
                latest: nightly(0, 4, 0, 2),
                release_url: "https://example.test/nightly2".to_string(),
            }
        );
    }

    #[test]
    fn channel_without_matching_release_reports_none() {
        let only_stable = r#"[{"tag_name":"v0.3.0","html_url":"https://example.test/stable"}]"#;

        assert_eq!(
            parse_releases(only_stable, version(0, 2, 0), Channel::Nightly).unwrap(),
            UpdateCheck::NoRelease {
                channel: Channel::Nightly
            }
        );

        let only_nightly = r#"[{"tag_name":"v0.3.0-nightly.1","html_url":"https://example.test/n","prerelease":true}]"#;
        assert_eq!(
            parse_releases(only_nightly, version(0, 2, 0), Channel::Stable).unwrap(),
            UpdateCheck::NoRelease {
                channel: Channel::Stable
            }
        );
    }

    #[test]
    fn equal_or_older_release_is_up_to_date() {
        let equal =
            r#"[{"tag_name":"v0.1.0","html_url":"https://example.test/r1","prerelease":false}]"#;
        let older =
            r#"[{"tag_name":"v0.0.9","html_url":"https://example.test/r2","prerelease":false}]"#;

        assert_eq!(
            parse_releases(equal, version(0, 1, 0), Channel::Stable).unwrap(),
            UpdateCheck::UpToDate {
                current: version(0, 1, 0)
            }
        );
        assert_eq!(
            parse_releases(older, version(0, 1, 0), Channel::Stable).unwrap(),
            UpdateCheck::UpToDate {
                current: version(0, 1, 0)
            }
        );
    }

    #[test]
    fn malformed_release_list_is_a_typed_error() {
        assert!(matches!(
            parse_releases("{not json", version(0, 1, 0), Channel::Stable),
            Err(Error::UpdateResponse { .. })
        ));
    }

    #[test]
    fn invalid_releases_are_skipped() {
        let text = r#"[
            {"tag_name":"nightly","html_url":"https://example.test/bad"},
            {"tag_name":"v9.0.0","html_url":"  "}
        ]"#;
        assert_eq!(
            parse_releases(text, version(0, 1, 0), Channel::Stable).unwrap(),
            UpdateCheck::NoRelease {
                channel: Channel::Stable
            }
        );
    }

    #[test]
    fn invalid_local_version_is_a_typed_error() {
        assert!(matches!(
            check_at("http://127.0.0.1:9/never", "not-a-version", Channel::Stable),
            Err(Error::UpdateResponse { .. })
        ));
    }
}
