use fh2mm_core::update::{self, UpdateCheck};

use super::*;

pub(crate) fn run_update(_check: bool) -> Result<()> {
    let result = update::check_latest()?;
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
