//src/routes/router.rs
use std::sync::Arc;
use axum::{
    routing::{get, post},
    Router,
};
use crate::{
    state::AppState,
    handlers::{
        user::{register, login},
        room::{create_room, list_rooms, join_room, check_password, search_room},
        ws::ws_handler,
    },
};
use crate::handlers::room::{get_room_messages, get_room_users};
use crate::middleware::require_auth;

pub fn create_router(state: Arc<AppState>) -> Router {
    Router::new()
        .route("/register", post(register))
        .route("/login", post(login))
        .route("/room", post(create_room))
        .route("/rooms", get(list_rooms))
        .route("/room/join", post(join_room))
        .route("/room/check", post(check_password))
        .route("/room/search", post(search_room))
        .route("/ws", get(ws_handler))
        .route("/room/{id}/messages", get(get_room_messages).layer(axum::middleware::from_fn(require_auth)))
        .route("/room/{id}/users", get(get_room_users).layer(axum::middleware::from_fn(require_auth)))
        .with_state(state)
}
