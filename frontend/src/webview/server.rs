use std::net::SocketAddr;
use std::sync::Arc;
use axum::{
    extract::{Path, State, WebSocketUpgrade, ws::{Message, WebSocket}},
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Json},
    routing::{delete, get, post},
    Router,
};
use serde_json::json;
use tokio::net::TcpListener;
use tokio::sync::watch;

use crate::webview::manager::WebViewManager;
use crate::webview::types::{
    ActionRequest, BrowserEvent, CreateSessionRequest, NavigateRequest, ProviderType,
};

#[derive(Clone)]
pub struct AppState {
    pub manager: Arc<WebViewManager>,
    pub auth_token: String,
    pub port: u16,
}

pub struct ServerHandle {
    pub port: u16,
    pub token: String,
    pub shutdown_tx: watch::Sender<bool>,
}

pub async fn start_local_server(
    manager: Arc<WebViewManager>,
    token: String,
) -> Result<ServerHandle, Box<dyn std::error::Error + Send + Sync>> {
    // Bind exclusively to 127.0.0.1 on an automatically assigned port
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let local_addr = listener.local_addr()?;
    let port = local_addr.port();

    let state = AppState {
        manager,
        auth_token: token.clone(),
        port,
    };

    let router = Router::new()
        .route("/sessions", post(create_session_handler).get(list_sessions_handler))
        .route("/sessions/:id", get(get_session_handler).delete(close_session_handler))
        .route("/sessions/:id/navigate", post(navigate_handler))
        .route("/sessions/:id/action", post(action_handler))
        .route("/sessions/:id/events", get(events_ws_handler))
        .with_state(state);

    let (shutdown_tx, mut shutdown_rx) = watch::channel(false);

    tokio::spawn(async move {
        let server = axum::serve(listener, router).with_graceful_shutdown(async move {
            loop {
                if shutdown_rx.changed().await.is_err() {
                    // Sender dropped without explicit shutdown: stay alive until process exit
                    std::future::pending::<()>().await;
                }
                if *shutdown_rx.borrow() {
                    break;
                }
            }
        });

        if let Err(e) = server.await {
            eprintln!("[LocalWebViewServer] Server error: {}", e);
        }
    });

    Ok(ServerHandle {
        port,
        token,
        shutdown_tx,
    })
}

// -----------------------------------------------------------------------------
// Authentication and Host Validation Helpers
// -----------------------------------------------------------------------------

fn validate_request(headers: &HeaderMap, state: &AppState) -> Result<(), (StatusCode, Json<serde_json::Value>)> {
    let authority = headers.get("host").and_then(|v| v.to_str().ok())
        .and_then(|host| host.parse::<axum::http::uri::Authority>().ok());
    if !authority.as_ref().is_some_and(|a| matches!(a.host(), "127.0.0.1" | "localhost") && a.port_u16() == Some(state.port)) {
        return Err((StatusCode::FORBIDDEN, Json(json!({"error":"Invalid loopback authority"}))));
    }
    // Native client only; browser-originated requests must not reach signed-in sessions.
    if headers.contains_key("origin") {
        return Err((StatusCode::FORBIDDEN, Json(json!({"error":"Browser origins are not permitted"}))));
    }

    // 2. Bearer Token Authentication
    let auth_header = headers.get("authorization").and_then(|h| h.to_str().ok());
    match auth_header {
        Some(auth) if auth.starts_with("Bearer ") => {
            let token = auth.trim_start_matches("Bearer ").trim();
            if token.len() == state.auth_token.len() && bool::from(subtle::ConstantTimeEq::ct_eq(token.as_bytes(), state.auth_token.as_bytes())) {
                Ok(())
            } else {
                Err((
                    StatusCode::UNAUTHORIZED,
                    Json(json!({ "error": "Unauthorized: Invalid bearer token" })),
                ))
            }
        }
        _ => Err((
            StatusCode::UNAUTHORIZED,
            Json(json!({ "error": "Unauthorized: Missing Authorization header" })),
        )),
    }
}

// -----------------------------------------------------------------------------
// Route Handlers
// -----------------------------------------------------------------------------

