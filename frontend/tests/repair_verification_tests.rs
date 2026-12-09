use axum::{
    extract::State,
    http::{HeaderMap, StatusCode},
    routing::{get, post},
    Json, Router,
};
use gpui::{point, px, Bounds, Corner, Size};
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use global_chat_frontend::actions::{format_outgoing_ai_prompt, resolve_submission_targets};
use global_chat_frontend::components::composer_editor::ComposerBuffer;
use global_chat_frontend::local_models::{
    build_local_http_client, compose_url_from_parts, delete_endpoint_api_key,
    execute_local_chat_completion, infer_capabilities_from_model_id, load_endpoint_api_key,
    make_local_handle, redact_secret, store_endpoint_api_key, test_and_discover_models,
    validate_and_normalize_endpoint_url, LocalEndpointError, LocalModelProfile, LocalProtocol,
    LocalProviderPreset, ModelCapabilities, ALL_LOCAL_PRESETS,
};
use global_chat_frontend::overlay_layout::{compute_point_menu_placement, compute_popup_placement};
use global_chat_frontend::persistence::LocalDb;
use global_chat_frontend::types::UiParticipant;

fn temp_test_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "global_chat_repair_test_{}_{}_{}",
        tag,
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0)
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn bounds_xywh(x: f32, y: f32, w: f32, h: f32) -> Bounds<gpui::Pixels> {
    Bounds {
        origin: point(px(x), px(y)),
        size: Size {
            width: px(w),
            height: px(h),
        },
    }
}

fn sample_participants() -> Vec<UiParticipant> {
    vec![
        UiParticipant {
            id: "user-primary".into(),
            display_name: "Anurag".into(),
            handle: "@user".into(),
            principal_type: "HUMAN".into(),
            role_title: "Founder".into(),
            provider_model: "Active (You)".into(),
            is_online: true,
        },
        UiParticipant {
            id: "human-colleague".into(),
            display_name: "Maya".into(),
            handle: "@maya".into(),
            principal_type: "HUMAN".into(),
            role_title: "Design".into(),
            provider_model: "Online".into(),
            is_online: true,
        },
        UiParticipant {
            id: "ai-grok".into(),
            display_name: "Grok".into(),
            handle: "@grok".into(),
            principal_type: "EXTERNAL_AGENT".into(),
            role_title: "Reasoning".into(),
            provider_model: "grok".into(),
            is_online: true,
        },
        UiParticipant {
            id: "local-lmstudio".into(),
            display_name: "LM Studio".into(),
            handle: "@lmstudio".into(),
            principal_type: "EXTERNAL_AGENT".into(),
            role_title: "Local Endpoint".into(),
            provider_model: "Local: LM Studio (qwen2.5:14b)".into(),
            is_online: true,
        },
    ]
}

// =========================================================================
// PHASE 1 & 6: Mention Popup Geometry, Boundary Clamping & Composer Draft
// =========================================================================

