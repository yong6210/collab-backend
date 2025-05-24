//src/main.rs
use std::net::SocketAddr;
use std::sync::Arc;
use dotenvy::dotenv;
use sqlx::postgres::PgPoolOptions;
use std::env;
use axum::{
    Router,
    routing::get_service,
};
use tower_http::services::ServeDir;
use crate::state::AppState;
use axum::routing::get;
use tokio;
mod handlers;
mod models;
mod routes;
mod state;
mod middleware;

#[tokio::main]
async fn main() {
    dotenv().ok();

    let database_url = env::var("DATABASE_URL").expect("DATABASE_URL must be set");
    let db = PgPoolOptions::new()
        .max_connections(5)
        .connect(&database_url)
        .await
        .expect("DB 연결 실패");

    let state = Arc::new(AppState::new(db));
    let app = routes::router::create_router(state.clone())
        .layer(crate::middleware::request_body_limit())
        .fallback_service(get_service(ServeDir::new("frontend")).handle_error(
            |err| async move {
                (
                    axum::http::StatusCode::INTERNAL_SERVER_ERROR,
                    format!("Unhandled internal error: {err}"),
                )
            },
        ));
    let addr = SocketAddr::from(([127, 0, 0, 1], 8080));
    println!("서버 실행: 🔥http://{}🔥", addr);

    axum::serve(
        tokio::net::TcpListener::bind(addr).await.unwrap(),
        app,
    )
        .await
        .unwrap();
}