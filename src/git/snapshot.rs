use std::path::Path;

use laravel::process::Process;

/// An immutable copy of a change between two branches, read from commits only.
#[derive(Debug)]
pub struct Snapshot {
    /// The commit where the source branch diverged from the base branch (their merge base).
    pub base_ref: String,
    /// The commit at the tip of the source branch.
    pub head_ref: String,
    /// The unified diff from `base_ref` to `head_ref`, as `git diff` writes it.
    pub diff: String,
    /// Files with uncommitted changes in the working tree, untracked ones included, which the diff leaves out.
    pub uncommitted_files: Vec<String>,
}

#[derive(Debug, thiserror::Error)]
pub enum SnapshotError {
    #[error("the branch {0} does not exist")]
    UnknownBranch(String),
    #[error("the branches share no history")]
    Unrelated,
    #[error("the source branch changes nothing since it diverged from the base branch")]
    Empty,
    #[error("the repository could not be read: {0}")]
    Unreadable(String),
}

impl Snapshot {
    /// Snapshots what `head` changed since it diverged from `base`, like a pull request of `head` into `base`.
    pub async fn take(root: &Path, base: &str, head: &str) -> Result<Self, SnapshotError> {
        let (base_ref, head_ref) = commits(root, base, head)?;

        if base_ref == head_ref {
            return Err(SnapshotError::Empty);
        }

        let diff = diff(root, &base_ref, &head_ref).await?;

        if diff.trim().is_empty() {
            return Err(SnapshotError::Empty);
        }

        Ok(Self {
            base_ref,
            head_ref,
            diff,
            uncommitted_files: uncommitted_files(root).await?,
        })
    }
}

/// The merge base of the two branches and the tip of `head`.
pub(super) fn commits(root: &Path, base: &str, head: &str) -> Result<(String, String), SnapshotError> {
    let repository = gix::open(root).map_err(unreadable)?;
    let base = tip(&repository, base)?;
    let head = tip(&repository, head)?;

    let merge_base = repository
        .merge_base(base, head)
        .map_err(unreadable)?
        .ok_or(SnapshotError::Unrelated)?;

    Ok((merge_base.to_string(), head.to_string()))
}

/// The commit a branch points at, local branches first and then remote-tracking ones (`origin/main`).
fn tip(repository: &gix::Repository, branch: &str) -> Result<gix::ObjectId, SnapshotError> {
    let mut reference = ["refs/heads/", "refs/remotes/"]
        .into_iter()
        .find_map(|prefix| {
            repository
                .try_find_reference(format!("{prefix}{branch}").as_str())
                .ok()
                .flatten()
        })
        .ok_or_else(|| SnapshotError::UnknownBranch(branch.to_owned()))?;

    reference.peel_to_id().map(|id| id.detach()).map_err(unreadable)
}

async fn diff(root: &Path, base_ref: &str, head_ref: &str) -> Result<String, SnapshotError> {
    // Every option the user's git config could change is pinned, so the stored diff has one known format...
    git(
        root,
        &[
            "diff",
            "--no-color",
            "--no-ext-diff",
            "--no-textconv",
            "--find-renames",
            "--histogram",
            "--unified=3",
            "--src-prefix=a/",
            "--dst-prefix=b/",
            base_ref,
            head_ref,
            "--",
        ],
    )
    .await
}

/// The files with uncommitted changes in the folder, untracked ones included.
pub async fn uncommitted_files(root: &Path) -> Result<Vec<String>, SnapshotError> {
    let status = git(
        root,
        &[
            "status",
            "--porcelain=v1",
            "-z",
            "--untracked-files=all",
            "--no-renames",
        ],
    )
    .await?;

    // Each entry is "XY path", with two status letters and a space before the path...
    let mut files: Vec<String> = status
        .split('\0')
        .filter_map(|entry| entry.get(3..))
        .filter(|path| !path.is_empty())
        .map(str::to_owned)
        .collect();

    files.sort();

    Ok(files)
}

/// Runs a read-only git command at the repository's root, without taking the index lock `git status` may take.
pub(super) async fn git(root: &Path, args: &[&str]) -> Result<String, SnapshotError> {
    let command = ["git", "--no-optional-locks", "-c", "core.quotePath=false"]
        .into_iter()
        .chain(args.iter().copied());

    let result = Process::new(command)
        .path(root)
        .run()
        .await
        .and_then(|result| Ok(result.ensure_successful()?))
        .map_err(|error| SnapshotError::Unreadable(error.to_string()))?;

    Ok(result.output().into_owned())
}

fn unreadable(error: impl std::error::Error) -> SnapshotError {
    SnapshotError::Unreadable(error.to_string())
}