#[test]
fn popup_placement_anchors_above_composer_and_flips_or_clamps_on_constraints() {
    let normal_vp = Size {
        width: px(1280.0),
        height: px(820.0),
    };
    let caret = bounds_xywh(340.0, 690.0, 2.0, 20.0);
    let p_above = compute_popup_placement(caret, 340.0, 290.0, normal_vp, true, 8.0);
    assert!(p_above.placed_above);
    assert_eq!(p_above.anchor, Corner::BottomLeft);
    assert_eq!(p_above.position, point(px(340.0), px(684.0)));
    assert_eq!(p_above.max_width, px(340.0));
    assert_eq!(p_above.max_height, px(290.0));

    // Editor near top of window -> flips below caret instead of clipping top edge
    let near_top = bounds_xywh(340.0, 48.0, 2.0, 20.0);
    let p_flipped = compute_popup_placement(near_top, 340.0, 290.0, normal_vp, true, 8.0);
    assert!(!p_flipped.placed_above);
    assert_eq!(p_flipped.anchor, Corner::TopLeft);
    assert_eq!(p_flipped.position, point(px(340.0), px(74.0)));

    // Caret near right window border -> shifted horizontally to stay within right margin
    let near_right = bounds_xywh(1210.0, 690.0, 2.0, 20.0);
    let p_right = compute_popup_placement(near_right, 340.0, 290.0, normal_vp, true, 8.0);
    assert!(f32::from(p_right.position.x) + f32::from(p_right.max_width) <= 1272.0);
    assert!(f32::from(p_right.position.x) >= 8.0);

    // Narrow window -> width shrinks cleanly below viewport width minus margins
    let tiny_vp = Size {
        width: px(320.0),
        height: px(280.0),
    };
    let p_tiny = compute_popup_placement(bounds_xywh(220.0, 220.0, 2.0, 18.0), 340.0, 290.0, tiny_vp, true, 8.0);
    assert!(f32::from(p_tiny.max_width) <= 304.0);
    assert!(f32::from(p_tiny.max_height) <= 206.0);
    assert!(f32::from(p_tiny.position.x) >= 8.0);

    // Right-click menu near bottom-right corner flips cleanly above click point
    let p_ctx = compute_point_menu_placement(point(px(1240.0), px(790.0)), 224.0, 320.0, normal_vp, false, 8.0);
    assert!(p_ctx.placed_above);
    assert!(f32::from(p_ctx.position.x) + f32::from(p_ctx.max_width) <= 1272.0);
}

#[test]
fn composer_at_query_detection_and_draft_preservation_work_cleanly() {
    let mut buf = ComposerBuffer::default();
    buf.insert_text_at_cursor("Hi, explain this architecture. @gr");
    assert_eq!(buf.active_at_query(), Some((31, "gr".to_string())));

    // Simulating selecting Grok chip (`complete_at_mention("", ...)`):
    // strips only `@gr` while keeping exact draft text and cursor position!
    if let Some((at_idx, _)) = buf.active_at_query() {
        let cur = buf.cursor_offset();
        buf.replace_range(at_idx..cur, "", true);
    }
    assert_eq!(buf.text, "Hi, explain this architecture. ");
    assert_eq!(buf.cursor_offset(), 31);
    assert_eq!(buf.active_at_query(), None);

    // Inserting `@` mid-draft after the space at offset 4 (`"Hi, |explain..."`)
    buf.insert_text_at_cursor("now");
    buf.move_to(4); // right after "Hi, "
    buf.insert_text_at_cursor("@lm");
    assert_eq!(buf.active_at_query(), Some((4, "lm".to_string())));
    if let Some((at_idx, _)) = buf.active_at_query() {
        let cur = buf.cursor_offset();
        buf.replace_range(at_idx..cur, "", true);
    }
    assert_eq!(buf.text, "Hi, explain this architecture. now");
    assert_eq!(buf.cursor_offset(), 4);
}

// =========================================================================
// PHASE 2: Recipient Selection, @everyone Routing & Outgoing Mention Prompt
// =========================================================================

