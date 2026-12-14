use super::*;

// Translation of core enums into interface labels.

pub(in crate::app) fn files_label(tr: &Translator, count: usize) -> String {
    tr.tf(i18n::FILES_COUNT_KEY, &[("count", count.to_string())])
}

pub(in crate::app) fn kind_label(tr: &Translator, kind: ModKind) -> String {
    tr.t(i18n::mod_kind_key(kind))
}

pub(in crate::app) fn switch_mode_label(tr: &Translator, mode: ProfileSwitchSaves) -> String {
    tr.t(i18n::switch_mode_key(mode))
}

pub(in crate::app) fn level_tag(tr: &Translator, level: Level) -> String {
    tr.t(match level {
        Level::Info => "common.log_level.info",
        Level::Ok => "common.log_level.ok",
        Level::Warn => "common.log_level.warn",
        Level::Error => "common.log_level.error",
    })
}
