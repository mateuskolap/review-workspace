use laravel::prelude::*;
use laravel::routing::{Action, resource};

use crate::http::handlers::{dashboard, folder_picker, repositories, repository_inspection, reviews};

pub fn routes(route: &mut Router) {
    route.get("/", dashboard::show);
    // Registering and editing happen in a dialog over the page, so the resource has no form pages.
    resource!(repositories).except([Action::Create, Action::Edit]);
    route.get("/repository-inspection", repository_inspection::show);
    route.post("/folder-picker", folder_picker::store);
    resource!(reviews::{index, create, store, show});

    resource!(reviews::steps::{show});
    resource!(reviews::steps::decision::{update}).single();
    resource!(reviews::steps::time::{update}).single();

    route.fallback(async || laravel::abort(404));
}
