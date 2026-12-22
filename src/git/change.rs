use std::path::Path;

use laravel::time::Timestamp;

use super::SnapshotError;
use super::snapshot::{commits, git};

/// Which files a change touches and when it was last committed: enough to tell who made it, without its diff.
#[derive(Clone, Debug, PartialEq)]
pub struct Change {
    pub files: Vec<String>,
    /// When the last commit was made.
    pub committed_at: Timestamp,
}

impl Change {
    /// What `head` changed since it diverged from `base`.
    pub async fn between_branches(root: &Path, base: &str, head: &str) -> Result<Self, SnapshotError> {
        let (base_ref, head_ref) = commits(root, base, head)?;

        Self::between_commits(root, &base_ref, &head_ref).await
    }

    pub async fn between_commits(root: &Path, base_ref: &str, head_ref: &str) -> Result<Self, SnapshotError> {
        let files = git(
            root,
            &["diff", "--name-only", "-z", "--find-renames", base_ref, head_ref, "--"],
        )
        .await?;
        let committed_at = git(root, &["show", "--no-patch", "--format=%cI", head_ref, "--"]).await?;

        Ok(Self {
            files: files
                .split('\0')
                .filter(|path| !path.is_empty())
                .map(str::to_owned)
                .collect(),
            committed_at: committed_at
                .trim()
                .parse()
                .map_err(|error| SnapshotError::Unreadable(format!("the commit's date: {error}")))?,
        })
    }
}