#[test]
fn recipient_routing_and_outgoing_prompt_preserve_mention_context_without_mutating_body() {
    let participants = sample_participants();
    let grok = participants.iter().find(|p| p.id == "ai-grok").unwrap().clone();
    let lms = participants.iter().find(|p| p.id == "local-lmstudio").unwrap().clone();

    // 1. Chip selected above editor (`@Grok`) + body without literal `@Grok`
    let body = "Hi, explain this architecture.";
    let selected = vec![grok.id.clone()];
    let resolved = resolve_submission_targets(
        &participants,
        &[],
        "Launch room",
        false,
        &selected,
        body,
    );
    assert!(!resolved.is_everyone);
    assert_eq!(resolved.target_ais.len(), 1);
    assert_eq!(resolved.target_ais[0].id, "ai-grok");

    // Outgoing prompt for connector prepends `@Grok `, while original `body` stays clean
    let formatted_grok = format_outgoing_ai_prompt(body, &grok, false, &selected);
    assert_eq!(formatted_grok, "@Grok Hi, explain this architecture.");

    // Multi-word display name (`LM Studio`) uses handle `@lmstudio`
    let selected_multi = vec![grok.id.clone(), lms.id.clone()];
    let formatted_lms = format_outgoing_ai_prompt(body, &lms, false, &selected_multi);
    assert_eq!(formatted_lms, "@lmstudio Hi, explain this architecture.");

    // Already inline mentioned -> do NOT duplicate prefix
    let already_inline = "Hey @grok can you inspect this?";
    assert_eq!(
        format_outgoing_ai_prompt(already_inline, &grok, false, &selected),
        already_inline
    );

    // 2. `@everyone` (AllRoomAI) targets ONLY room AI teammates (excludes humans Maya & Anurag!)
    let res_everyone = resolve_submission_targets(&participants, &[], "Launch room", true, &[], body);
    assert!(res_everyone.is_everyone);
    assert_eq!(res_everyone.target_ais.len(), 2);
    assert!(res_everyone.target_ais.iter().all(|a| a.principal_type != "HUMAN"));
    assert_eq!(
        format_outgoing_ai_prompt(body, &grok, true, &[]),
        "@everyone Hi, explain this architecture."
    );
    let inline_all = "Quick status update @everyone";
    assert_eq!(format_outgoing_ai_prompt(inline_all, &grok, true, &[]), inline_all);

    // 3. Unadded model `@Claude` NOT in room -> must NOT route to anything
    let res_unadded = resolve_submission_targets(&participants, &[], "Launch room", false, &[], "@Claude help");
    assert!(res_unadded.target_ais.is_empty());

    // 4. Empty AI room with everyone=true -> 0 AI targets, no panic
    let human_only = vec![participants[0].clone(), participants[1].clone()];
    let res_no_ais = resolve_submission_targets(&human_only, &[], "Launch room", true, &[], "hi");
    assert!(res_no_ais.target_ais.is_empty());
}

// =========================================================================
// PHASE 3: Local Model Presets, URL Validation, Vault Secrets & Live HTTP
// =========================================================================

#[test]
fn local_model_url_validation_presets_and_secret_handling() {
    // All 7 presets present including Custom Local Endpoint
    assert_eq!(ALL_LOCAL_PRESETS.len(), 7);
    assert!(ALL_LOCAL_PRESETS.contains(&LocalProviderPreset::Custom));
    assert!(ALL_LOCAL_PRESETS.contains(&LocalProviderPreset::LlamaCpp));
    assert!(ALL_LOCAL_PRESETS.contains(&LocalProviderPreset::Vllm));
    assert!(ALL_LOCAL_PRESETS.contains(&LocalProviderPreset::LocalAi));

    // Loopback URLs across localhost, 127.0.0.1, [::1], custom port & path
    assert!(validate_and_normalize_endpoint_url("http://localhost:11434", false).is_ok());
    assert!(validate_and_normalize_endpoint_url("127.0.0.1:8080/llama", false).is_ok());
    let ipv6 = validate_and_normalize_endpoint_url("http://[::1]:8000/v1", false).unwrap();
    assert!(ipv6.is_loopback);
    assert_eq!(ipv6.port, Some(8000));
    assert_eq!(ipv6.path_prefix, "/v1");

    // Host/port/path composition
    assert_eq!(
        compose_url_from_parts("http", "127.0.0.1", "8080", "api/v1").unwrap(),
        "http://127.0.0.1:8080/api/v1"
    );
    assert!(compose_url_from_parts("http", "localhost", "0", "").is_err());

    // Security rejections: non-http scheme, embedded user:pass, unapproved non-loopback
    assert!(matches!(
        validate_and_normalize_endpoint_url("javascript:alert(1)", true),
        Err(LocalEndpointError::InvalidUrl(_))
    ));
    assert!(matches!(
        validate_and_normalize_endpoint_url("http://user:secret@localhost:8080", true),
        Err(LocalEndpointError::InvalidUrl(_))
    ));
    assert!(matches!(
        validate_and_normalize_endpoint_url("http://192.168.1.50:8000", false),
        Err(LocalEndpointError::InvalidUrl(_))
    ));
    assert!(validate_and_normalize_endpoint_url("http://192.168.1.50:8000", true).is_ok());

    // Capability inference & handle slugging
    let caps = infer_capabilities_from_model_id("Qwen3-VL-32K-Instruct");
    assert!(caps.vision);
    assert!(caps.thinking);
    assert_eq!(caps.context_length, 32768);
    assert_eq!(make_local_handle("My Custom llama.cpp", "m1"), "@my-custom-llama-cpp");

    // Redaction ensures raw secret never leaks in messages/logs
    let err_msg = redact_secret("failed auth bearer sk-test-99999999 on endpoint", Some("sk-test-99999999"));
    assert!(!err_msg.contains("sk-test-99999999"));
    assert!(err_msg.contains("[REDACTED]"));

    // OS Credential storage round-trip on Windows Credential Manager
    let cred_id = format!("test-cred-{}", std::process::id());
    store_endpoint_api_key(&cred_id, "sk-local-vault-secret-42").unwrap();
    let loaded = load_endpoint_api_key(&cred_id).unwrap();
    assert_eq!(loaded.as_deref(), Some("sk-local-vault-secret-42"));
    delete_endpoint_api_key(&cred_id).unwrap();
    assert_eq!(load_endpoint_api_key(&cred_id).unwrap(), None);
}

