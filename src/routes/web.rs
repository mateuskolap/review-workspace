use laravel::prelude::*;

use crate::http::handlers::{dashboard, repositories, reviews};

pub fn routes(route: &mut Router) {
    route.get("/", dashboard::show);
    route.get("/repositories", repositories::index);
    route.get("/reviews", reviews::index);

    route.fallback(async || laravel::abort(404));
}
