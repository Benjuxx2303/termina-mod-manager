use super::*;
use fh2mm_core::deploy::{self, ActionKind, DeployOptions};
use fh2mm_core::instance;

pub(crate) fn run_deploy(data_root: &Path, instance_id: &str, dry_run: bool) -> Result<()> {
    let report = deploy::deploy(data_root, instance_id, &DeployOptions { dry_run })?;

    if report.dry_run {
        println!(
            "{}",
            tf("deploy.dry_run", &[("profile", report.profile.clone())])
        );
    }
    if report.actions.is_empty() {
        println!(
            "{}",
            tf("deploy.no_changes", &[("profile", report.profile.clone())])
        );
    } else {
        for action in &report.actions {
            let (symbol, verb) = match action.kind {
                ActionKind::Add => ("+", t("deploy.action.add")),
                ActionKind::Update => ("~", t("deploy.action.update")),
                ActionKind::Remove => ("-", t("deploy.action.remove")),
            };
            let method = action
                .method
                .map(|placement| tf("deploy.method", &[("method", placement_label(placement))]))
                .unwrap_or_default();
            let backup = if matches!(action.kind, ActionKind::Add | ActionKind::Update)
                && action.backup.is_some()
            {
                t("deploy.backup")
            } else {
                String::new()
            };
            println!(
                "{}",
                tf(
                    "deploy.action.line",
                    &[
                        ("symbol", symbol.to_string()),
                        ("verb", verb),
                        ("path", action.path.clone()),
                        ("mod", action.mod_id.clone()),
                        ("method", method),
                        ("backup", backup)
                    ]
                )
            );
        }
        let key = if report.dry_run {
            "deploy.would_apply"
        } else {
            "deploy.done"
        };
        println!(
            "{}",
            tf(key, &[("count", report.actions.len().to_string())])
        );
    }

    print_conflicts(&report.conflicts);
    print_warnings(&report.warnings);
    Ok(())
}

pub(crate) fn run_restore(data_root: &Path, instance_id: &str, yes: bool) -> Result<()> {
    let plan = deploy::restore_plan(data_root, instance_id)?;
    if plan.removed.is_empty() && plan.restored.is_empty() {
        println!("{}", t("restore.nothing"));
        return Ok(());
    }

    println!("{}", t("restore.title"));
    println!(
        "{}",
        tf(
            "restore.confirm.removed",
            &[("count", plan.removed.len().to_string())]
        )
    );
    println!(
        "{}",
        tf(
            "restore.confirm.restored",
            &[("count", plan.restored.len().to_string())]
        )
    );
    println!("{}", t("restore.confirm.note"));
    if !ask(yes)? {
        return cancelled();
    }

    let report = deploy::restore(data_root, instance_id)?;
    if report.removed.is_empty() && report.restored.is_empty() {
        println!("{}", t("restore.nothing"));
    } else {
        println!(
            "{}",
            tf(
                "restore.done",
                &[
                    ("removed", report.removed.len().to_string()),
                    ("restored", report.restored.len().to_string())
                ]
            )
        );
    }
    print_warnings(&report.warnings);
    Ok(())
}

pub(crate) fn run_repair(data_root: &Path, instance_id: &str) -> Result<()> {
    let report = deploy::repair(data_root, instance_id)?;
    if report.had_pending {
        println!(
            "{}",
            tf(
                "repair.done",
                &[
                    ("removed", report.removed.len().to_string()),
                    ("restored", report.restored.len().to_string())
                ]
            )
        );
        println!("{}", t("repair.hint"));
    } else {
        println!("{}", t("repair.nothing"));
    }
    print_warnings(&report.warnings);
    Ok(())
}

pub(crate) fn run_launch(data_root: &Path, instance_id: &str, method: LaunchMethod) -> Result<()> {
    let report = launch::launch(data_root, instance_id, method)?;
    let instance = instance::load(data_root, instance_id)?;
    if report.deployed {
        println!(
            "{}",
            tf("launch.deployed", &[("profile", instance.active_profile)])
        );
    }
    match report.method {
        LaunchMethod::Steam => {
            let url = report.url.unwrap_or_default();
            println!(
                "{}",
                tf("launch.done", &[("name", instance.name), ("url", url)])
            );
        }
        LaunchMethod::Exe => {
            let exe = report
                .exe
                .map(|path| path.display().to_string())
                .unwrap_or_default();
            println!(
                "{}",
                tf("launch.done_exe", &[("name", instance.name), ("exe", exe)])
            );
        }
    }
    Ok(())
}

pub(crate) fn run_conflicts(data_root: &Path, instance_id: &str) -> Result<()> {
    let conflicts = deploy::conflicts(data_root, instance_id)?;
    if conflicts.is_empty() {
        println!("{}", t("conflicts.none"));
    } else {
        print_conflicts(&conflicts);
    }
    Ok(())
}

pub(crate) fn run_status(data_root: &Path, instance_id: &str) -> Result<()> {
    let status = deploy::status(data_root, instance_id)?;
    let instance = instance::load(data_root, instance_id)?;

    println!(
        "{}",
        tf(
            "status.instance",
            &[("id", instance.id.clone()), ("name", instance.name.clone())]
        )
    );
    println!(
        "{}",
        tf(
            "status.folder",
            &[("path", instance.game_dir.display().to_string())]
        )
    );
    println!(
        "{}",
        tf("status.profile", &[("profile", status.profile.clone())])
    );
    match &status.deployed {
        Some(deployed) => println!(
            "{}",
            tf(
                "status.deployed",
                &[
                    ("profile", deployed.profile.clone()),
                    ("files", files_label(deployed.entries)),
                    ("date", deployed.deployed_at.clone())
                ]
            )
        ),
        None => println!("{}", t("status.not_deployed")),
    }
    let pending = if status.pending {
        t("common.yes")
    } else {
        t("common.no")
    };
    println!("{}", tf("status.pending", &[("value", pending)]));
    println!(
        "{}",
        tf(
            "status.conflicts",
            &[("count", status.conflicts.len().to_string())]
        )
    );

    print_conflicts(&status.conflicts);
    print_warnings(&status.warnings);
    Ok(())
}
