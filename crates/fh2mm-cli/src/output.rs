//! Shared terminal output, translations and small formatting helpers.

use std::io::Write;
use std::path::Path;
use std::sync::OnceLock;

use fh2mm_core::Warning;
use fh2mm_core::config;
use fh2mm_core::deploy::{Conflict, Placement};
use fh2mm_core::i18n::{self, Translator};
use fh2mm_core::instance::ProfileSwitchSaves;
use fh2mm_core::modpack::ModKind;

use crate::error::Result;

static TRANSLATOR: OnceLock<Translator> = OnceLock::new();

pub(crate) fn tr() -> &'static Translator {
    TRANSLATOR.get_or_init(|| Translator::load(None, &i18n::system_code()))
}

pub(crate) fn t(key: &'static str) -> String {
    tr().t(key)
}

pub(crate) fn tf(key: &'static str, args: &[(&str, String)]) -> String {
    tr().tf(key, args)
}

/// Clap attributes are evaluated at runtime, so help texts can be translated.
/// Clap needs `'static` strings, so each help text is leaked once per command
/// build; the process exits shortly after.
pub(crate) fn cli_help(key: &'static str) -> &'static str {
    Box::leak(tr().t(key).into_boxed_str())
}

/// Asks `s/N` on the terminal; `--yes` skips the question. Anything other
/// than an explicit yes cancels the action.
pub(crate) fn ask(yes: bool) -> Result<bool> {
    if yes {
        return Ok(true);
    }
    print!("{}", t("cli.confirm.prompt"));
    let _ = std::io::stdout().flush();
    let mut line = String::new();
    if std::io::stdin().read_line(&mut line).is_err() {
        return Ok(false);
    }
    let answer = line.trim().to_lowercase();
    Ok(matches!(answer.as_str(), "s" | "si" | "sí" | "y" | "yes"))
}

/// Reports that the user declined and leaves everything untouched.
pub(crate) fn cancelled() -> Result<()> {
    println!("{}", t("cli.confirm.cancelled"));
    Ok(())
}

pub(crate) fn init_translator(data_root: Option<&Path>) {
    let code = data_root
        .and_then(|root| config::load(root).ok())
        .and_then(|config| config.language)
        .unwrap_or_else(|| match data_root {
            Some(root) => i18n::default_for(root),
            None => i18n::system_code(),
        });
    let _ = TRANSLATOR.set(Translator::load(data_root, &code));
}

pub(crate) fn switch_mode_label(mode: ProfileSwitchSaves) -> String {
    t(i18n::switch_mode_key(mode))
}

pub(crate) fn placement_label(placement: Placement) -> String {
    tr().t(match placement {
        Placement::Hardlink => "common.placement.hardlink",
        Placement::Copy => "common.placement.copy",
    })
}

pub(crate) fn print_conflicts(conflicts: &[Conflict]) {
    for conflict in conflicts {
        println!(
            "{}",
            tf(
                "deploy.conflict",
                &[
                    ("path", conflict.path.clone()),
                    ("winner", conflict.winner.clone()),
                    ("losers", conflict.losers.join(", "))
                ]
            )
        );
        if conflict.managed {
            println!("{}", t("deploy.conflict.managed_short"));
        }
    }
}

pub(crate) fn print_warnings(warnings: &[Warning]) {
    for warning in warnings {
        println!("{}", tr().tf(warning.i18n_key(), &warning.i18n_args()));
    }
}

pub(crate) fn files_label(count: usize) -> String {
    tf(i18n::FILES_COUNT_KEY, &[("count", count.to_string())])
}

pub(crate) fn kind_label(kind: ModKind) -> String {
    tr().t(i18n::mod_kind_key(kind))
}
