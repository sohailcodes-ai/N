use axum::{
    body::Body,
    extract::{FromRequestParts, Path, Query, Request, State},
    http::{header::CONTENT_TYPE, request::Parts, Response, StatusCode},
    middleware::{self, Next},
    routing::{get, post},
    Router,
};
use std::net::SocketAddr;
use std::sync::Arc;
use tokio::sync::Mutex;
use async_trait::async_trait;

mod dto;
mod handlers;
mod session;

use crate::session::SimulationSession;

pub type SessionState = Arc<Mutex<SimulationSession>>;

/// Extractor that reads the shared simulation session from request extensions
/// (injected by the session middleware).
#[derive(Clone)]
pub struct SessionExtractor(pub SessionState);

#[async_trait]
impl<S> FromRequestParts<S> for SessionExtractor {
    type Rejection = StatusCode;
    async fn from_request_parts(parts: &mut Parts, _state: &S) -> Result<Self, Self::Rejection> {
        let session = parts
            .extensions
            .get::<SessionState>()
            .cloned()
            .ok_or(StatusCode::INTERNAL_SERVER_ERROR)?;
        Ok(SessionExtractor(session))
    }
}

fn html_root() -> &'static str {
    include_str!("../../../dashboard/index.html")
}

async fn root() -> &'static str {
    html_root()
}

pub fn app(session: SessionState) -> Router<()> {
    Router::new()
        .route("/", get(root))
        .merge(handlers::router())
        .layer(middleware::from_fn_with_state(session.clone(), session_middleware))
}

async fn session_middleware(
    session: SessionState,
    mut req: Request<Body>,
    next: Next,
) -> Result<Response<Body>, std::convert::Infallible> {
    req.extensions_mut().insert(session.clone());
    Ok(next.run(req).await)
}

#[tokio::main]
pub async fn main() {
    let session: SessionState = Arc::new(Mutex::new(SimulationSession::new(1234, 50, 10)));
    let app = app(session);
    let addr = SocketAddr::from(([0, 0, 0, 0], 3000));
    println!("N Genesis API listening on http://{}", addr);
    let listener = tokio::net::TcpListener::bind(addr).await.unwrap();
    axum::serve(listener, app).await.unwrap();
}
