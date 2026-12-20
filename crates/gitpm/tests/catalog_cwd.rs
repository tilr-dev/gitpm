//! Single test in its own binary because the working directory is process-wide.
mod common;

use common::TempDir;
use gitpm::{Manager, Options, catalog};
use std::{env, fs};

#[test]
fn relative_catalog_stays_bound_to_open_directory() {
    let dir = TempDir::new();
    let original_cwd = env::current_dir().unwrap();
    let opening_dir = dir.path().join("opening.json");
    let later_dir = dir.path().join("later");
    fs::create_dir(&opening_dir).unwrap();
    fs::create_dir(&later_dir).unwrap();

    let id = "365ade82-57cd-53a7-a61f-c790d46cba87";
    let source = common::author(&dir.path().join("source"), id, "demo");
    for catalog_dir in [
        opening_dir.join("catalog"),
        opening_dir.join("catalog.json"),
    ] {
        catalog::register(
            catalog_dir.to_str().unwrap(),
            source.to_str().unwrap(),
            "HEAD",
        )
        .unwrap();
    }

    for (index, location) in ["catalog", "catalog/catalog.json", "."]
        .into_iter()
        .enumerate()
    {
        env::set_current_dir(&opening_dir).unwrap();
        let manager = Manager::open_with(
            dir.path().join(format!("workspace-{index}")),
            Options {
                catalog: Some(location.into()),
                ..Options::default()
            },
        )
        .unwrap();
        let before = manager.browse_catalog().unwrap().items.len();
        assert!(before >= 2);
        env::set_current_dir(&later_dir).unwrap();
        assert_eq!(
            manager.browse_catalog().unwrap().items.len(),
            before,
            "{location}"
        );
        assert_eq!(manager.install_from_catalog(id, None).unwrap().id, id);
    }
    env::set_current_dir(&opening_dir).unwrap();
    let invalid_workspace = dir.path().join("invalid-workspace");
    let result = Manager::open_with(
        &invalid_workspace,
        Options {
            catalog: Some("catalog/catalog.json/.".into()),
            ..Options::default()
        },
    );
    assert!(matches!(result, Err(gitpm::Error::InvalidArgument(_))));
    assert!(!invalid_workspace.exists());
    env::set_current_dir(original_cwd).unwrap();
}
