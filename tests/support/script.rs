//! Builds a change in a temporary repository and reads the review script the analysis makes of it.

use app::analysis::{StepDraft, analyze};
use app::git::{CommitFiles, Snapshot};

use super::GitRepository;

/// Commits `before` on `main` and `after` on `feature`, then analyzes the change between them.
pub async fn change(before: &[(&str, &str)], after: &[(&str, &str)]) -> Vec<StepDraft> {
    let git = GitRepository::new().await;
    git.commit_files("Before", before).await;
    git.git(&["switch", "--create", "feature"]).await;
    git.commit_files("After", after).await;

    let snapshot = Snapshot::take(git.root(), "main", "feature").await.expect("a snapshot");
    let files = CommitFiles::open(git.root(), &snapshot.base_ref, &snapshot.head_ref).expect("the commits");

    analyze(&snapshot.diff, &files)
}

/// A change where every file is new, so every symbol in it is a changed symbol.
pub async fn added(files: &[(&str, &str)]) -> Vec<StepDraft> {
    change(&[("README.md", "# Project\n")], files).await
}

/// The script as the names of its steps, or the file of the ones without a symbol.
pub fn names(steps: &[StepDraft]) -> Vec<&str> {
    steps
        .iter()
        .map(|step| step.symbol_name.as_deref().unwrap_or(&step.file_path))
        .collect()
}

pub fn step<'a>(steps: &'a [StepDraft], name: &str) -> &'a StepDraft {
    &steps[index_of(steps, name)]
}

pub fn index_of(steps: &[StepDraft], name: &str) -> usize {
    steps
        .iter()
        .position(|step| step.symbol_name.as_deref() == Some(name))
        .unwrap_or_else(|| panic!("a step for {name} in {:?}", names(steps)))
}

/// The names of the steps the step called `name` depends on.
pub fn depends_on<'a>(steps: &'a [StepDraft], name: &str) -> Vec<&'a str> {
    steps[index_of(steps, name)]
        .depends_on
        .iter()
        .map(|&used| names(steps)[used])
        .collect()
}

/// The name of the step a test step comes right after.
pub fn tested_by<'a>(steps: &'a [StepDraft], name: &str) -> Option<&'a str> {
    steps[index_of(steps, name)].tests.map(|tested| names(steps)[tested])
}
