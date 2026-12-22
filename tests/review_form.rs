mod support;

use app::models::Repository;
use laravel::model::create;
use laravel::testing::prelude::*;
use support::GitRepository;

async fn register(git: &GitRepository, name: &str) -> Repository {
    create!(Repository {
        name,
        path: git.path(),
        default_branch: "main",
    })
    .await
    .unwrap()
}

#[laravel::test]
async fn the_form_offers_the_branches_of_the_chosen_repository(app: Application) {
    let git = GitRepository::new().await;
    git.git(&["switch", "--create", "feature"]).await;
    let repository = register(&git, "project").await;
    let other = GitRepository::new().await;
    other.git(&["switch", "--create", "work"]).await;
    let first_by_name = register(&other, "another").await;

    app.get("/review-form").await.assert_ok().assert_json(json!({
        "repositories": [{ "id": first_by_name.id }, { "id": repository.id }],
        "repository_id": first_by_name.id,
        "branches": ["main", "work"],
        "current_branch": "work",
        "readable": true,
        "models": [{ "id": "sonnet" }],
    }));

    app.get(format!("/review-form?repository={}", repository.id))
        .await
        .assert_ok()
        .assert_json(json!({
            "repository_id": repository.id,
            "branches": ["feature", "main"],
            "current_branch": "feature",
        }));
}

#[laravel::test]
async fn the_form_flags_a_repository_it_cannot_read(app: Application) -> laravel::Result<()> {
    let repository = Repository::factory().create().await?;

    app.get("/review-form").await.assert_ok().assert_json(json!({
        "repository_id": repository.id,
        "branches": [],
        "current_branch": null,
        "readable": false,
    }));

    Ok(())
}

#[laravel::test]
async fn the_form_opens_without_repositories(app: Application) {
    app.get("/review-form").await.assert_ok().assert_json(json!({
        "repositories": [],
        "repository_id": null,
        "readable": true,
    }));
}
