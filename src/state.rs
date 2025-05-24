//src/state.rs
use std::collections::HashMap;
use tokio::sync::Mutex;
use std::sync::Arc;
use sqlx::PgPool;
use axum::extract::ws::Message;
use std::time::Instant;
use crate::models::room::ChatMessage;

#[derive(Clone)]
pub struct AppState {
    pub db: PgPool,
    pub rooms: Arc<Mutex<HashMap<i32, Vec<ChatMessage>>>>,
    pub clients: Arc<Mutex<HashMap<i32, Vec<(String, tokio::sync::mpsc::UnboundedSender<Message>)>>>>,
    pub last_active: Arc<Mutex<HashMap<i32, Instant>>>,
}
impl AppState {
    pub fn new(db: sqlx::PgPool) -> Self {
        Self {
            db,
            rooms: Arc::new(Mutex::new(HashMap::new())),
            clients: Arc::new(Mutex::new(HashMap::new())),
            last_active: Arc::new(Mutex::new(HashMap::new())),
        }
    }
}
