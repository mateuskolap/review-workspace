// Each test crate includes this module and uses only part of it...
#![allow(dead_code)]

use std::path::{Path, PathBuf};

use laravel::process::Process;
use tempfile::TempDir;

/// A git repository in a temporary folder, removed when dropped.
pub struct GitRepository {
    _dir: TempDir,
    root: PathBuf,
}

impl GitRepository {
    /// A repository on `main` with one commit.
    pub async fn new() -> Self {
        Self::on_branch("main").await
    }

    pub async fn on_branch(branch: &str) -> Self {
        let dir = TempDir::new().expect("a temporary folder");
        let root = create_dir(&dir.path().join("project"));
        let repository = Self { _dir: dir, root };

        repository.git(&["init", "--initial-branch", branch]).await;
        repository.commit("Initial commit").await;

        repository
    }

    /// Clones `origin` into a new temporary folder, so the clone has `origin/HEAD`.
    pub async fn clone_of(origin: &Self, name: &str) -> Self {
        let dir = TempDir::new().expect("a temporary folder");
        let root = dir.path().join(name);

        git_in(dir.path(), &["clone", &origin.path(), name]).await;

        Self {
            _dir: dir,
            root: root.canonicalize().expect("the clone's folder"),
        }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn path(&self) -> String {
        self.root.display().to_string()
    }

    pub async fn commit(&self, message: &str) {
        self.git(&["commit", "--allow-empty", "--message", message]).await;
    }

    pub async fn git(&self, args: &[&str]) {
        git_in(&self.root, args).await;
    }
}

async fn git_in(dir: &Path, args: &[&str]) {
    Process::new(std::iter::once("git").chain(args.iter().copied()))
        .path(dir)
        .envs([
            ("GIT_CONFIG_GLOBAL", "/dev/null"),
            ("GIT_CONFIG_NOSYSTEM", "1"),
            ("GIT_AUTHOR_NAME", "Reviewer"),
            ("GIT_AUTHOR_EMAIL", "reviewer@example.com"),
            ("GIT_COMMITTER_NAME", "Reviewer"),
            ("GIT_COMMITTER_EMAIL", "reviewer@example.com"),
        ])
        .run()
        .await
        .expect("git to start")
        .ensure_successful()
        .expect("git to succeed");
}

fn create_dir(path: &Path) -> PathBuf {
    std::fs::create_dir_all(path).expect("the repository's folder");
    path.canonicalize().expect("the repository's folder")
}
