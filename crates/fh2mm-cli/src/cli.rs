//! Command-line definition.

use std::path::PathBuf;

use clap::{Parser, Subcommand};

use crate::output::cli_help;

#[derive(Debug, Parser)]
#[command(name = "fh2mm", version, about = cli_help("cli.about"))]
pub(crate) struct Cli {
    #[arg(
        long,
        global = true,
        value_name = cli_help("cli.value.instance"),
        help = cli_help("cli.arg.instance")
    )]
    pub(crate) instance: Option<String>,

    #[command(subcommand)]
    pub(crate) command: Command,
}

#[derive(Debug, Subcommand)]
pub(crate) enum Command {
    #[command(about = cli_help("cli.command.instance"))]
    Instance {
        #[command(subcommand)]
        command: InstanceCommand,
    },

    #[command(about = cli_help("cli.command.profile"))]
    Profile {
        #[command(subcommand)]
        command: ProfileCommand,
    },

    #[command(about = cli_help("cli.command.saveset"))]
    Saveset {
        #[command(subcommand)]
        command: SavesetCommand,
    },

    #[command(about = cli_help("cli.command.mod"))]
    Mod {
        #[command(subcommand)]
        command: ModCommand,
    },

    #[command(about = cli_help("cli.command.deploy"))]
    Deploy {
        #[arg(long, help = cli_help("cli.arg.dry_run"))]
        dry_run: bool,
    },

    #[command(about = cli_help("cli.command.restore"))]
    Restore {
        #[arg(long, help = cli_help("cli.arg.yes"))]
        yes: bool,
    },

    #[command(about = cli_help("cli.command.repair"))]
    Repair,

    #[command(about = cli_help("cli.command.launch"))]
    Launch {
        #[arg(
            long,
            conflicts_with = "exe",
            help = cli_help("cli.arg.launch_steam")
        )]
        steam: bool,

        #[arg(long, help = cli_help("cli.arg.launch_exe"))]
        exe: bool,
    },

    #[command(about = cli_help("cli.command.conflicts"))]
    Conflicts,

    #[command(about = cli_help("cli.command.status"))]
    Status,

    #[command(about = cli_help("cli.command.lang"))]
    Lang {
        #[command(subcommand)]
        command: LangCommand,
    },

    #[command(about = cli_help("cli.command.data"))]
    Data {
        #[command(subcommand)]
        command: DataCommand,
    },

    #[command(about = cli_help("cli.command.update"))]
    Update {
        #[arg(long, help = cli_help("cli.arg.update_check"))]
        check: bool,
        #[arg(
            long,
            value_parser = ["stable", "nightly"],
            help = cli_help("cli.arg.update_channel")
        )]
        channel: Option<String>,
    },
}

#[derive(Debug, Subcommand)]
pub(crate) enum DataCommand {
    #[command(about = cli_help("cli.command.data.export"))]
    Export {
        #[arg(
            value_name = cli_help("cli.value.file"),
            help = cli_help("cli.arg.export_zip")
        )]
        file: PathBuf,
    },

    #[command(about = cli_help("cli.command.data.import"))]
    Import {
        #[arg(
            value_name = cli_help("cli.value.path"),
            help = cli_help("cli.arg.import_source")
        )]
        source: PathBuf,

        #[arg(
            long,
            value_name = cli_help("cli.value.categories"),
            help = cli_help("cli.arg.import_only")
        )]
        only: Option<String>,

        #[arg(long, help = cli_help("cli.arg.yes"))]
        yes: bool,
    },
}

#[derive(Debug, Subcommand)]
pub(crate) enum LangCommand {
    #[command(about = cli_help("cli.command.lang.check"))]
    Check {
        #[arg(
            help = cli_help("cli.arg.lang_code"),
            value_name = cli_help("cli.value.lang")
        )]
        code: String,
    },
}

