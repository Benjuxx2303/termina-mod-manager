//! Language catalogs and runtime translation.
//!
//! Catalogs live in `lang/<code>.toml`. Spanish and English are embedded in
//! the binary; Spanish is the reference used by `lang check`. Extra catalogs
//! are read from `<data_root>/lang/` and replace a built-in catalog with the
//! same code. Lookups fall back to English and, if that fails, to the key.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

use serde::Deserialize;

use crate::error::{Error, Result};
use crate::instance::ProfileSwitchSaves;
use crate::modpack::ModKind;
use crate::paths;

/// Complete language used as the reference by `lang check`.
pub const REFERENCE_CODE: &str = "es";
/// Language used when a key is missing from the active catalog.
pub const FALLBACK_CODE: &str = "en";

const BUILTIN: &[(&str, &str)] = &[
    ("es", include_str!("../../../assets/lang/es.toml")),
    ("en", include_str!("../../../assets/lang/en.toml")),
    ("pt-BR", include_str!("../../../assets/lang/pt-BR.toml")),
    ("ru", include_str!("../../../assets/lang/ru.toml")),
];

/// Key for the number of files of a mod.
pub const FILES_COUNT_KEY: &str = "common.files_count";

/// Key describing a mod kind.
pub fn mod_kind_key(kind: ModKind) -> &'static str {
    match kind {
        ModKind::Plugin => "common.mod_kind.plugin",
        ModKind::Overhaul => "common.mod_kind.overhaul",
        ModKind::Unknown => "common.mod_kind.unknown",
    }
}

/// Key describing whether saves follow the active profile.
pub fn switch_mode_key(mode: ProfileSwitchSaves) -> &'static str {
    match mode {
        ProfileSwitchSaves::Keep => "saveset.switch_mode.keep",
        ProfileSwitchSaves::FollowProfile => "saveset.switch_mode.follow_profile",
    }
}

/// Descriptive fields stored in the `[meta]` table of a catalog.
#[derive(Debug, Clone, Deserialize)]
pub struct Meta {
    pub code: String,
    pub name: String,
    #[serde(default)]
    pub author: Option<String>,
    #[serde(default)]
    pub version: Option<u32>,
    #[serde(default = "reviewed_default")]
    pub reviewed: bool,
}

fn reviewed_default() -> bool {
    true
}

#[derive(Debug, Deserialize)]
struct CatalogFile {
    meta: Meta,
    #[serde(default)]
    strings: BTreeMap<String, String>,
}

/// One parsed language file.
#[derive(Debug, Clone)]
pub struct Catalog {
    pub meta: Meta,
    pub strings: BTreeMap<String, String>,
}

impl Catalog {
    fn from_text(path: &Path, text: &str) -> Result<Self> {
        let file: CatalogFile = toml::from_str(text).map_err(|source| Error::TomlDeserialize {
            path: path.to_path_buf(),
            source,
        })?;
        Ok(Self {
            meta: file.meta,
            strings: file.strings,
        })
    }

    fn empty(code: &str) -> Self {
        Self {
            meta: Meta {
                code: code.to_string(),
                name: code.to_string(),
                author: None,
                version: None,
                reviewed: true,
            },
            strings: BTreeMap::new(),
        }
    }

    /// Looks up a key, returning `None` when the catalog does not define it.
    pub fn get(&self, key: &str) -> Option<&str> {
        self.strings.get(key).map(String::as_str)
    }
}

/// Returns a built-in catalog by code (case-insensitive).
pub fn builtin(code: &str) -> Option<Catalog> {
    BUILTIN
        .iter()
        .find(|(candidate, _)| candidate.eq_ignore_ascii_case(code))
        .and_then(|(_, text)| Catalog::from_text(Path::new("<builtin>"), text).ok())
}

fn external_catalogs(data_root: &Path) -> Vec<Catalog> {
    let Ok(entries) = std::fs::read_dir(paths::lang_dir(data_root)) else {
        return Vec::new();
    };
    let mut catalogs = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        let is_toml = path
            .extension()
            .and_then(|ext| ext.to_str())
            .is_some_and(|ext| ext.eq_ignore_ascii_case("toml"));
        if !is_toml {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(&path) else {
            continue;
        };
        if let Ok(catalog) = Catalog::from_text(&path, &text) {
            catalogs.push(catalog);
        }
    }
    catalogs.sort_by(|a, b| a.meta.code.cmp(&b.meta.code));
    catalogs
}

