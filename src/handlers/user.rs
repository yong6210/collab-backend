//src/handlers/user.rs
use axum::{
    extract::{State, Json},
    http::StatusCode,
    response::IntoResponse,
};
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

/// 회원가입
pub async fn register(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<RegisterPayload>,
) -> impl IntoResponse {
    let user_id = Uuid::new_v4().to_string();
    // 비밀번호 해시 생성
    let salt = SaltString::generate(&mut OsRng);
    let argon2 = Argon2::default();
    let hashed = match argon2.hash_password(payload.password.as_bytes(), &salt) {
        Ok(h) => h.to_string(),
        Err(_) => return (StatusCode::INTERNAL_SERVER_ERROR, "비밀번호 해시 오류").into_response(),
    };

    // DB 저장
    let res = sqlx::query!(
        "INSERT INTO users (id, username, password) VALUES ($1, $2, $3)",
        user_id,
        payload.username,
        hashed
    ).execute(&state.db).await;

    if let Err(e) = res {
        if e.to_string().contains("duplicate key value violates unique constraint") {
            return (StatusCode::CONFLICT, "이미 존재하는 사용자명입니다").into_response();
        }
        return (StatusCode::INTERNAL_SERVER_ERROR, "DB 에러").into_response();
    }

    // JWT 토큰 발급
    let jwt_secret = env::var("JWT_SECRET").unwrap_or_else(|_| "dev_secret".to_string());
    let claims = Claims {
        sub: user_id.clone(),
        exp: chrono::Utc::now().timestamp() as usize + 60 * 60 * 24, // 24시간
    };
    let token = match encode(
        &Header::default(),
        &claims,
        &EncodingKey::from_secret(jwt_secret.as_ref()),
    ) {
        Ok(t) => t,
        Err(_) => return (StatusCode::INTERNAL_SERVER_ERROR, "토큰 생성 오류").into_response(),
    };

    (StatusCode::OK, Json(AuthResponse { token })).into_response()
}

/// 로그인
pub async fn login(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<LoginPayload>,
) -> impl IntoResponse {
    let user = sqlx::query!(
    "SELECT id, password FROM users WHERE username = $1",
    payload.username
)
        .fetch_optional(&state.db)
        .await;


    if let Ok(Some(user)) = user {
        let parsed_hash = PasswordHash::new(&user.password).unwrap();
        let argon2 = Argon2::default();
        if argon2.verify_password(payload.password.as_bytes(), &parsed_hash).is_ok() {
            // 토큰 발급
            let jwt_secret = env::var("JWT_SECRET").unwrap_or_else(|_| "dev_secret".to_string());
            let claims = Claims {
                sub: user.id,
                exp: chrono::Utc::now().timestamp() as usize + 60 * 60 * 24,
            };
            let token = encode(
                &Header::default(),
                &claims,
                &EncodingKey::from_secret(jwt_secret.as_ref()),
            ).unwrap();

            return (StatusCode::OK, Json(AuthResponse { token })).into_response();
        }
    }
    (StatusCode::UNAUTHORIZED, "아이디 또는 비밀번호가 올바르지 않습니다").into_response()
}
