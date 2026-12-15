use ::axum::Router;
use ::axum::extract::State;
use ::axum::http::StatusCode;
use ::axum::http::header::CONTENT_TYPE;
use ::axum::response::{IntoResponse, Response};
use ::axum::routing::{get, post};
use rustscript_core::App;
use tokio::sync::oneshot::{Receiver, channel};

use crate::server::{Reply, Sessions};

fn response(reply: Reply) -> Response {
    let status = StatusCode::from_u16(reply.status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);

    (status, [(CONTENT_TYPE, reply.kind)], reply.body).into_response()
}

async fn answer(reply: Receiver<Reply>) -> Response {
    match reply.await {
        Ok(reply) => response(reply),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

async fn page(State(sessions): State<Sessions>) -> Response {
    response(sessions.page())
}

async fn join(State(sessions): State<Sessions>, body: String) -> Response {
    let (sender, reply) = channel();

    sessions.join(&body, move |reply| drop(sender.send(reply)));
    answer(reply).await
}

async fn event(State(sessions): State<Sessions>, body: String) -> Response {
    let (sender, reply) = channel();

    sessions.event(&body, move |reply| drop(sender.send(reply)));
    answer(reply).await
}

async fn leave(State(sessions): State<Sessions>, body: String) -> StatusCode {
    sessions.leave(&body);
    StatusCode::NO_CONTENT
}

pub fn router(build: fn() -> App, title: &str) -> Router {
    Router::new()
        .route("/", get(page))
        .route("/rustscript/join", post(join))
        .route("/rustscript/event", post(event))
        .route("/rustscript/leave", post(leave))
        .fallback(page)
        .with_state(Sessions::new(build, title))
}
