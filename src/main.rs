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

use axum::{
    Router, middleware,
    routing::{get, post},
};
use axum_csrf::{CsrfConfig, CsrfLayer};
use sqlx::PgPool;
use std::{env, net::SocketAddr, sync::Arc};
use tokio::{net::TcpListener, sync::RwLock};

mod routes;
use routes::{
    apply::handle_apply,
    assets::serve_embedded_assets,
    calendar::handle_calendar_status_query,
    disabled::disabled_router,
    form::handle_form_submission,
    login::handle_login,
    message::handle_message_query,
    pages::{serve_about_page, serve_apply_form, serve_index, serve_resend_link_form},
    resend_link::handle_resend_link,
    version::handle_version,
};

mod workers;
use workers::{calendar::calendar_worker, email::email_worker};

mod constants;
use constants::APP_DISABLED;

mod headers;
use headers::security_headers;

mod rotation;

mod utils;

mod state;
use state::{AppState, CalendarCache};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    dotenvy::dotenv().ok();

    let port: u16 = env::var("APP_PORT")
        .expect("APP_PORT must be set")
        .parse()
        .expect("APP_PORT must be a valid number");

    // No database connection or workers in this case
    if *APP_DISABLED {
        return serve(disabled_router(), port).await;
    }

    let database_url = env::var("DATABASE_URL").expect("DATABASE_URL must be set");
    let db_pool = PgPool::connect(&database_url).await?;

    let initial_cache = Arc::new(RwLock::new(CalendarCache::unknown()));

    let state = AppState {
        db: db_pool,
        status: initial_cache,
    };

    let csrf_config = CsrfConfig::default().with_secure(true);

    let state_clone = state.clone();
    tokio::spawn(async move {
        email_worker(state_clone).await;
    });
    let state_clone = state.clone();
    tokio::spawn(async move {
        calendar_worker(state_clone).await;
    });

    let app = Router::new()
        .route("/", get(serve_index))
        .route("/apply", get(serve_apply_form))
        .route("/about", get(serve_about_page))
        .route("/resendlink", get(serve_resend_link_form))
        .route("/api/login", get(handle_login))
        .route("/api/submit", post(handle_form_submission))
        .route("/api/apply", post(handle_apply))
        .route("/api/resendlink", post(handle_resend_link))
        .route("/api/version", get(handle_version))
        .route("/api/message", get(handle_message_query))
        .route("/api/calendar", get(handle_calendar_status_query))
        .route("/assets/{*file}", get(serve_embedded_assets))
        .layer(CsrfLayer::new(csrf_config))
        .layer(middleware::from_fn(security_headers))
        .with_state(state);

    serve(app, port).await
}

async fn serve(app: Router, port: u16) -> anyhow::Result<()> {
    let addr = SocketAddr::from(([0, 0, 0, 0], port));
    println!("Server running on {addr}");

    let listener = TcpListener::bind(addr).await.unwrap();
    axum::serve(
        listener,
        app.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .await
    .unwrap();

    Ok(())
}
