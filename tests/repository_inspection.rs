mod support;

use app::models::Repository;
use laravel::model::create;
use laravel::testing::prelude::*;
use support::GitRepository;

#[laravel::test]
async fn inspecting_a_path_suggests_a_name_and_a_default_branch(app: Application) {
    let origin = GitRepository::on_branch("trunk").await;
    let clone = GitRepository::clone_of(&origin, "app").await;

    app.get(format!("/repository-inspection?path={}/", clone.path()))
        .header("accept", "application/json")
        .await
        .assert_ok()
        .assert_json(json!({
            "path": clone.path(),
            "name": "app",
            "default_branch": "trunk",
            "branches": ["trunk", "origin/trunk"],
        }));
}

#[laravel::test]
async fn inspecting_an_invalid_path_explains_why(app: Application) {
    let plain = tempfile::tempdir().unwrap();

    app.get(format!("/repository-inspection?path={}", plain.path().display()))
        .header("accept", "application/json")
        .await
        .assert_unprocessable()
        .assert_invalid_messages(&[("path", "não é um repositório git")]);
}

#[laravel::test]
async fn inspecting_a_registered_path_reports_the_duplicate(app: Application) -> laravel::Result<()> {
    let repository = GitRepository::new().await;
    let registered = create!(Repository {
        name: "project",
        path: repository.path(),
        default_branch: "main",
    })
    .await?;

    app.get(format!("/repository-inspection?path={}", repository.path()))
        .header("accept", "application/json")
        .await
        .assert_unprocessable()
        .assert_invalid_messages(&[("path", "já está cadastrado")]);

    app.get(format!(
        "/repository-inspection?path={}&repository={}",
        repository.path(),
        registered.id
    ))
    .header("accept", "application/json")
    .await
    .assert_ok()
    .assert_json(json!({ "name": "project" }));

    Ok(())
}
