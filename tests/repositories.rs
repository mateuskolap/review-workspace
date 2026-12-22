mod support;

use app::http::handlers::repositories;
use app::models::{Repository, RepositorySettings, Review, ReviewRound};
use laravel::model::create;
use laravel::testing::prelude::*;
use support::GitRepository;

#[laravel::test]
async fn the_repositories_page_lists_repositories_by_name(app: Application) -> laravel::Result<()> {
    Repository::factory()
        .state(|repository, _| repository.name("web"))
        .create()
        .await?;
    Repository::factory()
        .state(|repository, _| repository.name("api"))
        .create()
        .await?;

    app.get("/repositories")
        .await
        .assert_ok()
        .assert_inertia()
        .component("Repositories/Index")
        .has_count("repositories", 2)
        .equals("repositories.0.name", "api")
        .equals("repositories.1.name", "web");

    Ok(())
}

#[laravel::test]
async fn a_valid_path_registers_the_repository_and_returns_to_the_page_it_came_from(
    app: Application,
) -> laravel::Result<()> {
    let repository = GitRepository::new().await;

    app.post("/repositories")
        .from("/reviews")
        .form([
            ("path", format!("{}/", repository.path()).as_str()),
            ("name", "project"),
            ("default_branch", "main"),
        ])
        .await
        .assert_redirect_back_without_errors();

    let registered = Repository::query().first_or_fail().await?;

    assert_eq!(registered.name, "project");
    assert_eq!(registered.path, repository.path());
    assert_eq!(registered.default_branch, "main");
    assert_eq!(registered.settings, RepositorySettings::default());

    Ok(())
}

#[laravel::test]
async fn paths_that_are_not_a_git_repository_root_are_rejected(app: Application) {
    let repository = GitRepository::new().await;
    std::fs::create_dir(repository.root().join("src")).unwrap();
    let plain = tempfile::tempdir().unwrap();

    let cases = [
        (String::new(), "Informe o caminho"),
        ("project".to_owned(), "precisa ser absoluto"),
        (format!("{}/missing", repository.path()), "não existe"),
        (plain.path().display().to_string(), "não é um repositório git"),
        (format!("{}/src", repository.path()), "fica dentro do repositório"),
    ];

    for (path, message) in cases {
        app.post("/repositories")
            .from("/repositories")
            .form([("path", path.as_str()), ("name", "project"), ("default_branch", "main")])
            .await
            .assert_redirect_back_with_errors(&["path"])
            .assert_invalid_messages(&[("path", message)]);
    }

    app.assert_database_empty("repositories").await;
}

#[laravel::test]
async fn a_path_is_registered_only_once(app: Application) -> laravel::Result<()> {
    let repository = GitRepository::new().await;
    create!(Repository {
        name: "project",
        path: repository.path(),
        default_branch: "main",
    })
    .await?;

    app.post("/repositories")
        .from("/repositories")
        .form([
            ("path", format!("{}/", repository.path()).as_str()),
            ("name", "again"),
            ("default_branch", "main"),
        ])
        .await
        .assert_redirect_back_with_errors(&["path"])
        .assert_invalid_messages(&[("path", "já está cadastrado")]);

    app.assert_database_count("repositories", 1).await;

    Ok(())
}

#[laravel::test]
async fn the_default_branch_must_exist_in_the_repository(app: Application) {
    let repository = GitRepository::new().await;

    app.post("/repositories")
        .from("/repositories")
        .form([
            ("path", repository.path().as_str()),
            ("name", "project"),
            ("default_branch", "develop"),
        ])
        .await
        .assert_redirect_back_with_errors(&["default_branch"])
        .assert_invalid_messages(&[("default_branch", "não existe neste repositório")]);

    app.assert_database_empty("repositories").await;
}

#[laravel::test]
async fn a_name_and_a_default_branch_are_required(app: Application) {
    let repository = GitRepository::new().await;

    app.post("/repositories")
        .from("/repositories")
        .form([
            ("path", repository.path().as_str()),
            ("name", ""),
            ("default_branch", ""),
        ])
        .await
        .assert_redirect_back_with_errors(&["name", "default_branch"])
        .assert_invalid_messages(&[
            ("name", "Informe um nome"),
            ("default_branch", "Escolha a branch padrão"),
        ]);
}

#[laravel::test]
async fn a_repository_can_be_renamed_and_keep_its_path(app: Application) -> laravel::Result<()> {
    let repository = GitRepository::new().await;
    repository.git(&["branch", "develop"]).await;
    let registered = create!(Repository {
        name: "project",
        path: repository.path(),
        default_branch: "main",
    })
    .await?;

    app.put(format!("/repositories/{}", registered.id))
        .from("/repositories")
        .form([
            ("path", repository.path().as_str()),
            ("name", "Projeto"),
            ("default_branch", "develop"),
        ])
        .await
        .assert_redirect_back_without_errors();

    let updated = Repository::find_or_fail(registered.id).await?;

    assert_eq!(updated.name, "Projeto");
    assert_eq!(updated.path, repository.path());
    assert_eq!(updated.default_branch, "develop");

    Ok(())
}

