//src/handlers/auth.rs
use axum::{extract::{State, Json}, http::StatusCode};
use std::sync::Arc;
use crate::state::AppState;
use crate::models::user::{RegisterPayload, LoginPayload, AuthResponse};
use argon2::{Argon2, PasswordHasher, PasswordVerifier};
use argon2::password_hash::{SaltString, PasswordHash, rand_core::OsRng};
use uuid::Uuid;
use jsonwebtoken::{encode, EncodingKey, Header};
use serde::{Serialize, Deserialize};
use std::env;

#[derive(Debug, Serialize, Deserialize)]
pub struct Claims {
    pub sub: String,
    pub exp: usize,
}

#[axum::debug_handler]
pub async fn register(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<RegisterPayload>,
) -> Result<Json<AuthResponse>, (StatusCode, String)> {
    let user_id = Uuid::new_v4();

    // 비밀번호 해싱
    let salt = SaltString::generate(&mut OsRng);
    let argon2 = Argon2::default();
    let hashed = argon2
        .hash_password(payload.password.as_bytes(), &salt)
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, format!("Hash error: {}", e)))?
        .to_string();

    // DB 저장
    if let Err(e) = sqlx::query!(
        "INSERT INTO users (id, username, password) VALUES ($1, $2, $3)",
        user_id.to_string(),
        payload.username,
        hashed
    ).execute(&state.db).await {
        if e.to_string().contains("duplicate key value violates unique constraint") {
            return Err((StatusCode::CONFLICT, "이미 존재하는 사용자명입니다".to_string()));
        }
        return Err((StatusCode::INTERNAL_SERVER_ERROR, format!("DB error: {}", e)));
    }

    // JWT 발급
    let jwt_secret = env::var("JWT_SECRET").unwrap_or_else(|_| "dev_secret".to_string());
    let claims = Claims {
                    sub: user_id.to_string(),
        exp: chrono::Utc::now().timestamp() as usize + 60 * 60 * 24, // 24시간
    };
    let token = encode(
        &Header::default(),
        &claims,
        &EncodingKey::from_secret(jwt_secret.as_ref()),
    ).map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, format!("Token error: {}", e)))?;

    Ok(Json(AuthResponse { token }))
}

#[axum::debug_handler]
pub async fn login(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<LoginPayload>,
) -> Result<Json<AuthResponse>, (StatusCode, String)> {
    let user = sqlx::query!(
        "SELECT id, password FROM users WHERE username = $1",
        payload.username
    ).fetch_optional(&state.db).await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, format!("DB error: {}", e)))?;

    if let Some(user) = user {
        let parsed_hash = match PasswordHash::new(&user.password) {
            Ok(h) => h,
            Err(_) => return Err((StatusCode::INTERNAL_SERVER_ERROR, "Hash parse error".to_string())),
        };

        let argon2 = Argon2::default();
        if argon2.verify_password(payload.password.as_bytes(), &parsed_hash).is_ok() {
            let jwt_secret = env::var("JWT_SECRET").unwrap_or_else(|_| "dev_secret".to_string());
            let claims = Claims {
                sub: user.id.to_string(),
                exp: chrono::Utc::now().timestamp() as usize + 60 * 60 * 24,
            };
            let token = encode(
                &Header::default(),
                &claims,
                &EncodingKey::from_secret(jwt_secret.as_ref()),
            ).map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, format!("Token error: {}", e)))?;

            return Ok(Json(AuthResponse { token }));
        }
    }
    Err((StatusCode::UNAUTHORIZED, "Invalid username or password".into()))
}