#[derive(Debug, Subcommand)]
pub(crate) enum InstanceCommand {
    #[command(about = cli_help("cli.command.instance.add"))]
    Add {
        #[arg(long, value_name = cli_help("cli.value.name"), help = cli_help("cli.arg.name"))]
        name: String,

        #[arg(
            long,
            value_name = cli_help("cli.value.path"),
            help = cli_help("cli.arg.game_dir")
        )]
        game_dir: Option<PathBuf>,

        #[arg(long, value_name = cli_help("cli.value.id"), help = cli_help("cli.arg.id"))]
        id: Option<String>,

        #[arg(
            long,
            value_name = cli_help("cli.value.game_id"),
            help = cli_help("cli.arg.game")
        )]
        game: Option<String>,
    },

    #[command(about = cli_help("cli.command.instance.list"))]
    List,

    #[command(about = cli_help("cli.command.instance.use"))]
    Use {
        #[arg(value_name = cli_help("cli.value.id"), help = cli_help("cli.arg.instance_id"))]
        id: String,
    },

    #[command(about = cli_help("cli.command.instance.edit"))]
    Edit {
        #[arg(value_name = cli_help("cli.value.id"), help = cli_help("cli.arg.instance_id"))]
        id: String,

        #[arg(
            long,
            value_name = cli_help("cli.value.path"),
            help = cli_help("cli.arg.game_dir")
        )]
        game_dir: Option<PathBuf>,

        #[arg(
            long,
            value_name = cli_help("cli.value.id"),
            help = cli_help("cli.arg.new_instance_id")
        )]
        new_id: Option<String>,

        #[arg(
            long,
            value_name = cli_help("cli.value.app_id"),
            help = cli_help("cli.arg.steam_app_id")
        )]
        steam_app_id: Option<u32>,

        #[arg(long, help = cli_help("cli.arg.clear_steam_app_id"))]
        clear_steam_app_id: bool,
    },

    #[command(about = cli_help("cli.command.instance.order"))]
    Order {
        #[arg(
            value_name = cli_help("cli.value.id"),
            help = cli_help("cli.arg.instance_order")
        )]
        ids: Vec<String>,
    },

    #[command(about = cli_help("cli.command.instance.delete"))]
    Delete {
        #[arg(value_name = cli_help("cli.value.id"), help = cli_help("cli.arg.instance_id"))]
        id: String,

        #[arg(long, help = cli_help("cli.arg.yes"))]
        yes: bool,
    },
}