/// Loads the external catalog for `code`, falling back to the built-in one.
pub fn load_catalog(data_root: Option<&Path>, code: &str) -> Option<Catalog> {
    if let Some(root) = data_root
        && let Some(catalog) = external_catalogs(root)
            .into_iter()
            .find(|catalog| catalog.meta.code.eq_ignore_ascii_case(code))
    {
        return Some(catalog);
    }
    builtin(code)
}

/// Lists built-in and external catalogs, one entry per code. An external
/// catalog silently replaces the built-in one with the same code.
pub fn available(data_root: &Path) -> Vec<Meta> {
    let mut by_code: BTreeMap<String, Meta> = BTreeMap::new();
    for (code, text) in BUILTIN {
        if let Ok(catalog) = Catalog::from_text(Path::new(code), text) {
            by_code.insert(code.to_string(), catalog.meta);
        }
    }
    for catalog in external_catalogs(data_root) {
        by_code.insert(catalog.meta.code.clone(), catalog.meta);
    }
    by_code.into_values().collect()
}

/// Picks the best language for a system locale from the available codes.
pub fn resolve_locale(locale: &str, codes: &[String]) -> String {
    let normalized = locale.replace('_', "-");
    if let Some(code) = codes
        .iter()
        .find(|code| code.eq_ignore_ascii_case(&normalized))
    {
        return code.clone();
    }

    let language = normalized.split('-').next().unwrap_or_default();
    if let Some(code) = codes.iter().find(|code| {
        code.split('-')
            .next()
            .unwrap_or_default()
            .eq_ignore_ascii_case(language)
    }) {
        return code.clone();
    }

    if codes
        .iter()
        .any(|code| code.eq_ignore_ascii_case(FALLBACK_CODE))
    {
        return FALLBACK_CODE.to_string();
    }
    codes
        .first()
        .cloned()
        .unwrap_or_else(|| FALLBACK_CODE.to_string())
}

/// Language code to use on a fresh install, following the system locale.
pub fn default_for(data_root: &Path) -> String {
    let codes: Vec<String> = available(data_root)
        .into_iter()
        .map(|meta| meta.code)
        .collect();
    let locale = sys_locale::get_locale().unwrap_or_else(|| FALLBACK_CODE.to_string());
    resolve_locale(&locale, &codes)
}

/// Language code matching the current system locale.
pub fn system_code() -> String {
    let codes: Vec<String> = BUILTIN.iter().map(|(code, _)| code.to_string()).collect();
    let locale = sys_locale::get_locale().unwrap_or_else(|| FALLBACK_CODE.to_string());
    resolve_locale(&locale, &codes)
}

/// Active and fallback catalogs ready for lookups. Cheap to clone.
#[derive(Debug, Clone)]
pub struct Translator {
    active: Arc<Catalog>,
    fallback: Arc<Catalog>,
}

impl Translator {
    /// Loads `code` from the data directory or the built-ins. Never fails:
    /// unknown codes produce a translator that only answers with the English
    /// catalog (and finally with the key itself).
    pub fn load(data_root: Option<&Path>, code: &str) -> Self {
        let active = load_catalog(data_root, code).unwrap_or_else(|| Catalog::empty(code));
        let fallback =
            load_catalog(data_root, FALLBACK_CODE).unwrap_or_else(|| Catalog::empty(FALLBACK_CODE));
        Self {
            active: Arc::new(active),
            fallback: Arc::new(fallback),
        }
    }

    pub fn code(&self) -> &str {
        &self.active.meta.code
    }

    pub fn meta(&self) -> &Meta {
        &self.active.meta
    }

    /// Returns the text for `key`: active catalog, then English, then the key.
    pub fn t(&self, key: &str) -> String {
        if let Some(text) = self.active.get(key) {
            return text.to_string();
        }
        if let Some(text) = self.fallback.get(key) {
            return text.to_string();
        }
        key.to_string()
    }

    /// Like [`Translator::t`], replacing `{name}` placeholders.
    pub fn tf<S: AsRef<str>>(&self, key: &str, args: &[(&str, S)]) -> String {
        let mut text = self.t(key);
        for (name, value) in args {
            text = text.replace(&format!("{{{name}}}"), value.as_ref());
        }
        text
    }

    /// Renders a typed core error using its `error.<variant>` key.
    pub fn error_message(&self, error: &Error) -> String {
        let mut args = error.i18n_args();
        if let Some(kind) = error.entity_kind() {
            args.push(("kind", self.t(kind.i18n_key())));
        }
        self.tf(error.i18n_key(), &args)
    }
}

/// Result of comparing a catalog with the reference language.
#[derive(Debug, Clone)]
pub struct CheckReport {
    pub meta: Meta,
    pub missing: Vec<String>,
    pub extra: Vec<String>,
}

