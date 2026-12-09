use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::Arc;
use axum::body::Body;
use axum::http::{header, StatusCode};
use axum::response::Response;
use axum::routing::post;
use axum::Router;
use serde_json::json;

use global_chat_frontend::attachments::{
    prepare_sanitized_upload_path, sha256_hex, validate_and_stage_file,
};
use global_chat_frontend::capabilities::{
    evaluate_attachment_compatibility, CapabilityState, DeliveryRoutePlan,
};
use global_chat_frontend::conversation_memory::{
    assemble_local_prompt_window, build_web_rollover_summary, load_local_summary_snapshot,
    WebConversationRecord,
};
use global_chat_frontend::local_models::{
    apply_ollama_show_metadata, build_local_http_client, execute_local_chat_completion_rich,
    make_unique_local_handle, parse_lmstudio_v1_models_json, parse_ollama_tags_json,
    LocalModelProfile, LocalProtocol, LocalProviderPreset, ModelCapabilities,
};
use global_chat_frontend::persistence::LocalDb;
use global_chat_frontend::preprocessors::{
    base64_encode, extract_rtf_plain_text, prepare_attachment_for_model, PreparedPayload,
};
use global_chat_frontend::types::{UiParticipant, UiMessage};
use global_chat_frontend::webview::{BrowserAction, ProviderType, WebViewManager};

fn temp_test_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "gc-upgrade-test-{}-{}",
        tag,
        global_chat_frontend::time::uuid_simple()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn minimal_valid_png_bytes() -> Vec<u8> {
    // Minimal 1x1 PNG encoded via `image` crate so MIME, magic bytes, and pixel decoder all validate cleanly
    let img = image::RgbaImage::from_pixel(2, 2, image::Rgba([20, 180, 90, 255]));
    let mut cur = std::io::Cursor::new(Vec::new());
    image::DynamicImage::ImageRgba8(img)
        .write_to(&mut cur, image::ImageFormat::Png)
        .unwrap();
    cur.into_inner()
}