#[derive(Debug, Subcommand)]
pub(crate) enum ProfileCommand {
    #[command(about = cli_help("cli.command.profile.create"))]
    Create {
        #[arg(value_name = cli_help("cli.value.id"), help = cli_help("cli.arg.profile_id"))]
        id: String,

        #[arg(
            long,
            value_name = cli_help("cli.value.name"),
            help = cli_help("cli.arg.profile_name")
        )]
        name: Option<String>,
    },

    #[command(about = cli_help("cli.command.profile.list"))]
    List,

    #[command(about = cli_help("cli.command.profile.mods"))]
    Mods {
        #[arg(value_name = cli_help("cli.value.profile"), help = cli_help("cli.arg.profile"))]
        profile: Option<String>,
    },

    #[command(about = cli_help("cli.command.profile.add_mod"))]
    AddMod {
        #[arg(value_name = cli_help("cli.value.id"), help = cli_help("cli.arg.mod_id"))]
        id: String,
    },

    #[command(about = cli_help("cli.command.profile.remove_mod"))]
    RemoveMod {
        #[arg(value_name = cli_help("cli.value.id"), help = cli_help("cli.arg.mod_id"))]
        id: String,
    },

    #[command(about = cli_help("cli.command.profile.enable"))]
    Enable {
        #[arg(value_name = cli_help("cli.value.id"), help = cli_help("cli.arg.mod_id"))]
        id: String,
    },

    #[command(about = cli_help("cli.command.profile.disable"))]
    Disable {
        #[arg(value_name = cli_help("cli.value.id"), help = cli_help("cli.arg.mod_id"))]
        id: String,
    },

    #[command(about = cli_help("cli.command.profile.move"))]
    Move {
        #[arg(value_name = cli_help("cli.value.id"), help = cli_help("cli.arg.mod_id"))]
        id: String,

        #[arg(
            value_name = cli_help("cli.value.position"),
            help = cli_help("cli.arg.position")
        )]
        position: usize,
    },

    #[command(about = cli_help("cli.command.profile.clone"))]
    Clone {
        #[arg(
            value_name = cli_help("cli.value.profile"),
            help = cli_help("cli.arg.source_profile")
        )]
        source: String,

        #[arg(
            value_name = cli_help("cli.value.profile"),
            help = cli_help("cli.arg.target_profile")
        )]
        target: String,

        #[arg(
            long,
            value_name = cli_help("cli.value.name"),
            help = cli_help("cli.arg.new_profile_name")
        )]
        name: Option<String>,
    },

    #[command(about = cli_help("cli.command.profile.delete"))]
    Delete {
        #[arg(value_name = cli_help("cli.value.id"), help = cli_help("cli.arg.profile_id"))]
        id: String,

        #[arg(long, help = cli_help("cli.arg.yes"))]
        yes: bool,
    },

    #[command(about = cli_help("cli.command.profile.activate"))]
    Activate {
        #[arg(value_name = cli_help("cli.value.id"), help = cli_help("cli.arg.profile_id"))]
        id: String,
    },

    #[command(about = cli_help("cli.command.profile.save"))]
    Save {
        #[arg(
            long,
            value_name = cli_help("cli.value.name"),
            help = cli_help("cli.arg.snapshot_name")
        )]
        name: Option<String>,
    },

    #[command(about = cli_help("cli.command.profile.snapshots"))]
    Snapshots,

    #[command(about = cli_help("cli.command.profile.load"))]
    Load {
        #[arg(
            value_name = cli_help("cli.value.snapshot"),
            help = cli_help("cli.arg.snapshot")
        )]
        snapshot: String,

        #[arg(long, help = cli_help("cli.arg.yes"))]
        yes: bool,
    },

    #[command(about = cli_help("cli.command.profile.load_file"))]
    LoadFile {
        #[arg(
            value_name = cli_help("cli.value.file"),
            help = cli_help("cli.arg.profile_file")
        )]
        file: PathBuf,

        #[arg(long, help = cli_help("cli.arg.yes"))]
        yes: bool,
    },

    #[command(about = cli_help("cli.command.profile.restore"))]
    Restore {
        #[arg(long, help = cli_help("cli.arg.yes"))]
        yes: bool,
    },

    #[command(about = cli_help("cli.command.profile.export"))]
    Export {
        #[arg(value_name = cli_help("cli.value.id"), help = cli_help("cli.arg.profile_id"))]
        id: String,

        #[arg(
            long,
            short,
            value_name = cli_help("cli.value.file"),
            help = cli_help("cli.arg.profile_output")
        )]
        output: PathBuf,

        #[arg(long, help = cli_help("cli.arg.force"))]
        force: bool,
    },

    #[command(about = cli_help("cli.command.profile.import"))]
    Import {
        #[arg(
            value_name = cli_help("cli.value.file"),
            help = cli_help("cli.arg.profile_file")
        )]
        file: PathBuf,

        #[arg(
            long,
            value_name = cli_help("cli.value.id"),
            help = cli_help("cli.arg.new_profile_id")
        )]
        id: Option<String>,

        #[arg(
            long,
            value_name = cli_help("cli.value.name"),
            help = cli_help("cli.arg.new_profile_name")
        )]
        name: Option<String>,
    },

    #[command(about = cli_help("cli.command.profile.set_save_set"))]
    SetSaveSet {
        #[arg(value_name = cli_help("cli.value.id"), help = cli_help("cli.arg.profile_id"))]
        id: String,

        #[arg(
            value_name = cli_help("cli.value.save_set"),
            help = cli_help("cli.arg.save_set")
        )]
        save_set: String,
    },

    #[command(about = cli_help("cli.command.profile.clear_save_set"))]
    ClearSaveSet {
        #[arg(value_name = cli_help("cli.value.id"), help = cli_help("cli.arg.profile_id"))]
        id: String,
    },
}

#[derive(Debug, Subcommand)]
pub(crate) enum SavesetCommand {
    #[command(about = cli_help("cli.command.saveset.list"))]
    List,

