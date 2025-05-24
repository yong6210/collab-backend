use std::sync::Arc;
use axum::{
    extract::{ws::{WebSocket, Message}, State, WebSocketUpgrade},
    response::IntoResponse,
};
use futures_util::{StreamExt, SinkExt};
use tokio::sync::mpsc;
use tokio::sync::mpsc::{UnboundedSender, UnboundedReceiver};
use crate::state::AppState;
use std::fs;

/// 방 전체에 메시지 브로드캐스트
pub async fn broadcast_to_room(state: &AppState, room_id: i32, text: &str) {
    let clients = state.clients.lock().await;
    if let Some(list) = clients.get(&room_id) {
        for entry in list {
            let (_username, tx): &(String, UnboundedSender<Message>) = entry;
            let _ = tx.send(Message::text(text));
        }
    }
}

/// ws 핸들러 (라우터에서 ws_handler로 연결)
pub async fn ws_handler(
    State(state): State<Arc<AppState>>,
    ws: WebSocketUpgrade,
) -> impl IntoResponse {
    ws.on_upgrade(move |socket| handle_socket(state, socket))
}

/// 실제 소켓 통신 처리 (유저 1명당 1회만 실행됨)
pub async fn handle_socket(
    state: Arc<AppState>,
    socket: WebSocket,
) {
    let (mut ws_sender, mut ws_receiver) = socket.split();
    let (tx, mut rx): (UnboundedSender<Message>, UnboundedReceiver<Message>) = mpsc::unbounded_channel();
    // === 1. 최초 입장 메시지(room_id/username) ===
    let (room_id, username) = match ws_receiver.next().await {
        Some(Ok(Message::Text(text))) => {
            // 반드시 {"room_id":1,"username":"donggun"} 형태로 보내야 함!
            match serde_json::from_str::<serde_json::Value>(&text) {
                Ok(val)
                if val.get("room_id").is_some() && val.get("username").is_some() =>
                    {
                        let rid = val["room_id"].as_i64().unwrap() as i32;
                        let name = val["username"].as_str().unwrap().to_string();
                        (rid, name)
                    }
                _ => return,
            }
        }
        _ => return,
    };

    // === 2. clients에 등록 ===
    {
        let mut clients = state.clients.lock().await;
        clients.entry(room_id).or_default().push((username.clone(), tx.clone()));
    }

    // === 3. 입장 알림 (본인/전체) ===
    let join_msg = format!("{username}님 입장!");
    let _ = tx.send(Message::text(join_msg.clone())); // 본인
    broadcast_to_room(&state, room_id, &join_msg).await; // 전체

    // === 4. 쓰기 task (서버→클라이언트, 반드시 spawn!) ===
    let write_task = tokio::spawn(async move {
        while let Some(msg) = rx.recv().await {
            let _ = ws_sender.send(msg).await;
        }
    });

    // === 5. 읽기 루프 (클라이언트→서버, 미리보기/코드/채팅 분기) ===
    while let Some(Ok(msg)) = ws_receiver.next().await {
        if let Message::Text(text) = msg {
            // type별 메시지 분기
            if let Ok(json) = serde_json::from_str::<serde_json::Value>(&text) {
                match json.get("type").and_then(|v| v.as_str()) {
                    Some("preview") => {
                        // 프론트에서 미리보기 전송: {"type":"preview","html":"...","css":"...","js":"..."}
                        let html = json.get("html").and_then(|v| v.as_str()).unwrap_or("");
                        let css = json.get("css").and_then(|v| v.as_str()).unwrap_or("");
                        let js = json.get("js").and_then(|v| v.as_str()).unwrap_or("");
                        let _ = fs::write("frontend/preview.html", html);
                        let _ = fs::write("frontend/preview.css", css);
                        let _ = fs::write("frontend/preview.js", js);
                        let _ : Result<_, mpsc::error::SendError<Message>> =
                            tx.send(Message::text("미리보기 저장됨!".to_string()));
                        continue;
                    }
                    Some("code_update") => {
                        // 실시간 코드 동기화: {"type":"code_update","filename":"...","content":"...","sender":"..."}
                        let filename = json.get("filename").and_then(|v| v.as_str()).unwrap_or("");
                        let content = json.get("content").and_then(|v| v.as_str()).unwrap_or("");
                        let sender = json.get("sender").and_then(|v| v.as_str()).unwrap_or("");
                        let payload = serde_json::json!({
                            "type": "code_update",
                            "filename": filename,
                            "content": content,
                            "sender": sender,
                        });
                        broadcast_to_room(&state, room_id, &payload.to_string()).await;
                        continue;
                    }
                    _ => {
                        // (기본 채팅/입장/퇴장 등)
                        broadcast_to_room(&state, room_id, &format!("{username}: {text}")).await;
                        // 필요하면 DB저장도 가능
                        let _ = sqlx::query!(
                            "INSERT INTO room_messages (room_id, sender, content) VALUES ($1, $2, $3)",
                            room_id,
                            username.as_str(),
                            text.as_str()
                        ).execute(&state.db).await;
                    }
                }
            }
        }
    }

    // === 6. 연결 종료 처리 ===
    {
        let mut clients = state.clients.lock().await;
        if let Some(list) = clients.get_mut(&room_id) {
            list.retain(|(uname, _)| uname != &username);
            if list.is_empty() {
                clients.remove(&room_id);
                let _ = sqlx::query!("DELETE FROM rooms WHERE id = $1", room_id)
                    .execute(&state.db)
                    .await;
            }
        }
    }
    broadcast_to_room(&state, room_id, &format!("{username}님 퇴장!")).await;

    // === 7. 쓰기 task 종료 기다림 ===
    let _ = write_task.await;
}