#[test]
fn test_attachment_sha256_content_addressed_categories_and_preprocessors() {
    let dir = temp_test_dir("att");
    let storage = dir.join("storage");
    let src_dir = dir.join("src");
    std::fs::create_dir_all(&src_dir).unwrap();

    // 1. Real PNG image -> SHA-256 content-addressed blob + sanitized upload copy with original filename
    let img_path = src_dir.join("WIN_20261030_22_06_39_Pro.png");
    let png_bytes = minimal_valid_png_bytes();
    std::fs::write(&img_path, &png_bytes).unwrap();
    let expected_hash = sha256_hex(&png_bytes);
    assert_eq!(expected_hash.len(), 64);

    let att_img = validate_and_stage_file(&img_path, &storage).unwrap();
    assert!(att_img.is_image);
    assert_eq!(att_img.sha256_hash, expected_hash);
    assert_eq!(att_img.category, "IMAGE");
    assert!(att_img.storage_ref.starts_with(&format!("blobs/{}/att-{}", &expected_hash[..2], expected_hash)));
    let upload_path = prepare_sanitized_upload_path(&att_img).unwrap();
    assert!(upload_path.ends_with("WIN_20261030_22_06_39_Pro.png"));
    assert!(std::path::Path::new(&upload_path).is_file());

    // 2. RTF Document + CSV + Python code extraction
    let rtf_path = src_dir.join("spec.rtf");
    std::fs::write(&rtf_path, r#"{\rtf1\ansi {\fonttbl\f0 Arial;} Hello Global Chat\par Line Two}"#).unwrap();
    let att_rtf = validate_and_stage_file(&rtf_path, &storage).unwrap();
    assert_eq!(att_rtf.mime_type, "application/rtf");
    let extracted_rtf = extract_rtf_plain_text(r#"{\rtf1\ansi {\fonttbl\f0 Arial;} Hello Global Chat\par Line Two}"#);
    assert!(extracted_rtf.contains("Hello Global Chat"));
    assert!(extracted_rtf.contains("Line Two"));
    let rtf_payloads = prepare_attachment_for_model(&att_rtf, false, false, false, 4000);
    assert!(matches!(&rtf_payloads[0], PreparedPayload::TextExtract { text, .. } if text.contains("Hello Global Chat")));

    let csv_path = src_dir.join("metrics.csv");
    std::fs::write(&csv_path, "model,latency_ms\nqwen3.5,42\n").unwrap();
    let att_csv = validate_and_stage_file(&csv_path, &storage).unwrap();
    let csv_payloads = prepare_attachment_for_model(&att_csv, false, false, false, 4000);
    assert!(matches!(&csv_payloads[0], PreparedPayload::TextExtract { text, .. } if text.contains("qwen3.5")));

    let py_path = src_dir.join("worker.py");
    std::fs::write(&py_path, "def hello():\n    return 42\n").unwrap();
    let att_py = validate_and_stage_file(&py_path, &storage).unwrap();
    let py_payloads = prepare_attachment_for_model(&att_py, false, false, false, 4000);
    assert!(matches!(&py_payloads[0], PreparedPayload::TextExtract { text, .. } if text.contains("def hello()")));

    // 3. Executable masking is strictly blocked
    let exe_path = src_dir.join("fake.png");
    std::fs::write(&exe_path, b"MZ\x90\x00\x03\x00\x00\x00").unwrap();
    assert!(validate_and_stage_file(&exe_path, &storage).is_err());

    // 4. Non-vision model rejects image in capability evaluator unless Vision Override enabled
    let qwen_profile = LocalModelProfile {
        id: "loc-qwen".into(),
        preset: LocalProviderPreset::LmStudio,
        protocol: LocalProtocol::OpenAiCompatible,
        endpoint_url: "http://127.0.0.1:1234".into(),
        model_id: "qwen3.5-9b-uncensored-hauhaucs-aggressive".into(),
        display_name: "Qwen 3.5 Local".into(),
        handle: "@qwen3-5".into(),
        description: "".into(),
        avatar: "L".into(),
        capabilities: ModelCapabilities {
            vision: false,
            vision_probed: Some(false),
            ..Default::default()
        },
        has_api_key: false,
        status: "Connected".into(),
        last_error: None,
        updated_at_ms: 1,
    };
    let participants = vec![
        UiParticipant {
            id: "loc-qwen".into(),
            display_name: "Qwen 3.5 Local".into(),
            handle: "@qwen3-5".into(),
            principal_type: "EXTERNAL_AGENT".into(),
            role_title: "Local".into(),
            provider_model: "Local: Qwen 3.5 Local (qwen3.5-9b-uncensored-hauhaucs-aggressive)".into(),
            is_online: true,
        },
        UiParticipant {
            id: "web-grok".into(),
            display_name: "Grok".into(),
            handle: "@grok".into(),
            principal_type: "EXTERNAL_AGENT".into(),
            role_title: "Web".into(),
            provider_model: "Grok (Web)".into(),
            is_online: true,
        },
    ];
    let rep_no_override = evaluate_attachment_compatibility(
        &participants,
        &[qwen_profile.clone()],
        &[att_img.clone()],
        &HashSet::new(),
    );
    assert!(rep_no_override.has_blocked);
    let qwen_entry = rep_no_override.entries.iter().find(|e| e.recipient_id == "loc-qwen").unwrap();
    assert_eq!(qwen_entry.capability_state, CapabilityState::Unsupported);
    assert_eq!(qwen_entry.route, DeliveryRoutePlan::BlockedIncompatible);
    assert!(qwen_entry.can_override_vision);

    let grok_entry = rep_no_override.entries.iter().find(|e| e.recipient_id == "web-grok").unwrap();
    assert_eq!(grok_entry.route, DeliveryRoutePlan::NativeBrowserUpload);

    // Enabling vision override unlocks MultimodalVisionImage and Vision base64 payload encoding
    let mut ov = HashSet::new();
    ov.insert("loc-qwen".to_string());
    let rep_with_ov = evaluate_attachment_compatibility(
        &participants,
        &[qwen_profile],
        &[att_img.clone()],
        &ov,
    );
    assert!(!rep_with_ov.has_blocked);
    let vis_payload = prepare_attachment_for_model(&att_img, true, false, false, 4000);
    assert!(matches!(&vis_payload[0], PreparedPayload::ImageBase64 { mime_type, base64_data, .. } if mime_type == "image/png" && !base64_data.is_empty()));
    assert!(!base64_encode(b"abc").is_empty());

    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn test_lmstudio_v1_and_ollama_show_capability_discovery_parsing() {
    // 1. LM Studio /api/v1/models parsing: accurately distinguishes VLM vs non-vision LLM & loaded parallel slots
    let lms_body = json!({
        "models": [
            {
                "type": "llm",
                "key": "qwen3.5-9b-uncensored-hauhaucs-aggressive",
                "display_name": "Qwen 3.5 9B Uncensored",
                "params_string": "9B",
                "quantization": { "name": "Q4_K_M" },
                "capabilities": { "vision": false, "trained_for_tool_use": true },
                "max_context_length": 65536,
                "loaded_instances": [
                    { "id": "qwen3.5-9b-uncensored-hauhaucs-aggressive:2", "config": { "context_length": 32768, "parallel": 4 } }
                ]
            },
            {
                "type": "vlm",
                "key": "qwen2.5-vl-7b",
                "display_name": "Qwen2.5 VL 7B",
                "capabilities": { "vision": true, "trained_for_tool_use": false },
                "max_context_length": 32768,
                "loaded_instances": []
            },
            {
                "type": "embedding",
                "key": "text-embedding-nomic",
                "display_name": "Nomic Embed"
            }
        ]
    });
    let parsed = parse_lmstudio_v1_models_json(&lms_body).unwrap();
    assert_eq!(parsed.len(), 2); // embedding filtered out cleanly
    let q9 = parsed.iter().find(|m| m.id.contains("qwen3.5")).unwrap();
    assert!(!q9.capabilities.vision);
    assert_eq!(q9.capabilities.vision_probed, Some(false));
    assert!(q9.capabilities.tools);
    assert_eq!(q9.capabilities.context_length, 32768);
    assert_eq!(q9.capabilities.max_concurrent_requests, 4);
    assert_eq!(q9.loaded_instances, vec!["qwen3.5-9b-uncensored-hauhaucs-aggressive:2"]);

    let vlm = parsed.iter().find(|m| m.id == "qwen2.5-vl-7b").unwrap();
    assert!(vlm.capabilities.vision);
    assert_eq!(vlm.capabilities.vision_probed, Some(true));

    // 2. Ollama /api/tags + /api/show enrichment
    let tags = json!({
        "models": [
            { "name": "llama3.2-vision:11b", "details": { "parameter_size": "11B" } },
            { "name": "qwen3:8b", "details": { "parameter_size": "8B" } }
        ]
    });
    let mut ol = parse_ollama_tags_json(&tags).unwrap();
    apply_ollama_show_metadata(
        &mut ol[0],
        &json!({
            "capabilities": ["completion", "vision", "tools"],
            "model_info": { "llama.context_length": 131072 }
        }),
    );
    apply_ollama_show_metadata(
        &mut ol[1],
        &json!({
            "capabilities": ["completion", "tools", "thinking"],
            "model_info": { "qwen3.context_length": 40960 }
        }),
    );
    assert!(ol[0].capabilities.vision);
    assert_eq!(ol[0].capabilities.context_length, 131072);
    assert!(!ol[1].capabilities.vision);
    assert_eq!(ol[1].capabilities.vision_probed, Some(false));
    assert!(ol[1].capabilities.thinking);
    assert_eq!(ol[1].capabilities.context_length, 40960);

    // 3. Unique handle assignment for multiple models on same provider
    let used = vec!["@qwen".to_string(), "@qwen-2".to_string()];
    assert_eq!(make_unique_local_handle("@qwen", &used), "@qwen-3");
}

#[tokio::test]
async fn test_local_streaming_partial_preservation_non_stream_fallback_and_concurrent_models() {
    async fn mock_chat(
        axum::extract::Json(body): axum::extract::Json<serde_json::Value>,
    ) -> Response {
        let model = body.get("model").and_then(|v| v.as_str()).unwrap_or("");
        let stream_req = body.get("stream").and_then(|v| v.as_bool()).unwrap_or(false);

        if model == "mid-drop-model" {
            // Emit valid headers + two SSE chunks over wire first, then yield a TCP stream I/O error mid-generation
            let (tx, rx) = tokio::sync::mpsc::channel::<Result<axum::body::Bytes, std::io::Error>>(8);
            tokio::spawn(async move {
                let _ = tx
                    .send(Ok(axum::body::Bytes::from_static(
                        b"data: {\"choices\":[{\"delta\":{\"content\":\"Partial hello \"}}]}\r\n\r\n",
                    )))
                    .await;
                tokio::time::sleep(std::time::Duration::from_millis(20)).await;
                let _ = tx
                    .send(Ok(axum::body::Bytes::from_static(
                        b"data: {\"choices\":[{\"delta\":{\"content\":\"from Qwen\"}}]}\n\n",
                    )))
                    .await;
                tokio::time::sleep(std::time::Duration::from_millis(20)).await;
                let _ = tx
                    .send(Err(std::io::Error::new(
                        std::io::ErrorKind::UnexpectedEof,
                        "simulated tcp reset",
                    )))
                    .await;
            });
            return Response::builder()
                .status(StatusCode::OK)
                .header(header::CONTENT_TYPE, "text/event-stream")
                .body(Body::from_stream(tokio_stream::wrappers::ReceiverStream::new(rx)))
                .unwrap();
        }

        if model == "fallback-model" {
            if stream_req {
                let (tx, rx) = tokio::sync::mpsc::channel::<Result<axum::body::Bytes, std::io::Error>>(4);
                tokio::spawn(async move {
                    tokio::time::sleep(std::time::Duration::from_millis(15)).await;
                    let _ = tx
                        .send(Err(std::io::Error::new(
                            std::io::ErrorKind::InvalidData,
                            "bad sse chunk",
                        )))
                        .await;
                });
                return Response::builder()
                    .status(StatusCode::OK)
                    .header(header::CONTENT_TYPE, "text/event-stream")
                    .body(Body::from_stream(tokio_stream::wrappers::ReceiverStream::new(rx)))
                    .unwrap();
            } else {
                let json_body = json!({
                    "choices": [{ "message": { "content": "Non-stream fallback succeeded!" } }]
                })
                .to_string();
                return Response::builder()
                    .status(StatusCode::OK)
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(json_body))
                    .unwrap();
            }
        }

        if model == "failing-model" {
            return Response::builder()
                .status(StatusCode::INTERNAL_SERVER_ERROR)
                .body(Body::from(r#"{"error":{"message":"Out of VRAM on slot 1"}}"#))
                .unwrap();
        }

        // Concurrent healthy model echoing multimodal / history awareness
        let has_img = body
            .get("messages")
            .and_then(|m| m.as_array())
            .and_then(|a| a.last())
            .and_then(|last| last.get("content"))
            .and_then(|c| c.as_array())
            .is_some();
        let reply = if has_img {
            "Vision payload received cleanly."
        } else {
            "Healthy SSE stream ok."
        };
        let sse = format!(
            "data: {{\"choices\":[{{\"delta\":{{\"reasoning_content\":\"<thought>\",\"content\":\"\"}}}}]}}\n\n\
             data: {{\"choices\":[{{\"delta\":{{\"content\":\"{}\"}}}}]}}\n\n\
             data: [DONE]\n\n",
            reply
        );
        Response::builder()
            .status(StatusCode::OK)
            .header(header::CONTENT_TYPE, "text/event-stream")
            .body(Body::from(sse))
            .unwrap()
    }

    let app = Router::new().route("/v1/chat/completions", post(mock_chat));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });

    let base_url = format!("http://127.0.0.1:{}", addr.port());
    let client = build_local_http_client().unwrap();

    let mk_prof = |id: &str, model: &str| LocalModelProfile {
        id: id.into(),
        preset: LocalProviderPreset::LmStudio,
        protocol: LocalProtocol::OpenAiCompatible,
        endpoint_url: base_url.clone(),
        model_id: model.into(),
        display_name: model.into(),
        handle: format!("@{}", id),
        description: "".into(),
        avatar: "L".into(),
        capabilities: ModelCapabilities {
            vision: true,
            ..Default::default()
        },
        has_api_key: false,
        status: "Connected".into(),
        last_error: None,
        updated_at_ms: 1,
    };

    // 1. Mid-stream interruption MUST preserve partial tokens without wiping them out!
    let mut streamed = Vec::new();
    let mid_res = execute_local_chat_completion_rich(
        &client,
        &mk_prof("p-mid", "mid-drop-model"),
        None,
        None,
        &[],
        "hi",
        &[],
        |acc| streamed.push(acc.to_string()),
    )
    .await
    .unwrap();
    assert!(mid_res.interrupted);
    assert_eq!(mid_res.text, "Partial hello from Qwen");
    assert!(mid_res.interrupt_reason.unwrap().contains("Stream interrupted"));

    // 2. Early stream decode error before first token automatically retries with stream:false!
    let fb_res = execute_local_chat_completion_rich(
        &client,
        &mk_prof("p-fb", "fallback-model"),
        None,
        None,
        &[],
        "hi",
        &[],
        |_| {},
    )
    .await
    .unwrap();
    assert!(!fb_res.interrupted);
    assert!(fb_res.used_non_stream_fallback);
    assert_eq!(fb_res.text, "Non-stream fallback succeeded!");

    // 3. Two models on same provider run concurrently; failure of one NEVER affects the other!
    let p_fail = mk_prof("p-fail", "failing-model");
    let p_ok = mk_prof("p-ok", "qwen-vision-ok");
    assert_eq!(p_fail.provider_connection_id(), p_ok.provider_connection_id());
    assert_ne!(p_fail.id, p_ok.id);

    let img_payload = [global_chat_frontend::local_models::LocalAttachmentImage {
        mime_type: "image/png".into(),
        base64_data: base64_encode(&minimal_valid_png_bytes()),
    }];
    let (r_fail, r_ok) = tokio::join!(
        execute_local_chat_completion_rich(&client, &p_fail, None, None, &[], "hi", &[], |_| {}),
        execute_local_chat_completion_rich(&client, &p_ok, None, None, &[], "describe image", &img_payload, |_| {}),
    );
    assert!(r_fail.is_err());
    let ok_out = r_ok.unwrap();
    assert!(ok_out.text.contains("Vision payload received cleanly."));
}

#[tokio::test]
async fn test_independent_web_conversation_tabs_upload_rollover_and_persistence() {
    let dir = temp_test_dir("web-multi");
    let db_path = dir.join("global_chat.db");
    let db = LocalDb::open(&db_path).unwrap();

    let profiles_dir = dir.join("browser_profiles");
    let wm = Arc::new(WebViewManager::with_config(profiles_dir.clone(), false));

    // Seed real Chromium SQLite Cookies DB so SessionVerifier recognizes Grok as Authenticated
    let network_dir = profiles_dir.join("grok").join("Default").join("Network");
    std::fs::create_dir_all(&network_dir).unwrap();
    let cookie_db = network_dir.join("Cookies");
    {
        let conn = rusqlite::Connection::open(&cookie_db).unwrap();
        conn.execute_batch(
            "CREATE TABLE cookies (
                creation_utc INTEGER NOT NULL,
                host_key TEXT NOT NULL,
                name TEXT NOT NULL,
                value TEXT NOT NULL,
                expires_utc INTEGER NOT NULL
            );",
        )
        .unwrap();
        conn.execute(
            "INSERT INTO cookies (creation_utc, host_key, name, value, expires_utc)
             VALUES (1, '.grok.com', 'sso', 'valid-token', 0)",
            [],
        )
        .unwrap();
    }

    let mut diag = global_chat_frontend::types::StructuredDiagnostics {
        correlation_id: "c1".into(),
        provider_id: "grok".into(),
        participant_id: Some("ai-grok".into()),
        visibility: global_chat_frontend::types::WindowVisibility::Hidden,
        ..Default::default()
    };

    let ses = wm
        .ensure_session_ready_for_prompt(ProviderType::Grok, Some("ai-grok".into()), None, &mut diag)
        .await
        .unwrap();

    // Create staged image for Room A upload verification
    let src_img = dir.join("diagram.png");
    std::fs::write(&src_img, minimal_valid_png_bytes()).unwrap();
    let staged = validate_and_stage_file(&src_img, &dir.join("blobs")).unwrap();
    let clean_path = prepare_sanitized_upload_path(&staged).unwrap();

    // Room A (`room-1::ai-grok`) uploads real file & submits
    let up_a = wm
        .execute_conversation_action(
            &ses.session_id,
            "room-1::ai-grok",
            None,
            None,
            BrowserAction::UploadFiles {
                files: vec![(clean_path, staged.filename.clone())],
            },
        )
        .await
        .unwrap();
    assert!(up_a.success);

    wm.execute_conversation_action(
        &ses.session_id,
        "room-1::ai-grok",
        None,
        None,
        BrowserAction::TypeText {
            selector: "prompt".into(),
            text: "Room 1 image prompt".into(),
        },
    )
    .await
    .unwrap();
    wm.execute_conversation_action(
        &ses.session_id,
        "room-1::ai-grok",
        None,
        None,
        BrowserAction::Submit { selector: "send".into() },
    )
    .await
    .unwrap();

    let url_a = wm
        .execute_conversation_action(&ses.session_id, "room-1::ai-grok", None, None, BrowserAction::GetCurrentThreadUrl)
        .await
        .unwrap()
        .data
        .unwrap();
    let url_b = wm
        .execute_conversation_action(&ses.session_id, "dm-grok::ai-grok", None, None, BrowserAction::GetCurrentThreadUrl)
        .await
        .unwrap()
        .data
        .unwrap();
    let str_a = url_a.get("url").and_then(|v| v.as_str()).unwrap().to_string();
    let str_b = url_b.get("url").and_then(|v| v.as_str()).unwrap().to_string();
    assert_ne!(str_a, str_b);

    // Failed upload on missing file MUST fail cleanly BEFORE submit
    let bad_up = wm
        .execute_conversation_action(
            &ses.session_id,
            "room-1::ai-grok",
            None,
            None,
            BrowserAction::UploadFiles {
                files: vec![(dir.join("missing.png").to_string_lossy().to_string(), "missing.png".into())],
            },
        )
        .await
        .unwrap();
    assert!(!bad_up.success);

    // Trigger rollover ONLY in Room A while DM remains at Epoch #1
    let rolled = wm
        .execute_conversation_action(&ses.session_id, "room-1::ai-grok", None, None, BrowserAction::StartNewConversation)
        .await
        .unwrap()
        .data
        .unwrap();
    assert_eq!(rolled.get("epoch").and_then(|v| v.as_u64()), Some(2));
    let rollover_prompt = build_web_rollover_summary("Launch room", "Grok", &[("Operator".into(), "Initial msg".into())], 2);
    assert!(rollover_prompt.contains("Epoch #2"));

    // Persist web conversation session & verify reload across app restart
    let mut rec_a = WebConversationRecord::new("room-1", "ai-grok", "grok", 28_000);
    rec_a.provider_thread_url = rolled.get("url").and_then(|v| v.as_str()).unwrap().to_string();
    rec_a.cdp_target_id = rolled.get("cdp_target_id").and_then(|v| v.as_str()).unwrap().to_string();
    rec_a.active_epoch = 2;
    rec_a.rolled_over_from_url = str_a.clone();
    db.upsert_web_conversation_session(&rec_a).unwrap();

    drop(db);
    let db_reopened = LocalDb::open(&db_path).unwrap();
    let ws = db_reopened.load_workspace_state().unwrap();
    let loaded = ws
        .web_sessions
        .iter()
        .find(|w| w.session_key == "room-1::ai-grok")
        .unwrap();
    assert_eq!(loaded.active_epoch, 2);
    assert_eq!(loaded.rolled_over_from_url, str_a);

    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn test_local_4_exchange_rolling_window_and_atomic_markdown_compaction() {
    let dir = temp_test_dir("local-mem");
    let db_path = dir.join("chat.db");
    let db = LocalDb::open(&db_path).unwrap();
    let storage = dir.join("app_data");

    // Simulate 6 completed turns in room_1 and 1 turn in room_2 for the same local agent
    for turn in 1..=6 {
        db.record_local_exchange(
            "room_1",
            "local-qwen",
            &format!("u-{}", turn),
            &format!("a-{}", turn),
            &format!("Turn {} decision: must use Rust GPUI with limit {}", turn, turn * 10),
            &format!("Acknowledged turn {} with detailed response.", turn),
            if turn == 2 { "spec.pdf" } else { "" },
            true,
        )
        .unwrap();
    }
    db.record_local_exchange(
        "room_2",
        "local-qwen",
        "u-other",
        "a-other",
        "Completely separate room 2 topic",
        "Room 2 isolated reply",
        "",
        true,
    )
    .unwrap();

    let room1_exchanges = db.load_completed_local_exchanges("room_1", "local-qwen").unwrap();
    assert_eq!(room1_exchanges.len(), 6);

    let (summary_opt, pairs, snap_opt) = assemble_local_prompt_window(
        &storage,
        "room_1",
        "Launch room",
        "local-qwen",
        "Qwen Local",
        "qwen3.5-9b",
        32768,
        &room1_exchanges,
    );

    // Exactly latest 4 exchanges = 8 message turns (user+assistant pairs 3, 4, 5, 6) preserved verbatim!
    assert_eq!(pairs.len(), 8);
    assert!(pairs[0].1.contains("Turn 3 decision"));
    assert!(pairs[7].1.contains("Acknowledged turn 6"));

    // Exchanges 1..=2 MUST be compacted into conversation_summary.md + summary_metadata.json!
    let summary_md = summary_opt.unwrap();
    assert!(summary_md.contains("Turn #1"));
    assert!(summary_md.contains("Turn #2"));
    assert!(summary_md.contains("spec.pdf"));
    let snap = snap_opt.unwrap();
    assert_eq!(snap.metadata.version, 1);
    assert_eq!(snap.metadata.last_summarized_seq, 2);
    assert_eq!(snap.metadata.retained_recent_exchanges, 4);
    assert!(std::path::Path::new(&snap.summary_path).is_file());
    assert!(std::path::Path::new(&snap.metadata_path).is_file());

    // Reload directly from disk and verify room_2 never bled into room_1
    let disk_snap = load_local_summary_snapshot(&storage, "room_1", "local-qwen").unwrap();
    assert!(!disk_snap.summary_md.contains("Completely separate room 2 topic"));
    assert!(load_local_summary_snapshot(&storage, "room_2", "local-qwen").is_none());

    // Add 7th exchange -> incremental compaction only folds Exchange #3 and keeps #4..=#7 verbatim
    db.record_local_exchange(
        "room_1",
        "local-qwen",
        "u-7",
        "a-7",
        "Turn 7 question?",
        "Turn 7 answer",
        "",
        true,
    )
    .unwrap();
    let room1_exchanges_7 = db.load_completed_local_exchanges("room_1", "local-qwen").unwrap();
    let (summary_2, pairs_2, snap_2) = assemble_local_prompt_window(
        &storage,
        "room_1",
        "Launch room",
        "local-qwen",
        "Qwen Local",
        "qwen3.5-9b",
        32768,
        &room1_exchanges_7,
    );
    assert_eq!(pairs_2.len(), 8);
    assert!(pairs_2[0].1.contains("Turn 4 decision"));
    assert!(summary_2.unwrap().contains("Turn #3"));
    assert_eq!(snap_2.unwrap().metadata.version, 2);

    // Tight model context limit (e.g. 256 tokens) trims cleanly without overflowing
    let (_, tight_pairs, _) = assemble_local_prompt_window(
        &storage,
        "room_1",
        "Launch room",
        "local-qwen",
        "Qwen Local",
        "qwen3.5-9b",
        256,
        &room1_exchanges_7,
    );
    assert!(tight_pairs.len() < 8);

    // Silence unused UiMessage import check cleanly
    let _msg_check = UiMessage::default();

    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn test_ai_card_badge_resolution_preserves_grok_system_and_failure_badges() {
    use global_chat_frontend::components::messages::resolve_ai_card_theme;

    let (icon_grok, _, _, _, _, badge_grok, _, _, _) =
        resolve_ai_card_theme("Grok", "GROK", Some("Completed"));
    assert_eq!(badge_grok, "GROK");
    assert_ne!(icon_grok, "⚡");

    let (icon_fail, _, _, _, _, badge_fail, _, _, _) =
        resolve_ai_card_theme("Grok", "DELIVERY FAILED", Some("Failed"));
    assert_eq!(icon_fail, "⚠");
    assert_eq!(badge_fail, "DELIVERY FAILED");

    let (icon_sys, _, _, _, _, badge_sys, _, _, _) =
        resolve_ai_card_theme("System", "SYSTEM", None);
    assert_eq!(icon_sys, "⚙");
    assert_eq!(badge_sys, "SYSTEM");

    let (icon_lms, _, _, _, _, badge_lms, _, _, _) =
        resolve_ai_card_theme("LM Studio", "LM STUDIO", Some("Completed"));
    assert_eq!(icon_lms, "⚡");
    assert_eq!(badge_lms, "LM STUDIO");

    let (_, _, _, _, _, badge_fallback, _, _, _) =
        resolve_ai_card_theme("Local Runner", "", Some("Completed"));
    assert_eq!(badge_fallback, "LOCAL RIG");
}

#[test]
fn test_cdp_tab_fragmented_websocket_reassembly_and_pong() {
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use global_chat_frontend::webview::tab_session::TabCdpConn;

    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();

    let server = std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut hs = [0u8; 2048];
        let _ = stream.read(&mut hs);
        let reply_hs = "HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: dummy==\r\n\r\n";
        stream.write_all(reply_hs.as_bytes()).unwrap();

        // Read masked client WS frame for Runtime.evaluate id=1
        let mut hdr = [0u8; 2];
        stream.read_exact(&mut hdr).unwrap();
        let lcode = hdr[1] & 0x7f;
        let plen = if lcode == 126 {
            let mut ext = [0u8; 2];
            stream.read_exact(&mut ext).unwrap();
            u16::from_be_bytes(ext) as usize
        } else {
            lcode as usize
        };
        let mut mask = [0u8; 4];
        stream.read_exact(&mut mask).unwrap();
        let mut body = vec![0u8; plen];
        stream.read_exact(&mut body).unwrap();

        let write_srv_frame = |s: &mut std::net::TcpStream, first_byte: u8, payload: &[u8]| {
            let mut f = vec![first_byte];
            if payload.len() < 126 {
                f.push(payload.len() as u8);
            } else {
                f.push(126);
                f.extend_from_slice(&(payload.len() as u16).to_be_bytes());
            }
            f.extend_from_slice(payload);
            s.write_all(&f).unwrap();
        };

        // 1. Send an async CDP event before replying
        write_srv_frame(&mut stream, 0x81, br#"{"method":"Page.fileChooserOpened","params":{"backendNodeId":77}}"#);
        // 2. Send a WebSocket Ping (client must Pong and keep waiting)
        write_srv_frame(&mut stream, 0x89, b"hb");
        // Verify Pong arrives back
        let mut pong_hdr = [0u8; 2];
        stream.read_exact(&mut pong_hdr).unwrap();
        assert_eq!(pong_hdr[0] & 0x0f, 0xA);
        let pl = (pong_hdr[1] & 0x7f) as usize;
        let mut pong_rest = vec![0u8; 4 + pl];
        stream.read_exact(&mut pong_rest).unwrap();

        // 3. Send a fragmented text response across 2 frames: (FIN=0, 0x1) + (FIN=1, 0x0)
        let full = br#"{"id":1,"result":{"result":{"type":"string","value":"{\"ok\":true,\"frag\":\"reassembled\"}"}}}"#;
        let mid = full.len() / 2;
        write_srv_frame(&mut stream, 0x01, &full[..mid]);
        write_srv_frame(&mut stream, 0x80, &full[mid..]);
    });

    let ws_url = format!("ws://127.0.0.1:{}/devtools/page/tab-1", port);
    let mut conn = TabCdpConn::connect_ws(port, "tab-1", &ws_url).unwrap();
    let val = conn.eval_json("1+1").unwrap();
    assert_eq!(val["ok"].as_bool(), Some(true));
    assert_eq!(val["frag"].as_str(), Some("reassembled"));
    server.join().unwrap();
}

#[tokio::test]
#[ignore = "Launches installed Edge; run explicitly on an interactive Windows host"]
async fn test_headless_edge_grok_upload_guard_user_bubble_exclusion_and_single_upload() {
    use global_chat_frontend::webview::{dom_ext::DomExtScripts, dom_scripts::DomScripts, tab_session::TabCdpConn};

    let edge_path = [
        r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe",
        r"C:\Program Files\Microsoft\Edge\Application\msedge.exe",
    ]
    .into_iter()
    .map(PathBuf::from)
    .find(|p| p.exists());
    let Some(edge_path) = edge_path else {
        return;
    };

    let dir = temp_test_dir("edge-grok");
    let src_img = dir.join("probe.png");
    std::fs::write(&src_img, minimal_valid_png_bytes()).unwrap();
    let staged = validate_and_stage_file(&src_img, &dir.join("blobs")).unwrap();
    let upload_path = prepare_sanitized_upload_path(&staged).unwrap();

    let html = r#"<!doctype html><html><body>
      <div class="message-bubble" data-testid="user-message">You
@everyone hi</div>
      <form data-composer="">
        <div data-testid="attachment-chips" id="chips">
          <div data-attachment="" data-state="uploading" data-variant="media">
            <span>Uploading…</span>
            <button type="button" aria-label="Remove stale.png" onclick="this.parentElement.remove(); document.getElementById('sendBtn').setAttribute('aria-label', 'Submit');">x</button>
          </div>
        </div>
        <div class="tiptap ProseMirror" contenteditable="true" aria-label="Message Grok">@everyone old</div>
        <button id="sendBtn" type="submit" aria-label="Sends when the upload finishes" data-composer-action="send">Send</button>
      </form>
      <input id="fileInp" class="hidden" multiple type="file" />
      <script>
        window.__changeCount = 0;
        const inp = document.getElementById('fileInp');
        inp.addEventListener('change', () => {
          window.__changeCount++;
          const chips = document.getElementById('chips');
          for (const f of inp.files) {
            const d = document.createElement('div');
            d.setAttribute('data-attachment', '');
            d.setAttribute('data-state', 'ready');
            d.innerHTML = `<img alt="${f.name}" src="https://assets.grok.com/test.png" width="40" height="40"><button type="button" aria-label="Remove ${f.name}" onclick="this.parentElement.remove()">x</button>`;
            chips.appendChild(d);
          }
          document.getElementById('sendBtn').setAttribute('aria-label', 'Submit');
        });
      </script>
    </body></html>"#;

    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let http_port = listener.local_addr().unwrap().port();
    let page_html = html.to_string();
    let app = axum::Router::new().route(
        "/",
        axum::routing::get(move || {
            let body = page_html.clone();
            async move { axum::response::Html(body) }
        }),
    );
    tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });

    let profile_dir = dir.join("edge_prof");
    std::fs::create_dir_all(&profile_dir).unwrap();
    let mut child = std::process::Command::new(edge_path)
        .arg(format!("--user-data-dir={}", profile_dir.display()))
        .arg("--headless=new")
        .arg("--remote-debugging-port=0")
        .arg("--no-first-run")
        .arg("--no-default-browser-check")
        .arg(format!("http://127.0.0.1:{}/", http_port))
        .spawn()
        .expect("spawn headless Edge");

    let mut tab_opt = None;
    for _ in 0..40 {
        if let Some(port) = global_chat_frontend::webview::cdp::is_cdp_alive(&profile_dir) {
            if let Ok(targets) = global_chat_frontend::webview::cdp::list_targets(port) {
                if let Some(t) = targets.iter().find(|t| t.target_type == "page" && t.url.contains(&http_port.to_string())) {
                    if let Some(ws) = t.web_socket_debugger_url.as_deref() {
                        if let Ok(conn) = TabCdpConn::connect_ws(port, &t.id, ws) {
                            tab_opt = Some(conn);
                            break;
                        }
                    }
                }
            }
        }
        tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    }

    let mut tab = tab_opt.expect("Headless Edge CDP connection must succeed");
    tokio::time::sleep(std::time::Duration::from_millis(450)).await;
    // 1. Stuck uploading chip + "Sends when the upload finishes" must BLOCK submit_prompt & flag pending=true
    let v_busy = tab
        .eval_json(&DomExtScripts::verify_uploaded_attachments(&["stale.png".into()], 0))
        .unwrap();
    assert_eq!(v_busy["pending"].as_bool(), Some(true));
    assert_eq!(v_busy["verified"].as_bool(), Some(false));

    let blocked_sub = tab.eval_json(&DomScripts::submit_prompt(ProviderType::Grok)).unwrap();
    assert_eq!(blocked_sub["success"].as_bool(), Some(false));
    assert_eq!(blocked_sub["upload_pending"].as_bool(), Some(true));

    // 2. Grok user-message bubble MUST NOT be mistaken for an assistant turn
    let no_assistant = tab
        .eval_json(&DomScripts::read_newest_response(ProviderType::Grok))
        .unwrap();
    assert_eq!(no_assistant["found"].as_bool(), Some(false));

    // 3. upload_files_real clears the stuck stale chip and triggers SINGLE upload (`window.__changeCount === 1`)
    let up_res = tab
        .upload_files_real(ProviderType::Grok, &[(upload_path, "probe.png".into())])
        .unwrap();
    assert_eq!(up_res["verified"].as_bool(), Some(true));
    let cnt = tab.eval_json("window.__changeCount").unwrap();
    assert_eq!(cnt.as_u64(), Some(1), "Must fire upload change handler exactly once, not twice");

    // 4. type_text replaces "@everyone old" cleanly without leaving old text behind, and submit_prompt succeeds
    let escaped = serde_json::to_string("@Grok describe image").unwrap();
    let typed = tab.eval_json(&DomScripts::type_text(&escaped, ProviderType::Grok)).unwrap();
    assert_eq!(typed["success"].as_bool(), Some(true));
    let sub_ok = tab.eval_json(&DomScripts::submit_prompt(ProviderType::Grok)).unwrap();
    assert_eq!(sub_ok["success"].as_bool(), Some(true));

    let _ = child.kill();
    let _ = child.wait();
    let _ = std::fs::remove_dir_all(dir);
}

