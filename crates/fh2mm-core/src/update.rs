//! Update check against the public GitHub Releases API.
//!
//! No download or replacement happens here: the core only asks GitHub for the
//! latest release tag and compares it with the version compiled into the
//! binary.

use std::fmt;
use std::path::PathBuf;
use std::time::Duration;

use serde::Deserialize;

use crate::error::{Error, Result};

/// GitHub release endpoint of the project.
pub const RELEASE_URL: &str =
    "https://api.github.com/repos/Benjuxx2303/termina-mod-manager/releases/latest";

const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);
const TOTAL_TIMEOUT: Duration = Duration::from_secs(10);

/// Semantic version `MAJOR.MINOR.PATCH`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version {
    pub major: u64,
    pub minor: u64,
    pub patch: u64,
}

impl Version {
    /// Parses `X.Y.Z`, accepting an optional leading `v`.
    pub fn parse(text: &str) -> Option<Self> {
        let trimmed = text.trim();
        let digits = trimmed
            .strip_prefix('v')
            .or_else(|| trimmed.strip_prefix('V'))
            .unwrap_or(trimmed);
        let mut parts = digits.split('.');
        let major = parse_part(parts.next()?)?;
        let minor = parse_part(parts.next()?)?;
        let patch = parse_part(parts.next()?)?;
        if parts.next().is_some() {
            return None;
        }
        Some(Self {
            major,
            minor,
            patch,
        })
    }
}

impl fmt::Display for Version {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}.{}.{}", self.major, self.minor, self.patch)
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
}

#[derive(Debug, Deserialize)]
struct ReleasePayload {
    tag_name: String,
    html_url: String,
}

/// Checks the latest published release against the compiled version.
pub fn check_latest() -> Result<UpdateCheck> {
    check_latest_at(RELEASE_URL, env!("CARGO_PKG_VERSION"))
}

/// Like [`check_latest`], with an explicit endpoint and current version.
pub fn check_latest_at(url: &str, current: &str) -> Result<UpdateCheck> {
    let current = Version::parse(current).ok_or_else(|| Error::UpdateResponse {
        message: format!("invalid local version «{current}»"),
    })?;
    let text = fetch(url)?;
    parse_release(&text, current)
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

/// Compares a GitHub release JSON document with `current`.
pub fn parse_release(text: &str, current: Version) -> Result<UpdateCheck> {
    let payload: ReleasePayload =
        serde_json::from_str(text).map_err(|err| Error::UpdateResponse {
            message: err.to_string(),
        })?;
    let latest = Version::parse(&payload.tag_name).ok_or_else(|| Error::UpdateResponse {
        message: format!("unsupported release tag «{}»", payload.tag_name),
    })?;
    if latest <= current {
        return Ok(UpdateCheck::UpToDate { current });
    }
    let release_url = payload.html_url.trim().to_string();
    if release_url.is_empty() {
        return Err(Error::UpdateResponse {
            message: "release has no URL".to_string(),
        });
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
        }
    }

    #[test]
    fn parses_versions_with_and_without_v() {
        assert_eq!(Version::parse("1.2.3"), Some(version(1, 2, 3)));
        assert_eq!(Version::parse("v0.2.0"), Some(version(0, 2, 0)));
        assert_eq!(Version::parse(" V10.0.1 "), Some(version(10, 0, 1)));
    }

    #[test]
    fn rejects_invalid_versions() {
        for text in ["", "v", "1.2", "1.2.3.4", "1.-2.3", "v1.2.x", "1.2.3-beta"] {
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
    fn newer_tag_reports_available() {
        let text = r#"{
            "tag_name": "v0.2.0",
            "html_url": "https://github.com/Benjuxx2303/termina-mod-manager/releases/tag/v0.2.0"
        }"#;

        let result = parse_release(text, version(0, 1, 0)).unwrap();

        assert_eq!(
            result,
            UpdateCheck::Available {
                current: version(0, 1, 0),
                latest: version(0, 2, 0),
                release_url:
                    "https://github.com/Benjuxx2303/termina-mod-manager/releases/tag/v0.2.0"
                        .to_string(),
            }
        );
    }

    #[test]
    fn equal_or_older_tag_is_up_to_date() {
        let equal = r#"{"tag_name":"v0.1.0","html_url":"https://example.test"}"#;
        let older = r#"{"tag_name":"v0.0.9","html_url":"https://example.test"}"#;

        assert_eq!(
            parse_release(equal, version(0, 1, 0)).unwrap(),
            UpdateCheck::UpToDate {
                current: version(0, 1, 0)
            }
        );
        assert_eq!(
            parse_release(older, version(0, 1, 0)).unwrap(),
            UpdateCheck::UpToDate {
                current: version(0, 1, 0)
            }
        );
    }

    #[test]
    fn malformed_release_is_a_typed_error() {
        let broken = "{not json";
        let bad_tag = r#"{"tag_name":"nightly","html_url":"https://example.test"}"#;
        let no_url = r#"{"tag_name":"v9.0.0","html_url":"  "}"#;

        assert!(matches!(
            parse_release(broken, version(0, 1, 0)),
            Err(Error::UpdateResponse { .. })
        ));
        assert!(matches!(
            parse_release(bad_tag, version(0, 1, 0)),
            Err(Error::UpdateResponse { .. })
        ));
        assert!(matches!(
            parse_release(no_url, version(0, 1, 0)),
            Err(Error::UpdateResponse { .. })
        ));
    }

    #[test]
    fn invalid_local_version_is_a_typed_error() {
        assert!(matches!(
            check_latest_at("http://127.0.0.1:9/never", "not-a-version"),
            Err(Error::UpdateResponse { .. })
        ));
    }
}
