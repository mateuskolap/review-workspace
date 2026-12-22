use std::path::Path;

use gix::object::Kind;

use super::snapshot::tip;

/// Reads files as they are in the two commits of a snapshot, without touching the working tree.
pub struct CommitFiles {
    repository: gix::Repository,
    base: gix::ObjectId,
    head: gix::ObjectId,
}

#[derive(Debug, thiserror::Error)]
#[error("the repository could not be read: {0}")]
pub struct CommitFilesError(String);

impl CommitFiles {
    pub fn open(root: &Path, base_ref: &str, head_ref: &str) -> Result<Self, CommitFilesError> {
        let repository = gix::open(root).map_err(unreadable)?;
        let base = gix::ObjectId::from_hex(base_ref.as_bytes()).map_err(unreadable)?;
        let head = gix::ObjectId::from_hex(head_ref.as_bytes()).map_err(unreadable)?;

        Ok(Self { repository, base, head })
    }

    /// The files at the last commit of a branch, with nothing to compare them with.
    pub fn at_tip(root: &Path, branch: &str) -> Result<Self, CommitFilesError> {
        let repository = gix::open(root).map_err(unreadable)?;
        let tip = tip(&repository, branch).map_err(unreadable)?;

        Ok(Self {
            repository,
            base: tip,
            head: tip,
        })
    }

    /// The id of the head commit.
    pub fn head(&self) -> String {
        self.head.to_string()
    }

    /// The file as it was at the base commit, when it existed there and is text.
    pub fn at_base(&self, path: &str) -> Option<String> {
        self.read(self.base, path)
    }

    /// The file as it is at the head commit, when it exists there and is text.
    pub fn at_head(&self, path: &str) -> Option<String> {
        self.read(self.head, path)
    }

    /// The path of every file at the head commit.
    pub fn paths_at_head(&self) -> Vec<String> {
        let Some(tree) = self
            .repository
            .find_commit(self.head)
            .ok()
            .and_then(|commit| commit.tree().ok())
        else {
            return Vec::new();
        };

        let Ok(entries) = tree.traverse().breadthfirst.files() else {
            return Vec::new();
        };

        entries
            .into_iter()
            .filter(|entry| entry.mode.is_blob())
            .map(|entry| entry.filepath.to_string())
            .collect()
    }

    fn read(&self, commit: gix::ObjectId, path: &str) -> Option<String> {
        let tree = self.repository.find_commit(commit).ok()?.tree().ok()?;
        let entry = tree.lookup_entry_by_path(path).ok()??;
        let object = entry.object().ok()?;

        if object.kind != Kind::Blob {
            return None;
        }

        String::from_utf8(object.detach().data).ok()
    }
}

fn unreadable(error: impl std::error::Error) -> CommitFilesError {
    CommitFilesError(error.to_string())
}
