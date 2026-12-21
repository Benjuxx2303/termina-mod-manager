use fh2mm_core::config;
use fh2mm_core::update::{self, Channel, UpdateCheck};

use super::*;

pub(crate) fn run_update(data_root: &Path, _check: bool, channel: Option<Channel>) -> Result<()> {
    let channel = match channel {
        Some(channel) => channel,
        None => config::load(data_root)
            .ok()
            .and_then(|config| config.update_channel)
            .unwrap_or_default(),
    };
    let result = update::check(channel)?;
    println!("{}", format_check(&result));
    Ok(())
}

pub(crate) fn format_check(result: &UpdateCheck) -> String {
    match result {
        UpdateCheck::UpToDate { current } => {
            tf("update.up_to_date", &[("version", current.to_string())])
        }
        UpdateCheck::Available {
            current,
            latest,
            release_url,
        } => tf(
            "update.available",
            &[
                ("current", current.to_string()),
                ("latest", latest.to_string()),
                ("url", release_url.clone()),
            ],
        ),
        UpdateCheck::NoRelease { channel } => {
            tf("update.no_release", &[("channel", t(channel.i18n_key()))])
        }
    }
}

#[cfg(test)]
mod tests {
    use fh2mm_core::update::Version;

    use super::*;

    fn version(major: u64, minor: u64, patch: u64) -> Version {
        Version {
            major,
            minor,
            patch,
            nightly: None,
        }
    }

    #[test]
    fn formats_up_to_date() {
        let text = format_check(&UpdateCheck::UpToDate {
            current: version(0, 1, 0),
        });

        assert!(text.contains("0.1.0"), "{text}");
    }

    #[test]
    fn formats_available_with_version_and_url() {
        let text = format_check(&UpdateCheck::Available {
            current: version(0, 1, 0),
            latest: version(0, 2, 0),
            release_url: "https://example.test/release".to_string(),
        });

        assert!(text.contains("0.2.0"), "{text}");
        assert!(text.contains("https://example.test/release"), "{text}");
    }
}

#[cfg(test)]
mod channel_tests {
    use super::*;

    #[test]
    fn formats_no_release_for_channel() {
        let text = format_check(&UpdateCheck::NoRelease {
            channel: Channel::Nightly,
        });

        assert!(!text.is_empty(), "{text}");
    }
}
