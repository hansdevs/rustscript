use std::sync::atomic::Ordering;

use axum::Json;
use axum::routing::get;
use tokio::net::TcpListener;

async fn total() -> Json<i64> {
    Json(api::TOTAL.load(Ordering::Relaxed))
}

#[tokio::main]
async fn main() -> std::io::Result<()> {
    let app = rustscript::axum::router(api::counter::app, "Page and API").route("/api/total", get(total));
    let listener = TcpListener::bind("127.0.0.1:3000").await?;

    println!("Page and API is running at http://localhost:3000");

    axum::serve(listener, app).await
}
