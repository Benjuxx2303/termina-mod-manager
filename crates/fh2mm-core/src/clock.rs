//! Timestamps shared by the modules that write state files.

use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

/// Current local time as an RFC 3339 string, falling back to UTC.
pub(crate) fn now_rfc3339() -> String {
    let now = OffsetDateTime::now_local().unwrap_or_else(|_| OffsetDateTime::now_utc());
    now.format(&Rfc3339).unwrap_or_default()
}

/// Current local time as a stamp for exported file names (`20261204_1644`).
pub(crate) fn now_for_export() -> String {
    let now = OffsetDateTime::now_local().unwrap_or_else(|_| OffsetDateTime::now_utc());
    format!(
        "{:04}{:02}{:02}_{:02}{:02}",
        now.year(),
        u8::from(now.month()),
        now.day(),
        now.hour(),
        now.minute()
    )
}

/// Current local time as a compact, filename-friendly stamp (`20261202-153000`).
pub(crate) fn now_for_path() -> String {
    let now = OffsetDateTime::now_local().unwrap_or_else(|_| OffsetDateTime::now_utc());
    format!(
        "{:04}{:02}{:02}-{:02}{:02}{:02}",
        now.year(),
        u8::from(now.month()),
        now.day(),
        now.hour(),
        now.minute(),
        now.second()
    )
}