#[derive(Clone)]
struct MockLlmState {
    expected_token: Option<String>,
    last_prompt: Arc<Mutex<Option<String>>>,
}

#[tokio::test]
async fn live_mock_local_endpoints_discover_stream_and_handle_errors() {
    // 1. Mock OpenAI-compatible server requiring bearer auth (custom port & /v1 path)
    let captured = Arc::new(Mutex::new(None::<String>));
    let state = MockLlmState {
        expected_token: Some("secret-local-token".into()),
        last_prompt: captured.clone(),
    };

    let app = Router::new()
        .route(
            "/v1/models",
            get(|State(st): State<MockLlmState>, headers: HeaderMap| async move {
                let auth = headers.get("authorization").and_then(|v| v.to_str().ok()).unwrap_or("");
                if st.expected_token.as_deref().map(|t| format!("Bearer {}", t)).as_deref() != Some(auth) {
                    return (StatusCode::UNAUTHORIZED, Json(json!({"error": "unauthorized"}))).into_response();
                }
                (
                    StatusCode::OK,
                    Json(json!({
                        "data": [
                            {"id": "qwen2.5-coder:14b", "context_length": 65536},
                            {"id": "qwen2.5-coder:14b"},
                            {"id": "deepseek-r1:8b"}
                        ]
                    })),
                )
                    .into_response()
            }),
        )
        .route(
            "/v1/chat/completions",
            post(|State(st): State<MockLlmState>, headers: HeaderMap, Json(body): Json<Value>| async move {
                let auth = headers.get("authorization").and_then(|v| v.to_str().ok()).unwrap_or("");
                if auth != "Bearer secret-local-token" {
                    return (StatusCode::UNAUTHORIZED, "unauthorized").into_response();
                }
                if let Some(p) = body.get("messages").and_then(|m| m.as_array()).and_then(|a| a.last()).and_then(|m| m.get("content")).and_then(|c| c.as_str()) {
                    *st.last_prompt.lock().unwrap() = Some(p.to_string());
                }
                let sse = concat!(
                    "data: {\"choices\":[{\"delta\":{\"content\":\"Hello \"}}]}\n\n",
                    "data: {\"choices\":[{\"delta\":{\"content\":\"from custom local!\"}}]}\n\n",
                    "data: [DONE]\n\n"
                );
                (StatusCode::OK, [("content-type", "text/event-stream")], sse).into_response()
            }),
        )
        .with_state(state);

    use axum::response::IntoResponse;
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let server_handle = tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });

    let base_url = format!("http://127.0.0.1:{}", addr.port());

    // Wrong key -> Unauthorized
    let unauth_err = test_and_discover_models(&base_url, LocalProtocol::OpenAiCompatible, Some("wrong"), false)
        .await
        .unwrap_err();
    assert!(matches!(unauth_err, LocalEndpointError::Unauthorized(_)));

    // Valid key -> discovers deduplicated models & capabilities
    let (norm, models) = test_and_discover_models(
        &format!("{}/v1", base_url),
        LocalProtocol::OpenAiCompatible,
        Some("secret-local-token"),
        false,
    )
    .await
    .unwrap();
    assert_eq!(norm.base_url, format!("{}/v1", base_url));
    assert_eq!(models.len(), 2);
    assert_eq!(models[0].id, "qwen2.5-coder:14b");
    assert_eq!(models[0].capabilities.context_length, 65536);

    // Execute streaming chat completion with mention-prefixed prompt
    let profile = LocalModelProfile {
        id: "prof-custom-1".into(),
        preset: LocalProviderPreset::Custom,
        protocol: LocalProtocol::OpenAiCompatible,
        endpoint_url: norm.base_url.clone(),
        model_id: "qwen2.5-coder:14b".into(),
        display_name: "Custom Coder".into(),
        handle: "@custom-coder".into(),
        description: "Local vLLM box".into(),
        avatar: "C".into(),
        capabilities: ModelCapabilities::default(),
        has_api_key: true,
        status: "Connected".into(),
        last_error: None,
        updated_at_ms: 1,
    };
    let client = build_local_http_client().unwrap();
    let mut chunks = Vec::new();
    let full = execute_local_chat_completion(
        &client,
        &profile,
        Some("secret-local-token"),
        Some("Be concise"),
        "@custom-coder inspect repo",
        |acc| chunks.push(acc.to_string()),
    )
    .await
    .unwrap();
    assert_eq!(full, "Hello from custom local!");
    assert!(!chunks.is_empty());
    assert_eq!(captured.lock().unwrap().as_deref(), Some("@custom-coder inspect repo"));

    // 2. Mock Ollama native server (tags + NDJSON streaming + malformed JSON check)
    let ollama_app = Router::new()
        .route(
            "/api/tags",
            get(|| async {
                Json(json!({
                    "models": [
                        {"name": "llama3.3:latest", "details": {"parameter_size": "70B", "context_length": 131072}}
                    ]
                }))
            }),
        )
        .route(
            "/api/chat",
            post(|| async {
                let ndjson = concat!(
                    "{\"message\":{\"content\":\"Ollama \"},\"done\":false}\n",
                    "{\"message\":{\"content\":\"streaming ok\"},\"done\":true}\n"
                );
                (StatusCode::OK, [("content-type", "application/x-ndjson")], ndjson)
            }),
        )
        .route("/bad/v1/models", get(|| async { (StatusCode::OK, "{not-valid-json") }));

    let ol_listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let ol_addr = ol_listener.local_addr().unwrap();
    let ol_handle = tokio::spawn(async move {
        let _ = axum::serve(ol_listener, ollama_app).await;
    });
    let ol_url = format!("http://127.0.0.1:{}", ol_addr.port());

    let (_, ol_models) = test_and_discover_models(&ol_url, LocalProtocol::OllamaNative, None, false)
        .await
        .unwrap();
    assert_eq!(ol_models.len(), 1);
    assert_eq!(ol_models[0].parameter_size.as_deref(), Some("70B"));

    let ol_prof = LocalModelProfile {
        id: "prof-ol".into(),
        preset: LocalProviderPreset::Ollama,
        protocol: LocalProtocol::OllamaNative,
        endpoint_url: ol_url.clone(),
        model_id: "llama3.3:latest".into(),
        display_name: "Ollama".into(),
        handle: "@ollama".into(),
        description: "".into(),
        avatar: "L".into(),
        capabilities: ModelCapabilities::default(),
        has_api_key: false,
        status: "Connected".into(),
        last_error: None,
        updated_at_ms: 2,
    };
    let ol_full = execute_local_chat_completion(&client, &ol_prof, None, None, "ping", |_| {})
        .await
        .unwrap();
    assert_eq!(ol_full, "Ollama streaming ok");

    // Malformed JSON gives clean error
    let bad_err = test_and_discover_models(&format!("{}/bad", ol_url), LocalProtocol::OpenAiCompatible, None, false)
        .await
        .unwrap_err();
    assert!(matches!(bad_err, LocalEndpointError::InvalidResponse(_)));

    // Unreachable port gives clear error
    let closed_err = test_and_discover_models("http://127.0.0.1:1", LocalProtocol::OpenAiCompatible, None, false)
        .await
        .unwrap_err();
    assert!(matches!(
        closed_err,
        LocalEndpointError::Unreachable(_) | LocalEndpointError::Timeout(_)
    ));

    server_handle.abort();
    ol_handle.abort();
}

