use laravel::testing::prelude::*;

#[laravel::test]
async fn the_dashboard_renders_as_the_home_page(app: Application) {
    app.get("/")
        .await
        .assert_ok()
        .assert_inertia()
        .component("Dashboard")
        .has("name");
}
