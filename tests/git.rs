mod support;

use std::path::Path;

use app::git::{LocalRepository, OpenError};
use laravel::testing::prelude::*;
use support::GitRepository;

#[laravel::test]
async fn a_repository_is_opened_from_its_root(_app: Application) {
    let repository = GitRepository::new().await;
    repository.git(&["branch", "feature"]).await;

    let local = LocalRepository::open(repository.root()).unwrap();

    assert_eq!(local.root, repository.root());
    assert_eq!(local.name(), "project");
    assert_eq!(local.branches, ["feature", "main"]);
    assert_eq!(local.default_branch.as_deref(), Some("main"));
}

#[laravel::test]
async fn the_default_branch_follows_origin_head(_app: Application) {
    let origin = GitRepository::on_branch("trunk").await;
    origin.git(&["branch", "main"]).await;

    let clone = GitRepository::clone_of(&origin, "app").await;
    let local = LocalRepository::open(clone.root()).unwrap();

    assert_eq!(local.name(), "app");
    assert_eq!(local.branches, ["trunk", "origin/main", "origin/trunk"]);
    assert_eq!(local.default_branch.as_deref(), Some("trunk"));
}

#[laravel::test]
async fn origin_head_without_a_local_branch_suggests_the_remote_one(_app: Application) {
    let origin = GitRepository::on_branch("trunk").await;
    origin.git(&["branch", "main"]).await;

    let clone = GitRepository::clone_of(&origin, "app").await;
    clone.git(&["remote", "set-head", "origin", "main"]).await;

    let local = LocalRepository::open(clone.root()).unwrap();

    assert_eq!(local.default_branch.as_deref(), Some("origin/main"));
}

#[laravel::test]
async fn without_origin_head_master_is_the_fallback(_app: Application) {
    let repository = GitRepository::on_branch("master").await;
    repository.git(&["branch", "develop"]).await;

    let local = LocalRepository::open(repository.root()).unwrap();

    assert_eq!(local.default_branch.as_deref(), Some("master"));
}

#[laravel::test]
async fn no_branch_is_suggested_without_origin_head_main_or_master(_app: Application) {
    let repository = GitRepository::on_branch("develop").await;

    let local = LocalRepository::open(repository.root()).unwrap();

    assert_eq!(local.default_branch, None);
}

#[laravel::test]
async fn paths_that_are_not_a_repository_root_are_rejected(_app: Application) {
    let repository = GitRepository::new().await;
    let nested = repository.root().join("src");
    std::fs::create_dir(&nested).unwrap();
    let file = repository.root().join("README.md");
    std::fs::write(&file, "# Project").unwrap();
    let plain = tempfile::tempdir().unwrap();

    assert!(matches!(
        LocalRepository::open(Path::new("project")),
        Err(OpenError::Relative)
    ));
    assert!(matches!(
        LocalRepository::open(&repository.root().join("missing")),
        Err(OpenError::Missing)
    ));
    assert!(matches!(LocalRepository::open(&file), Err(OpenError::NotDirectory)));
    assert!(matches!(
        LocalRepository::open(plain.path()),
        Err(OpenError::NotRepository)
    ));
    assert!(matches!(
        LocalRepository::open(&nested),
        Err(OpenError::Nested(root)) if root == repository.root()
    ));
}

#[laravel::test]
async fn bare_repositories_are_rejected(_app: Application) {
    let repository = GitRepository::new().await;
    let bare = tempfile::tempdir().unwrap();
    let bare_path = bare.path().join("project.git");
    let bare_path_text = bare_path.display().to_string();
    repository.git(&["clone", "--bare", ".", &bare_path_text]).await;

    assert!(matches!(LocalRepository::open(&bare_path), Err(OpenError::Bare)));
}

#[laravel::test]
async fn the_checked_out_branch_is_the_current_one(_app: Application) {
    let repository = GitRepository::new().await;
    repository.git(&["switch", "--create", "feature"]).await;

    let local = LocalRepository::open(repository.root()).unwrap();
    assert_eq!(local.current_branch.as_deref(), Some("feature"));

    repository.git(&["switch", "--detach", "main"]).await;

    let local = LocalRepository::open(repository.root()).unwrap();
    assert_eq!(local.current_branch, None);
}
