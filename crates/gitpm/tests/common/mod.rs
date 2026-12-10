use std::{
    fs,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};

static NEXT: AtomicU64 = AtomicU64::new(0);
#[allow(dead_code)]
pub struct TempDir(PathBuf);
#[allow(dead_code)]
impl TempDir {
    pub fn new() -> Self {
        let path = std::env::temp_dir().join(format!(
            "gitpm-integration-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&path).unwrap();
        Self(fs::canonicalize(path).unwrap())
    }
    pub fn path(&self) -> &Path {
        &self.0
    }
}
impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Expected source-keyed clone destination, independent of registration lifetime.
#[allow(dead_code)]
pub fn clone_path(root: &Path, source: &Path) -> PathBuf {
    let source = source
        .canonicalize()
        .unwrap_or_else(|_| source.to_path_buf());
    let record = gitpm::Installed {
        source: source.to_string_lossy().into_owned(),
        ..Default::default()
    };
    root.join(record.clone_folder(""))
}

/// A committed author fixture whose UUID is fixed before its first release.
#[allow(dead_code)]
pub fn author(path: &Path, id: &str, name: &str) -> PathBuf {
    std::fs::create_dir_all(path.join("dist")).unwrap();
    let run = |args: &[&str]| {
        let output = std::process::Command::new("git")
            .arg("-C")
            .arg(path)
            .args(args)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
    };
    run(&["init", "-q", "-b", "main"]);
    run(&["config", "user.name", "Test"]);
    run(&["config", "user.email", "test@example.invalid"]);
    run(&["config", "commit.gpgsign", "false"]);
    run(&["config", "tag.gpgsign", "false"]);
    std::fs::write(
        path.join("plugin.json"),
        serde_json::json!({"id": id, "name": name, "version": "0.1.0"}).to_string(),
    )
    .unwrap();
    std::fs::write(
        path.join("dist/index.js"),
        format!("export const greeting = \"Hello from {name} 0.1.0\";\n"),
    )
    .unwrap();
    std::fs::write(path.join(".gitignore"), ".DS_Store\nnode_modules/\n").unwrap();
    run(&["add", "."]);
    run(&["commit", "-qm", "Initial fixture"]);
    run(&["tag", "v0.1.0"]);
    path.canonicalize().unwrap()
}

/// Detached checkout owned by one installed or forgotten Git package.
#[allow(dead_code)]
pub fn worktree_path(root: &Path, id: &str) -> PathBuf {
    root.join("worktrees").join(id)
}
