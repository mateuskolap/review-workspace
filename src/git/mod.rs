//! Read-only access to the local git repositories the panel reviews.

mod change;
mod commits;
pub mod diff;
pub mod patch;
mod snapshot;

use std::io;
use std::path::{Path, PathBuf};

use gix::refs::TargetRef;

pub use change::Change;
pub use commits::{CommitFiles, CommitFilesError};
pub use snapshot::{Snapshot, SnapshotError, new_tip, uncommitted_files};

/// What the panel needs to know about a repository on disk to register it.
#[derive(Debug)]
pub struct LocalRepository {
    /// The canonical path of the working tree's root.
    pub root: PathBuf,
    /// Local branches first, then remote-tracking branches (`origin/main`), each sorted by name.
    pub branches: Vec<String>,
    /// The branch the repository most likely merges into, when one can be detected.
    pub default_branch: Option<String>,
    /// The local branch checked out in the working tree, unless `HEAD` is detached.
    pub current_branch: Option<String>,
}

#[derive(Debug, thiserror::Error)]
pub enum OpenError {
    #[error("the path is not absolute")]
    Relative,
    #[error("the path does not exist")]
    Missing,
    #[error("the path is not a directory")]
    NotDirectory,
    #[error("the path is not inside a git repository")]
    NotRepository,
    #[error("the path is inside the repository at {}", .0.display())]
    Nested(PathBuf),
    #[error("the repository has no working tree")]
    Bare,
    #[error("the repository could not be read: {0}")]
    Unreadable(String),
}

impl LocalRepository {
    /// Opens the repository whose working tree root is `path`.
    pub fn open(path: &Path) -> Result<Self, OpenError> {
        if !path.is_absolute() {
            return Err(OpenError::Relative);
        }

        let path = dunce::canonicalize(path).map_err(|error| match error.kind() {
            io::ErrorKind::NotFound => OpenError::Missing,
            _ => OpenError::Unreadable(error.to_string()),
        })?;

        if !path.is_dir() {
            return Err(OpenError::NotDirectory);
        }

        let repository = gix::discover(&path).map_err(|_| OpenError::NotRepository)?;
        let root = dunce::canonicalize(repository.workdir().ok_or(OpenError::Bare)?).map_err(unreadable)?;

        if root != path {
            return Err(OpenError::Nested(root));
        }

        let branches = branches(&repository)?;
        let default_branch = default_branch(&repository, &branches);
        let current_branch = repository
            .head_name()
            .ok()
            .flatten()
            .map(|name| name.shorten().to_string());

        Ok(Self {
            root,
            branches,
            default_branch,
            current_branch,
        })
    }

    /// The name of the repository's folder, the suggested name for it in the panel.
    pub fn name(&self) -> String {
        self.root
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default()
    }

    pub fn has_branch(&self, name: &str) -> bool {
        self.branches.iter().any(|branch| branch == name)
    }
}

/// The folders the repository is checked out in: `root` and its other worktrees.
pub fn checkouts(root: &Path) -> Vec<PathBuf> {
    let mut folders = vec![root.to_owned()];

    if let Ok(repository) = gix::open(root) {
        let worktrees = repository.worktrees().unwrap_or_default();

        folders.extend(
            worktrees
                .iter()
                .filter_map(|worktree| worktree.base().ok())
                // Git records the folder its own way, with `/` even on Windows. One that is gone stays as recorded...
                .map(|folder| dunce::canonicalize(&folder).unwrap_or(folder)),
        );
    }

    folders
}

/// The folder `branch` is checked out in: `root`, or one of its worktrees.
pub fn checkout_of(root: &Path, branch: &str) -> Option<PathBuf> {
    checkouts(root)
        .into_iter()
        .find(|folder| current_branch(folder).as_deref() == Some(branch))
}

/// The local branch checked out in the folder, unless its `HEAD` is detached.
pub fn current_branch(folder: &Path) -> Option<String> {
    let head = gix::open(folder).ok()?.head_name().ok()??;

    Some(head.shorten().to_string())
}

/// The name a branch has when checked out: `origin/feature` is worked on as `feature`.
pub fn checkout_name(root: &Path, branch: &str) -> String {
    let Ok(repository) = gix::open(root) else {
        return branch.to_owned();
    };

    if let Ok(Some(_)) = repository.try_find_reference(format!("refs/heads/{branch}").as_str()) {
        return branch.to_owned();
    }

    repository
        .remote_names()
        .iter()
        .find_map(|remote| branch.strip_prefix(&format!("{remote}/")))
        .unwrap_or(branch)
        .to_owned()
}

fn branches(repository: &gix::Repository) -> Result<Vec<String>, OpenError> {
    let references = repository.references().map_err(unreadable)?;
    let mut local = names(references.local_branches().map_err(unreadable)?);
    let mut remote = names(references.remote_branches().map_err(unreadable)?);

    local.sort();
    remote.sort();
    local.append(&mut remote);

    Ok(local)
}

/// Names of the branches that point at a commit, leaving out symbolic refs such as `origin/HEAD`.
fn names(references: gix::reference::iter::Iter<'_, '_>) -> Vec<String> {
    references
        .filter_map(Result::ok)
        .filter(|reference| matches!(reference.target(), TargetRef::Object(_)))
        .map(|reference| reference.name().shorten().to_string())
        .collect()
}

/// Follows `origin/HEAD`, preferring the local copy of the branch it names, then falls back to `main` or `master`.
fn default_branch(repository: &gix::Repository, branches: &[String]) -> Option<String> {
    let exists = |name: &str| branches.iter().any(|branch| branch == name);

    let remote_head = repository
        .try_find_reference("refs/remotes/origin/HEAD")
        .ok()
        .flatten()
        .and_then(|reference| match reference.target() {
            TargetRef::Symbolic(name) => Some(name.shorten().to_string()),
            TargetRef::Object(_) => None,
        });

    if let Some(remote) = remote_head {
        let local = remote.strip_prefix("origin/").unwrap_or(&remote);

        if exists(local) {
            return Some(local.to_owned());
        }

        if exists(&remote) {
            return Some(remote);
        }
    }

    ["main", "master"]
        .into_iter()
        .find(|name| exists(name))
        .map(str::to_owned)
}

fn unreadable(error: impl std::error::Error) -> OpenError {
    OpenError::Unreadable(error.to_string())
}