    #[command(about = cli_help("cli.command.saveset.create"))]
    Create {
        #[arg(value_name = cli_help("cli.value.id"), help = cli_help("cli.arg.save_set_id"))]
        id: String,

        #[arg(
            long,
            value_name = cli_help("cli.value.name"),
            help = cli_help("cli.arg.save_set_name")
        )]
        name: Option<String>,
    },

    #[command(about = cli_help("cli.command.saveset.clone"))]
    Clone {
        #[arg(
            value_name = cli_help("cli.value.save_set"),
            help = cli_help("cli.arg.source_save_set")
        )]
        source: String,

        #[arg(
            value_name = cli_help("cli.value.save_set"),
            help = cli_help("cli.arg.target_save_set")
        )]
        target: String,

        #[arg(
            long,
            value_name = cli_help("cli.value.name"),
            help = cli_help("cli.arg.save_set_name")
        )]
        name: Option<String>,
    },

    #[command(about = cli_help("cli.command.saveset.rename"))]
    Rename {
        #[arg(value_name = cli_help("cli.value.id"), help = cli_help("cli.arg.save_set_id"))]
        id: String,

        #[arg(
            value_name = cli_help("cli.value.name"),
            help = cli_help("cli.arg.save_set_name")
        )]
        name: String,
    },

    #[command(about = cli_help("cli.command.saveset.delete"))]
    Delete {
        #[arg(value_name = cli_help("cli.value.id"), help = cli_help("cli.arg.save_set_id"))]
        id: String,

        #[arg(long, help = cli_help("cli.arg.yes"))]
        yes: bool,
    },

    #[command(about = cli_help("cli.command.saveset.activate"))]
    Activate {
        #[arg(value_name = cli_help("cli.value.id"), help = cli_help("cli.arg.save_set_id"))]
        id: String,
    },

    #[command(about = cli_help("cli.command.saveset.export"))]
    Export {
        #[arg(value_name = cli_help("cli.value.id"), help = cli_help("cli.arg.save_set_id"))]
        id: String,

        #[arg(
            long,
            short,
            value_name = cli_help("cli.value.file"),
            help = cli_help("cli.arg.output")
        )]
        output: PathBuf,

        #[arg(long, help = cli_help("cli.arg.force"))]
        force: bool,
    },

    #[command(about = cli_help("cli.command.saveset.import"))]
    Import {
        #[arg(
            value_name = cli_help("cli.value.file"),
            help = cli_help("cli.arg.save_set_file")
        )]
        file: PathBuf,

        #[arg(
            long,
            value_name = cli_help("cli.value.id"),
            help = cli_help("cli.arg.new_save_set_id")
        )]
        id: Option<String>,

        #[arg(
            long,
            value_name = cli_help("cli.value.name"),
            help = cli_help("cli.arg.save_set_name")
        )]
        name: Option<String>,
    },

    #[command(about = cli_help("cli.command.saveset.open"))]
    Open {
        #[arg(value_name = cli_help("cli.value.id"), help = cli_help("cli.arg.save_set_id"))]
        id: String,
    },

    #[command(about = cli_help("cli.command.saveset.detach"))]
    Detach {
        #[arg(long, help = cli_help("cli.arg.yes"))]
        yes: bool,
    },

    #[command(about = cli_help("cli.command.saveset.adopt"))]
    Adopt {
        #[arg(
            long,
            value_name = cli_help("cli.value.name"),
            help = cli_help("cli.arg.save_set_name")
        )]
        name: Option<String>,
    },

    #[command(about = cli_help("cli.command.saveset.switch_mode"))]
    SwitchMode {
        #[arg(
            value_name = cli_help("cli.value.mode"),
            help = cli_help("cli.arg.switch_mode")
        )]
        mode: String,
    },
}

#[derive(Debug, Subcommand)]
pub(crate) enum ModCommand {
    #[command(about = cli_help("cli.command.mod.import"))]
    Import {
        #[arg(
            value_name = cli_help("cli.value.file"),
            help = cli_help("cli.arg.archive_file")
        )]
        file: PathBuf,

        #[arg(
            long,
            value_name = cli_help("cli.value.id"),
            help = cli_help("cli.arg.mod_id_new")
        )]
        id: Option<String>,

        #[arg(
            long,
            value_name = cli_help("cli.value.name"),
            help = cli_help("cli.arg.mod_name")
        )]
        name: Option<String>,

        #[arg(
            long,
            value_name = cli_help("cli.value.prefix"),
            help = cli_help("cli.arg.prefix")
        )]
        prefix: Option<String>,
    },

    #[command(about = cli_help("cli.command.mod.list"))]
    List,
}
