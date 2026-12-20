//! End-to-end tests of the `gitpm` binary on local Git repositories and catalogs.
//! Hermetic: each test runs the CLI with a cleared environment, a fixture HOME/TMPDIR
//! and Git config, and every GITPM_* path inside its own temp directory.
mod common;
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
    sync::atomic::{AtomicU64, Ordering},
};
static NEXT: AtomicU64 = AtomicU64::new(0);
struct Fixture {
    dir: PathBuf,
    repo: PathBuf,
    root: PathBuf,
}
impl Fixture {
    fn new() -> Self {
        let dir = std::env::temp_dir().join(format!(
            "gitpm-cli-test-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&dir).unwrap();
        fs::create_dir(dir.join("tmp")).unwrap();
        fs::create_dir(dir.join("home")).unwrap();
        // The catalog location every command gets must exist (it starts empty).
        fs::create_dir(dir.join("catalog")).unwrap();
        fs::write(
            dir.join("home/.gitconfig"),
            "[user]\n\tname = Test\n\temail = test@example.invalid\n[init]\n\tdefaultBranch = main\n[commit]\n\tgpgsign = false\n[tag]\n\tgpgsign = false\n",
        )
        .unwrap();
        let dir = fs::canonicalize(dir).unwrap();
        let f = Self {
            repo: dir.join("upstream"),
            root: dir.join("workspace"),
            dir,
        };
        fs::create_dir(&f.repo).unwrap();
        f.git(&["init", "-b", "main"]);
        f.git(&["config", "user.name", "Test"]);
        f.git(&["config", "user.email", "test@example.invalid"]);
        f.release("1.0.0", "hello v1");
        f
    }
    /// Process with a hermetic environment: nothing from the developer's shell
    /// (GITPM_*/PM_* exported by .env, global/system Git config, TERM, NO_COLOR) reaches it.
    /// Only PATH, a fixture HOME/TMPDIR with its own Git config and what the test
    /// sets explicitly.
    fn command(&self, program: impl AsRef<std::ffi::OsStr>) -> Command {
        let mut command = Command::new(program);
        command
            .env_clear()
            .env("PATH", std::env::var_os("PATH").unwrap_or_default())
            .env("HOME", self.dir.join("home"))
            .env("TMPDIR", self.dir.join("tmp"))
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_GLOBAL", self.dir.join("home/.gitconfig"));
        command
    }
    /// The CLI under test, with every GITPM_* path inside the fixture.
    fn pm(&self) -> Command {
        let mut command = self.command(env!("CARGO_BIN_EXE_gitpm"));
        command
            .env("GITPM_ROOT", &self.root)
            .env("GITPM_SOURCES", self.dir.join("sources.txt"))
            .env("GITPM_CATALOG", self.dir.join("catalog"));
        command
    }
    fn git(&self, args: &[&str]) {
        self.git_in(&self.repo, args);
    }
    fn git_in(&self, repo: &Path, args: &[&str]) {
        let out = self
            .command("git")
            .arg("-C")
            .arg(repo)
            .args(args)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
    }
    fn release(&self, version: &str, contents: &str) {
        fs::create_dir_all(self.repo.join("dist")).unwrap();
        fs::write(
            self.repo.join("plugin.json"),
            format!(r#"{{"id":"3dce1568-569c-5b53-9321-37185e751947","name": "fixture", "version":"{version}"}}"#),
        )
        .unwrap();
        fs::write(self.repo.join("dist/index.js"), contents).unwrap();
        self.git(&["add", "."]);
        self.git(&["commit", "-m", version]);
        self.git(&["tag", "-f", &format!("v{version}")]);
    }
    fn cli(&self, args: &[&str], success: bool) -> String {
        let out = self
            .pm()
            .current_dir(&self.dir)
            .arg("--root")
            .arg(&self.root)
            .args(args)
            .output()
            .unwrap();
        assert_eq!(
            out.status.success(),
            success,
            "{args:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8(out.stdout).unwrap()
    }
    /// [`Fixture::cli`] with neither `--catalog` nor `GITPM_CATALOG`.
    fn cli_without_catalog(&self, args: &[&str], success: bool) -> String {
        let out = self
            .pm()
            .env_remove("GITPM_CATALOG")
            .current_dir(&self.dir)
            .arg("--root")
            .arg(&self.root)
            .args(args)
            .output()
            .unwrap();
        assert_eq!(
            out.status.success(),
            success,
            "{args:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8(out.stdout).unwrap()
    }
    fn install(&self) {
        self.cli(&["install", self.repo.to_str().unwrap()], true);
    }
    fn state(&self) -> serde_json::Value {
        serde_json::from_str(&self.cli(&["list"], true)).unwrap()
    }
    fn content(&self) -> String {
        fs::read_to_string(
            self.root
                .join("dist/3dce1568-569c-5b53-9321-37185e751947/index.js"),
        )
        .unwrap()
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        if std::env::var_os("GITPM_KEEP_TEST_ARTIFACTS").is_none() {
            let _ = fs::remove_dir_all(&self.dir);
        }
    }
}

#[test]
fn every_command_uses_explicit_paths_without_touching_another_workspace() {
    let f = Fixture::new();
    f.install();
    let selected = f.dir.join("staging/workspace");
    let other_before = tree_snapshot(&f.root);
    // Both cwd and GITPM_ROOT point at the active workspace. Only --root selects staging.
    let run = |args: &[&str]| {
        let mut command = f.pm();
        // Direct-origin lifecycle commands do not need a catalog. The fixture's
        // catalog directory is populated later by the catalog command group.
        if !matches!(args[0], "catalog" | "install-catalog" | "download-catalog") {
            command.env_remove("GITPM_CATALOG");
        }
        let out = command
            .current_dir(&f.root)
            .arg("--root")
            .arg(&selected)
            .args(args)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{args:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        assert_eq!(
            tree_snapshot(&f.root),
            other_before,
            "{args:?} changed the other workspace"
        );
        assert!(!f.root.join("gitpm-workspace").exists());
        String::from_utf8(out.stdout).unwrap()
    };
    let repo = f.repo.to_str().unwrap();
    run(&["install", repo]);
    assert_eq!(
        fs::read_to_string(selected.join("dist/3dce1568-569c-5b53-9321-37185e751947/index.js"))
            .unwrap(),
        "hello v1"
    );
    let list: serde_json::Value = serde_json::from_str(&run(&["list"])).unwrap();
    assert!(list["packages"]["3dce1568-569c-5b53-9321-37185e751947"].is_object());
    run(&["check"]);
    f.release("2.0.0", "hello v2");
    run(&["update", "3dce1568-569c-5b53-9321-37185e751947"]);
    assert_eq!(
        fs::read_to_string(selected.join("dist/3dce1568-569c-5b53-9321-37185e751947/index.js"))
            .unwrap(),
        "hello v2"
    );
    run(&["rollback", "3dce1568-569c-5b53-9321-37185e751947"]);
    assert_eq!(
        fs::read_to_string(selected.join("dist/3dce1568-569c-5b53-9321-37185e751947/index.js"))
            .unwrap(),
        "hello v1"
    );
    run(&["update", "all", "--dry-run"]);
    run(&["update", "all"]);
    run(&["disable", "3dce1568-569c-5b53-9321-37185e751947"]);
    assert!(
        !selected
            .join("dist/3dce1568-569c-5b53-9321-37185e751947")
            .exists()
    );
    run(&["enable", "3dce1568-569c-5b53-9321-37185e751947"]);
    run(&["sync-dist", "--dry-run"]);
    run(&["sync-dist"]);
    run(&["forget", "3dce1568-569c-5b53-9321-37185e751947"]);
    run(&["restore", "3dce1568-569c-5b53-9321-37185e751947"]);

    let fork = f.dir.join("fork");
    let fork = fork.to_str().unwrap();
    run(&[
        "fork",
        "3dce1568-569c-5b53-9321-37185e751947",
        "--into",
        fork,
    ]);
    run(&["commit", fork, "2.0.1"]);
    run(&["install", fork]);
    let fork_id = common::manifest_id(Path::new(fork));

    run(&[
        "replace",
        "3dce1568-569c-5b53-9321-37185e751947",
        "--with",
        fork_id.as_str(),
    ]);
    assert!(
        !selected
            .join("dist/3dce1568-569c-5b53-9321-37185e751947")
            .exists()
    );
    run(&[
        "replace",
        "3dce1568-569c-5b53-9321-37185e751947",
        "--with",
        "3dce1568-569c-5b53-9321-37185e751947",
    ]);
    assert!(
        selected
            .join("dist/3dce1568-569c-5b53-9321-37185e751947")
            .exists()
    );
    run(&["uninstall", fork_id.as_str(), "--force"]);
    run(&["uninstall", "3dce1568-569c-5b53-9321-37185e751947"]);
    run(&["download", repo]);
    assert!(
        !selected
            .join("dist/3dce1568-569c-5b53-9321-37185e751947")
            .exists()
    );
    run(&["uninstall", "3dce1568-569c-5b53-9321-37185e751947"]);

    run(&["catalog", "register", repo, "--ref", "v2.0.0"]);
    let sources = f.dir.join("sources.txt");
    fs::write(&sources, format!("{repo}\n")).unwrap();
    run(&["catalog", "update", "--sources", sources.to_str().unwrap()]);
    run(&["catalog", "show"]);
    run(&["catalog", "links"]);
    run(&["install-catalog", "3dce1568-569c-5b53-9321-37185e751947"]);
    assert!(
        selected
            .join("dist/3dce1568-569c-5b53-9321-37185e751947")
            .exists()
    );
    run(&["uninstall", "3dce1568-569c-5b53-9321-37185e751947"]);
    run(&["download-catalog", "3dce1568-569c-5b53-9321-37185e751947"]);
    assert!(
        !selected
            .join("dist/3dce1568-569c-5b53-9321-37185e751947")
            .exists()
    );
    run(&["uninstall", "3dce1568-569c-5b53-9321-37185e751947"]);

    // Repository-only commands must not even open the explicitly selected workspace.
    let absent = f.dir.join("must-not-open");
    let author = f.dir.join("author");
    let author = author.to_str().unwrap();
    for args in [
        vec!["init", "demo", "--into", author],
        vec!["commit", author, "0.2.0"],
        vec!["remote", author, repo],
        vec!["auth", "check", repo],
        vec!["catalog", "show"],
        vec!["catalog", "links"],
        vec!["catalog", "update", "--sources", sources.to_str().unwrap()],
        vec!["catalog", "register", repo, "--ref", "v2.0.0"],
    ] {
        let out = f
            .pm()
            .current_dir(&f.root)
            .arg("--root")
            .arg(&absent)
            .args(&args)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{args:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        assert!(!absent.exists(), "{args:?} opened a workspace");
        assert!(!f.dir.join(".must-not-open.lock").exists());
        assert_eq!(tree_snapshot(&f.root), other_before);
    }
}

fn tree_snapshot(root: &Path) -> std::collections::BTreeMap<PathBuf, Option<Vec<u8>>> {
    fn visit(
        root: &Path,
        path: &Path,
        out: &mut std::collections::BTreeMap<PathBuf, Option<Vec<u8>>>,
    ) {
        for entry in fs::read_dir(path).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                out.insert(path.strip_prefix(root).unwrap().to_owned(), None);
                visit(root, &path, out);
            } else {
                out.insert(
                    path.strip_prefix(root).unwrap().to_owned(),
                    Some(fs::read(path).unwrap()),
                );
            }
        }
    }
    let mut out = std::collections::BTreeMap::new();
    visit(root, root, &mut out);
    out
}

#[test]
fn lifecycle_and_three_removal_levels() {
    let f = Fixture::new();
    f.install();
    assert_eq!(f.content(), "hello v1");
    f.release("2.0.0", "hello v2");
    f.cli(&["update", "3dce1568-569c-5b53-9321-37185e751947"], true);
    assert_eq!(f.content(), "hello v2");
    assert_eq!(
        f.state()["packages"]["3dce1568-569c-5b53-9321-37185e751947"]["current"]["version"],
        "2.0.0"
    );
    f.cli(&["rollback", "3dce1568-569c-5b53-9321-37185e751947"], true);
    assert_eq!(f.content(), "hello v1");
    f.cli(&["update", "3dce1568-569c-5b53-9321-37185e751947"], true);
    assert_eq!(f.content(), "hello v2");
    f.cli(&["disable", "3dce1568-569c-5b53-9321-37185e751947"], true);
    assert_eq!(
        f.state()["packages"]["3dce1568-569c-5b53-9321-37185e751947"]["enabled"],
        false
    );
    // dist/ holds only active packages.
    assert!(
        !f.root
            .join("dist/3dce1568-569c-5b53-9321-37185e751947")
            .exists()
    );
    f.cli(&["enable", "3dce1568-569c-5b53-9321-37185e751947"], true);
    assert_eq!(f.content(), "hello v2");
    f.cli(&["forget", "3dce1568-569c-5b53-9321-37185e751947"], true);
    assert!(f.state()["packages"].as_object().unwrap().is_empty());
    assert!(
        f.root
            .join("worktrees/3dce1568-569c-5b53-9321-37185e751947")
            .join(".git")
            .exists()
    );
    assert!(
        !f.root
            .join("dist/3dce1568-569c-5b53-9321-37185e751947")
            .exists()
    );
    f.cli(&["restore", "3dce1568-569c-5b53-9321-37185e751947"], true);
    assert_eq!(
        f.state()["packages"]["3dce1568-569c-5b53-9321-37185e751947"]["enabled"],
        true
    );
    assert_eq!(f.content(), "hello v2");
    f.cli(&["uninstall", "3dce1568-569c-5b53-9321-37185e751947"], true);
    assert!(
        !f.root
            .join("worktrees/3dce1568-569c-5b53-9321-37185e751947")
            .exists()
    );
    assert!(
        !f.root
            .join("dist/3dce1568-569c-5b53-9321-37185e751947")
            .exists()
    );
}
#[test]
fn lifecycle_and_check_without_a_catalog() {
    let f = Fixture::new();
    let row = |out: &str| {
        out.lines()
            .find(|l| l.starts_with("3dce1568-569c-5b53-9321-37185e751947 "))
            .unwrap_or_else(|| panic!("no row: {out}"))
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
    };
    f.cli_without_catalog(&["install", f.repo.to_str().unwrap()], true);
    let out = f.cli_without_catalog(&["check"], true);
    assert!(out.contains("Catalog: none"), "{out}");
    assert_eq!(
        row(&out),
        "3dce1568-569c-5b53-9321-37185e751947 1.0.0 1.0.0 yes origin up to date"
    );
    f.release("2.0.0", "hello v2");
    let state = fs::read(f.root.join("state.json")).unwrap();
    let out = f.cli_without_catalog(&["check"], true);
    assert_eq!(
        row(&out),
        "3dce1568-569c-5b53-9321-37185e751947 1.0.0 2.0.0 (major) yes origin update available"
    );
    assert!(
        out.contains("3dce1568-569c-5b53-9321-37185e751947: 1.0.0 → 2.0.0"),
        "{out}"
    );
    assert_eq!(fs::read(f.root.join("state.json")).unwrap(), state);
    assert_eq!(f.content(), "hello v1", "check never updates");
    f.cli_without_catalog(&["update", "3dce1568-569c-5b53-9321-37185e751947"], true);
    assert_eq!(f.content(), "hello v2");
    let out = f.cli_without_catalog(&["check"], true);
    assert_eq!(
        row(&out),
        "3dce1568-569c-5b53-9321-37185e751947 2.0.0 2.0.0 yes origin up to date"
    );
    f.cli_without_catalog(&["rollback", "3dce1568-569c-5b53-9321-37185e751947"], true);
    assert_eq!(f.content(), "hello v1");
    f.cli_without_catalog(&["forget", "3dce1568-569c-5b53-9321-37185e751947"], true);
    f.cli_without_catalog(&["restore", "3dce1568-569c-5b53-9321-37185e751947"], true);
    assert_eq!(f.content(), "hello v1");
    // An origin that disappeared is a row, not a failed check.
    fs::rename(&f.repo, f.dir.join("moved")).unwrap();
    let out = f.cli_without_catalog(&["check"], true);
    assert!(
        row(&out)
            .starts_with("3dce1568-569c-5b53-9321-37185e751947 1.0.0 — yes origin origin unreachable: Repository not found"),
        "{out}"
    );
    f.cli_without_catalog(&["uninstall", "3dce1568-569c-5b53-9321-37185e751947"], true);
    assert!(
        !f.root
            .join("worktrees/3dce1568-569c-5b53-9321-37185e751947")
            .exists()
    );
}
#[test]
fn failed_update_keeps_files_and_state() {
    let f = Fixture::new();
    f.install();
    let before = f.state();
    // The newest release needs a package nobody can install.
    fs::write(f.repo.join("dist/index.js"), "v2").unwrap();
    fs::write(
        f.repo.join("plugin.json"),
        r#"{"id":"3dce1568-569c-5b53-9321-37185e751947","name": "fixture", "version":"2.0.0","dependencies":{"a68376c0-a262-545a-a4f8-afe9998880a6":"1"}}"#,
    )
    .unwrap();
    f.git(&["add", "."]);
    f.git(&["commit", "-m", "dependency"]);
    f.git(&["tag", "v2.0.0"]);
    f.cli(&["update", "3dce1568-569c-5b53-9321-37185e751947"], false);
    assert_eq!(f.state(), before);
    assert_eq!(f.content(), "hello v1");
}
#[test]
fn protects_local_edits_and_force_is_explicit() {
    let f = Fixture::new();
    f.install();
    fs::write(
        f.root
            .join("worktrees/3dce1568-569c-5b53-9321-37185e751947")
            .join("my-work.txt"),
        "keep me",
    )
    .unwrap();
    f.cli(&["update", "3dce1568-569c-5b53-9321-37185e751947"], false);
    f.cli(
        &["uninstall", "3dce1568-569c-5b53-9321-37185e751947"],
        false,
    );
    assert!(
        f.root
            .join("worktrees/3dce1568-569c-5b53-9321-37185e751947")
            .join("my-work.txt")
            .exists()
    );
    f.cli(
        &[
            "uninstall",
            "3dce1568-569c-5b53-9321-37185e751947",
            "--force",
        ],
        true,
    );
    assert!(
        !f.root
            .join("worktrees/3dce1568-569c-5b53-9321-37185e751947")
            .exists()
    );
}
#[test]
fn rejects_duplicate_path_escape_and_missing_payload() {
    let f = Fixture::new();
    f.install();
    let before = f.state();
    let again = f.cli(&["install", f.repo.to_str().unwrap()], true);
    assert_eq!(
        again,
        "3dce1568-569c-5b53-9321-37185e751947 already installed (1.0.0)\n"
    );
    f.cli(&["uninstall", "../upstream", "--force"], false);
    assert!(f.repo.exists());
    assert_eq!(f.state(), before);
    f.cli(&["uninstall", "3dce1568-569c-5b53-9321-37185e751947"], true);
    fs::remove_dir_all(f.repo.join("dist")).unwrap();
    f.git(&["add", "."]);
    f.git(&["commit", "-m", "missing dist"]);
    f.cli(&["install", f.repo.to_str().unwrap(), "--dev"], false);
    assert!(f.state()["packages"].as_object().unwrap().is_empty());
}
#[test]
fn recovery_and_lock() {
    let f = Fixture::new();
    f.install();
    let manager = gitpm::Manager::open(&f.root).unwrap();
    assert!(gitpm::Manager::open(&f.root).is_err());
    drop(manager);
    // An interrupted, uncommitted transaction is discarded by the next command that
    // opens the workspace; the read-only `list` leaves it alone.
    fs::create_dir_all(
        f.root
            .join(".pm-txn/new/dist/3dce1568-569c-5b53-9321-37185e751947"),
    )
    .unwrap();
    fs::write(
        f.root
            .join(".pm-txn/new/dist/3dce1568-569c-5b53-9321-37185e751947/index.js"),
        "half",
    )
    .unwrap();
    f.cli(&["list"], true);
    assert!(f.root.join(".pm-txn").exists(), "list must not recover");
    assert_eq!(f.content_after_recovery(), "hello v1");
    assert!(!f.root.join(".pm-txn").exists());
}
impl Fixture {
    fn content_after_recovery(&self) -> String {
        self.cli(&["enable", "3dce1568-569c-5b53-9321-37185e751947"], true);
        self.content()
    }
}

#[test]
fn direct_git_refs_and_local_author_commit() {
    let f = Fixture::new();
    f.git(&["tag", "-f", "v1.0.0"]);
    let repo = f.repo.to_str().unwrap();
    f.cli(&["install", repo, "--ref", "v1.0.0"], true);
    assert_eq!(
        f.state()["packages"]["3dce1568-569c-5b53-9321-37185e751947"]["mode"],
        serde_json::json!({"pinned": "v1.0.0"})
    );
    fs::write(f.repo.join("dist/index.js"), "author release").unwrap();
    f.cli(&["commit", repo, "1.0.1"], true);
    f.cli(&["commit", repo, "1.0.1"], false);
    // Pinned: update says so and changes nothing; --release returns to releases.
    assert_eq!(
        f.cli(&["update", "3dce1568-569c-5b53-9321-37185e751947"], true),
        "3dce1568-569c-5b53-9321-37185e751947 pinned at 1.0.0 (v1.0.0)\n"
    );
    assert_eq!(f.content(), "hello v1");
    assert_eq!(
        f.cli(
            &[
                "update",
                "3dce1568-569c-5b53-9321-37185e751947",
                "--release"
            ],
            true
        ),
        "3dce1568-569c-5b53-9321-37185e751947 updated 1.0.0 → 1.0.1\n"
    );
    assert!(
        f.state()["packages"]["3dce1568-569c-5b53-9321-37185e751947"]
            .get("mode")
            .is_none()
    );
    assert_eq!(f.content(), "author release");
    f.cli(
        &[
            "update",
            "3dce1568-569c-5b53-9321-37185e751947",
            "--ref",
            "v1.0.1",
        ],
        true,
    );
    assert_eq!(f.content(), "author release");
    let sha = f.state()["packages"]["3dce1568-569c-5b53-9321-37185e751947"]["current"]["commit"]
        .as_str()
        .unwrap()
        .to_owned();
    f.cli(&["rollback", "3dce1568-569c-5b53-9321-37185e751947"], true);
    assert_eq!(f.content(), "hello v1");
    f.cli(&["uninstall", "3dce1568-569c-5b53-9321-37185e751947"], true);
    f.cli(&["install", repo, "--ref", &sha], true);
    assert_eq!(f.content(), "author release");
}

mod scaffold {
    use super::*;

    #[test]
    fn derived_identity_is_refused() {
        let f = Fixture::new();
        fs::write(
            f.dir.join("home/.gitconfig"),
            "[init]\n\tdefaultBranch = main\n[commit]\n\tgpgsign = false\n[tag]\n\tgpgsign = false\n",
        )
        .unwrap();
        f.git(&["config", "--unset", "user.name"]);
        f.git(&["config", "--unset", "user.email"]);
        fs::write(f.repo.join("dist/index.js"), "next release").unwrap();

        // Names are explicit, but EMAIL is Git's implicit email fallback. Plain
        // `git var` accepts it; user.useConfigOnly rejects it.
        for variable in ["GIT_AUTHOR_IDENT", "GIT_COMMITTER_IDENT"] {
            let ident = f
                .command("git")
                .arg("-C")
                .arg(&f.repo)
                .args(["var", variable])
                .env("GIT_AUTHOR_NAME", "Test")
                .env("GIT_COMMITTER_NAME", "Test")
                .env("EMAIL", "derived@example.invalid")
                .output()
                .unwrap();
            assert!(
                ident.status.success(),
                "{}",
                String::from_utf8_lossy(&ident.stderr)
            );
        }

        let git_output = |args: &[&str]| {
            let out = f
                .command("git")
                .arg("-C")
                .arg(&f.repo)
                .args(args)
                .output()
                .unwrap();
            assert!(
                out.status.success(),
                "{}",
                String::from_utf8_lossy(&out.stderr)
            );
            out.stdout
        };
        let state = || {
            (
                git_output(&["rev-parse", "HEAD"]),
                git_output(&["status", "--porcelain"]),
                git_output(&["tag", "--list"]),
                fs::read(f.repo.join("plugin.json")).unwrap(),
                fs::read(f.repo.join("dist/index.js")).unwrap(),
                fs::read(f.repo.join(".git/config")).unwrap(),
                fs::read(f.repo.join(".git/index")).unwrap(),
            )
        };
        let before = state();
        let out = f
            .pm()
            .args(["commit", f.repo.to_str().unwrap(), "1.0.1"])
            .env("GIT_AUTHOR_NAME", "Test")
            .env("GIT_COMMITTER_NAME", "Test")
            .env("EMAIL", "derived@example.invalid")
            .output()
            .unwrap();
        assert!(!out.status.success());
        let stderr = String::from_utf8(out.stderr).unwrap();
        assert!(stderr.contains("invalid_argument"), "{stderr}");
        assert!(
            stderr.contains("no Git identity configured; set user.name and user.email"),
            "{stderr}"
        );
        assert_eq!(state(), before);
    }
}

#[test]
fn catalog_manifest_is_verified_before_install() {
    let f = Fixture::new();
    f.git(&["tag", "-f", "v1.0.0"]);
    let manager = gitpm::Manager::open(&f.root).unwrap();
    let wrong = gitpm::catalog::Release {
        manifest: gitpm::Manifest {
            id: "3dce1568-569c-5b53-9321-37185e751947".into(),
            version: "99.0.0".into(),
            ..Default::default()
        },
        source: f.repo.to_str().unwrap().into(),
        commit: String::from_utf8(
            f.command("git")
                .arg("-C")
                .arg(&f.repo)
                .args(["rev-parse", "v1.0.0"])
                .output()
                .unwrap()
                .stdout,
        )
        .unwrap()
        .trim()
        .to_owned(),
        reference: "v99.0.0".into(),
        files: Default::default(),
        build: None,
        path: None,
    };
    assert!(manager.install_release(&wrong).is_err());
    assert!(manager.state().unwrap().packages.is_empty());
    assert!(
        !f.root
            .join("dist/3dce1568-569c-5b53-9321-37185e751947")
            .exists()
    );
}

#[test]
fn explicit_same_commit_and_numeric_versions_sort_correctly() {
    let f = Fixture::new();
    f.install();
    f.git(&["tag", "-f", "v1.0.0"]);
    f.cli(
        &[
            "update",
            "3dce1568-569c-5b53-9321-37185e751947",
            "--ref",
            "v1.0.0",
        ],
        true,
    );
    assert!(
        f.state()["packages"]["3dce1568-569c-5b53-9321-37185e751947"]
            .get("pinned")
            .is_none()
    );
    use gitpm::catalog::version_key;
    assert!(version_key("1.10.0").unwrap() > version_key("1.9.0").unwrap());
    for invalid in ["01.0.0", "v1.0.0", "1.0", "1.0.0+dev", "-1.0.0"] {
        assert!(version_key(invalid).is_err());
    }
    assert!(version_key("1.0.0-dev").unwrap() < version_key("1.0.0").unwrap());
}

/// Every `.gitpm.json` / `pm.json` under `dir`: the CLI has no config file.
fn config_files(dir: &std::path::Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        if name == ".gitpm.json" || name == "pm.json" || name == ".pm.json" {
            found.push(path.clone());
        }
        if path.is_dir() && !path.is_symlink() {
            found.extend(config_files(&path));
        }
    }
    found
}

#[test]
fn init_generates_ids_for_equal_names_in_separate_repositories() {
    let f = Fixture::new();
    let mut ids = Vec::new();
    for folder in ["first", "second"] {
        let output = f.cli(&["init", "hello", "--into", folder], true);
        let repo = f.dir.join(folder);
        let id = common::manifest_id(&repo);
        assert!(output.contains(&format!("ID: {id}\n")), "{output}");
        let manifest: serde_json::Value =
            serde_json::from_slice(&fs::read(repo.join("plugin.json")).unwrap()).unwrap();
        assert_eq!(manifest["name"], "hello");
        f.cli(&["install", repo.to_str().unwrap()], true);
        assert_eq!(f.state()["packages"][&id]["current"]["version"], "0.1.0");
        assert!(f.root.join("dist").join(&id).join("index.js").is_file());
        f.cli(&["commit", repo.to_str().unwrap(), "0.1.1"], true);
        assert_eq!(common::manifest_id(&repo), id);
        f.cli(&["init", "hello", "--into", folder], false);
        ids.push(id);
    }
    assert_ne!(ids[0], ids[1]);
    assert_eq!(f.state()["packages"].as_object().unwrap().len(), 2);
    f.cli(&["uninstall", "hello", "--force"], false);
    assert!(config_files(&f.dir).is_empty());
}

#[test]
fn init_validates_names_and_never_prompts_or_reads_namespace_settings() {
    use std::process::Stdio;
    let f = Fixture::new();
    for args in [
        vec!["init"],
        vec!["init", "acme/hello", "--into", "x"],
        vec!["init", "../escape", "--into", "x"],
        vec!["init", "hello", "--namespace", "me"],
        vec!["init", "hello"],
    ] {
        let output = f
            .pm()
            .current_dir(&f.dir)
            .env("GITPM_NAMESPACE", "me")
            .env("PM_NAMESPACE", "me")
            .args(&args)
            .stdin(Stdio::null())
            .output()
            .unwrap();
        assert!(!output.status.success(), "{args:?}");
    }
    assert!(!f.dir.join("x").exists());
    assert!(!f.root.exists());
    assert!(config_files(&f.dir).is_empty());
}

#[test]
fn fork_clones_recorded_source_and_preserves_original_installation() {
    let f = Fixture::new();
    f.install();
    let installed = f
        .root
        .join("worktrees/3dce1568-569c-5b53-9321-37185e751947");
    fs::write(installed.join("dist/index.js"), "local edit").unwrap();
    fs::write(installed.join("notes.txt"), "untracked work").unwrap();
    let state = fs::read(f.root.join("state.json")).unwrap();
    let destination = f.dir.join("ce6c8a3b-b2f8-5391-8ef8-4cbb7873f5d4");
    let out = f.cli(
        &[
            "fork",
            "3dce1568-569c-5b53-9321-37185e751947",
            "--into",
            "ce6c8a3b-b2f8-5391-8ef8-4cbb7873f5d4",
        ],
        true,
    );
    let fork_id = common::manifest_id(&destination);

    assert!(
        out.contains(
            format!("{fork_id} forked from 3dce1568-569c-5b53-9321-37185e751947 (repository root)")
                .as_str()
        ),
        "{out}"
    );
    let git_at = |path: &std::path::Path, args: &[&str]| {
        let out = f
            .command("git")
            .arg("-C")
            .arg(path)
            .args(args)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8(out.stdout).unwrap().trim().to_owned()
    };
    assert_eq!(
        git_at(&installed, &["rev-parse", "HEAD"]),
        git_at(&destination, &["rev-parse", "HEAD^"])
    );
    assert_eq!(git_at(&destination, &["branch", "--show-current"]), "fork");
    assert_eq!(git_at(&destination, &["remote"]), "upstream");
    assert_eq!(
        git_at(&destination, &["remote", "get-url", "upstream"]),
        fs::canonicalize(&f.repo).unwrap().to_string_lossy()
    );
    assert_eq!(
        fs::read_to_string(destination.join("dist/index.js")).unwrap(),
        "hello v1"
    );
    assert!(!destination.join("notes.txt").exists());
    assert_eq!(fs::read(f.root.join("state.json")).unwrap(), state);
    assert_eq!(f.content(), "hello v1");
    fs::write(destination.join("dist/index.js"), "independent edit").unwrap();
    assert_eq!(
        fs::read_to_string(installed.join("dist/index.js")).unwrap(),
        "local edit"
    );
    // An existing folder that is not a multi-package repository is refused.
    f.cli(
        &[
            "fork",
            "3dce1568-569c-5b53-9321-37185e751947",
            "--into",
            destination.to_str().unwrap(),
        ],
        false,
    );
    assert_eq!(
        fs::read_to_string(destination.join("dist/index.js")).unwrap(),
        "independent edit"
    );
}

#[test]
fn fork_rejects_managed_destinations_and_unknown_plugins() {
    let f = Fixture::new();
    f.install();
    // A fork repository inside a managed repository is refused.
    let installed = f
        .root
        .join("worktrees/3dce1568-569c-5b53-9321-37185e751947");
    let out = f
        .pm()
        .current_dir(&installed)
        .args([
            "fork",
            "3dce1568-569c-5b53-9321-37185e751947",
            "--into",
            "me-hello",
        ])
        .output()
        .unwrap();
    assert!(!out.status.success());
    assert!(!installed.join("me-hello").exists());
    f.cli(
        &[
            "fork",
            "unknown",
            "--into",
            "16e197a7-ee41-5f9b-8375-55ad2de7ccd4",
        ],
        false,
    );
    assert!(!f.dir.join("16e197a7-ee41-5f9b-8375-55ad2de7ccd4").exists());
    for args in [
        vec![
            "fork",
            "3dce1568-569c-5b53-9321-37185e751947",
            "--ns",
            "me",
            "--into",
            "x",
        ],
        vec!["fork", "3dce1568-569c-5b53-9321-37185e751947"],
        vec!["fork", "--into", "x"],
        vec![
            "fork",
            "3dce1568-569c-5b53-9321-37185e751947",
            "--namespace",
            "x",
        ],
        vec![
            "fork",
            "3dce1568-569c-5b53-9321-37185e751947",
            "--into",
            "../x",
        ],
    ] {
        let output = f.pm().current_dir(&f.dir).args(&args).output().unwrap();
        assert!(!output.status.success(), "{args:?}");
    }
    assert!(!f.dir.join("x").exists());
}

#[test]
fn uuid_fork_and_original_coexist_and_release_independently() {
    let f = Fixture::new();
    let source = f.dir.join("dd3387ed-a5a3-5059-81ad-b1f6987a28f2");
    f.cli(
        &[
            "init",
            "demo",
            "--into",
            "dd3387ed-a5a3-5059-81ad-b1f6987a28f2",
        ],
        true,
    );
    let original_id = common::manifest_id(&source);

    f.cli(&["install", source.to_str().unwrap()], true);
    assert!(
        f.root
            .join(format!("dist/{original_id}/index.js").as_str())
            .exists()
    );
    let fork = f.dir.join("826a054b-0fad-5e5a-8890-f87c6452943b");
    // The source repository itself is never the fork repository.
    let before = fs::read(source.join("plugin.json")).unwrap();
    f.cli(
        &[
            "fork",
            original_id.as_str(),
            "--into",
            source.to_str().unwrap(),
        ],
        false,
    );
    assert_eq!(fs::read(source.join("plugin.json")).unwrap(), before);
    f.cli(
        &[
            "fork",
            original_id.as_str(),
            "--into",
            "826a054b-0fad-5e5a-8890-f87c6452943b",
        ],
        true,
    );
    let fork_id = common::manifest_id(&fork);

    let m: serde_json::Value =
        serde_json::from_slice(&fs::read(fork.join("plugin.json")).unwrap()).unwrap();
    assert_eq!(m["id"], fork_id.as_str());
    assert_eq!(m["forkOf"]["id"], original_id.as_str());
    assert_eq!(
        m["forkOf"]["commit"],
        f.state()["packages"][original_id.as_str()]["current"]["commit"]
    );
    f.cli(&["install", fork.to_str().unwrap(), "--dev"], true);
    assert!(
        f.root
            .join(format!("dist/{fork_id}/index.js").as_str())
            .exists()
    );
    assert_eq!(
        f.state()["packages"][fork_id.as_str()]["forkOf"],
        m["forkOf"]
    );
    fs::write(fork.join("dist/index.js"), "fork release").unwrap();
    f.cli(&["commit", fork.to_str().unwrap(), "0.1.1"], true);
    f.cli(&["update", fork_id.as_str(), "--ref", "v0.1.1"], true);
    assert_eq!(
        fs::read_to_string(f.root.join(format!("dist/{fork_id}/index.js").as_str())).unwrap(),
        "fork release"
    );
    f.cli(&["rollback", fork_id.as_str()], true);
    f.cli(&["uninstall", "dan", "--force"], false); // a name is not a package ID
    assert!(
        f.root
            .join("worktrees")
            .join(&fork_id)
            .join(".git")
            .exists()
    );
    f.cli(&["uninstall", fork_id.as_str()], true);
    assert!(
        f.root
            .join(format!("dist/{original_id}/index.js").as_str())
            .exists()
    );
    assert!(
        config_files(&f.dir).is_empty(),
        "{:?}",
        config_files(&f.dir)
    );
}

#[test]
fn uuids_reject_scoped_names_and_path_traversal() {
    let f = Fixture::new();
    f.install();
    f.cli(&["init", "../bad", "--into", "bad"], false);
    for id in [
        "../hello",
        "a/../hello",
        "/hello",
        "75494f24-1c7e-5480-9e39-738ff3d038c4/c",
        "a//b",
        "hello",
    ] {
        f.cli(&["uninstall", id, "--force"], false);
    }
    // Another package with the same alias has an independent UUID.
    let source = f.dir.join("hello/demo");
    f.cli(&["init", "hello", "--into", "hello/demo"], true);
    assert!(source.join("plugin.json").exists());
    f.cli(&["install", source.to_str().unwrap()], true);
    assert!(
        f.root
            .join("worktrees/3dce1568-569c-5b53-9321-37185e751947")
            .join(".git")
            .exists()
    );
    assert!(
        f.root
            .join("worktrees")
            .join(common::manifest_id(&source))
            .join(".git")
            .is_file()
    );
}

#[cfg(unix)]
#[test]
fn catalog_publication_reports_the_dist_symlink_path() {
    let f = Fixture::new();
    std::os::unix::fs::symlink("index.js", f.repo.join("dist/link.js")).unwrap();
    f.release("1.1.0", "new release");
    fs::write(f.dir.join("sources.txt"), "./upstream\n").unwrap();

    for args in [
        &[
            "catalog",
            "register",
            f.repo.to_str().unwrap(),
            "--ref",
            "v1.1.0",
        ][..],
        &["catalog", "update"][..],
    ] {
        let output = f.pm().current_dir(&f.dir).args(args).output().unwrap();
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(!output.status.success(), "{args:?}");
        assert!(
            stderr.contains("Error kind: unsupported"),
            "{args:?}: {stderr}"
        );
        assert!(
            stderr.contains("symlinks are not supported: dist/link.js"),
            "{args:?}: {stderr}"
        );
    }
}

#[test]
fn local_catalog_register_read_install_and_immutable_versions() {
    let f = Fixture::new();
    let catalog_dir = f.dir.join("local-catalog");
    let location = catalog_dir.to_str().unwrap();
    let repo = f.repo.to_str().unwrap();
    f.cli(
        &[
            "--catalog",
            location,
            "catalog",
            "register",
            repo,
            "--ref",
            "HEAD",
        ],
        true,
    );
    let file = catalog_dir.join("catalog.json");
    let original = fs::read(&file).unwrap();
    assert!(
        f.cli(&["--catalog", location, "catalog", "links"], true)
            .contains("packages")
    );
    f.cli(
        &[
            "--catalog",
            location,
            "catalog",
            "register",
            repo,
            "--ref",
            "HEAD",
        ],
        true,
    );
    assert_eq!(fs::read(&file).unwrap(), original);
    f.cli(
        &[
            "--catalog",
            file.to_str().unwrap(),
            "install-catalog",
            "3dce1568-569c-5b53-9321-37185e751947",
        ],
        true,
    );
    assert!(
        f.cli(&["--catalog", location, "check"], true)
            .contains("3dce1568-569c-5b53-9321-37185e751947")
    );
    fs::write(
        f.repo.join("dist/index.js"),
        "changed without a version bump",
    )
    .unwrap();
    f.git(&["add", "."]);
    f.git(&["commit", "-m", "same version different commit"]);
    f.cli(
        &[
            "--catalog",
            location,
            "catalog",
            "register",
            repo,
            "--ref",
            "HEAD",
        ],
        false,
    );
    assert_eq!(fs::read(&file).unwrap(), original);
    fs::write(&file, "not JSON").unwrap();
    f.cli(
        &[
            "--catalog",
            location,
            "catalog",
            "register",
            repo,
            "--ref",
            "HEAD",
        ],
        false,
    );
    assert_eq!(fs::read_to_string(&file).unwrap(), "not JSON");
    f.cli(
        &[
            "--catalog",
            "https://example.invalid/catalog",
            "catalog",
            "register",
            repo,
            "--ref",
            "HEAD",
        ],
        false,
    );
}

#[test]
fn split_catalog_hashes_and_direct_lookup_are_independent_of_directory_indexes() {
    use gitpm::{Manager, catalog};
    let f = Fixture::new();
    fs::write(
        f.repo.join("plugin.json"),
        r#"{"id":"3dce1568-569c-5b53-9321-37185e751947","name": "fixture", "version":"1.0.0"}"#,
    )
    .unwrap();
    fs::write(f.repo.join("dist/index.js"), "abc").unwrap();
    f.git(&["add", "."]);
    f.git(&["commit", "-m", "scoped"]);
    let dir = f.dir.join("catalog");
    let location = dir.to_str().unwrap();
    let release = catalog::register_build(
        location,
        f.repo.to_str().unwrap(),
        "HEAD",
        Some(catalog::Build {
            url: "https://example.invalid/builds/hello.tar.zst".into(),
            sha256: "a".repeat(64),
        }),
    )
    .unwrap();
    assert_eq!(
        release.files["index.js"].sha256,
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
    assert_eq!(release.files["index.js"].size, 3);
    let root = fs::read(dir.join("catalog.json")).unwrap();
    let value: serde_json::Value = serde_json::from_slice(&root).unwrap();
    assert_eq!(value["directories"]["packages"], "packages/");
    assert!(value.get("plugins").is_none());
    assert!(
        dir.join("packages/3dce1568-569c-5b53-9321-37185e751947/versions/1.0.0/release.json")
            .exists()
    );
    catalog::register_build(
        location,
        f.repo.to_str().unwrap(),
        "HEAD",
        release.build.clone(),
    )
    .unwrap();
    assert_eq!(fs::read(dir.join("catalog.json")).unwrap(), root);
    fs::remove_file(dir.join("catalog.json")).unwrap();
    fs::remove_file(dir.join("packages/catalog.json")).unwrap();
    let found = catalog::lookup(location, "3dce1568-569c-5b53-9321-37185e751947", None).unwrap();
    assert_eq!(found.build.as_ref().unwrap().sha256, "a".repeat(64));
    // Exercise Git hash verification separately from the placeholder build metadata.
    let found = catalog::Release {
        build: None,
        ..found
    };
    let manager = Manager::open(&f.root).unwrap();
    let mut tampered = found.clone();
    tampered.files.get_mut("index.js").unwrap().sha256 = "0".repeat(64);
    assert!(
        manager
            .install_release(&tampered)
            .unwrap_err()
            .to_string()
            .contains("hashes")
    );
    assert!(manager.state().unwrap().packages.is_empty());
    manager.install_release(&found).unwrap();
    assert_eq!(
        fs::read_to_string(
            f.root
                .join("dist/3dce1568-569c-5b53-9321-37185e751947/index.js")
        )
        .unwrap(),
        "abc"
    );
    let selected = catalog::selected(location, &manager.state().unwrap()).unwrap();
    assert_eq!(selected.packages.len(), 1);
    let index_path = dir.join("packages/3dce1568-569c-5b53-9321-37185e751947/plugin.json");
    let mut index: serde_json::Value =
        serde_json::from_slice(&fs::read(&index_path).unwrap()).unwrap();
    index["versions"]["1.0.0"] = "../../escape.json".into();
    fs::write(index_path, serde_json::to_vec(&index).unwrap()).unwrap();
    assert!(catalog::lookup(location, "3dce1568-569c-5b53-9321-37185e751947", None).is_err());
    assert!(catalog::lookup(location, "../escape", None).is_err());
}

#[test]
fn v1_catalog_is_refused_and_left_unchanged() {
    use gitpm::catalog;
    let f = Fixture::new();
    let first = f.dir.join("first");
    let release =
        catalog::register(first.to_str().unwrap(), f.repo.to_str().unwrap(), "HEAD").unwrap();
    let old = serde_json::json!({"plugins": {"3dce1568-569c-5b53-9321-37185e751947": {"source": release.source, "versions": {"1.0.0": release}}}});
    let dir = f.dir.join("old");
    fs::create_dir(&dir).unwrap();
    let original = serde_json::to_vec(&old).unwrap();
    fs::write(dir.join("catalog.json"), &original).unwrap();
    let location = dir.to_str().unwrap();
    assert_eq!(
        catalog::lookup(location, "3dce1568-569c-5b53-9321-37185e751947", None)
            .unwrap_err()
            .kind(),
        "catalog"
    );
    for args in [
        &["--catalog", location, "catalog", "show"][..],
        &[
            "--catalog",
            location,
            "install-catalog",
            "3dce1568-569c-5b53-9321-37185e751947",
        ][..],
        &[
            "--catalog",
            location,
            "catalog",
            "register",
            f.repo.to_str().unwrap(),
            "--ref",
            "HEAD",
        ][..],
        &["--catalog", location, "catalog", "update"][..],
    ] {
        f.cli(args, false);
    }
    assert_eq!(fs::read(dir.join("catalog.json")).unwrap(), original);
    assert_eq!(fs::read_dir(&dir).unwrap().count(), 1, "nothing written");
    assert!(
        !f.root.join("dist").exists() || fs::read_dir(f.root.join("dist")).unwrap().count() == 0
    );
    // migrate-catalog is gone.
    let out = f
        .pm()
        .args(["--catalog", location, "migrate-catalog"])
        .output()
        .unwrap();
    assert!(!out.status.success());
    assert!(
        String::from_utf8_lossy(&out.stderr)
            .contains("unknown command: migrate-catalog; use --help")
    );
}

#[test]
fn invalid_build_metadata_does_not_publish_release() {
    use gitpm::catalog;
    let f = Fixture::new();
    let dir = f.dir.join("catalog");
    let result = catalog::register_build(
        dir.to_str().unwrap(),
        f.repo.to_str().unwrap(),
        "HEAD",
        Some(catalog::Build {
            url: "file:///tmp/build".into(),
            sha256: "a".repeat(64),
        }),
    );
    assert!(result.is_err());
    assert!(
        !dir.join("packages/3dce1568-569c-5b53-9321-37185e751947/versions/1.0.0/release.json")
            .exists()
    );
}

#[test]
fn stable_install_and_update_ignore_untagged_head_and_sort_versions() {
    let f = Fixture::new();
    f.release("1.9.0", "nine");
    f.release("1.10.0", "ten");
    f.git(&["tag", "-d", "v1.10.0"]);
    f.git(&["tag", "-a", "v1.10.0", "-m", "annotated release"]);
    // A newer-looking version on the branch is not a release.
    fs::write(
        f.repo.join("plugin.json"),
        r#"{"id":"3dce1568-569c-5b53-9321-37185e751947","name": "fixture", "version":"9.0.0"}"#,
    )
    .unwrap();
    fs::write(f.repo.join("dist/index.js"), "unreleased").unwrap();
    f.git(&["add", "."]);
    f.git(&["commit", "-m", "development"]);
    f.install();
    assert_eq!(f.content(), "ten");
    f.cli(&["update", "3dce1568-569c-5b53-9321-37185e751947"], true);
    assert_eq!(f.content(), "ten");
    f.cli(
        &["update", "3dce1568-569c-5b53-9321-37185e751947", "--dev"],
        true,
    );
    assert_eq!(f.content(), "unreleased");
    let before = f.state();
    // The default branch is followed now.
    f.cli(&["update", "3dce1568-569c-5b53-9321-37185e751947"], true);
    assert_eq!(before, f.state());
    // An explicit return to releases may go down to the newest one.
    f.cli(
        &[
            "update",
            "3dce1568-569c-5b53-9321-37185e751947",
            "--release",
        ],
        true,
    );
    assert_eq!(f.content(), "ten");
    f.cli(
        &[
            "update",
            "3dce1568-569c-5b53-9321-37185e751947",
            "--dev",
            "--ref",
            "HEAD",
        ],
        false,
    );
}

#[test]
fn catalog_index_summary_is_published_and_used_by_the_cli() {
    let f = Fixture::new();
    fs::write(f.repo.join("plugin.json"), r#"{"id":"3dce1568-569c-5b53-9321-37185e751947","name": "fixture", "version":"1.10.0","title":"Newest","description":"Details","provides":"theme","tags":["ui"]}"#).unwrap();
    f.git(&["add", "."]);
    f.git(&["commit", "-m", "release metadata"]);
    f.git(&["tag", "v1.10.0"]);
    fs::write(f.dir.join("sources.txt"), "./upstream\n").unwrap();
    f.cli(&["catalog", "update"], true);
    let path = f
        .dir
        .join("catalog/packages/3dce1568-569c-5b53-9321-37185e751947/plugin.json");
    let bytes = fs::read(&path).unwrap();
    let index: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(index["schema"], 1);
    assert_eq!(
        index["latest"],
        serde_json::json!({
            "version": "1.10.0", "title": "Newest", "description": "Details",
            "provides": ["theme"], "tags": ["ui"],
        })
    );
    // Register an older version: the generation and registration paths agree.
    f.cli(
        &[
            "catalog",
            "register",
            f.repo.to_str().unwrap(),
            "--ref",
            "v1.0.0",
        ],
        true,
    );
    assert_eq!(fs::read(&path).unwrap(), bytes);
    f.git(&["tag", "v9.0.0"]); // The newest tag has a mismatched manifest.
    f.cli(&["catalog", "update"], false);
    assert_eq!(
        fs::read(&path).unwrap(),
        bytes,
        "failed generation leaves index intact"
    );
    fs::write(
        f.dir.join(
            "catalog/packages/3dce1568-569c-5b53-9321-37185e751947/versions/1.10.0/release.json",
        ),
        "{broken",
    )
    .unwrap();
    let overview = f.cli(&["catalog", "show"], true);
    assert!(overview.contains("Title: Newest"), "{overview}");
    assert!(overview.contains("Provides: theme"), "{overview}");
}

#[test]
fn catalog_update_restores_summary_when_a_moved_tag_is_kept() {
    let f = Fixture::new();
    fs::write(f.dir.join("sources.txt"), "./upstream\n").unwrap();
    f.cli(&["catalog", "update"], true);
    let package = f
        .dir
        .join("catalog/packages/3dce1568-569c-5b53-9321-37185e751947");
    let release_path = package.join("versions/1.0.0/release.json");
    let original_release = fs::read(&release_path).unwrap();
    let index_path = package.join("plugin.json");
    let mut index: serde_json::Value =
        serde_json::from_slice(&fs::read(&index_path).unwrap()).unwrap();
    let original_summary = index.as_object_mut().unwrap().remove("latest").unwrap();
    fs::write(&index_path, serde_json::to_vec(&index).unwrap()).unwrap();
    f.release("1.0.0", "replacement under a moved tag");
    f.cli(&["catalog", "update"], true);
    let restored: serde_json::Value =
        serde_json::from_slice(&fs::read(&index_path).unwrap()).unwrap();
    assert_eq!(restored["latest"], original_summary);
    assert_eq!(fs::read(&release_path).unwrap(), original_release);
}

#[test]
fn catalog_update_keeps_published_records_when_tags_move() {
    use gitpm::catalog;
    let f = Fixture::new();
    let catalog_dir = f.dir.join("generated");
    let location = catalog_dir.to_str().unwrap();
    // Paths are relative to the list file, and duplicate lines are harmless.
    let sources = f.dir.join("sources.txt");
    fs::write(&sources, "# Git sources\n\n./upstream\n./upstream\n").unwrap();
    f.cli(&["--catalog", location, "catalog", "update"], true);
    let first = catalog::lookup(location, "3dce1568-569c-5b53-9321-37185e751947", None).unwrap();
    assert_eq!(first.manifest.version, "1.0.0");
    assert!(!first.files.is_empty());
    let original_root = fs::read(catalog_dir.join("catalog.json")).unwrap();
    f.release("1.10.0", "ten");
    f.cli(
        &[
            "--catalog",
            location,
            "catalog",
            "update",
            "--sources",
            sources.to_str().unwrap(),
        ],
        true,
    );
    assert_eq!(
        catalog::lookup(location, "3dce1568-569c-5b53-9321-37185e751947", None)
            .unwrap()
            .manifest
            .version,
        "1.10.0"
    );
    assert_eq!(
        fs::read(catalog_dir.join("catalog.json")).unwrap(),
        original_root
    );
    let index = catalog_dir.join("packages/3dce1568-569c-5b53-9321-37185e751947/plugin.json");
    let original_index = fs::read(&index).unwrap();
    f.cli(&["--catalog", location, "catalog", "update"], true);
    assert_eq!(fs::read(&index).unwrap(), original_index);
    f.release("2.0.0", "two");
    // Move an old tag to a different commit with the same manifest version: the
    // published record is kept with a warning, the new version is published.
    f.release("1.0.0", "replacement");
    let (ok, out, err) = f.output(&["--catalog", location, "catalog", "update"]);
    assert!(ok, "{err}");
    assert!(
        out.contains("Catalog ready: 3 release(s) checked from sources."),
        "{out}"
    );
    assert!(
        err.contains(
            "Warning: release 3dce1568-569c-5b53-9321-37185e751947@1.0.0: tag now points to "
        ) && err.contains("; the published record is kept"),
        "{err}"
    );
    assert!(
        catalog_dir
            .join("packages/3dce1568-569c-5b53-9321-37185e751947/versions/2.0.0/release.json")
            .exists()
    );
    assert_eq!(
        catalog::lookup(
            location,
            "3dce1568-569c-5b53-9321-37185e751947",
            Some("1.0.0")
        )
        .unwrap()
        .commit,
        first.commit
    );
}

#[test]
fn catalog_update_validates_every_source_before_writing_and_retains_removed_sources() {
    let f = Fixture::new();
    let directory = f.dir.join("generated");
    let location = directory.to_str().unwrap();
    let sources = f.dir.join("sources.txt");
    let no_tags = f.dir.join("c21efd12-26ee-55fc-b4f7-3a0f72947a6b");
    f.cli(
        &[
            "init",
            "no-tags",
            "--into",
            "c21efd12-26ee-55fc-b4f7-3a0f72947a6b",
        ],
        true,
    );
    assert!(
        f.command("git")
            .arg("-C")
            .arg(&no_tags)
            .args(["tag", "-d", "v0.1.0"])
            .output()
            .unwrap()
            .status
            .success()
    );
    fs::write(
        &sources,
        "./upstream\n./c21efd12-26ee-55fc-b4f7-3a0f72947a6b\n",
    )
    .unwrap();
    f.cli(&["--catalog", location, "catalog", "update"], false);
    assert!(!directory.exists());
    // Stable installs have no implicit fallback to the development branch.
    f.cli(&["install", no_tags.to_str().unwrap()], false);
    f.cli(&["install", no_tags.to_str().unwrap(), "--dev"], true);
    fs::write(&sources, "./upstream\n").unwrap();
    f.cli(&["--catalog", location, "catalog", "update"], true);
    f.cli(
        &[
            "init",
            "second",
            "--into",
            "a8d6dcf6-38d1-5b3f-9159-67cd0f185077",
        ],
        true,
    );
    fs::write(&sources, "./a8d6dcf6-38d1-5b3f-9159-67cd0f185077\n").unwrap();
    f.cli(&["--catalog", location, "catalog", "update"], true);
    assert!(
        directory
            .join("packages/3dce1568-569c-5b53-9321-37185e751947/plugin.json")
            .exists()
    );
    let second_id = common::manifest_id(&f.dir.join("a8d6dcf6-38d1-5b3f-9159-67cd0f185077"));
    assert!(
        directory
            .join("packages")
            .join(second_id)
            .join("plugin.json")
            .exists()
    );
}

#[test]
fn release_manifest_must_match_tag_and_update_warns_on_retagging() {
    let f = Fixture::new();
    f.install();
    let before = f.state();
    // A moved release tag of the installed version: up to date with a warning.
    f.release("1.0.0", "replacement");
    let (ok, out, err) = f.output(&["update", "3dce1568-569c-5b53-9321-37185e751947"]);
    assert!(ok, "{err}");
    assert_eq!(
        out.trim(),
        "3dce1568-569c-5b53-9321-37185e751947 up to date (1.0.0)"
    );
    assert!(
        err.contains("Warning: release tag v1.0.0 now points to ")
            && err.contains("; the installed commit is kept"),
        "{err}"
    );
    assert_eq!(f.state(), before);
    assert_eq!(f.content(), "hello v1");
    f.git(&["tag", "v8.0.0"]); // manifest still says 1.0.0
    let dir = f.dir.join("generated");
    fs::write(f.dir.join("sources.txt"), "./upstream\n").unwrap();
    f.cli(
        &["--catalog", dir.to_str().unwrap(), "catalog", "update"],
        false,
    );
    assert!(!dir.exists());
}

#[test]
fn update_after_a_deleted_release_tag_is_up_to_date_with_a_warning() {
    let f = Fixture::new();
    f.install();
    let before = f.state();
    f.git(&["tag", "-d", "v1.0.0"]);
    let (ok, out, err) = f.output(&["update", "3dce1568-569c-5b53-9321-37185e751947"]);
    assert!(ok, "{err}");
    assert_eq!(
        out.trim(),
        "3dce1568-569c-5b53-9321-37185e751947 up to date (1.0.0)"
    );
    assert_eq!(
        err.trim(),
        "Warning: installed release 3dce1568-569c-5b53-9321-37185e751947@1.0.0 no longer exists on the origin"
    );
    let (ok, out, err) = f.output(&["update", "all"]);
    assert!(ok, "{err}");
    assert!(
        out.contains("3dce1568-569c-5b53-9321-37185e751947 up to date (1.0.0)"),
        "{out}"
    );
    assert!(
        err.contains("Warning: installed release 3dce1568-569c-5b53-9321-37185e751947@1.0.0 no longer exists on the origin"),
        "{err}"
    );
    assert_eq!(f.state(), before);
}

#[test]
fn info_shows_directory_tree_without_installing() {
    use gitpm::catalog;
    use gitpm_cli::catalog::info;
    let f = Fixture::new();
    let dir = f.dir.join("catalog");
    let location = dir.to_str().unwrap();
    let release = catalog::register(location, f.repo.to_str().unwrap(), "HEAD").unwrap();
    let result = f.cli(&["--catalog", location, "catalog", "show"], true);
    assert!(result.contains("Directories and packages:"));
    assert!(result.contains("packages/"));
    assert!(result.contains("3dce1568-569c-5b53-9321-37185e751947/"));
    assert!(result.contains("3dce1568-569c-5b53-9321-37185e751947 — latest: 1.0.0, versions: 1"));
    assert!(result.contains(&release.source));
    assert!(!f.root.exists());
    fs::write(
        dir.join("catalog.json"),
        r#"{"schema":1,"directories":{"escape":"../"}}"#,
    )
    .unwrap();
    assert!(info(location).is_err());
    fs::write(
        dir.join("catalog.json"),
        r#"{"schema":1,"directories":{"missing":"missing/"}}"#,
    )
    .unwrap();
    assert!(info(location).is_err());
}

#[test]
fn auth_check_is_read_only_and_accepts_empty_repositories() {
    let f = Fixture::new();
    let before = fs::read(f.repo.join(".git/config")).unwrap();
    let out = f.cli(&["auth", "check", f.repo.to_str().unwrap()], true);
    assert!(out.contains("Read access confirmed"));
    assert!(!f.root.exists());
    assert_eq!(fs::read(f.repo.join(".git/config")).unwrap(), before);
    let empty = f.dir.join("empty.git");
    assert!(
        f.command("git")
            .args(["init", "--bare"])
            .arg(&empty)
            .output()
            .unwrap()
            .status
            .success()
    );
    f.cli(&["auth", "check", empty.to_str().unwrap()], true);
    f.cli(
        &["auth", "check", f.dir.join("missing.git").to_str().unwrap()],
        false,
    );
    f.cli(&["auth", "login", f.repo.to_str().unwrap()], false);
    f.cli(&["auth", "check"], false);
    assert!(!f.root.exists());
    let output = f
        .pm()
        .args([
            "auth",
            "check",
            "https://user:supersecret@example.com/repo.git",
        ])
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(!String::from_utf8_lossy(&output.stderr).contains("supersecret"));
}

#[test]
fn uninstall_without_tty_refuses_and_lists_lost_work_including_stash() {
    let f = Fixture::new();
    f.install();
    let repo = f
        .root
        .join("worktrees/3dce1568-569c-5b53-9321-37185e751947");
    let git = |args: &[&str]| f.git_in(&repo, args);
    git(&["config", "user.name", "Test"]);
    git(&["config", "user.email", "test@example.invalid"]);
    fs::write(repo.join("dist/index.js"), "stashed edit").unwrap();
    git(&["stash", "push", "-m", "wip"]);
    let before = f.state();
    let out = f
        .pm()
        .arg("--root")
        .arg(&f.root)
        .args(["uninstall", "3dce1568-569c-5b53-9321-37185e751947"])
        .stdin(std::process::Stdio::null())
        .output()
        .unwrap();
    assert!(!out.status.success());
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("stash: stash@{0}"), "{stderr}");
    assert!(!String::from_utf8_lossy(&out.stdout).contains("[y/N]"));
    assert_eq!(f.state(), before);
    assert!(repo.join(".git").is_file());

    // One refusal tells everything: a consumer and the lost work, from the plan.
    let app = f.dir.join("app");
    f.cli(&["init", "a", "--into", app.to_str().unwrap()], true);
    let app_id = common::manifest_id(&app);
    let manifest = app.join("plugin.json");
    let mut json: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&manifest).unwrap()).unwrap();
    json["dependencies"] = serde_json::json!({"3dce1568-569c-5b53-9321-37185e751947": "^1"});
    fs::write(&manifest, serde_json::to_string_pretty(&json).unwrap()).unwrap();
    f.cli(&["commit", app.to_str().unwrap(), "0.1.1"], true);
    f.cli(&["install", app.to_str().unwrap()], true);
    let out = f
        .pm()
        .arg("--root")
        .arg(&f.root)
        .args(["uninstall", "3dce1568-569c-5b53-9321-37185e751947"])
        .stdin(std::process::Stdio::null())
        .output()
        .unwrap();
    assert!(!out.status.success());
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        stderr.contains(&format!(
            "Error: cannot uninstall 3dce1568-569c-5b53-9321-37185e751947: required by {app_id}"
        )) && stderr.contains("  - stash: stash@{0}")
            && stderr.contains("Error kind: has_dependents"),
        "{stderr}"
    );
    assert!(repo.join(".git").is_file());
    f.cli(
        &[
            "uninstall",
            "3dce1568-569c-5b53-9321-37185e751947",
            "--force",
        ],
        true,
    );
    assert!(!repo.exists());
}

#[test]
fn uninstall_on_tty_asks_before_losing_work() {
    // A pseudo-terminal via script(1); skipped where it is unavailable.
    if !std::path::Path::new("/usr/bin/script").exists() {
        return;
    }
    let f = Fixture::new();
    f.install();
    let repo = f
        .root
        .join("worktrees/3dce1568-569c-5b53-9321-37185e751947");
    fs::write(repo.join("notes.txt"), "untracked work").unwrap();
    // BSD script(1) takes the command as arguments; util-linux needs -c.
    let util_linux = Command::new("script")
        .arg("--version")
        .output()
        .is_ok_and(|o| o.status.success());
    // stdin is the terminal; stderr goes to a file, so the prompt's stream is visible.
    let script = if util_linux {
        "script -qec \"'$0' --root '$1' uninstall 3dce1568-569c-5b53-9321-37185e751947 2>'$2'\" /dev/null"
    } else {
        "script -q /dev/null sh -c \"exec '$0' --root '$1' uninstall 3dce1568-569c-5b53-9321-37185e751947 2>'$2'\""
    };
    let stderr_file = f.dir.join("uninstall.stderr");
    // `before` runs while the prompt waits, before the answer is typed.
    let ask_after = |before: &str, answer: &str| {
        let out = f
            .command("sh")
            .arg("-c")
            .arg(format!(
                "(sleep 1; {before}printf '{answer}\\n'; sleep 1) | {script}"
            ))
            .arg(env!("CARGO_BIN_EXE_gitpm"))
            .arg(&f.root)
            .arg(&stderr_file)
            .output()
            .unwrap();
        (
            String::from_utf8_lossy(&out.stdout).into_owned(),
            fs::read_to_string(&stderr_file).unwrap_or_default(),
        )
    };
    let ask = |answer: &str| ask_after("", answer);
    let (output, stderr) = ask("n");
    assert!(stderr.contains("Delete anyway? [y/N]"), "{stderr}");
    assert!(stderr.contains("untracked: notes.txt"), "{stderr}");
    assert!(
        stderr.contains("uninstall cancelled; nothing was changed"),
        "{stderr}"
    );
    // stdout carries only result lines.
    assert!(!output.contains("Delete anyway"), "{output}");
    assert!(repo.join("notes.txt").exists());
    assert_eq!(
        f.state()["packages"]["3dce1568-569c-5b53-9321-37185e751947"]["enabled"],
        true
    );
    // Work that appears while the prompt waits is not covered by the answer.
    let later = repo.join("later.txt");
    let (output, stderr) = ask_after(&format!("touch '{}'; ", later.display()), "y");
    assert!(stderr.contains("Delete anyway? [y/N]"), "{stderr}");
    assert!(
        stderr.contains("  - untracked: later.txt") && stderr.contains("Error kind: local_changes"),
        "{stderr}"
    );
    let refusal = &stderr[stderr.find("Error:").unwrap()..];
    assert!(!refusal.contains("notes.txt"), "{stderr}");
    assert!(!output.contains("uninstalled"), "{output}");
    assert!(repo.join("notes.txt").exists() && later.exists());
    fs::remove_file(&later).unwrap();
    let (output, stderr) = ask("y");
    assert!(stderr.contains("Delete anyway? [y/N]"), "{stderr}");
    assert!(
        output.contains("3dce1568-569c-5b53-9321-37185e751947 uninstalled"),
        "{output}"
    );
    assert!(!repo.exists());
    assert!(f.state()["packages"].as_object().unwrap().is_empty());
}

#[test]
fn install_names_the_first_extra_argument_and_creates_nothing() {
    let f = Fixture::new();
    let before = tree_snapshot(&f.dir);
    for args in [
        &["install", "a", "b", "c"][..],
        &["install", "a", "b", "c", "d"],
    ] {
        let (success, stdout, stderr) = f.output(args);
        assert!(!success);
        assert!(stdout.is_empty());
        assert_eq!(
            stderr,
            "error: unexpected argument 'c' found\n\nUsage: gitpm install <SOURCE> [ID]\n\nFor more information, try '--help'.\n"
        );
        assert_eq!(tree_snapshot(&f.dir), before);
    }
}

#[test]
fn usage_errors_name_the_problem_and_create_nothing() {
    let f = Fixture::new();
    for (args, message) in [
        (
            &["bogus", "b04244a9-1cd8-5cbe-b988-0fd30b27d359"][..],
            "unknown command: bogus",
        ),
        (
            &["catalog", "show", "extra"][..],
            "error: unexpected argument 'extra' found\n\nUsage: gitpm catalog show\n",
        ),
        (
            &["catalog", "links", "extra"][..],
            "error: unexpected argument 'extra' found\n\nUsage: gitpm catalog links\n",
        ),
        (
            &["catalog", "update", "extra"][..],
            "error: unexpected argument 'extra' found\n\nUsage: gitpm catalog update\n",
        ),
        (
            &["catalog", "register"][..],
            "error: missing required argument '<SOURCE>'\n\nUsage: gitpm catalog register <SOURCE> --ref <REF>\n",
        ),
        (
            &["catalog", "show", "--sources", "list.txt"][..],
            "--sources requires catalog update",
        ),
        (
            &["catalog", "links", "--ref", "HEAD"][..],
            "--ref is not valid for catalog links",
        ),
        (
            &[
                "catalog",
                "update",
                "--package",
                "b04244a9-1cd8-5cbe-b988-0fd30b27d359",
            ][..],
            "--package requires install/download/commit/catalog register",
        ),
        (
            &[
                "catalog",
                "show",
                "--build-url",
                "https://example.invalid/build",
                "--build-sha256",
                "a",
            ][..],
            "build options require catalog register",
        ),
        (
            &["catalog", "register", "source"][..],
            "catalog register requires --ref",
        ),
        (&["list", "--bogus"][..], "unknown option: --bogus"),
        (
            &[
                "update",
                "b04244a9-1cd8-5cbe-b988-0fd30b27d359",
                "--ref",
                "a",
                "--ref",
                "b",
            ][..],
            "--ref given more than once",
        ),
        (
            &[
                "uninstall",
                "b04244a9-1cd8-5cbe-b988-0fd30b27d359",
                "--force",
                "--force",
            ][..],
            "--force given more than once",
        ),
        (
            &["update"][..],
            "error: missing required argument '<ID>'\n\nUsage: gitpm update <ID>\n",
        ),
        (
            &["rollback", "75494f24-1c7e-5480-9e39-738ff3d038c4", "c"][..],
            "error: unexpected argument 'c' found\n\nUsage: gitpm rollback <ID>\n",
        ),
        (&["uninstall", "bad id"][..], "UUID"),
        (
            &[
                "install-catalog",
                "b04244a9-1cd8-5cbe-b988-0fd30b27d359",
                "--version",
                "1.x",
            ][..],
            "1.x",
        ),
        (&["namespace"][..], "unknown command: namespace"),
        (&["namespace", "me"][..], "unknown command: namespace"),
        (&["init", "hello"][..], "init needs --into DIR"),
        // Library refusals before anything is created (Options are validated first).
        (
            &[
                "--catalog",
                "./missing",
                "update",
                "b04244a9-1cd8-5cbe-b988-0fd30b27d359",
            ][..],
            "catalog location ./missing does not exist",
        ),
        (
            &["list", "--namespace", "me"][..],
            "unknown option: --namespace",
        ),
        // One target per command; `--channel` is gone without an alias.
        (
            &["install", "./x", "--channel", "dev"][..],
            "unknown option: --channel; use --help",
        ),
        (
            &["install", "./x", "--ref", "a", "--dev"][..],
            "--dev conflicts with --ref",
        ),
        (
            &[
                "update",
                "b04244a9-1cd8-5cbe-b988-0fd30b27d359",
                "--dev",
                "--release",
            ][..],
            "--release conflicts with --dev",
        ),
        (
            &["rollback", "b04244a9-1cd8-5cbe-b988-0fd30b27d359", "--dev"][..],
            "--dev requires install/download/update",
        ),
        (
            &["update", "all", "--dev"][..],
            "update all takes no --ref, --dev or --release; it follows each package's recorded mode",
        ),
        (
            &["download", "./x", "--ref", "a", "--dev"][..],
            "--dev conflicts with --ref",
        ),
        (
            &["download", "./x", "--version", "1.0.0"][..],
            "--version is not valid for download",
        ),
        (
            &[
                "download-catalog",
                "b04244a9-1cd8-5cbe-b988-0fd30b27d359",
                "--ref",
                "a",
            ][..],
            "--ref is not valid for download-catalog",
        ),
        (&["download-catalog", "Bad"][..], "invalid"),
        (
            &["list", "--force"][..],
            "--force is only valid with uninstall/disable/enable/install/install-catalog/forget",
        ),
    ] {
        let out = f
            .pm()
            .current_dir(&f.dir)
            .arg("--root")
            .arg(&f.root)
            .args(args)
            .output()
            .unwrap();
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(!out.status.success(), "{args:?} succeeded");
        assert!(stderr.contains(message), "{args:?}: {stderr}");
        assert!(!f.root.exists(), "{args:?} created the workspace");
        assert!(config_files(&f.dir).is_empty(), "{args:?} wrote config");
    }
}

#[test]
fn catalog_commands_name_the_missing_catalog_and_create_nothing() {
    let f = Fixture::new();
    for args in [
        &["catalog", "show"][..],
        &["catalog", "links"][..],
        &["catalog", "update"][..],
        &["catalog", "register", "x", "--ref", "HEAD"][..],
        &["install-catalog", "b04244a9-1cd8-5cbe-b988-0fd30b27d359"][..],
        &["download-catalog", "b04244a9-1cd8-5cbe-b988-0fd30b27d359"][..],
    ] {
        let out = f
            .pm()
            .env_remove("GITPM_CATALOG")
            .current_dir(&f.dir)
            .args(args)
            .output()
            .unwrap();
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(!out.status.success(), "{args:?} succeeded");
        assert!(
            stderr.contains(&format!(
                "{} needs a catalog: pass --catalog",
                if args[0] == "catalog" {
                    format!("catalog {}", args[1])
                } else {
                    args[0].to_owned()
                }
            )),
            "{args:?}: {stderr}"
        );
        assert!(!f.root.exists(), "{args:?} created the workspace");
    }
    // A direct Git install, list and check of an empty workspace need no catalog.
    let out = f
        .pm()
        .env_remove("GITPM_CATALOG")
        .args(["check"])
        .output()
        .unwrap();
    assert!(out.status.success());
    let out = f
        .pm()
        .env_remove("GITPM_CATALOG")
        .args(["install", f.repo.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(f.content(), "hello v1");
}

#[test]
fn defaults_are_relative_to_the_current_directory() {
    let f = Fixture::new();
    let out = f
        .command(env!("CARGO_BIN_EXE_gitpm"))
        .current_dir(&f.dir)
        .args(["install", "./upstream"])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(
        f.dir
            .join("gitpm-workspace/dist/3dce1568-569c-5b53-9321-37185e751947/index.js")
            .exists()
    );
    let out = f
        .command(env!("CARGO_BIN_EXE_gitpm"))
        .current_dir(&f.dir)
        .args([
            "init",
            "hello",
            "--into",
            "ce6c8a3b-b2f8-5391-8ef8-4cbb7873f5d4",
        ])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(
        f.dir
            .join("ce6c8a3b-b2f8-5391-8ef8-4cbb7873f5d4/plugin.json")
            .exists()
    );
    assert!(config_files(&f.dir).is_empty());
}

#[test]
fn legacy_pm_variables_are_ignored() {
    let f = Fixture::new();
    let legacy = f.dir.join("legacy");
    // Only legacy names: they must not act as GITPM_ROOT/CATALOG/SOURCES/NAMESPACE.
    let cli = |args: &[&str]| {
        f.command(env!("CARGO_BIN_EXE_gitpm"))
            .current_dir(&f.dir)
            .env("PM_ROOT", legacy.join("root"))
            .env("PM_CATALOG", legacy.join("catalog"))
            .env("PM_SOURCES", legacy.join("sources.txt"))
            .env("PM_CONFIG", legacy.join("pm.json"))
            .env("PM_NAMESPACE", "legacy")
            .args(args)
            .output()
            .unwrap()
    };
    let out = cli(&["install", "./upstream"]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(
        f.dir
            .join("gitpm-workspace/dist/3dce1568-569c-5b53-9321-37185e751947/index.js")
            .exists()
    );
    let out = cli(&["catalog", "show"]);
    assert!(!out.status.success());
    assert!(
        String::from_utf8_lossy(&out.stderr)
            .contains("needs a catalog: pass --catalog DIR_OR_JSON_OR_URL or set GITPM_CATALOG")
    );
    let out = cli(&["init", "hello", "--into", "hello"]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let out = cli(&[
        "init",
        "hello",
        "--into",
        "3dce1568-569c-5b53-9321-37185e751947",
    ]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let m: serde_json::Value = serde_json::from_slice(
        &fs::read(
            f.dir
                .join("3dce1568-569c-5b53-9321-37185e751947/plugin.json"),
        )
        .unwrap(),
    )
    .unwrap();
    assert!(gitpm::valid_id(m["id"].as_str().unwrap()).is_ok());
    assert_eq!(m["name"], "hello");
    // The workspace is ./gitpm-workspace (PM_ROOT ignored), so hello is found there.
    let out = cli(&[
        "fork",
        "3dce1568-569c-5b53-9321-37185e751947",
        "--into",
        "ce6c8a3b-b2f8-5391-8ef8-4cbb7873f5d4",
    ]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(
        f.dir
            .join("ce6c8a3b-b2f8-5391-8ef8-4cbb7873f5d4/plugin.json")
            .exists()
    );
    assert!(!legacy.exists());
    assert!(config_files(&f.dir).is_empty());
}

#[test]
fn init_install_and_fork_into_explicit_folders() {
    let f = Fixture::new();
    f.cli(&["init", "hello", "--into", "author"], true);
    let original = common::manifest_id(&f.dir.join("author"));
    f.cli(&["install", "./author"], true);
    let out = f.cli(&["fork", &original, "--into", "fork"], true);
    let fork = common::manifest_id(&f.dir.join("fork"));
    assert_ne!(original, fork);
    assert!(
        out.contains(&format!("{fork} forked from {original} (repository root)")),
        "{out}"
    );
    assert!(
        out.contains(&format!("gitpm replace {original} --with {fork}")),
        "{out}"
    );
    let manifest: serde_json::Value =
        serde_json::from_slice(&fs::read(f.dir.join("fork/plugin.json")).unwrap()).unwrap();
    assert_eq!(manifest["forkOf"]["id"], original);
    assert_eq!(manifest["replaces"]["id"], original);
    assert_eq!(manifest["name"], "hello");
    f.cli(&["install", "./fork", "--dev"], true);
    assert!(
        f.root
            .join("dist")
            .join(&original)
            .join("index.js")
            .exists()
    );
    assert!(f.root.join("dist").join(&fork).join("index.js").exists());
    assert!(config_files(&f.dir).is_empty());
}

#[test]
fn missing_git_keeps_auth_and_repository_error_kinds() {
    let f = Fixture::new();
    let empty = f.dir.join("empty-path");
    fs::create_dir(&empty).unwrap();
    for (args, kind) in [
        (
            vec!["auth", "check", "https://example.invalid/repo.git"],
            "auth",
        ),
        (vec!["install", f.repo.to_str().unwrap()], "git"),
    ] {
        let output = f.pm().env("PATH", &empty).args(&args).output().unwrap();
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(!output.status.success(), "{args:?}");
        assert!(
            stderr.contains(&format!("Error kind: {kind}")),
            "{args:?}: {stderr}"
        );
    }
}

#[cfg(unix)]
#[test]
fn auth_check_reports_config_probe_timeout_without_running_ls_remote() {
    use std::os::unix::fs::PermissionsExt;
    let f = Fixture::new();
    let bin = f.dir.join("fakebin");
    fs::create_dir(&bin).unwrap();
    let fifo = f.dir.join("probe.fifo");
    assert!(f.command("mkfifo").arg(&fifo).status().unwrap().success());
    let wrapper = bin.join("git");
    // With no writer, opening the FIFO blocks until gitpm kills the probe.
    fs::write(&wrapper, "#!/bin/sh\ncase \" $* \" in\n*' config --get core.sshCommand '*) exec /bin/cat \"$GITPMT_PROBE_FIFO\";;\n*' ls-remote '*) printf fallback > \"$GITPMT_FALLBACK\"; exit 0;;\nesac\nexit 1\n").unwrap();
    fs::set_permissions(&wrapper, fs::Permissions::from_mode(0o755)).unwrap();
    let fallback = f.dir.join("fallback");
    let path = std::env::join_paths(std::iter::once(bin).chain(std::env::split_paths(
        &std::env::var_os("PATH").unwrap_or_default(),
    )))
    .unwrap();
    let output = f
        .pm()
        .env("PATH", path)
        .env("GITPMT_PROBE_FIFO", fifo)
        .env("GITPMT_FALLBACK", &fallback)
        .args(["auth", "check", "https://example.invalid/repo.git"])
        .output()
        .unwrap();
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        !output.status.success(),
        "probe timeout was swallowed: {stderr}"
    );
    assert!(stderr.contains("Error kind: git"), "{stderr}");
    assert!(
        stderr.contains("git config --get core.sshCommand: timed out after 10s"),
        "{stderr}"
    );
    assert!(!fallback.exists(), "ls-remote ran after the failed probe");
}

#[cfg(unix)]
#[test]
fn custom_ssh_is_shared_by_auth_install_catalog_and_check() {
    use std::os::unix::fs::PermissionsExt;
    for variable in ["GIT_SSH", "GIT_SSH_COMMAND"] {
        let f = Fixture::new();
        let helper = f.dir.join("local-ssh");
        let log = f.dir.join("ssh.log");
        fs::write(&helper, "#!/bin/sh\ncase \"$1\" in -G) exit 1;; esac\nprintf '%s\\n' \"$*\" >> \"$GITPMT_SSH_LOG\"\nexec git-upload-pack \"$GITPMT_SSH_REPO\"\n").unwrap();
        fs::set_permissions(&helper, fs::Permissions::from_mode(0o755)).unwrap();
        let source = "git@example.invalid:repo.git";
        fs::write(f.dir.join("sources.txt"), format!("{source}\n")).unwrap();
        let mut previous = 0;
        for args in [
            vec!["auth", "check", source],
            vec!["install", source],
            vec!["check"],
            vec!["catalog", "update"],
            vec!["catalog", "register", source, "--ref", "v1.0.0"],
        ] {
            let mut command = f.pm();
            command
                .current_dir(&f.dir)
                .env(variable, &helper)
                .env("GITPMT_SSH_LOG", &log)
                .env("GITPMT_SSH_REPO", &f.repo)
                .args(&args);
            if args == ["check"] {
                // Exercise origin lookup without the fixture's not-yet-built catalog.
                command.env_remove("GITPM_CATALOG");
            }
            if variable == "GIT_SSH_COMMAND" {
                command.env("GIT_SSH", "/nonexistent-must-not-be-used");
            }
            let output = command.output().unwrap();
            assert!(
                output.status.success(),
                "{variable} {args:?}: {}",
                String::from_utf8_lossy(&output.stderr)
            );
            let calls = fs::read_to_string(&log).unwrap().lines().count();
            assert!(
                calls > previous,
                "{variable} {args:?} must use the SSH helper"
            );
            previous = calls;
        }
        assert_eq!(f.content(), "hello v1");
    }
}

#[test]
fn gitpm_variables_set_root_catalog_and_sources() {
    let f = Fixture::new();
    fs::write(f.dir.join("sources.txt"), "./upstream\n").unwrap();
    // pm() sets GITPM_ROOT, GITPM_CATALOG and GITPM_SOURCES; no flags here.
    let out = f
        .pm()
        .current_dir(&f.dir)
        .args(["catalog", "update"])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(
        f.dir
            .join("catalog/packages/3dce1568-569c-5b53-9321-37185e751947/plugin.json")
            .exists()
    );
    let out = f
        .pm()
        .current_dir(&f.dir)
        .args(["install-catalog", "3dce1568-569c-5b53-9321-37185e751947"])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(f.content(), "hello v1");
}

#[test]
fn help_names_the_binary_and_removed_commands_are_unknown() {
    let f = Fixture::new();
    let help = f.cli(&["--help"], true);
    assert!(help.starts_with("gitpm "));
    // The removed `sync` command (sync-dist is another command).
    assert!(!help.contains("  sync "));
    assert!(help.contains("  sync-dist "));
    assert!(!help.contains("--publish"));
    for args in [
        &["sync"][..],
        &["catalog", "update", "--publish"][..],
        &["sync", "--dry-run"][..],
    ] {
        let out = f.pm().args(args).output().unwrap();
        assert!(!out.status.success(), "{args:?} succeeded");
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(stderr.contains("unknown"), "{args:?}: {stderr}");
    }
    // Removed commands and aliases are unknown commands, not hidden ones.
    assert!(
        !help
            .lines()
            .any(|l| l.starts_with("  create ") || l.contains("migrate-catalog"))
    );
    for command in [
        "create",
        "migrate-catalog",
        "info",
        "catalog-update",
        "register",
    ] {
        let out = f
            .pm()
            .args([
                command,
                "3dce1568-569c-5b53-9321-37185e751947",
                "--into",
                "x",
            ])
            .output()
            .unwrap();
        assert!(!out.status.success());
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(
            stderr.contains(&format!("unknown command: {command}; use --help")),
            "{stderr}"
        );
    }
    assert!(!f.root.exists());
}

#[test]
fn update_all_previews_applies_and_rejects_unsupported_options() {
    let f = Fixture::new();
    f.install();
    f.release("2.0.0", "hello v2");
    let before = f.state();
    let preview = f.cli(&["update", "all", "--dry-run"], true);
    assert!(
        preview.contains("3dce1568-569c-5b53-9321-37185e751947 would be updated 1.0.0 → 2.0.0"),
        "{preview}"
    );
    assert!(preview.contains("Nothing was changed."));
    assert_eq!(f.state(), before);
    assert_eq!(f.content(), "hello v1");
    for args in [
        vec!["update", "all", "--ref", "main"],
        vec!["update", "all", "--dev"],
        vec![
            "update",
            "3dce1568-569c-5b53-9321-37185e751947",
            "--dry-run",
        ],
    ] {
        f.cli(&args, false);
        assert_eq!(f.state(), before);
    }
    let out = f.cli(&["update", "all"], true);
    assert!(out.contains("1 updates, 0 installs"), "{out}");
    assert!(
        out.contains("3dce1568-569c-5b53-9321-37185e751947 updated 1.0.0 → 2.0.0"),
        "{out}"
    );
    assert_eq!(f.content(), "hello v2");
    let out = f.cli(&["update", "all"], true);
    assert!(out.contains("0 updates, 0 installs"), "{out}");
    assert!(
        out.contains("3dce1568-569c-5b53-9321-37185e751947 up to date (2.0.0)"),
        "{out}"
    );
}

#[test]
fn install_again_reports_already_installed_and_changes_nothing() {
    let f = Fixture::new();
    f.install();
    let source = f.repo.to_str().unwrap();
    let state = || fs::read(f.root.join("state.json")).unwrap();
    let dist = f
        .root
        .join("dist/3dce1568-569c-5b53-9321-37185e751947/index.js");
    let (before, modified) = (state(), fs::metadata(&dist).unwrap().modified().unwrap());
    // Same source, same revision.
    assert_eq!(
        f.cli(&["install", source], true),
        "3dce1568-569c-5b53-9321-37185e751947 already installed (1.0.0)\n"
    );
    assert_eq!(state(), before);
    assert_eq!(fs::metadata(&dist).unwrap().modified().unwrap(), modified);
    // Same source, a newer release: not installed, update moves to it.
    f.release("1.1.0", "hello v2");
    assert_eq!(
        f.cli(&["install", source], true),
        "3dce1568-569c-5b53-9321-37185e751947 already installed (1.0.0); run update\n"
    );
    assert_eq!(state(), before);
    assert!(f.state()["packages"]["3dce1568-569c-5b53-9321-37185e751947"]["previous"].is_null());
    // An explicit --ref or --dev is named in the hint, never silently ignored.
    assert_eq!(
        f.cli(&["install", source, "--ref", "v1.1.0"], true),
        "3dce1568-569c-5b53-9321-37185e751947 already installed (1.0.0); requested --ref v1.1.0 — run update 3dce1568-569c-5b53-9321-37185e751947 --ref v1.1.0\n"
    );
    // Same revision, another mode (the tag would pin it): named too.
    assert_eq!(
        f.cli(&["install", source, "--ref", "v1.0.0"], true),
        "3dce1568-569c-5b53-9321-37185e751947 already installed (1.0.0); requested --ref v1.0.0 — run update 3dce1568-569c-5b53-9321-37185e751947 --ref v1.0.0\n"
    );
    assert_eq!(
        f.cli(&["install", source, "--dev"], true),
        "3dce1568-569c-5b53-9321-37185e751947 already installed (1.0.0); requested --dev — run update 3dce1568-569c-5b53-9321-37185e751947 --dev\n"
    );
    assert_eq!(state(), before);
    assert_eq!(f.content(), "hello v1");
    assert!(!f.root.join(".pm-txn").exists());
    // Another source with the same ID: refused as before.
    let other = f.dir.join("other");
    let out = f
        .command("git")
        .args(["clone", "-q", source])
        .arg(&other)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let out = f.pm().arg("install").arg(&other).output().unwrap();
    assert!(!out.status.success());
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        stderr.contains("already installed: 3dce1568-569c-5b53-9321-37185e751947")
            && stderr.contains("Error kind: already_installed"),
        "{stderr}"
    );
    assert_eq!(state(), before);
    assert_eq!(
        f.cli(&["update", "3dce1568-569c-5b53-9321-37185e751947"], true),
        "3dce1568-569c-5b53-9321-37185e751947 updated 1.0.0 → 1.1.0\n"
    );
}

#[test]
fn mutating_commands_print_one_line_per_package_and_no_ok_lines() {
    let f = Fixture::new();
    f.install();
    f.release("1.1.0", "hello v2");
    f.cli(&["update", "3dce1568-569c-5b53-9321-37185e751947"], true);
    for (args, expected) in [
        (
            &["rollback", "3dce1568-569c-5b53-9321-37185e751947"][..],
            "3dce1568-569c-5b53-9321-37185e751947 rolled back 1.1.0 → 1.0.0\n",
        ),
        (
            &[
                "update",
                "3dce1568-569c-5b53-9321-37185e751947",
                "--ref",
                "v1.0.0",
            ][..],
            "3dce1568-569c-5b53-9321-37185e751947 pinned at 1.0.0 (v1.0.0)\n",
        ),
        (
            &["update", "3dce1568-569c-5b53-9321-37185e751947"][..],
            "3dce1568-569c-5b53-9321-37185e751947 pinned at 1.0.0 (v1.0.0)\n",
        ),
        (
            &[
                "update",
                "3dce1568-569c-5b53-9321-37185e751947",
                "--release",
            ][..],
            "3dce1568-569c-5b53-9321-37185e751947 updated 1.0.0 → 1.1.0\n",
        ),
        (
            &["rollback", "3dce1568-569c-5b53-9321-37185e751947"][..],
            "3dce1568-569c-5b53-9321-37185e751947 rolled back 1.1.0 → 1.0.0\n",
        ),
        (
            &["disable", "3dce1568-569c-5b53-9321-37185e751947"][..],
            "3dce1568-569c-5b53-9321-37185e751947 disabled\n",
        ),
        (
            &["enable", "3dce1568-569c-5b53-9321-37185e751947"][..],
            "3dce1568-569c-5b53-9321-37185e751947 enabled\n",
        ),
        (
            &["forget", "3dce1568-569c-5b53-9321-37185e751947"][..],
            "3dce1568-569c-5b53-9321-37185e751947 forgotten (clone kept; restore re-registers it)\n",
        ),
        (
            &["restore", "3dce1568-569c-5b53-9321-37185e751947"][..],
            "3dce1568-569c-5b53-9321-37185e751947 restored 1.0.0\n",
        ),
        (
            &["uninstall", "3dce1568-569c-5b53-9321-37185e751947"][..],
            "3dce1568-569c-5b53-9321-37185e751947 uninstalled\n",
        ),
    ] {
        assert_eq!(f.cli(args, true), expected, "{args:?}");
    }
    let source = fs::canonicalize(&f.repo).unwrap();
    let source = source.to_str().unwrap();
    assert_eq!(
        f.cli(&["download", source], true),
        format!("downloaded 3dce1568-569c-5b53-9321-37185e751947@1.1.0 from {source} (disabled)\n")
    );
    assert!(
        !f.root
            .join("dist/3dce1568-569c-5b53-9321-37185e751947")
            .exists()
    );
    assert_eq!(
        f.cli(&["enable", "3dce1568-569c-5b53-9321-37185e751947"], true),
        "3dce1568-569c-5b53-9321-37185e751947 enabled\n"
    );
    assert_eq!(f.content(), "hello v2");
}

#[test]
fn command_help_prints_only_that_command() {
    let f = Fixture::new();
    let full = f.cli(&["--help"], true);
    for flag in ["--help", "-h"] {
        let init = f.cli(&["init", flag], true);
        assert!(
            init.contains("--multi") && init.contains("--no-release"),
            "{init}"
        );
        assert!(
            init.starts_with("  init ") && !init.contains("sync-dist"),
            "{init}"
        );
        assert!(full.contains(init.trim_end()));
    }
    let sync = f.cli(&["sync-dist", "--help"], true);
    assert!(
        sync.contains("--dry-run") && sync.starts_with("  sync-dist "),
        "{sync}"
    );
    let list = f.cli(&["list", "--help"], true);
    assert!(
        list.contains("--provides") && !list.contains("install GIT_SOURCE"),
        "{list}"
    );
    let update = f.cli(&["update", "-h"], true);
    assert!(
        update.contains("update ID") && update.contains("update all"),
        "{update}"
    );
    for flag in ["--help", "-h"] {
        let group = f.cli(&["catalog", flag], true);
        for subcommand in ["show", "links", "update", "register"] {
            let single = f.cli(&["catalog", subcommand, flag], true);
            assert!(
                single.starts_with(&format!("  catalog {subcommand} ")),
                "{single}"
            );
            assert!(group.contains(single.trim_end()));
            assert!(full.contains(single.trim_end()));
            assert_eq!(
                single
                    .lines()
                    .filter(|l| l.starts_with("  catalog "))
                    .count(),
                1
            );
        }
    }
    let out = f.pm().args(["nope", "--help"]).output().unwrap();
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("unknown command: nope"));
    assert!(!f.root.exists());
}

impl Fixture {
    /// Run the CLI; returns (success, stdout, stderr).
    fn output(&self, args: &[&str]) -> (bool, String, String) {
        let out = self
            .pm()
            .current_dir(&self.dir)
            .arg("--root")
            .arg(&self.root)
            .args(args)
            .stdin(std::process::Stdio::null())
            .output()
            .unwrap();
        (
            out.status.success(),
            String::from_utf8_lossy(&out.stdout).into_owned(),
            String::from_utf8_lossy(&out.stderr).into_owned(),
        )
    }
}

/// The CLI passes the catalog location to the library unchanged: a missing local catalog
/// is a library error with a kind; `--ref`, `--dev` and `--release` exclude each other
/// as usage errors, and `--channel` is gone.
#[test]
fn a_missing_catalog_is_a_library_error_and_targets_are_exclusive() {
    let f = Fixture::new();
    let source = f.repo.to_str().unwrap();
    let (ok, _, stderr) = f.output(&["--catalog", "./missing", "install", source]);
    assert!(!ok);
    assert!(
        stderr.contains("Error: catalog location ./missing does not exist"),
        "{stderr}"
    );
    assert!(stderr.contains("Error kind: invalid_argument"), "{stderr}");
    assert!(
        !f.root.exists(),
        "a refused catalog location created the workspace"
    );
    for (args, message) in [
        (
            vec!["install", source, "--ref", "x", "--dev"],
            "Error: --dev conflicts with --ref",
        ),
        (
            vec![
                "update",
                "3dce1568-569c-5b53-9321-37185e751947",
                "--dev",
                "--release",
            ],
            "Error: --release conflicts with --dev",
        ),
        (
            vec![
                "update",
                "3dce1568-569c-5b53-9321-37185e751947",
                "--ref",
                "x",
                "--release",
            ],
            "Error: --release conflicts with --ref",
        ),
        (
            vec!["install", source, "--release"],
            "Error: --release requires update",
        ),
        (
            vec!["install", source, "--channel", "dev"],
            "Error: unknown option: --channel; use --help",
        ),
        (
            vec!["update", "all", "--release"],
            "Error: update all takes no --ref, --dev or --release; it follows each package's recorded mode",
        ),
    ] {
        let (ok, _, stderr) = f.output(&args);
        assert!(!ok, "{args:?}");
        assert!(stderr.contains(message), "{args:?}: {stderr}");
        assert!(!stderr.contains("Error kind"), "a usage error: {stderr}");
        assert!(!f.root.exists(), "{args:?} created the workspace");
    }
    // A tag pins the package.
    let (ok, stdout, stderr) = f.output(&["install", source, "--ref", "v1.0.0"]);
    assert!(ok, "{stderr}");
    assert!(
        stdout.starts_with("installed 3dce1568-569c-5b53-9321-37185e751947@1.0.0 from "),
        "{stdout}"
    );
}

/// `list` reads the committed state while another process holds the workspace lock.
#[test]
fn list_works_while_the_workspace_is_locked() {
    let f = Fixture::new();
    f.install();
    let manager = gitpm::Manager::open(&f.root).unwrap();
    let state = f.state();
    assert_eq!(
        state["resolved"][0]["id"],
        "3dce1568-569c-5b53-9321-37185e751947"
    );
    let (ok, _, stderr) = f.output(&["enable", "3dce1568-569c-5b53-9321-37185e751947"]);
    assert!(!ok);
    assert!(stderr.contains("Error kind: locked"), "{stderr}");
    drop(manager);
}

/// Library messages are neutral; the CLI adds the command that helps as a `Hint:` line.
#[test]
fn errors_print_a_command_hint_by_kind() {
    let f = Fixture::new();
    f.install();
    f.cli(&["forget", "3dce1568-569c-5b53-9321-37185e751947"], true);
    let (ok, _, stderr) = f.output(&["install", f.repo.to_str().unwrap()]);
    assert!(!ok);
    assert!(
        stderr.contains(
            "Error: 3dce1568-569c-5b53-9321-37185e751947 was forgotten and its clone is kept\n"
        ),
        "{stderr}"
    );
    assert!(stderr.contains("Error kind: already_installed"), "{stderr}");
    assert!(
        stderr.contains("Hint: ")
            && stderr.contains("`gitpm restore 3dce1568-569c-5b53-9321-37185e751947`")
            && stderr.contains("`gitpm uninstall 3dce1568-569c-5b53-9321-37185e751947`"),
        "{stderr}"
    );
    // A usage error has no kind and no hint.
    let (ok, _, stderr) = f.output(&["list", "--force"]);
    assert!(!ok);
    assert!(
        !stderr.contains("Error kind") && !stderr.contains("Hint:"),
        "{stderr}"
    );
}

/// `update` reports broken release tags it passed over, as install does.
#[test]
fn update_past_a_broken_historical_tag_warns_about_it() {
    let f = Fixture::new();
    f.install();
    // 1.5.0: a tag whose manifest is invalid; 2.0.0: valid.
    fs::write(f.repo.join("plugin.json"), "{broken").unwrap();
    f.git(&["add", "."]);
    f.git(&["commit", "-m", "broken"]);
    f.git(&["tag", "v1.5.0"]);
    f.release("2.0.0", "hello v2");
    let (ok, stdout, stderr) = f.output(&["update", "3dce1568-569c-5b53-9321-37185e751947"]);
    assert!(ok, "{stderr}");
    assert_eq!(
        stdout,
        "3dce1568-569c-5b53-9321-37185e751947 updated 1.0.0 → 2.0.0 (major)\n"
    );
    assert!(
        stderr.contains("Warning: skipped release tag v1.5.0: invalid manifest"),
        "{stderr}"
    );
    f.cli(&["rollback", "3dce1568-569c-5b53-9321-37185e751947"], true);
    f.release("2.1.0", "hello v2.1");
    let (ok, stdout, stderr) = f.output(&["update", "all"]);
    assert!(ok, "{stderr}");
    assert!(
        stdout.contains("3dce1568-569c-5b53-9321-37185e751947 updated 1.0.0 → 2.1.0"),
        "{stdout}"
    );
    assert!(
        stderr.contains("Warning: skipped release tag v1.5.0: invalid manifest"),
        "{stderr}"
    );
}

#[test]
fn install_rejects_option_like_ref_before_clone() {
    let f = Fixture::new();
    let trace = f.dir.join("git.trace");
    let install = |reference: &str| {
        fs::write(&trace, "").unwrap();
        let out = f
            .pm()
            .env("GIT_TRACE", &trace)
            .args(["install", f.repo.to_str().unwrap(), "--ref", reference])
            .output()
            .unwrap();
        let stderr = String::from_utf8(out.stderr).unwrap();
        assert!(!out.status.success(), "{reference}");
        assert!(stderr.contains("Error kind: invalid_argument"), "{stderr}");
        let log = fs::read_to_string(&trace).unwrap();
        (stderr, log.contains("git clone "))
    };

    let (error, cloned) = install("-x");
    assert!(error.contains("invalid git ref"), "{error}");
    assert!(!cloned, "option-like ref triggered a clone");

    // A plausible but missing name needs a clone, also proving the trace sees it.
    let (error, cloned) = install("missing-branch");
    assert!(error.contains("unknown ref missing-branch"), "{error}");
    assert!(cloned, "missing ref did not trigger a clone");
}

/// `--ref` names exact refs only; the already-installed line says the recorded mode.
#[test]
fn refs_are_exact_and_the_mode_is_named() {
    let f = Fixture::new();
    let source = f.repo.to_str().unwrap();
    for bad in ["HEAD~1", "main~1", "v1.0.0~1"] {
        let (ok, _, stderr) = f.output(&["install", source, "--ref", bad]);
        assert!(!ok, "{bad}");
        assert!(
            stderr.contains("Error kind: invalid_argument"),
            "{bad}: {stderr}"
        );
    }
    f.cli(&["install", source, "--ref", "v1.0.0"], true);
    assert_eq!(
        f.cli(&["install", source, "--ref", "v1.0.0"], true),
        "3dce1568-569c-5b53-9321-37185e751947 already installed (1.0.0, pinned at v1.0.0)\n"
    );
    assert_eq!(
        f.cli(&["install", source, "--ref", "HEAD"], true),
        "3dce1568-569c-5b53-9321-37185e751947 already installed (1.0.0, pinned at v1.0.0); requested --ref HEAD — run update 3dce1568-569c-5b53-9321-37185e751947 --ref HEAD\n"
    );
    assert_eq!(
        f.cli(
            &[
                "update",
                "3dce1568-569c-5b53-9321-37185e751947",
                "--ref",
                "HEAD"
            ],
            true
        ),
        "3dce1568-569c-5b53-9321-37185e751947 follows branch main at 1.0.0\n"
    );
}

#[test]
fn verified_catalog_protects_updates_and_detach_drops_it() {
    let f = Fixture::new();
    let catalog_dir = f.dir.join("verified-catalog");
    let location = catalog_dir.to_str().unwrap();
    let repo = f.repo.to_str().unwrap();
    f.cli(
        &[
            "--catalog",
            location,
            "catalog",
            "register",
            repo,
            "--ref",
            "v1.0.0",
        ],
        true,
    );
    // Unverified: discovery only.
    f.cli(
        &[
            "--catalog",
            location,
            "install-catalog",
            "3dce1568-569c-5b53-9321-37185e751947",
        ],
        true,
    );
    let out = f.cli(&["--catalog", location, "check"], true);
    assert!(
        out.contains(&format!("Catalog: {location} (unverified: discovery only)")),
        "{out}"
    );
    assert!(f.state()["resolved"][0].get("catalog").is_none());
    f.cli(&["uninstall", "3dce1568-569c-5b53-9321-37185e751947"], true);

    // The owner marks the catalog verified by hand.
    let file = catalog_dir.join("catalog.json");
    let mut value: serde_json::Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
    value["verified"] = serde_json::Value::Bool(true);
    fs::write(&file, serde_json::to_vec_pretty(&value).unwrap()).unwrap();
    fs::write(f.dir.join("sources.txt"), format!("{repo}\n")).unwrap();
    let before = fs::read(&file).unwrap();
    f.cli(&["--catalog", location, "catalog", "update"], false);
    assert_eq!(fs::read(&file).unwrap(), before);
    let info = f.cli(&["--catalog", location, "catalog", "show"], true);
    assert!(info.contains("Verified: yes"), "{info}");

    f.cli(
        &[
            "--catalog",
            location,
            "install-catalog",
            "3dce1568-569c-5b53-9321-37185e751947",
        ],
        true,
    );
    assert!(f.state()["resolved"][0]["catalog"].is_string());
    f.release("1.1.0", "hello v2");
    // No catalog given: the recorded verified catalog is read.
    let out = f.cli_without_catalog(&["update", "3dce1568-569c-5b53-9321-37185e751947"], true);
    assert!(
        out.contains(
            "3dce1568-569c-5b53-9321-37185e751947 kept at 1.0.0 (upstream 1.1.0 not in catalog)"
        ),
        "{out}"
    );
    let out = f.cli(&["--catalog", location, "check"], true);
    assert!(
        out.contains(&format!("Catalog: {location} (verified)")),
        "{out}"
    );
    assert!(out.contains("up to date"), "{out}");
    assert!(!out.contains("upstream 1.1.0 not in catalog"), "{out}");
    f.cli(&["update", "all", "--detach"], false);
    f.cli(&["install", repo, "--detach"], false);

    let out = f.cli_without_catalog(
        &["update", "3dce1568-569c-5b53-9321-37185e751947", "--detach"],
        true,
    );
    assert!(
        out.contains("3dce1568-569c-5b53-9321-37185e751947 detached from catalog")
            && out.contains("updated 1.0.0 → 1.1.0"),
        "{out}"
    );
    assert!(f.state()["resolved"][0].get("catalog").is_none());
    assert_eq!(f.content(), "hello v2");
    f.cli(
        &["update", "3dce1568-569c-5b53-9321-37185e751947", "--detach"],
        false,
    );
}

/// `update` marks a major update, passes over pre-releases (`check` names them) and
/// `install-catalog --version` takes one by name; `update` then follows its track.
#[test]
fn update_lines_mark_major_updates() {
    let f = Fixture::new();
    let row = |out: &str| {
        out.lines()
            .find(|l| l.starts_with("3dce1568-569c-5b53-9321-37185e751947 "))
            .unwrap_or_else(|| panic!("no row: {out}"))
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
    };
    f.cli_without_catalog(&["install", f.repo.to_str().unwrap()], true);
    f.release("1.1.0", "hello v1.1");
    assert_eq!(
        f.cli_without_catalog(&["update", "3dce1568-569c-5b53-9321-37185e751947"], true),
        "3dce1568-569c-5b53-9321-37185e751947 updated 1.0.0 → 1.1.0\n"
    );
    f.release("2.0.0-beta.1", "hello v2 beta");
    assert_eq!(
        f.cli_without_catalog(&["update", "3dce1568-569c-5b53-9321-37185e751947"], true),
        "3dce1568-569c-5b53-9321-37185e751947 up to date (1.1.0)\n"
    );
    let out = f.cli_without_catalog(&["check"], true);
    assert_eq!(
        row(&out),
        "3dce1568-569c-5b53-9321-37185e751947 1.1.0 1.1.0 yes origin up to date; pre-release 2.0.0-beta.1"
    );
    f.release("2.0.0", "hello v2");
    let out = f.cli_without_catalog(&["check"], true);
    assert_eq!(
        row(&out),
        "3dce1568-569c-5b53-9321-37185e751947 1.1.0 2.0.0 (major) yes origin update available"
    );
    assert_eq!(
        f.cli_without_catalog(&["update", "all"], true),
        "3dce1568-569c-5b53-9321-37185e751947 updated 1.1.0 → 2.0.0 (major)\n1 updates, 0 installs, 0 kept back.\n"
    );

    // A catalog pre-release is installed by name and then followed to its release.
    let other = Fixture::new();
    let location = other.dir.join("cat");
    let location = location.to_str().unwrap();
    other.release("1.1.0-rc.1", "hello rc1");
    other.release("1.1.0-rc.2", "hello rc2");
    let repo = other.repo.to_str().unwrap();
    for tag in ["v1.0.0", "v1.1.0-rc.1", "v1.1.0-rc.2"] {
        other.cli(
            &[
                "--catalog",
                location,
                "catalog",
                "register",
                repo,
                "--ref",
                tag,
            ],
            true,
        );
    }
    let out = other.cli(
        &[
            "--catalog",
            location,
            "install-catalog",
            "3dce1568-569c-5b53-9321-37185e751947",
        ],
        true,
    );
    assert!(
        out.contains("installed 3dce1568-569c-5b53-9321-37185e751947@1.0.0 from"),
        "{out}"
    );
    other.cli(
        &[
            "--catalog",
            location,
            "uninstall",
            "3dce1568-569c-5b53-9321-37185e751947",
        ],
        true,
    );
    let out = other.cli(
        &[
            "--catalog",
            location,
            "install-catalog",
            "3dce1568-569c-5b53-9321-37185e751947",
            "--version",
            "1.1.0-rc.1",
        ],
        true,
    );
    assert!(
        out.contains("installed 3dce1568-569c-5b53-9321-37185e751947@1.1.0-rc.1 from"),
        "{out}"
    );
    assert_eq!(
        other.cli(
            &[
                "--catalog",
                location,
                "update",
                "3dce1568-569c-5b53-9321-37185e751947"
            ],
            true
        ),
        "3dce1568-569c-5b53-9321-37185e751947 updated 1.1.0-rc.1 → 1.1.0-rc.2\n"
    );
    other.cli(
        &[
            "--catalog",
            location,
            "install-catalog",
            "3dce1568-569c-5b53-9321-37185e751947",
            "--version",
            "1.1.0+build",
        ],
        false,
    );
}

/// A catalog package with pre-releases only: `info` says so, an install without
/// `--version` is refused with `catalog`, `--version` installs the pre-release.
#[test]
fn catalog_package_with_pre_releases_only() {
    let f = Fixture::new();
    f.git(&["tag", "-d", "v1.0.0"]);
    f.release("2.0.0-beta.1", "hello beta");
    let location = f.dir.join("cat");
    let location = location.to_str().unwrap();
    let repo = f.repo.to_str().unwrap();
    f.cli(
        &[
            "--catalog",
            location,
            "catalog",
            "register",
            repo,
            "--ref",
            "v2.0.0-beta.1",
        ],
        true,
    );
    let info = f.cli(&["--catalog", location, "catalog", "show"], true);
    assert!(info.contains("latest: pre-releases only"), "{info}");
    let out = f
        .pm()
        .current_dir(&f.dir)
        .args(["--root", f.root.to_str().unwrap(), "--catalog", location])
        .args(["install-catalog", "3dce1568-569c-5b53-9321-37185e751947"])
        .output()
        .unwrap();
    assert!(!out.status.success());
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("only pre-release versions"), "{stderr}");
    let out = f.cli(
        &[
            "--catalog",
            location,
            "install-catalog",
            "3dce1568-569c-5b53-9321-37185e751947",
            "--version",
            "2.0.0-beta.1",
        ],
        true,
    );
    assert!(
        out.contains("installed 3dce1568-569c-5b53-9321-37185e751947@2.0.0-beta.1 from"),
        "{out}"
    );
}

#[test]
fn update_all_local_work_prints_the_library_message_unchanged() {
    let f = Fixture::new();
    f.install();
    let repo = f
        .root
        .join("worktrees/3dce1568-569c-5b53-9321-37185e751947");
    let git = |args: &[&str]| f.git_in(&repo, args);
    fs::write(repo.join("local.txt"), "local work").unwrap();
    git(&["add", "local.txt"]);
    git(&["commit", "-qm", "local"]);
    git(&["tag", "local-only"]);
    git(&["reset", "--hard", "HEAD~1"]);
    let error = {
        let manager = gitpm::Manager::open(&f.root).unwrap();
        manager.update_all().unwrap_err()
    };
    let (ok, out, err) = f.output(&["update", "all"]);
    assert!(!ok);
    assert!(out.is_empty(), "{out}");
    assert_eq!(err, format!("Error: {error}\nError kind: local_changes\n"));
    assert!(
        err.contains(
            "3dce1568-569c-5b53-9321-37185e751947: unpublished local work blocks update all; unpublished tag: local-only"
        ),
        "{err}"
    );
}

#[test]
fn catalog_group_runs_every_subcommand() {
    let f = Fixture::new();
    f.release("1.1.0", "hello v2");
    let sources = f.dir.join("group-sources.txt");
    fs::write(&sources, format!("{}\n", f.repo.display())).unwrap();
    let location = f.dir.join("group-catalog");
    let location = location.to_str().unwrap();
    let out = f.cli(
        &[
            "catalog",
            "update",
            "--catalog",
            location,
            "--sources",
            sources.to_str().unwrap(),
        ],
        true,
    );
    assert_eq!(out, "Catalog ready: 2 release(s) checked from sources.\n");
    f.release("1.2.0", "hello v3");
    let out = f.cli(
        &[
            "--catalog",
            location,
            "catalog",
            "register",
            f.repo.to_str().unwrap(),
            "--ref",
            "v1.2.0",
            "--package",
            "3dce1568-569c-5b53-9321-37185e751947",
            "--build-url",
            "https://example.invalid/build.tar.gz",
            "--build-sha256",
            &"a".repeat(64),
        ],
        true,
    );
    let release: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(
        release["manifest"]["id"],
        "3dce1568-569c-5b53-9321-37185e751947"
    );
    let show = f.cli(&["--catalog", location, "catalog", "show"], true);
    assert!(
        show.contains("3dce1568-569c-5b53-9321-37185e751947 — latest: 1.2.0, versions: 3"),
        "{show}"
    );
    let links = f.cli(&["--catalog", location, "catalog", "links"], true);
    let links: serde_json::Value = serde_json::from_str(&links).unwrap();
    assert_eq!(links["schema"], 1);
    assert!(!f.root.exists());
}

#[test]
fn catalog_group_errors_create_nothing() {
    let f = Fixture::new();
    let empty = f.dir.join("empty");
    fs::create_dir(&empty).unwrap();
    for (args, message) in [
        (
            vec!["catalog"],
            "catalog needs a subcommand: show, links, update or register; use gitpm catalog --help",
        ),
        (
            vec!["catalog", "publish"],
            "unknown catalog command: publish; use gitpm catalog --help",
        ),
        (
            vec!["catalog", "publish", "--help"],
            "unknown catalog command: publish; use gitpm catalog --help",
        ),
    ] {
        let out = Command::new(env!("CARGO_BIN_EXE_gitpm"))
            .env_clear()
            .current_dir(&empty)
            .args(["--root", "workspace", "--catalog", "catalog-dir"])
            .args(args)
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(1));
        assert_eq!(
            String::from_utf8_lossy(&out.stderr),
            format!("Error: {message}\n")
        );
        assert!(out.stdout.is_empty());
        assert_eq!(fs::read_dir(&empty).unwrap().count(), 0);
    }
}

#[test]
fn catalog_update_http_error_has_a_command_hint() {
    let f = Fixture::new();
    let (ok, out, err) = f.output(&[
        "--catalog",
        "https://example.invalid/catalog.json",
        "catalog",
        "update",
    ]);
    assert!(!ok);
    assert!(out.is_empty());
    assert!(
        err.contains("writing a catalog requires a local folder; HTTP(S) catalogs are read-only"),
        "{err}"
    );
    assert!(err.contains("Error kind: invalid_argument"), "{err}");
    assert!(
        err.contains(
            "Hint: `gitpm catalog update` writes a local catalog folder; upload its files yourself"
        ),
        "{err}"
    );
    assert!(!f.root.exists());
}

#[test]
fn file_formats_use_version_one_and_refuse_other_versions() {
    let f = Fixture::new();
    fs::write(f.dir.join("sources.txt"), f.repo.to_str().unwrap()).unwrap();
    f.cli(&["catalog", "update"], true);
    f.cli(&["install", f.repo.to_str().unwrap()], true);
    for (path, field, args, kind) in [
        (
            f.root.join("state.json"),
            "format",
            vec!["list"],
            "unsupported",
        ),
        (
            f.dir.join("catalog/catalog.json"),
            "schema",
            vec!["catalog", "links"],
            "catalog",
        ),
        (
            f.dir
                .join("catalog/packages/3dce1568-569c-5b53-9321-37185e751947/plugin.json"),
            "schema",
            vec!["catalog", "show"],
            "catalog",
        ),
    ] {
        let original = fs::read(&path).unwrap();
        let mut value: serde_json::Value = serde_json::from_slice(&original).unwrap();
        assert_eq!(value[field], 1, "{}", path.display());
        f.cli(&args, true);
        for version in [0, 2, 3, 99] {
            value[field] = version.into();
            let bytes = serde_json::to_vec_pretty(&value).unwrap();
            fs::write(&path, &bytes).unwrap();
            let out = f.pm().args(&args).output().unwrap();
            assert!(!out.status.success(), "{args:?}: version {version}");
            let error = String::from_utf8(out.stderr).unwrap();
            assert!(error.contains(kind), "{error}");
            assert_eq!(
                fs::read(&path).unwrap(),
                bytes,
                "input must not be rewritten"
            );
        }
        fs::write(&path, original).unwrap();
    }
}

#[test]
fn linked_updates_only_discover_releases_from_link_sources() {
    let f = Fixture::new();
    let managed = Fixture::new();
    let manifest = managed.repo.join("plugin.json");
    let mut package: serde_json::Value =
        serde_json::from_slice(&fs::read(&manifest).unwrap()).unwrap();
    package["id"] = "b4db3752-788f-590f-815a-60e10be71ae5".into();
    fs::write(&manifest, serde_json::to_vec(&package).unwrap()).unwrap();
    managed.git(&["add", "plugin.json"]);
    managed.git(&["commit", "-m", "Set managed package ID"]);
    managed.git(&["tag", "-f", "v1.0.0"]);
    let managed_source = managed.repo.to_str().unwrap();
    let link_source = f.repo.to_str().unwrap();
    f.cli_without_catalog(&["install", managed_source], true);
    f.git(&["config", "remote.origin.url", link_source]);
    f.cli_without_catalog(&["link", link_source], true);
    f.release("1.1.0", "next linked release");

    let trace = f.dir.join("git-trace.json");
    let update = |id| {
        let output = f
            .pm()
            .env_remove("GITPM_CATALOG")
            .env("GIT_TRACE2_EVENT", &trace)
            .args(["update", id])
            .output()
            .unwrap();
        let stdout = String::from_utf8(output.stdout).unwrap();
        assert!(
            output.status.success(),
            "{stdout}\n{}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert!(
            stdout
                .contains("version 1.1.0 is available; package is dev-linked and was not updated"),
            "{stdout}"
        );

        let queries: Vec<_> = fs::read_to_string(&trace)
            .unwrap()
            .lines()
            .map(|line| serde_json::from_str::<serde_json::Value>(line).unwrap())
            .filter(|event| event["event"] == "start")
            .filter_map(|event| {
                let argv = event["argv"].as_array()?;
                argv.iter()
                    .any(|arg| arg == "ls-remote")
                    .then(|| argv.last().unwrap().as_str().unwrap().to_owned())
            })
            .collect();
        fs::remove_file(&trace).unwrap();
        queries
    };

    let moved_source = managed.dir.join("unreachable");
    fs::rename(&managed.repo, &moved_source).unwrap();
    let single = update("3dce1568-569c-5b53-9321-37185e751947");
    fs::rename(&moved_source, &managed.repo).unwrap();
    let all = update("all");
    assert_eq!(
        [single, all],
        [[link_source], [link_source]],
        "ls-remote sources for update ID and update all, respectively"
    );
}

#[test]
fn link_exposes_live_files_and_renders_library_release_disposition() {
    let f = Fixture::new();
    f.git(&["config", "remote.origin.url", f.repo.to_str().unwrap()]);
    let linked = f.cli_without_catalog(&["link", f.repo.to_str().unwrap()], true);
    assert!(
        linked.contains("3dce1568-569c-5b53-9321-37185e751947 dev-linked 1.0.0"),
        "{linked}"
    );
    fs::write(f.repo.join("dist/live.txt"), "uncommitted bytes").unwrap();
    assert_eq!(
        fs::read_to_string(
            f.root
                .join("dist/3dce1568-569c-5b53-9321-37185e751947/live.txt")
        )
        .unwrap(),
        "uncommitted bytes"
    );
    let check = f.cli_without_catalog(&["check"], true);
    assert!(check.contains("dev-linked and unchanged"), "{check}");
    f.release("1.1.0", "next release");
    for args in [
        vec!["update", "3dce1568-569c-5b53-9321-37185e751947"],
        vec!["update", "3dce1568-569c-5b53-9321-37185e751947", "--dev"],
        vec!["update", "all", "--dry-run"],
        vec!["update", "all"],
    ] {
        let output = f.cli_without_catalog(&args, true);
        assert!(
            output
                .contains("version 1.1.0 is available; package is dev-linked and was not updated"),
            "{output}"
        );
    }
    let listed: serde_json::Value =
        serde_json::from_str(&f.cli_without_catalog(&["list"], true)).unwrap();
    assert_eq!(
        listed["packages"]["3dce1568-569c-5b53-9321-37185e751947"]["version"],
        "1.0.0"
    );
    assert!(
        listed["packages"]["3dce1568-569c-5b53-9321-37185e751947"]
            .get("current")
            .is_none()
    );
    f.cli_without_catalog(&["uninstall", "3dce1568-569c-5b53-9321-37185e751947"], true);
    assert_eq!(
        fs::read_to_string(f.repo.join("dist/live.txt")).unwrap(),
        "uncommitted bytes"
    );
}