/// Compares `code` with Spanish. Returns `None` for unknown languages.
pub fn check(data_root: &Path, code: &str) -> Option<CheckReport> {
    let reference = load_catalog(Some(data_root), REFERENCE_CODE)?;
    let catalog = load_catalog(Some(data_root), code)?;

    let missing = reference
        .strings
        .keys()
        .filter(|key| !catalog.strings.contains_key(*key))
        .cloned()
        .collect();
    let extra = catalog
        .strings
        .keys()
        .filter(|key| !reference.strings.contains_key(*key))
        .cloned()
        .collect();

    Some(CheckReport {
        meta: catalog.meta,
        missing,
        extra,
    })
}

#[cfg(test)]
mod tests {
    use std::fs;

    use tempfile::tempdir;

    use super::*;

    fn catalog_text(code: &str, strings: &str) -> String {
        format!("[meta]\ncode = \"{code}\"\nname = \"{code}\"\n\n[strings]\n{strings}\n")
    }

    #[test]
    fn english_has_every_spanish_key() {
        let es = builtin(REFERENCE_CODE).unwrap();
        let en = builtin(FALLBACK_CODE).unwrap();

        for key in es.strings.keys() {
            assert!(en.strings.contains_key(key), "missing English key: {key}");
        }
    }

    #[test]
    fn every_builtin_catalog_parses() {
        for (code, _) in BUILTIN {
            assert!(builtin(code).is_some(), "catalog {code} does not parse");
        }
    }

    #[test]
    fn pt_br_and_ru_are_not_reviewed() {
        assert!(!builtin("pt-BR").unwrap().meta.reviewed);
        assert!(!builtin("ru").unwrap().meta.reviewed);
        assert!(builtin(REFERENCE_CODE).unwrap().meta.reviewed);
    }

    #[test]
    fn missing_key_returns_the_key() {
        let translator = Translator::load(None, "es");

        assert_eq!(
            translator.t("this.key.does.not.exist"),
            "this.key.does.not.exist"
        );
    }

    #[test]
    fn substitutes_placeholders() {
        let translator = Translator::load(None, "es");

        let text = translator.tf("deploy.done", &[("count", "3")]);

        assert!(text.contains('3'));
        assert!(!text.contains("{count}"));
    }

    #[test]
    fn unknown_external_key_falls_back_to_english() {
        let tmp = tempdir().unwrap();
        fs::create_dir_all(paths::lang_dir(tmp.path())).unwrap();
        fs::write(
            paths::lang_dir(tmp.path()).join("es.toml"),
            catalog_text("es", "\"app.title\" = \"Personalizado\""),
        )
        .unwrap();

        let translator = Translator::load(Some(tmp.path()), "es");

        assert_eq!(translator.t("app.title"), "Personalizado");
        assert_eq!(
            translator.t("app.subtitle"),
            "Mod manager for Fear & Hunger 2: Termina"
        );
    }

    #[test]
    fn external_catalog_replaces_builtin() {
        let tmp = tempdir().unwrap();
        fs::create_dir_all(paths::lang_dir(tmp.path())).unwrap();
        fs::write(
            paths::lang_dir(tmp.path()).join("custom.toml"),
            catalog_text("custom", "\"app.title\" = \"Custom\""),
        )
        .unwrap();

        let codes: Vec<String> = available(tmp.path())
            .into_iter()
            .map(|meta| meta.code)
            .collect();

        assert!(codes.contains(&"custom".to_string()));
    }

    #[test]
    fn resolves_system_locales() {
        let codes: Vec<String> = ["es", "en", "pt-BR", "ru"]
            .iter()
            .map(|code| code.to_string())
            .collect();

        assert_eq!(resolve_locale("es-ES", &codes), "es");
        assert_eq!(resolve_locale("pt-BR", &codes), "pt-BR");
        assert_eq!(resolve_locale("pt-PT", &codes), "pt-BR");
        assert_eq!(resolve_locale("ru-RU", &codes), "ru");
        assert_eq!(resolve_locale("en-GB", &codes), "en");
        assert_eq!(resolve_locale("fr-FR", &codes), "en");
    }

    #[test]
    fn check_reports_missing_and_extra_keys() {
        let tmp = tempdir().unwrap();
        fs::create_dir_all(paths::lang_dir(tmp.path())).unwrap();
        fs::write(
            paths::lang_dir(tmp.path()).join("test.toml"),
            catalog_text("test", "\"app.title\" = \"Test\"\n\"only.here\" = \"x\""),
        )
        .unwrap();

        let report = check(tmp.path(), "test").unwrap();

        assert!(!report.missing.is_empty());
        assert_eq!(report.extra, vec!["only.here".to_string()]);
    }
}
