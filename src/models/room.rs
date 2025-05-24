//src/models/room.rs
use serde::{Serialize, Deserialize};
use chrono::{DateTime, Utc};

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct ChatMessage {
    pub sender: String,
    pub content: String,
    pub timestamp: DateTime<Utc>,
}

#[derive(Debug, Deserialize)]
pub struct CreateRoomPayload {
    pub name: String,
    pub password: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct RoomResponse {
    pub id: i32,
    pub name: String,
    pub has_password: bool,
}

#[derive(Debug, Serialize)]
pub struct ListRoomsResponse {
    pub rooms: Vec<RoomResponse>,
}

#[derive(Debug, Deserialize)]
pub struct JoinRoomPayload {
    pub room_id: i32,
    pub password: Option<String>,
    pub username: String,
}

#[derive(Debug, Deserialize)]
pub struct CheckPasswordPayload {
    pub room_id: i32,
    pub password: String,
}

#[derive(Debug, Deserialize)]
pub struct SearchRoomPayload {
    pub query: String,
}
