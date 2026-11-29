use std::path::Path;

use bakalibrary::cli::{Cli, Command, OverridesCommand};
use clap::Parser;

#[test]
fn no_subcommand_means_serve() {
    let cli = Cli::parse_from(["bakalibrary"]);
    assert_eq!(cli.command, None);
    assert_eq!(Command::default(), Command::Serve);
    assert_eq!(Command::default().name(), "serve");
    assert_eq!(Command::default().phase(), 6);
}

#[test]
fn top_level_commands_parse() {
    for (args, expected) in [
        (vec!["bakalibrary", "plan"], Command::Plan),
        (vec!["bakalibrary", "apply"], Command::Apply),
        (vec!["bakalibrary", "review"], Command::Review),
        (vec!["bakalibrary", "serve"], Command::Serve),
    ] {
        let cli = Cli::parse_from(args);
        assert_eq!(cli.command, Some(expected));
    }
}

#[test]
fn explain_takes_a_name_and_optional_candidates_and_limit() {
    let cli = Cli::parse_from([
        "bakalibrary",
        "explain",
        "[ReinForce] Kaguya-sama wa Kokurasetai - Ultra Romantic",
        "--candidates",
        "/tmp/candidates.json",
        "--limit",
        "5",
    ]);
    assert_eq!(
        cli.command,
        Some(Command::Explain {
            name: "[ReinForce] Kaguya-sama wa Kokurasetai - Ultra Romantic".to_owned(),
            candidates: Some(std::path::PathBuf::from("/tmp/candidates.json")),
            limit: 5,
        })
    );
    assert_eq!(cli.command.as_ref().map(Command::name), Some("explain"));
}

#[test]
fn explain_defaults_to_the_live_search_and_ten_rows() {
    let cli = Cli::parse_from(["bakalibrary", "explain", "Some Release"]);
    assert_eq!(
        cli.command,
        Some(Command::Explain {
            name: "Some Release".to_owned(),
            candidates: None,
            limit: 10,
        })
    );
}

#[test]
fn inspect_takes_a_path() {
    let cli = Cli::parse_from(["bakalibrary", "inspect", "/data/media/Anime"]);
    assert_eq!(
        cli.command,
        Some(Command::Inspect {
            path: Path::new("/data/media/Anime").to_path_buf(),
            root: None,
        })
    );
}

#[test]
fn inspect_takes_a_root() {
    let cli = Cli::parse_from([
        "bakalibrary",
        "inspect",
        "/data/media/Anime/Show S01",
        "--root",
        "/data/media/Anime",
    ]);
    assert_eq!(
        cli.command,
        Some(Command::Inspect {
            path: Path::new("/data/media/Anime/Show S01").to_path_buf(),
            root: Some(Path::new("/data/media/Anime").to_path_buf()),
        })
    );
}

#[test]
fn match_dry_run_is_a_flag() {
    let cli = Cli::parse_from(["bakalibrary", "match"]);
    assert_eq!(cli.command, Some(Command::Match { dry_run: false }));
    let cli = Cli::parse_from(["bakalibrary", "match", "--dry-run"]);
    assert_eq!(cli.command, Some(Command::Match { dry_run: true }));
}

#[test]
fn pin_takes_a_release_and_a_ref() {
    let cli = Cli::parse_from(["bakalibrary", "pin", "Some.Release", "anilist:12345"]);
    assert_eq!(
        cli.command,
        Some(Command::Pin {
            release: "Some.Release".to_owned(),
            reference: "anilist:12345".to_owned(),
        })
    );
}

#[test]
fn overrides_export_and_import_parse() {
    let cli = Cli::parse_from(["bakalibrary", "overrides", "export", "out.toml"]);
    assert_eq!(
        cli.command,
        Some(Command::Overrides {
            cmd: OverridesCommand::Export {
                path: Path::new("out.toml").to_path_buf()
            }
        })
    );
    let cli = Cli::parse_from(["bakalibrary", "overrides", "import", "in.toml"]);
    assert_eq!(
        cli.command,
        Some(Command::Overrides {
            cmd: OverridesCommand::Import {
                path: Path::new("in.toml").to_path_buf()
            }
        })
    );
    let command = cli.command.unwrap();
    assert_eq!(command.name(), "overrides import");
    assert_eq!(command.phase(), 4);
}

#[test]
fn config_flag_is_global() {
    let before = Cli::parse_from(["bakalibrary", "--config", "/etc/bakalibrary.toml", "plan"]);
    assert_eq!(
        before.config.as_deref(),
        Some(Path::new("/etc/bakalibrary.toml"))
    );
    let after = Cli::parse_from(["bakalibrary", "plan", "--config", "/etc/bakalibrary.toml"]);
    assert_eq!(
        after.config.as_deref(),
        Some(Path::new("/etc/bakalibrary.toml"))
    );
}

#[test]
fn unknown_subcommand_is_rejected() {
    assert!(Cli::try_parse_from(["bakalibrary", "nope"]).is_err());
}

#[test]
fn command_names_and_phases_are_stable() {
    let cases = [
        (
            Command::Inspect {
                path: Path::new(".").to_path_buf(),
                root: None,
            },
            "inspect",
            2,
        ),
        (Command::Match { dry_run: false }, "match", 4),
        (Command::Review, "review", 4),
        (
            Command::Pin {
                release: "r".to_owned(),
                reference: "anilist:1".to_owned(),
            },
            "pin",
            4,
        ),
        (Command::Plan, "plan", 5),
        (Command::Apply, "apply", 5),
        (
            Command::Refresh {
                release: "r".to_owned(),
            },
            "refresh",
            6,
        ),
    ];
    for (command, name, phase) in cases {
        assert_eq!(command.name(), name);
        assert_eq!(command.phase(), phase);
    }
}
