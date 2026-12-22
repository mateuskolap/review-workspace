use laravel::prelude::*;
use laravel::routing::{Action, resource};

use crate::http::handlers::{dashboard, diagnostics, folder_picker, repositories, repository_inspection, reviews};

pub fn routes(route: &mut Router) {
    route.get("/", dashboard::show);
    // Registering and editing happen in a dialog over the page, so the resource has no form pages.
    resource!(repositories).except([Action::Create, Action::Edit]);
    route.get("/repository-inspection", repository_inspection::show);
    route.post("/folder-picker", folder_picker::store);
    route.get("/diagnostics", diagnostics::show);
    route.post("/diagnostics/test-run", diagnostics::test_run::store);
    resource!(reviews::{index, create, store, show});

    resource!(reviews::events::{index});
    resource!(reviews::messages::{store});

    resource!(reviews::steps::{show});
    resource!(reviews::steps::explanation::{store}).single();
    resource!(reviews::steps::messages::{store});
    resource!(reviews::steps::decision::{update}).single();
    resource!(reviews::steps::time::{update}).single();

    route.fallback(async || laravel::abort(404));
}
