use laravel::testing::prelude::*;

#[laravel::test]
async fn the_repositories_page_renders(app: Application) {
    app.get("/repositories")
        .await
        .assert_ok()
        .assert_inertia()
        .component("Repositories/Index");
}
