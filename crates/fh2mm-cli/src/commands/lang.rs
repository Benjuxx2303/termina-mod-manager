use super::*;
use fh2mm_core::i18n;

pub(crate) fn run_lang(data_root: &Path, command: LangCommand) -> Result<()> {
    match command {
        LangCommand::Check { code } => {
            let Some(report) = i18n::check(data_root, &code) else {
                return Err(CliError::Message(tf(
                    "lang.check.unknown",
                    &[("code", code)],
                )));
            };

            println!(
                "{}",
                tf(
                    "lang.check.title",
                    &[
                        ("code", report.meta.code.clone()),
                        ("name", report.meta.name.clone())
                    ]
                )
            );
            if !report.meta.reviewed {
                println!("{}", t("lang.check.unreviewed"));
            }
            if report.missing.is_empty() {
                println!("{}", t("lang.check.ok"));
            } else {
                println!(
                    "{}",
                    tf(
                        "lang.check.missing",
                        &[("count", report.missing.len().to_string())]
                    )
                );
                for key in &report.missing {
                    println!("{}", tf("lang.check.item", &[("key", key.clone())]));
                }
            }
            if !report.extra.is_empty() {
                println!(
                    "{}",
                    tf(
                        "lang.check.extra",
                        &[("count", report.extra.len().to_string())]
                    )
                );
                for key in &report.extra {
                    println!("{}", tf("lang.check.item", &[("key", key.clone())]));
                }
            }
            println!(
                "{}",
                tf(
                    "lang.check.summary",
                    &[
                        ("missing", report.missing.len().to_string()),
                        ("extra", report.extra.len().to_string())
                    ]
                )
            );
            Ok(())
        }
    }
}
