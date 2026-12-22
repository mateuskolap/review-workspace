mod support;

use app::git::diff::{FileStatus, LineKind};
use app::git::patch::{ChangedFile, Patch, diff_of};
use laravel::testing::prelude::*;
use support::GitRepository;

/// What a change adds and removes, in order.
fn changed(files: &[ChangedFile]) -> Vec<String> {
    files
        .iter()
        .flat_map(|file| &file.diff.hunks)
        .flat_map(|hunk| &hunk.lines)
        .filter_map(|line| match line.kind {
            LineKind::Added => Some(format!("+{}", line.text)),
            LineKind::Removed => Some(format!("-{}", line.text)),
            _ => None,
        })
        .collect()
}

fn read(text: &str) -> Patch {
    Patch::read(text).expect("a patch")
}

/// Thirty lines, some of them replaced.
fn lines(replaced: &[(usize, &str)]) -> String {
    (1..=30)
        .map(|number| {
            let line = replaced.iter().find(|(at, _)| *at == number);

            line.map_or_else(|| format!("line {number}\n"), |(_, text)| format!("{text}\n"))
        })
        .collect()
}

/// A repository with the file, for patches that start from its first commit.
async fn repository() -> GitRepository {
    let git = GitRepository::new().await;
    git.commit_files("Before", &[("notes.txt", &lines(&[]))]).await;

    git
}

#[laravel::test]
async fn a_commit_tells_its_subject_and_its_date(_app: Application) {
    let git = repository().await;
    git.commit_files(
        "feat(notas): corrige a décima linha, que estava errada desde a primeira versão do arquivo",
        &[("notes.txt", &lines(&[(10, "ten")]))],
    )
    .await;

    let patch = read(&git.format_patch(1).await);

    assert_eq!(
        patch.subject.as_deref(),
        Some("feat(notas): corrige a décima linha, que estava errada desde a primeira versão do arquivo")
    );
    assert!(patch.made_at.is_some());
    assert_eq!(patch.paths(), ["notes.txt"]);
    assert_eq!(changed(&patch.changes()), ["-line 10", "+ten"]);
}

#[laravel::test]
async fn a_series_of_commits_is_one_change(_app: Application) {
    let git = repository().await;
    git.commit_files(
        "First",
        &[
            ("notes.txt", &lines(&[(10, "ten")])),
            ("new.txt", "a\nb\n"),
            ("gone.txt", "x\n"),
        ],
    )
    .await;
    std::fs::remove_file(git.root().join("gone.txt")).expect("the file");
    git.commit_files(
        "Second",
        &[
            ("notes.txt", &lines(&[(10, "TEN"), (25, "twenty-five")])),
            ("new.txt", "a\nc\n"),
        ],
    )
    .await;

    let patch = read(&git.format_patch(2).await);
    let files = patch.changes();

    assert_eq!(patch.subject.as_deref(), Some("First"));
    assert_eq!(patch.paths().len(), 2);

    let new = files.iter().find(|file| file.diff.path == "new.txt").expect("the file");
    assert_eq!(new.diff.status, FileStatus::Added);
    assert_eq!(changed(std::slice::from_ref(new)), ["+a", "+c"]);

    let notes = files
        .iter()
        .find(|file| file.diff.path == "notes.txt")
        .expect("the file");
    assert_eq!(
        changed(std::slice::from_ref(notes)),
        ["-line 10", "+TEN", "-line 25", "+twenty-five"]
    );
}

#[test]
fn a_text_without_changes_is_not_a_patch() {
    assert!(Patch::read("").is_none());
    assert!(Patch::read("Segue o patch em anexo.\n\n--\nAbraços").is_none());
}

#[laravel::test]
async fn a_new_patch_shows_only_what_it_has_of_new(_app: Application) {
    let git = repository().await;
    git.commit_files("One", &[("notes.txt", &lines(&[(5, "five"), (20, "twenty")]))])
        .await;
    let first = read(&git.format_patch(1).await);

    git.git(&["reset", "--hard", "HEAD~1"]).await;
    git.commit_files(
        "Two",
        &[
            (
                "notes.txt",
                &lines(&[(5, "five"), (20, "TWENTY"), (28, "twenty-eight")]),
            ),
            ("new.txt", "a\n"),
        ],
    )
    .await;
    let second = read(&git.format_patch(1).await);

    let mut since = changed(&second.since(&first));
    since.sort();
    assert_eq!(since, ["+TWENTY", "+a", "+twenty-eight", "-line 28", "-twenty"]);
    assert!(second.since(&second).is_empty());
}

#[laravel::test]
async fn what_a_new_patch_gave_up_shows_as_undone(_app: Application) {
    let git = repository().await;
    git.commit_files(
        "One",
        &[
            ("notes.txt", &lines(&[(5, "five"), (20, "twenty")])),
            ("new.txt", "a\n"),
        ],
    )
    .await;
    let first = read(&git.format_patch(1).await);

    git.git(&["reset", "--hard", "HEAD~1"]).await;
    git.commit_files("Two", &[("notes.txt", &lines(&[(5, "five")]))]).await;
    let second = read(&git.format_patch(1).await);

    let since = second.since(&first);
    let new = since.iter().find(|file| file.diff.path == "new.txt").expect("the file");

    assert_eq!(new.diff.status, FileStatus::Deleted);
    let mut lines = changed(&since);
    lines.sort();
    assert_eq!(lines, ["+line 20", "-a", "-twenty"]);
}

#[laravel::test]
async fn a_change_moved_to_another_base_is_not_new(_app: Application) {
    let git = repository().await;
    git.commit_files("One", &[("notes.txt", &lines(&[(20, "twenty")]))])
        .await;
    let first = read(&git.format_patch(1).await);

    // The file got lines at the top before the same change was made again, along with another one...
    git.git(&["reset", "--hard", "HEAD~1"]).await;
    git.commit_files("Base", &[("notes.txt", &format!("top\ntop\n{}", lines(&[])))])
        .await;
    git.commit_files(
        "Two",
        &[(
            "notes.txt",
            &format!("top\ntop\n{}", lines(&[(8, "eight"), (20, "twenty")])),
        )],
    )
    .await;
    let second = read(&git.format_patch(1).await);

    assert_eq!(changed(&second.since(&first)), ["-line 8", "+eight"]);
}

#[laravel::test]
async fn the_diff_of_a_patch_reads_as_the_patch(_app: Application) {
    let git = repository().await;
    git.commit_files(
        "One",
        &[("notes.txt", &lines(&[(5, "five"), (20, "twenty")])), ("é.txt", "a")],
    )
    .await;
    let patch = read(&git.format_patch(1).await);

    assert_eq!(read(&patch.diff()).diff(), patch.diff());
    assert_eq!(diff_of(&patch.changes()), patch.diff());
}
