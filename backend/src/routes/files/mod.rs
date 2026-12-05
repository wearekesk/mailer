//! Authenticated file endpoints under `/files` (HTML previews, CSV exports,
//! attachment downloads). Each submodule mounts its own routes.

pub mod sending;

use poem::Route;

pub fn routes() -> Route {
    sending::mount(Route::new())
}
