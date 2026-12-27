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
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
};
use hmac::{Hmac, KeyInit, Mac};
use lettre::{Address, AsyncTransport, Message, message::header::ContentType};
use rand::{RngExt, distr::Alphanumeric};
use sha2::Sha256;

use crate::constants::MAILER;

/// Logs an unexpected error, and hides its details from the client
pub fn internal_error(err: impl std::fmt::Display) -> Response {
    eprintln!("Request failed: {err}");
    (
        StatusCode::INTERNAL_SERVER_ERROR,
        "Something went wrong. Please try again later.",
    )
        .into_response()
}

pub fn generate_random_token() -> String {
    rand::rng()
        .sample_iter(&Alphanumeric)
        .take(32) // 32-character token
        .map(char::from)
        .collect()
}

/// Reads the login token from the cookies of a request
pub fn cookie_token(headers: &HeaderMap) -> Option<&str> {
    headers
        .get(header::COOKIE)?
        .to_str()
        .ok()?
        .split(';')
        .find_map(|cookie| cookie.trim().strip_prefix("token="))
}

pub fn is_valid_name(name: &str) -> bool {
    !name.is_empty() && name.chars().count() <= 100 && !name.chars().any(char::is_control)
}

pub fn is_valid_email(email: &str) -> bool {
    email.len() <= 254 && email.parse::<Address>().is_ok()
}

pub fn is_valid_message(message: &str) -> bool {
    !message.is_empty() && message.chars().count() <= 5000 && !message.contains('\0')
}

pub fn capitalize_first(s: String) -> String {
    let mut chars = s.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().to_string() + chars.as_str(),
        None => String::new(),
    }
}

pub fn generate_hash(str: &str, hash_key: &str) -> String {
    let mut mac = Hmac::<Sha256>::new_from_slice(hash_key.as_bytes())
        .expect("HMAC can take a key of any size");
    mac.update(str.as_bytes());
    let result = mac.finalize();
    let code_bytes = result.into_bytes();
    hex::encode(code_bytes) // Convert to hex string
}

pub fn check_hash(str: &str, provided_hash: &str, hash_key: &str) -> bool {
    let mut mac = Hmac::<Sha256>::new_from_slice(hash_key.as_bytes())
        .expect("HMAC can take a key of any size");
    mac.update(str.as_bytes());
    // Compares in constant time
    hex::decode(provided_hash).is_ok_and(|hash| mac.verify_slice(&hash).is_ok())
}

pub fn escape_html(str: String) -> String {
    str.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#x27;")
        .replace('/', "&#x2F;")
        .replace('\n', "<br>")
}

pub async fn send_email(
    from: &str,
    to: &str,
    reply_to: &str,
    subject: &str,
    body: &str,
) -> anyhow::Result<()> {
    let email = Message::builder()
        .from(from.parse()?)
        .to(to.parse()?)
        .reply_to(reply_to.parse()?)
        .subject(subject)
        .header(ContentType::TEXT_HTML)
        .body(body.to_string())?;

    MAILER.send(email).await?;
    Ok(())
}
