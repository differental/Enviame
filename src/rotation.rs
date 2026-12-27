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

// Login links sent on request have the form "uid.new_token.signature". Opening one replaces the
// user's token, which ends their old link. The signature also covers the token being replaced,
// so a link can't be used once another one has been, and nothing about it needs to be stored.

use sqlx::PgPool;

use crate::constants::MID_HASH_KEY;
use crate::utils::{check_hash, generate_hash, generate_random_token};

fn payload(uid: i32, new_token: &str, current_token: &str) -> String {
    format!("rotate:{uid}:{new_token}:{current_token}")
}

pub fn create_link_token(uid: i32, current_token: &str) -> String {
    let new_token = generate_random_token();
    let signature = generate_hash(&payload(uid, &new_token, current_token), &MID_HASH_KEY);
    format!("{uid}.{new_token}.{signature}")
}

/// Replaces the user's token if this is an unused link. Returns the token to log in with.
pub async fn apply_link_token(db: &PgPool, link_token: String) -> sqlx::Result<String> {
    let parts: Vec<&str> = link_token.split('.').collect();
    let [uid, new_token, signature] = parts[..] else {
        return Ok(link_token);
    };
    let Ok(uid) = uid.parse::<i32>() else {
        return Ok(link_token);
    };

    let user = sqlx::query!("SELECT token FROM users WHERE uid = $1", uid)
        .fetch_optional(db)
        .await?;
    if let Some(user) = user
        && check_hash(
            &payload(uid, new_token, &user.token),
            signature,
            &MID_HASH_KEY,
        )
    {
        sqlx::query!(
            "UPDATE users SET token = $1 WHERE uid = $2 AND token = $3",
            new_token,
            uid,
            user.token
        )
        .execute(db)
        .await?;
    }
    Ok(new_token.to_owned())
}