async fn create_session_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(payload): Json<CreateSessionRequest>,
) -> impl IntoResponse {
    if let Err(err_resp) = validate_request(&headers, &state) {
        return err_resp.into_response();
    }

    let provider = match ProviderType::from_str_loose(&payload.provider) {
        Some(p) => p,
        None => {
            return (
                StatusCode::BAD_REQUEST,
                Json(json!({ "error": format!("Unsupported provider '{}'. Supported: chatgpt, claude, gemini", payload.provider) })),
            ).into_response();
        }
    };

    match state.manager.create_session(provider, payload.initial_url, None).await {
        Ok(session) => (StatusCode::CREATED, Json(json!(session))).into_response(),
        Err(err) => (
            StatusCode::BAD_REQUEST,
            Json(json!({ "error": err })),
        ).into_response(),
    }
}

async fn list_sessions_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> impl IntoResponse {
    if let Err(err_resp) = validate_request(&headers, &state) {
        return err_resp.into_response();
    }

    let sessions = state.manager.list_sessions().await;
    (StatusCode::OK, Json(json!(sessions))).into_response()
}

async fn get_session_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> impl IntoResponse {
    if let Err(err_resp) = validate_request(&headers, &state) {
        return err_resp.into_response();
    }

    match state.manager.get_session(&id).await {
        Some(session) => (StatusCode::OK, Json(json!(session))).into_response(),
        None => (
            StatusCode::NOT_FOUND,
            Json(json!({ "error": format!("Session '{}' not found", id) })),
        ).into_response(),
    }
}

async fn navigate_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(payload): Json<NavigateRequest>,
) -> impl IntoResponse {
    if let Err(err_resp) = validate_request(&headers, &state) {
        return err_resp.into_response();
    }

    match state.manager.navigate(&id, &payload.url).await {
        Ok(()) => (StatusCode::OK, Json(json!({ "success": true, "navigated_to": payload.url }))).into_response(),
        Err(err) => (
            StatusCode::BAD_REQUEST,
            Json(json!({ "error": err })),
        ).into_response(),
    }
}

async fn action_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(payload): Json<ActionRequest>,
) -> impl IntoResponse {
    if let Err(err_resp) = validate_request(&headers, &state) {
        return err_resp.into_response();
    }

    match state.manager.execute_action(&id, payload.action).await {
        Ok(result) => (StatusCode::OK, Json(json!(result))).into_response(),
        Err(err) => (
            StatusCode::BAD_REQUEST,
            Json(json!({ "error": err })),
        ).into_response(),
    }
}

async fn close_session_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> impl IntoResponse {
    if let Err(err_resp) = validate_request(&headers, &state) {
        return err_resp.into_response();
    }

    match state.manager.close_session(&id).await {
        Ok(()) => (StatusCode::OK, Json(json!({ "success": true, "closed_session": id }))).into_response(),
        Err(err) => (
            StatusCode::BAD_REQUEST,
            Json(json!({ "error": err })),
        ).into_response(),
    }
}

async fn events_ws_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    ws: WebSocketUpgrade,
) -> impl IntoResponse {
    if let Err(err_resp) = validate_request(&headers, &state) {
        return err_resp.into_response();
    }

    let manager = state.manager.clone();
    let target_session_id = id;

    ws.on_upgrade(move |socket| handle_socket(socket, manager, target_session_id))
}

async fn handle_socket(mut socket: WebSocket, manager: Arc<WebViewManager>, session_id: String) {
    let mut rx = manager.subscribe_events();

    while let Ok(event) = rx.recv().await {
        let is_match = match &event {
            BrowserEvent::StateChanged { session_id: s, .. } => s == &session_id,
            BrowserEvent::PageLoaded { session_id: s, .. } => s == &session_id,
            BrowserEvent::ResponseDelta { session_id: s, .. } => s == &session_id,
            BrowserEvent::ActionCompleted { session_id: s, .. } => s == &session_id,
            BrowserEvent::Error { session_id: s, .. } => s == &session_id,
            BrowserEvent::AuthVerified { session_id: s, .. } => s == &session_id,
            BrowserEvent::AuthCancelled { session_id: s, .. } => s == &session_id,
            BrowserEvent::SessionSynced(info) => info.id == session_id,
            BrowserEvent::AuthStateSynced { provider, .. } => session_id.contains(provider),
        };

        if is_match {
            if let Ok(serialized) = serde_json::to_string(&event) {
                if socket.send(Message::Text(serialized)).await.is_err() {
                    break;
                }
            }
        }
    }
}