// =========================================================================
// PHASE 4 & 5: Atomic Room Creation, FK Owner Recovery & Context Menus
// =========================================================================

#[test]
fn atomic_room_creation_recovers_missing_operator_id_and_persists_unicode_metadata() {
    let dir = temp_test_dir("atomic_room");
    let db_path = dir.join("chat.db");
    let db = LocalDb::open(&db_path).unwrap();

    // Passing unseeded `"usr-current-operator"` when only seeded/other rows exist must NOT leave partial room or fail FK!
    let (rid, meta) = db
        .create_room_with_metadata("Launch αβγ-2026 🚀", "Cross-agent launch war room", None, "usr-nonexistent-owner")
        .unwrap();
    assert!(!rid.is_empty());
    assert!(!meta.owner_id.is_empty());

    // Duplicate room name fails atomically without adding a second room
    let dup = db.create_room_with_metadata("launch αβγ-2026 🚀", "", None, &meta.owner_id);
    assert!(dup.is_err());

    // >60 Unicode scalar chars fails cleanly
    let too_long: String = "α".repeat(61);
    assert!(db.create_room_with_metadata(&too_long, "", None, &meta.owner_id).is_err());

    // Persistence of LocalModelProfile (zero secrets stored in SQLite!)
    let local_prof = LocalModelProfile {
        id: "local-profile-sql".into(),
        preset: LocalProviderPreset::LlamaCpp,
        protocol: LocalProtocol::OpenAiCompatible,
        endpoint_url: "http://127.0.0.1:8080".into(),
        model_id: "custom-7b".into(),
        display_name: "LlamaCpp Local".into(),
        handle: "@llamacpp".into(),
        description: "Local GPU".into(),
        avatar: "L".into(),
        capabilities: ModelCapabilities::default(),
        has_api_key: true,
        status: "Connected".into(),
        last_error: None,
        updated_at_ms: 100,
    };
    db.upsert_local_model_profile(&local_prof).unwrap();

    // Verify no plaintext credential or API key touches the SQLite database file
    let secret_probe = "sk-never-write-to-sqlite-987654";
    store_endpoint_api_key(&local_prof.id, secret_probe).unwrap();
    let db_bytes = std::fs::read(&db_path).unwrap();
    let db_text = String::from_utf8_lossy(&db_bytes);
    assert!(!db_text.contains(secret_probe));
    assert_eq!(load_endpoint_api_key(&local_prof.id).unwrap().as_deref(), Some(secret_probe));
    delete_endpoint_api_key(&local_prof.id).unwrap();

    // Workspace reload recovers room + owner participant + local model profile
    let ws = db.load_workspace_state().unwrap();
    assert!(ws.spaces.iter().any(|(t, _)| t == "Launch αβγ-2026 🚀"));
    assert_eq!(ws.local_models.len(), 1);
    assert_eq!(ws.local_models[0].id, "local-profile-sql");

    // Rename + Pin/Mute + Leave vs Disband lifecycle
    db.rename_room(&rid, "Renamed War Room").unwrap();
    let mut updated_meta = meta.clone();
    updated_meta.is_pinned = true;
    updated_meta.is_muted = true;
    db.save_room_metadata(&rid, &updated_meta).unwrap();

    let ws2 = db.load_workspace_state().unwrap();
    let renamed = ws2.room_metadata.get("Renamed War Room").unwrap();
    assert!(renamed.is_pinned);
    assert!(renamed.is_muted);
    // Pinned room rises above unpinned Launch room
    assert_eq!(ws2.spaces[0].0, "Renamed War Room");

    // Disbanding archives cleanly and never harms default Launch room
    assert!(db.archive_or_leave_room("room-global-control", &meta.owner_id, true).is_err());
    db.archive_or_leave_room(&rid, &meta.owner_id, true).unwrap();
    let ws3 = db.load_workspace_state().unwrap();
    assert!(!ws3.spaces.iter().any(|(t, _)| t == "Renamed War Room"));

    let _ = std::fs::remove_dir_all(&dir);
}

