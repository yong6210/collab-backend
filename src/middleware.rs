//src/middleware.rs
use tower_http::limit::RequestBodyLimitLayer;
use axum::http::{Request, StatusCode};
use axum::middleware::Next;
use axum::response::Response;
use jsonwebtoken::{decode, DecodingKey, Validation};
use crate::handlers::auth::Claims;

pub fn request_body_limit() -> RequestBodyLimitLayer {
    RequestBodyLimitLayer::new(1024 * 1024) // 1MB
}
pub async fn require_auth(
    req: axum::http::Request<axum::body::Body>,
    next: axum::middleware::Next,
) -> Result<axum::response::Response, axum::http::StatusCode> {
    if let Some(token) = req.headers().get("authorization") {
        let token_str = token.to_str().unwrap().replace("Bearer ", "");
        let jwt_secret = std::env::var("JWT_SECRET").unwrap_or_else(|_| "dev_secret".to_string());
        if decode::<Claims>(
            &token_str,
            &DecodingKey::from_secret(jwt_secret.as_bytes()),
            &Validation::default(),
        ).is_ok() {
            return Ok(next.run(req).await)
        }
    }
    Err(StatusCode::UNAUTHORIZED)
}