use ::axum::Router;
use ::axum::extract::State;
use ::axum::http::header::{CONTENT_TYPE, COOKIE, SET_COOKIE};
use ::axum::http::{HeaderMap, HeaderValue, StatusCode};
use ::axum::response::{IntoResponse, Response};
use ::axum::routing::{get, post};
use rustscript_core::App;
use tokio::sync::oneshot::{Receiver, channel};

use crate::server::{Caller, MARK, Reply, Sessions, guards};

fn response(reply: Reply) -> Response {
    let status = StatusCode::from_u16(reply.status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
    let mut response = (status, [(CONTENT_TYPE, reply.kind)], reply.body).into_response();

    for (name, value) in guards(reply.kind) {
        if let Ok(value) = HeaderValue::from_str(&value) {
            response.headers_mut().insert(name, value);
        }
    }

    for cookie in reply.cookies {
        if let Ok(value) = HeaderValue::from_str(&cookie) {
            response.headers_mut().append(SET_COOKIE, value);
        }
    }

    response
}

fn caller(headers: &HeaderMap) -> Caller<'_> {
    let named = |name: &str| headers.get(name).and_then(|value| value.to_str().ok());

    Caller {
        cookies: headers
            .get(COOKIE)
            .and_then(|value| value.to_str().ok())
            .unwrap_or_default(),
        secure: named("x-forwarded-proto").is_some_and(|scheme| scheme.eq_ignore_ascii_case("https")),
    }
}

fn is_foreign(headers: &HeaderMap) -> bool {
    !headers.contains_key(MARK)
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

async fn join(State(sessions): State<Sessions>, headers: HeaderMap, body: String) -> Response {
    if is_foreign(&headers) {
        return response(Sessions::refusal());
    }

    let (sender, reply) = channel();

    sessions.join(&body, caller(&headers), move |reply| drop(sender.send(reply)));
    answer(reply).await
}

async fn event(State(sessions): State<Sessions>, headers: HeaderMap, body: String) -> Response {
    if is_foreign(&headers) {
        return response(Sessions::refusal());
    }

    let (sender, reply) = channel();

    sessions.event(&body, caller(&headers), move |reply| drop(sender.send(reply)));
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
