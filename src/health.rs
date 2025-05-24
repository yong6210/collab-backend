// === src/health.rs ===
#[get("/health")]
async fn health_check() -> &'static str {
    "ok"
}