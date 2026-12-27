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
    Json,
    extract::{Query, State},
    http::{HeaderMap, header},
    response::IntoResponse,
};
use serde::{Deserialize, Serialize};

use crate::rotation::apply_link_token;
use crate::state::AppState;
use crate::utils::{cookie_token, internal_error};

#[derive(Deserialize)]
pub struct LoginRequest {
    // Set when opening a login link. Otherwise, the token is in the cookie
    token: Option<String>,
}

#[derive(Serialize)]
struct LoginResponse {
    email: Option<String>,
    name: Option<String>,
    verified: Option<bool>,
    role: Option<i32>,
}

pub async fn handle_login(
    Query(params): Query<LoginRequest>,
    State(state): State<AppState>,
    headers: HeaderMap,
) -> impl IntoResponse {
    let token = params
        .token
        .or_else(|| cookie_token(&headers).map(str::to_owned))
        .unwrap_or_default();
    let token = match apply_link_token(&state.db, token).await {
        Ok(token) => token,
        Err(err) => return internal_error(err),
    };

    let result = match sqlx::query!(
        "SELECT email, name, verified, role FROM users WHERE token = $1",
        token
    )
    .fetch_optional(&state.db)
    .await
    {
        Ok(result) => result,
        Err(err) => return internal_error(err),
    };

    match result {
        Some(user) => {
            if !user.verified
                && let Err(err) = sqlx::query!(
                    "UPDATE users SET verified = $1 WHERE token = $2",
                    true,
                    token
                )
                .execute(&state.db)
                .await
            {
                return internal_error(err);
            }

            (
                [(
                    header::SET_COOKIE,
                    format!("token={token}; Path=/; HttpOnly; Secure; SameSite=Strict"),
                )],
                Json(LoginResponse {
                    email: Some(user.email),
                    name: Some(user.name),
                    verified: Some(user.verified),
                    role: Some(user.role),
                }),
            )
                .into_response()
        }
        None => Json(LoginResponse {
            email: None,
            name: None,
            verified: None,
            role: None,
        })
        .into_response(),
    }
}
