use fh2mm_core::transfer::{self, DataCategories};

use super::*;

pub(crate) fn run_data(data_root: &Path, command: DataCommand) -> Result<()> {
    match command {
        DataCommand::Export { file } => {
            let report = transfer::export(data_root, &file)?;
            println!(
                "{}",
                tf(
                    "data.exported",
                    &[
                        ("path", report.path.display().to_string()),
                        ("files", report.files.to_string()),
                    ]
                )
            );
            Ok(())
        }
        DataCommand::Import { source, only, yes } => {
            let categories = parse_categories(only.as_deref())?;
            let summary = transfer::inspect_source(&source)?;
            if summary.is_empty() {
                println!("{}", t("data.import.empty"));
                return Ok(());
            }
            println!("{}", t("data.import.confirm.title"));
            println!(
                "{}",
                tf(
                    "data.import.confirm.source",
                    &[("path", source.display().to_string())]
                )
            );
            println!(
                "{}",
                tf(
                    "data.import.confirm.counts",
                    &[
                        ("defs", summary.defs.to_string()),
                        ("mods", summary.mods.to_string()),
                        ("instances", summary.instances.to_string()),
                        ("savesets", summary.savesets.to_string()),
                    ]
                )
            );
            println!("{}", t("data.import.confirm.note"));
            if !ask(yes)? {
                return cancelled();
            }
            let report = transfer::import_data(data_root, &source, categories)?;
            println!(
                "{}",
                tf(
                    "data.imported",
                    &[
                        ("path", report.backup.display().to_string()),
                        ("defs", report.imported.defs.to_string()),
                        ("mods", report.imported.mods.to_string()),
                        ("instances", report.imported.instances.to_string()),
                        ("savesets", report.imported.savesets.to_string()),
                    ]
                )
            );
            for warning in &report.warnings {
                println!("{}", tf(warning.i18n_key(), &warning.i18n_args()));
            }
            Ok(())
        }
    }
}

fn parse_categories(text: Option<&str>) -> Result<DataCategories> {
    let Some(text) = text else {
        return Ok(DataCategories::all());
    };
    let mut categories = DataCategories {
        defs: false,
        mods: false,
        instances: false,
        savesets: false,
    };
    for part in text
        .split(',')
        .map(str::trim)
        .filter(|part| !part.is_empty())
    {
        match part {
            "defs" => categories.defs = true,
            "mods" => categories.mods = true,
            "instances" => categories.instances = true,
            "savesets" => categories.savesets = true,
            other => {
                return Err(CliError::Message(tf(
                    "cli.error.unknown_category",
                    &[("value", other.to_string())],
                )));
            }
        }
    }
    if !categories.any() {
        return Err(CliError::Message(t("error.no_data_selected")));
    }
    Ok(categories)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_category_lists() {
        assert_eq!(parse_categories(None).ok(), Some(DataCategories::all()));
        assert_eq!(
            parse_categories(Some("defs, savesets")).ok(),
            Some(DataCategories {
                defs: true,
                mods: false,
                instances: false,
                savesets: true,
            })
        );
        assert!(parse_categories(Some("")).is_err());
        assert!(parse_categories(Some("unknown")).is_err());
    }
}
