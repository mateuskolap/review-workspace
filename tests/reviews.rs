use laravel::testing::prelude::*;

#[laravel::test]
async fn the_reviews_page_renders(app: Application) {
    app.get("/reviews")
        .await
        .assert_ok()
        .assert_inertia()
        .component("Reviews/Index");
}