#[tokio::test]
async fn test_issue2_separated_thinking_final_tools_cancel_memory_and_concurrency() {
    use std::sync::atomic::{AtomicBool, Ordering};
    use global_chat_frontend::local_models::{
        execute_local_chat_completion_events, LocalStreamBuffers, LocalStreamEvent,
        SseStreamParser,
    };

    // 1. Verify LM Studio /api/v1/models extracts capabilities.reasoning -> capabilities.thinking
    let lms_models = json!({
        "models": [{
            "type": "llm",
            "id": "ornith-1.0-9b",
            "display_name": "Ornith 9B",
            "capabilities": { "reasoning": true, "vision": false, "trained_for_tool_use": true },
            "max_context_length": 32768
        }]
    });
    let parsed_lms = parse_lmstudio_v1_models_json(&lms_models).unwrap();
    assert!(parsed_lms[0].capabilities.thinking, "LM Studio reasoning capability must map to capabilities.thinking");

    // 2. Verify LM Studio native /api/v1/chat SSE events keep reasoning and message strictly separated
    let mut native_parser = SseStreamParser::new(LocalProtocol::OpenAiCompatible);
    let native_sse_lines = [
        "event: reasoning.start",
        "data: {\"type\":\"reasoning.start\"}",
        "",
        "event: reasoning.delta",
        "data: {\"type\":\"reasoning.delta\",\"content\":\"Step 1: analyze.\\n\"}",
        "",
        "event: reasoning.delta",
        "data: {\"type\":\"reasoning.delta\",\"content\":\"Step 2: verify.\"}",
        "",
        "event: reasoning.end",
        "data: {\"type\":\"reasoning.end\"}",
        "",
        "event: message.start",
        "data: {\"type\":\"message.start\"}",
        "",
        "event: message.delta",
        "data: {\"type\":\"message.delta\",\"content\":\"Final **answer** is 42.\"}",
        "",
        "event: message.end",
        "data: {\"type\":\"message.end\"}",
        "",
        "event: chat.end",
        "data: {\"type\":\"chat.end\",\"result\":{\"stats\":{\"tokens_per_second\":38.5}}}",
    ];
    let mut saw_events = Vec::new();
    for line in native_sse_lines {
        saw_events.extend(native_parser.feed_line(line));
    }
    saw_events.extend(native_parser.finish());
    assert!(saw_events.iter().any(|e| matches!(e, LocalStreamEvent::ThinkingStarted)));
    assert!(saw_events.iter().any(|e| matches!(e, LocalStreamEvent::ThinkingCompleted)));
    assert!(saw_events.iter().any(|e| matches!(e, LocalStreamEvent::ResponseStarted)));
    assert!(saw_events.iter().any(|e| matches!(e, LocalStreamEvent::ResponseCompleted)));
    assert_eq!(native_parser.buffers.thinking_buffer, "Step 1: analyze.\nStep 2: verify.");
    assert_eq!(native_parser.buffers.final_response_buffer, "Final **answer** is 42.");
    assert_eq!(native_parser.buffers.generation_status, "completed");

    // 3. Verify literal `<think>` text inside `delta.content` is NOT stripped by regex heuristics
    let mut literal_parser = SseStreamParser::new(LocalProtocol::OpenAiCompatible);
    let _ = literal_parser.feed_line("data: {\"choices\":[{\"delta\":{\"content\":\"Example tag: `<think>` should remain.\"},\"finish_reason\":\"stop\"}]}");
    assert_eq!(literal_parser.buffers.thinking_buffer, "");
    assert_eq!(literal_parser.buffers.final_response_buffer, "Example tag: `<think>` should remain.");

    // 4. Mock server testing:
    //    (a) OpenAI /v1/chat/completions reasoning_content + content + tool_calls
    //    (b) Thinking-only empty final answer
    //    (c) Ollama /api/chat message.thinking + message.content + message.tool_calls + tool result
    //    (d) Mid-thinking interruption
    //    (e) Cancellation mid-stream & concurrent second non-reasoning model
    let app = Router::new()
        .route("/oa-think/v1/chat/completions", post(|| async {
            let body = concat!(
                "data: {\"choices\":[{\"delta\":{\"reasoning_content\":\"Chain \"}}]}\n\n",
                "data: {\"choices\":[{\"delta\":{\"reasoning\":\"of thought\"}}]}\n\n",
                "data: {\"choices\":[{\"delta\":{\"content\":\"Here is your \"}}]}\n\n",
                "data: {\"choices\":[{\"delta\":{\"content\":\"clean answer.\"},\"finish_reason\":\"stop\"}]}\n\n",
                "data: [DONE]\n\n"
            );
            Response::builder()
                .status(StatusCode::OK)
                .header(header::CONTENT_TYPE, "text/event-stream")
                .body(Body::from(body))
                .unwrap()
        }))
        .route("/oa-think-only/v1/chat/completions", post(|| async {
            let body = concat!(
                "data: {\"choices\":[{\"delta\":{\"reasoning_content\":\"Internal deliberation only\"}}]}\n\n",
                "data: {\"choices\":[{\"delta\":{},\"finish_reason\":\"stop\"}]}\n\n",
                "data: [DONE]\n\n"
            );
            Response::builder()
                .status(StatusCode::OK)
                .header(header::CONTENT_TYPE, "text/event-stream")
                .body(Body::from(body))
                .unwrap()
        }))
        .route("/oa-plain/v1/chat/completions", post(|| async {
            let body = concat!(
                "data: {\"choices\":[{\"delta\":{\"content\":\"Direct concurrent answer.\"},\"finish_reason\":\"stop\"}]}\n\n",
                "data: [DONE]\n\n"
            );
            Response::builder()
                .status(StatusCode::OK)
                .header(header::CONTENT_TYPE, "text/event-stream")
                .body(Body::from(body))
                .unwrap()
        }))
        .route("/ol/api/chat", post(|| async {
            let body = concat!(
                "{\"message\":{\"role\":\"assistant\",\"thinking\":\"Ollama internal thought.\"},\"done\":false}\n",
                "{\"message\":{\"role\":\"assistant\",\"tool_calls\":[{\"id\":\"tc1\",\"function\":{\"name\":\"search\",\"arguments\":{\"q\":\"rust\"}}}]},\"done\":false}\n",
                "{\"message\":{\"role\":\"tool\",\"tool_name\":\"search\",\"tool_call_id\":\"tc1\",\"content\":\"found\"},\"done\":false}\n",
                "{\"message\":{\"role\":\"assistant\",\"content\":\"Ollama final answer.\"},\"done\":true,\"eval_count\":12}\n"
            );
            Response::builder()
                .status(StatusCode::OK)
                .header(header::CONTENT_TYPE, "application/x-ndjson")
                .body(Body::from(body))
                .unwrap()
        }));

    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap(); });

    // Raw TCP listener for deterministic mid-thinking interruption, mid-response interruption, and slow-stream cancellation
    let stream_listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let stream_addr = stream_listener.local_addr().unwrap();
    tokio::spawn(async move {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        loop {
            let Ok((mut sock, _)) = stream_listener.accept().await else { break };
            tokio::spawn(async move {
                let mut req_buf = vec![0u8; 4096];
                let n = sock.read(&mut req_buf).await.unwrap_or(0);
                let req_str = String::from_utf8_lossy(&req_buf[..n]);
                let hdr = "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nTransfer-Encoding: chunked\r\nConnection: close\r\n\r\n";
                let _ = sock.write_all(hdr.as_bytes()).await;
                let write_chunk = |s: &str| {
                    format!("{:x}\r\n{}\r\n", s.len(), s).into_bytes()
                };
                if req_str.contains("/cancel") {
                    let _ = sock.write_all(&write_chunk("data: {\"choices\":[{\"delta\":{\"reasoning_content\":\"Thinking step 1 \"}}]}\n\n")).await;
                    tokio::time::sleep(std::time::Duration::from_millis(80)).await;
                    let _ = sock.write_all(&write_chunk("data: {\"choices\":[{\"delta\":{\"content\":\"Partial answer\"}}]}\n\n")).await;
                    tokio::time::sleep(std::time::Duration::from_millis(600)).await;
                    let _ = sock.write_all(&write_chunk("data: {\"choices\":[{\"delta\":{\"content\":\" after cancel\"}}]}\n\n")).await;
                    let _ = sock.write_all(b"0\r\n\r\n").await;
                } else if req_str.contains("/drop-think") {
                    let _ = sock.write_all(&write_chunk("data: {\"choices\":[{\"delta\":{\"reasoning_content\":\"Interrupted thinking...\"}}]}\n\n")).await;
                    let _ = sock.flush().await;
                    tokio::time::sleep(std::time::Duration::from_millis(40)).await;
                    // Drop TCP abruptly without `0\r\n\r\n` terminator!
                } else {
                    let _ = sock.write_all(&write_chunk("data: {\"choices\":[{\"delta\":{\"reasoning_content\":\"Completed thinking.\"}}]}\n\n")).await;
                    let _ = sock.write_all(&write_chunk("data: {\"choices\":[{\"delta\":{\"content\":\"Partial final\"}}]}\n\n")).await;
                    let _ = sock.flush().await;
                    tokio::time::sleep(std::time::Duration::from_millis(40)).await;
                }
            });
        }
    });

    let client = build_local_http_client().unwrap();
    let base_prof = |id: &str, url: String, proto: LocalProtocol| LocalModelProfile {
        id: id.into(),
        preset: if proto == LocalProtocol::OllamaNative { LocalProviderPreset::Ollama } else { LocalProviderPreset::LmStudio },
        protocol: proto,
        endpoint_url: url,
        model_id: "m1".into(),
        display_name: id.into(),
        handle: format!("@{}", id),
        description: "".into(),
        avatar: "AI".into(),
        capabilities: ModelCapabilities::default(),
        has_api_key: false,
        status: "Connected".into(),
        last_error: None,
        updated_at_ms: 0,
    };

    let p_think = base_prof("think", format!("http://127.0.0.1:{}/oa-think", addr.port()), LocalProtocol::OpenAiCompatible);
    let p_plain = base_prof("plain", format!("http://127.0.0.1:{}/oa-plain", addr.port()), LocalProtocol::OpenAiCompatible);
    let p_only = base_prof("only", format!("http://127.0.0.1:{}/oa-think-only", addr.port()), LocalProtocol::OpenAiCompatible);
    let p_ol = base_prof("ol", format!("http://127.0.0.1:{}/ol", addr.port()), LocalProtocol::OllamaNative);
    let p_cancel = base_prof("cancel", format!("http://127.0.0.1:{}/cancel", stream_addr.port()), LocalProtocol::OpenAiCompatible);
    let p_drop_think = base_prof("dthink", format!("http://127.0.0.1:{}/drop-think", stream_addr.port()), LocalProtocol::OpenAiCompatible);
    let p_drop_resp = base_prof("dresp", format!("http://127.0.0.1:{}/drop-resp", stream_addr.port()), LocalProtocol::OpenAiCompatible);

    // Concurrent execution of thinking model + non-thinking model + Ollama tool+thinking model
    let mut bufs_think = LocalStreamBuffers::default();
    let (r_think, r_plain, r_only, r_ol) = tokio::join!(
        execute_local_chat_completion_events(&client, &p_think, None, None, &[], "hi", &[], None, |ev, _| bufs_think.apply_event(ev)),
        execute_local_chat_completion_events(&client, &p_plain, None, None, &[], "hi", &[], None, |_, _| {}),
        execute_local_chat_completion_events(&client, &p_only, None, None, &[], "hi", &[], None, |_, _| {}),
        execute_local_chat_completion_events(&client, &p_ol, None, None, &[], "hi", &[], None, |_, _| {}),
    );
    let o_think = r_think.unwrap();
    assert_eq!(o_think.thinking_text, "Chain of thought");
    assert_eq!(o_think.text, "Here is your clean answer.");
    assert_eq!(bufs_think.thinking_buffer, "Chain of thought");
    assert_eq!(bufs_think.final_response_buffer, "Here is your clean answer.");

    let o_plain = r_plain.unwrap();
    assert_eq!(o_plain.thinking_text, "");
    assert_eq!(o_plain.text, "Direct concurrent answer.");

    let o_only = r_only.unwrap();
    assert_eq!(o_only.thinking_text, "Internal deliberation only");
    assert_eq!(o_only.text, "", "Thinking-only run must NOT promote thinking text into final response");

    let o_ol = r_ol.unwrap();
    assert_eq!(o_ol.thinking_text, "Ollama internal thought.");
    assert_eq!(o_ol.text, "Ollama final answer.");
    assert_eq!(o_ol.tool_calls.len(), 1);
    assert_eq!(o_ol.tool_calls[0].name, "search");
    assert_eq!(o_ol.tool_results.len(), 1);
    assert_eq!(o_ol.tool_results[0].content, "found");

    // Mid-stream cancellation + mid-thinking & mid-response interruptions
    let cancel_flag = Arc::new(AtomicBool::new(false));
    let cancel_trigger = cancel_flag.clone();
    tokio::spawn(async move {
        tokio::time::sleep(std::time::Duration::from_millis(160)).await;
        cancel_trigger.store(true, Ordering::Relaxed);
    });
    let o_cancel = execute_local_chat_completion_events(&client, &p_cancel, None, None, &[], "hi", &[], Some(cancel_flag), |_, _| {})
        .await
        .unwrap();
    assert_eq!(o_cancel.generation_status, "cancelled");
    assert_eq!(o_cancel.thinking_text, "Thinking step 1 ");
    assert_eq!(o_cancel.text, "Partial answer");

    let o_dt = execute_local_chat_completion_events(&client, &p_drop_think, None, None, &[], "hi", &[], None, |_, _| {})
        .await
        .unwrap();
    assert!(o_dt.interrupted, "Mid-thinking chunked EOF must be marked interrupted");
    assert_eq!(o_dt.thinking_text, "Interrupted thinking...");
    assert_eq!(o_dt.text, "");

    let o_dr = execute_local_chat_completion_events(&client, &p_drop_resp, None, None, &[], "hi", &[], None, |_, _| {})
        .await
        .unwrap();
    assert!(o_dr.interrupted, "Mid-response chunked EOF must be marked interrupted");
    assert_eq!(o_dr.thinking_text, "Completed thinking.");
    assert_eq!(o_dr.text, "Partial final");

    // Persistence & Conversation Memory isolation: thinking MUST NEVER enter prompt history (`assistant_text`)
    let db_dir = temp_test_dir("think_persist");
    let db = LocalDb::open(&db_dir.join("chat.db")).unwrap();
    let msg = UiMessage {
        id: "m-sep-1".into(),
        sender: "Ornith".into(),
        sender_type: "EXTERNAL_AGENT".into(),
        badge: "LM STUDIO".into(),
        role_subtitle: "ornith".into(),
        text: o_think.text.clone(),
        thinking_content: Some(o_think.thinking_text.clone()),
        generation_status: Some("completed".into()),
        tool_calls_info: o_ol.tool_calls.clone(),
        tool_results_info: o_ol.tool_results.clone(),
        timestamp: "12:00".into(),
        activity_state: Some("Completed".into()),
        ..Default::default()
    };
    db.upsert_message("room-t", "Test Room", "MULTI_AGENT", &msg, None).unwrap();
    db.record_local_exchange_rich(
        "room-t",
        "local-think",
        "u-1",
        "m-sep-1",
        "Explain rust ownership",
        &o_think.text,
        &o_think.thinking_text,
        "",
        "[]",
        "completed",
        "",
        true,
    )
    .unwrap();

    let ws = db.load_workspace_state().unwrap();
    let loaded_msg = ws.channel_history.get("Test Room").unwrap().iter().find(|m| m.id == "m-sep-1").unwrap();
    assert_eq!(loaded_msg.text, "Here is your clean answer.");
    assert_eq!(loaded_msg.thinking_content.as_deref(), Some("Chain of thought"));
    assert_eq!(loaded_msg.tool_calls_info.len(), 1);
    assert_eq!(loaded_msg.tool_results_info.len(), 1);

    let exs = db.load_completed_local_exchanges("room-t", "local-think").unwrap();
    assert_eq!(exs.len(), 1);
    assert_eq!(exs[0].assistant_text, "Here is your clean answer.");
    assert!(!exs[0].assistant_text.contains("Chain of thought"));

    let _ = std::fs::remove_dir_all(&db_dir);
}
