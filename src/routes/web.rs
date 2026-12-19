use laravel::prelude::*;
use laravel::routing::resource;

use crate::http::handlers::{dashboard, repositories, repository_inspection, reviews};

pub fn routes(route: &mut Router) {
    route.get("/", dashboard::show);
    resource!(repositories);
    route.get("/repository-inspection", repository_inspection::show);
    route.get("/reviews", reviews::index);

    route.fallback(async || laravel::abort(404));
}