#[laravel::test]
async fn a_moved_repository_can_point_at_its_new_path(app: Application) -> laravel::Result<()> {
    let moved = GitRepository::new().await;
    let registered = Repository::factory().create().await?;

    app.put(format!("/repositories/{}", registered.id))
        .from("/repositories")
        .form([
            ("path", moved.path().as_str()),
            ("name", registered.name.as_str()),
            ("default_branch", "main"),
        ])
        .await
        .assert_redirect_back_without_errors();

    assert_eq!(Repository::find_or_fail(registered.id).await?.path, moved.path());

    Ok(())
}

#[laravel::test]
async fn a_repository_has_its_own_limits_for_a_large_round(app: Application) -> laravel::Result<()> {
    let git = GitRepository::new().await;
    let registered = create!(Repository {
        name: "project",
        path: git.path(),
        default_branch: "main",
    })
    .await?;
    let save = |settings: Option<serde_json::Value>| {
        let mut form = json!({ "path": git.path(), "name": "project", "default_branch": "main" });

        if let Some(settings) = settings {
            form["settings"] = settings;
        }

        app.put(format!("/repositories/{}", registered.id))
            .from("/repositories")
            .json(form)
    };
    let settings = async || Ok::<_, laravel::Error>(Repository::find_or_fail(registered.id).await?.settings);

    assert_eq!(settings().await?, RepositorySettings::default());

    let limits = RepositorySettings {
        max_steps: 15,
        max_minutes: 25,
    };

    save(Some(json!(limits))).await;
    assert_eq!(settings().await?, limits);

    // A form without them leaves them alone...
    save(None).await;
    assert_eq!(settings().await?, limits);

    save(Some(json!({ "max_steps": 0, "max_minutes": 5000 })))
        .await
        .assert_invalid(&["settings.max_steps", "settings.max_minutes"]);
    assert_eq!(settings().await?, limits);

    Ok(())
}

#[laravel::test]
async fn a_repository_cannot_take_another_ones_path(app: Application) -> laravel::Result<()> {
    let repository = GitRepository::new().await;
    create!(Repository {
        name: "project",
        path: repository.path(),
        default_branch: "main",
    })
    .await?;
    let other = Repository::factory().create().await?;

    app.put(format!("/repositories/{}", other.id))
        .from("/repositories")
        .form([
            ("path", repository.path().as_str()),
            ("name", other.name.as_str()),
            ("default_branch", "main"),
        ])
        .await
        .assert_redirect_back_with_errors(&["path"]);

    assert_eq!(Repository::find_or_fail(other.id).await?.path, other.path);

    Ok(())
}

#[laravel::test]
async fn removing_a_repository_leaves_its_folder_untouched(app: Application) -> laravel::Result<()> {
    let repository = GitRepository::new().await;
    let registered = create!(Repository {
        name: "project",
        path: repository.path(),
        default_branch: "main",
    })
    .await?;

    app.delete(format!("/repositories/{}", registered.id))
        .await
        .assert_redirect_to_route(repositories::index, ());

    app.assert_model_missing(&registered).await;
    assert!(repository.root().join(".git").is_dir());

    Ok(())
}

#[laravel::test]
async fn removing_a_repository_removes_its_reviews(app: Application) -> laravel::Result<()> {
    let round = ReviewRound::factory().create().await?;
    let review = Review::find_or_fail(round.review_id).await?;
    let kept = ReviewRound::factory().create().await?;

    app.delete(format!("/repositories/{}", review.repository_id))
        .await
        .assert_redirect_to_route(repositories::index, ());

    app.assert_model_missing(&review).await;
    app.assert_model_missing(&round).await;
    app.assert_model_exists(&kept).await;

    Ok(())
}

#[laravel::test]
async fn the_repositories_page_counts_each_repositorys_reviews(app: Application) -> laravel::Result<()> {
    let api = Repository::factory()
        .state(|repository, _| repository.name("api"))
        .create()
        .await?;
    Repository::factory()
        .state(|repository, _| repository.name("web"))
        .create()
        .await?;
    Review::factory()
        .count(2)
        .for_(Review::repository, &api)
        .create()
        .await?;

    app.get("/repositories")
        .await
        .assert_inertia()
        .equals("repositories.0.reviews_count", 2)
        .equals("repositories.1.reviews_count", 0);

    Ok(())
}
