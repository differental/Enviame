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
    extract::{ConnectInfo, State},
    http::{HeaderMap, StatusCode},
    response::IntoResponse,
};
use axum_csrf::CsrfToken;
use serde::{Deserialize, Serialize};
use std::net::SocketAddr;

use crate::constants::{ALLOW_MODIFY_DB, MID_HASH_KEY};
use crate::state::AppState;
use crate::utils::{generate_hash, internal_error, is_valid_message};

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum MessagePriority {
    Standard,
    Urgent,
    Immediate,
}

impl std::fmt::Display for MessagePriority {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            MessagePriority::Standard => write!(f, "standard"),
            MessagePriority::Urgent => write!(f, "urgent"),
            MessagePriority::Immediate => write!(f, "immediate"),
        }
    }
}

#[derive(Deserialize)]
pub struct FormData {
    csrf_token: String,
    token: Option<String>,
    message: String,
    priority: MessagePriority,
}

#[derive(Serialize)]
struct SubmissionResponse {
    mid: i32,
    mid_hash: String,
}

pub async fn handle_form_submission(
    State(state): State<AppState>,
    token: CsrfToken,
    headers: HeaderMap,
    ConnectInfo(remote_addr): ConnectInfo<SocketAddr>,
    Json(payload): Json<FormData>,
) -> impl IntoResponse {
    // If not prod or beta, do not modify database. See constants
    if !*ALLOW_MODIFY_DB {
        return (
            StatusCode::IM_A_TEAPOT,
            "Form submission ignored. This is not a production build.",
        )
            .into_response();
    }

    // Validate csrf token
    if token.verify(&payload.csrf_token).is_err() {
        return (StatusCode::BAD_REQUEST, "CSRF token invalid.").into_response();
    }

    if !is_valid_message(payload.message.trim()) {
        return (
            StatusCode::BAD_REQUEST,
            "Messages must have between 1 and 5000 characters.",
        )
            .into_response();
    }

    let user = match payload.token {
        Some(ref token) => match sqlx::query!(
            "SELECT uid, name, email, verified, role FROM users WHERE token = $1",
            token
        )
        .fetch_optional(&state.db)
        .await
        {
            Ok(user) => user,
            Err(err) => return internal_error(err),
        },
        None => None,
    };

    // Disallow guests (temporarily)
    let Some(user) = user else {
        return (
            StatusCode::FORBIDDEN,
            "Guests are currently not allowed to send messages. Apply for an account below.",
        )
            .into_response();
    };

    let sender_status = match user {
        ref u if u.verified && u.role == 1 => "trusted",
        ref u if u.verified => "verified",
        _ => "unverified",
    };

    let user_agent = headers
        .get("user-agent")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_string();

    let ip = headers
        .get("x-forwarded-for")
        .and_then(|v| v.to_str().ok())
        // The last entry is added by the reverse proxy, any others can be forged by the client
        .and_then(|s| s.rsplit(',').next())
        .map(|s| s.trim().to_string())
        .unwrap_or_else(|| remote_addr.ip().to_string());

    let message_id = match sqlx::query!(
        "INSERT INTO messages (status, user_uid, sender, name, email, message, priority, ua, ip) VALUES ('pending', $1, $2, $3, $4, $5, $6, $7, $8) RETURNING id",
        user.uid,
        sender_status,
        user.name,
        user.email,
        payload.message.trim(),
        payload.priority.to_string(),
        user_agent,
        ip
    )
        .fetch_one(&state.db)
        .await
    {
        Ok(message) => message.id,
        Err(err) => return internal_error(err),
    };
    let mid_hash = generate_hash(&message_id.to_string(), &MID_HASH_KEY);

    (
        StatusCode::ACCEPTED,
        Json(SubmissionResponse {
            mid: message_id,
            mid_hash,
        }),
    )
        .into_response()
}
