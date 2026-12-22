// Each test crate includes this module and uses only part of it...
#![allow(dead_code)]

use std::path::{Path, PathBuf};

use laravel::process::{self, FakeResult, Invocation, Process};
use tempfile::TempDir;

pub mod script;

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
            root: dunce::canonicalize(root).expect("the clone's folder"),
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

    /// Writes `contents` to `path` in the working tree, creating its folders.
    pub fn write(&self, path: &str, contents: &str) {
        let file = self.root.join(path);
        std::fs::create_dir_all(file.parent().expect("a parent folder")).expect("the file's folder");
        std::fs::write(file, contents).expect("the file");
    }

    /// Writes the files and commits everything in the working tree.
    pub async fn commit_files(&self, message: &str, files: &[(&str, &str)]) {
        for (path, contents) in files {
            self.write(path, contents);
        }

        self.git(&["add", "--all"]).await;
        self.git(&["commit", "--message", message]).await;
    }

    /// The commit a revision points at.
    pub async fn rev_parse(&self, revision: &str) -> String {
        git_in(&self.root, &["rev-parse", revision]).await.trim().to_owned()
    }

    /// The diff between two commits.
    pub async fn diff(&self, base: &str, head: &str) -> String {
        git_in(&self.root, &["diff", base, head]).await
    }

    /// What `git format-patch` makes of the last `commits` commits.
    pub async fn format_patch(&self, commits: usize) -> String {
        git_in(&self.root, &["format-patch", "--stdout", &format!("-{commits}")]).await
    }

    pub async fn git(&self, args: &[&str]) {
        git_in(&self.root, args).await;
    }
}

/// Git without the machine's settings.
const GIT_ENV: [(&str, &str); 6] = [
    ("GIT_CONFIG_GLOBAL", "/dev/null"),
    ("GIT_CONFIG_NOSYSTEM", "1"),
    ("GIT_AUTHOR_NAME", "Reviewer"),
    ("GIT_AUTHOR_EMAIL", "reviewer@example.com"),
    ("GIT_COMMITTER_NAME", "Reviewer"),
    ("GIT_COMMITTER_EMAIL", "reviewer@example.com"),
];

/// Runs git for real while the other programs are faked, as a fake answers every command: `.with("git *", real_git)`.
pub fn real_git(process: &Invocation) -> FakeResult {
    let output = std::process::Command::new("git")
        .args(process.arguments())
        .current_dir(process.path())
        .envs(GIT_ENV)
        .output()
        .expect("git to start");

    process::result()
        .output(output.stdout)
        .error_output(output.stderr)
        .exit_code(output.status.code().unwrap_or(1))
}

async fn git_in(dir: &Path, args: &[&str]) -> String {
    Process::new(std::iter::once("git").chain(args.iter().copied()))
        .path(dir)
        .envs(GIT_ENV)
        .run()
        .await
        .expect("git to start")
        .ensure_successful()
        .expect("git to succeed")
        .output()
        .into_owned()
}

fn create_dir(path: &Path) -> PathBuf {
    std::fs::create_dir_all(path).expect("the repository's folder");
    dunce::canonicalize(path).expect("the repository's folder")
}
