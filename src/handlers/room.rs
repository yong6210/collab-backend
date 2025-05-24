//src/handlers/room.rs
use axum::{
    extract::{State, Json},
    http::StatusCode,
    response::IntoResponse,
};
use std::sync::Arc;
use crate::state::AppState;
use crate::models::room::{
    CreateRoomPayload, RoomResponse, ListRoomsResponse,
    JoinRoomPayload, CheckPasswordPayload, SearchRoomPayload,
};
use serde_json::json;
use crate::models::room::ChatMessage;
use chrono::{DateTime, Utc};

pub async fn get_room_users(
    State(state): State<Arc<AppState>>,
    axum::extract::Path(room_id): axum::extract::Path<i32>,
) -> impl IntoResponse {
    let clients = state.clients.lock().await;
    let users = if let Some(list) = clients.get(&room_id) {
        list.iter().map(|(username, _)| username.clone()).collect::<Vec<_>>()
    } else {
        vec![]
    };
    (StatusCode::OK, Json(users))
}

pub async fn get_room_messages(
    State(state): State<Arc<AppState>>,
    axum::extract::Path(room_id): axum::extract::Path<i32>,
) -> impl IntoResponse {
    let messages = sqlx::query!(
        "SELECT sender, content, created_at FROM room_messages WHERE room_id = $1 ORDER BY created_at DESC LIMIT 100",
        room_id
    )
        .fetch_all(&state.db)
        .await;

    match messages {
        Ok(rows) => {
            let resp: Vec<ChatMessage> = rows.into_iter().map(|r| ChatMessage {
                sender: r.sender,
                content: r.content,
                timestamp: r.created_at
                    .map(|t| DateTime::<Utc>::from_naive_utc_and_offset(t, Utc))
                    .unwrap_or_else(Utc::now),
            }).collect();
            (StatusCode::OK, Json(resp)).into_response()
        }
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("DB error: {e}")
        ).into_response(),
    }
}

pub async fn create_room(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<CreateRoomPayload>,
) -> impl IntoResponse {
    let has_password = payload.password.is_some();
    let rec = sqlx::query!(
        "INSERT INTO rooms (name, password) VALUES ($1, $2) RETURNING id",
        payload.name,
        payload.password
    )
        .fetch_one(&state.db)
        .await;

    match rec {
        Ok(row) => (
            StatusCode::OK,
            Json(RoomResponse {
                id: row.id,
                name: payload.name,
                has_password,
            })
        ).into_response(),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("DB error: {e}")
        ).into_response(),
    }
}

pub async fn list_rooms(
    State(state): State<Arc<AppState>>,
) -> impl IntoResponse {
    let rooms = sqlx::query!(
        "SELECT id, name, password FROM rooms"
    )
        .fetch_all(&state.db)
        .await;

    match rooms {
        Ok(rows) => {
            let resp = ListRoomsResponse {
                rooms: rows.into_iter().map(|r| RoomResponse {
                    id: r.id,
                    name: r.name,
                    has_password: r.password.is_some(),
                }).collect()
            };
            (StatusCode::OK, Json(resp)).into_response()
        }
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("DB error: {e}")
        ).into_response(),
    }
}

pub async fn join_room(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<JoinRoomPayload>,
) -> impl IntoResponse {
    // 방 존재 확인 + 비밀번호 검증
    let room = sqlx::query!(
        "SELECT password FROM rooms WHERE id = $1",
        payload.room_id
    ).fetch_optional(&state.db).await;

    match room {
        Ok(Some(row)) => {
            if row.password.is_some() {
                if payload.password != row.password {
                    return (StatusCode::UNAUTHORIZED, "비밀번호 불일치").into_response();
                }
            }
            (StatusCode::OK, Json(json!({"joined": true}))).into_response()
        }
        Ok(None) => (StatusCode::NOT_FOUND, "방이 존재하지 않음").into_response(),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, format!("DB error: {e}")).into_response(),
    }
}

pub async fn check_password(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<CheckPasswordPayload>,
) -> impl IntoResponse {
    let room = sqlx::query!(
        "SELECT password FROM rooms WHERE id = $1",
        payload.room_id
    ).fetch_optional(&state.db).await;

    match room {
        Ok(Some(row)) => {
            if row.password.is_some() && Some(payload.password) == row.password {
                (StatusCode::OK, Json(json!({"joined": true}))).into_response()
            } else {
                (StatusCode::UNAUTHORIZED, Json(json!({"valid": false}))).into_response()
            }
        }
        Ok(None) => (StatusCode::NOT_FOUND, "방이 존재하지 않음").into_response(),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, format!("DB error: {e}")).into_response(),
    }
}

pub async fn search_room(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<SearchRoomPayload>,
) -> impl IntoResponse {
    let rooms = sqlx::query!(
        "SELECT id, name, password FROM rooms WHERE name ILIKE $1",
        format!("%{}%", payload.query)
    )
        .fetch_all(&state.db)
        .await;
}
