use laravel::http::middleware::LimitBody;
use laravel::prelude::*;
use laravel::routing::{Action, resource};

use crate::http::handlers::{diagnostics, folder_picker, repositories, repository_inspection, review_form, reviews};

/// How large a request with a patch may be. A form escapes much of it, so the patch itself fits in less.
const PATCH_LIMIT: usize = 20;

pub fn routes(route: &mut Router) {
    route.get("/", repositories::index);
    // Registering and editing happen in a dialog over the page, so the resource has no form pages.
    resource!(repositories).except([Action::Index, Action::Create, Action::Edit]);
    // Both lists used to have a page of their own...
    route.get("/repositories", async || redirect!(repositories::index));
    route.get("/reviews", async || redirect!(repositories::index));
    route.get("/repository-inspection", repository_inspection::show);
    route.post("/folder-picker", folder_picker::store);
    route.get("/diagnostics", diagnostics::show);
    route.post("/diagnostics/test-run", diagnostics::test_run::store);
    // The new review form is a dialog too, and reads what it offers from here as it opens.
    route.get("/review-form", review_form::show);
    route.get("/review-form/sessions", review_form::sessions::index);
    route
        .post("/review-form/patch", review_form::patch::store)
        .middleware(LimitBody::megabytes(PATCH_LIMIT));
    resource!(reviews::{show, destroy});
    resource!(reviews::{store}).middleware(LimitBody::megabytes(PATCH_LIMIT));

    resource!(reviews::events::{index});
    resource!(reviews::messages::{store});
    resource!(reviews::conventions::{index});
    resource!(reviews::adherence::{store}).single();
    resource!(reviews::batch::{show, store}).single();
    resource!(reviews::commit_request::{store}).single();
    resource!(reviews::closure::{store}).single();
    resource!(reviews::rounds::{store}).middleware(LimitBody::megabytes(PATCH_LIMIT));
    resource!(reviews::evaluation::{store}).single();
    resource!(reviews::split::{update}).single();
    resource!(reviews::part_titles::{store}).single();
    resource!(reviews::change_requests::{update});

    resource!(reviews::steps::{show});
    resource!(reviews::steps::explanation::{store}).single();
    resource!(reviews::steps::messages::{store});
    resource!(reviews::steps::decision::{update}).single();
    resource!(reviews::steps::time::{update}).single();

    route.fallback(async || laravel::abort(404));
}
