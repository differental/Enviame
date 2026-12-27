// Enviame - Full-stack Priority Messenger with a Rust backend that respects priority settings and delivers messages.
// Copyright (C) 2025 Brian Chen (differental)
//
// This program is free software: you can redistribute it and/or modify
// it under the terms of the GNU Affero General Public License as published
// by the Free Software Foundation, version 3.
//
// This program is distributed in the hope that it will be useful,
// but WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
// GNU Affero General Public License for more details.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see <https://www.gnu.org/licenses/>.

use askama::Template;
use axum::{
    Router,
    http::{StatusCode, Uri},
    response::{Html, IntoResponse},
    routing::get,
};

use crate::routes::assets::serve_embedded_assets;

#[derive(Template)]
#[template(path = "disabled.html")]
struct DisabledPageTemplate;

async fn serve_disabled(uri: Uri) -> impl IntoResponse {
    if uri.path().starts_with("/api/") {
        return (
            StatusCode::SERVICE_UNAVAILABLE,
            "This service is unavailable.",
        )
            .into_response();
    }

    let rendered = DisabledPageTemplate.render().unwrap();
    (StatusCode::SERVICE_UNAVAILABLE, Html(rendered)).into_response()
}

/// Replaces the whole app when APP_DISABLED is set
pub fn disabled_router() -> Router {
    Router::new()
        .route("/assets/{*file}", get(serve_embedded_assets))
        .fallback(serve_disabled)
}
