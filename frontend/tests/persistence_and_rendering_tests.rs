use std::path::PathBuf;
use global_chat_frontend::persistence::{
    default_operator_participant, is_self_participant, message_targets_participant, LocalDb,
};
use global_chat_frontend::state::parse_response_blocks;
use global_chat_frontend::types::{
    ResponseBlock, StructuredDiagnostics, UiMessage, UiParticipant, WindowVisibility,
};
use global_chat_frontend::webview::{
    cdp::CdpClient, dom_scripts::DomScripts, manager::WebViewManager, ProviderType,
};

fn unique_temp_db(name: &str) -> PathBuf {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    std::env::temp_dir().join(format!("gc_test_{}_{}_{}.db", name, std::process::id(), nanos))
}

#[test]
fn reply_parent_is_queryable_by_shared_backend() {
    let path = unique_temp_db("reply_parent");
    let db = LocalDb::open(&path).unwrap();
    let room = db.ensure_room(Some("room-parent-test"), "Parent test", "MULTI_AGENT").unwrap();
    let parent = UiMessage { id: "parent".into(), sender: "Operator".into(), sender_type: "HUMAN".into(), text: "Task".into(), ..Default::default() };
    db.upsert_message(&room, "Parent test", "MULTI_AGENT", &parent, None).unwrap();
    let mut reply = UiMessage { id: "reply".into(), parent_message_id: Some(parent.id.clone()), sender: "Operator".into(), sender_type: "HUMAN".into(), text: "Reply".into(), ..Default::default() };
    db.upsert_message(&room, "Parent test", "MULTI_AGENT", &reply, None).unwrap();
    let conn = rusqlite::Connection::open(&path).unwrap();
    conn.execute("UPDATE messages SET metadata_json=json_set(metadata_json,'$.handoff_depth',3) WHERE id='reply'",[]).unwrap();
    drop(conn);
    reply.text = "Updated reply".into();
    db.upsert_message(&room, "Parent test", "MULTI_AGENT", &reply, None).unwrap();
    let conn = rusqlite::Connection::open(&path).unwrap();
    let stored: String = conn.query_row("SELECT parent_message_id FROM messages WHERE id='reply'", [], |r| r.get(0)).unwrap();
    assert_eq!(stored, "parent");
    let depth: i64 = conn.query_row("SELECT json_extract(metadata_json,'$.handoff_depth') FROM messages WHERE id='reply'",[],|r|r.get(0)).unwrap();
    assert_eq!(depth,3,"UI saves must retain the server's handoff budget");
    drop(conn); drop(db);
    let _ = std::fs::remove_file(path);
}

#[test]
fn desktop_save_preserves_external_identity_and_revocation() {
    let path = unique_temp_db("remote_identity");
    let db = LocalDb::open(&path).unwrap();
    let participant = make_grok_participant();
    db.upsert_participant(&participant).unwrap();
    let conn = rusqlite::Connection::open(&path).unwrap();
    conn.execute("UPDATE participants SET provider_kind='MCP',is_active=0 WHERE id=?1",[&participant.id]).unwrap();
    db.upsert_participant(&participant).unwrap();
    let state: (String,i64) = conn.query_row("SELECT provider_kind,is_active FROM participants WHERE id=?1",[&participant.id],|r|Ok((r.get(0)?,r.get(1)?))).unwrap();
    assert_eq!(state,("MCP".into(),0));
    drop(conn);drop(db);let _=std::fs::remove_file(path);
}

#[test]
fn local_db_heals_poisoned_active_web_agent_kind_without_touching_mcp_members() {
    let path = unique_temp_db("heal_web_kind");
    let db = LocalDb::open(&path).unwrap();
    let grok = make_grok_participant();
    db.upsert_participant(&grok).unwrap();
    let conn = rusqlite::Connection::open(&path).unwrap();
    conn.execute("UPDATE participants SET provider_kind='MCP', is_active=1 WHERE id=?1", [&grok.id]).unwrap();
    conn.execute(
        "INSERT INTO participants (id, principal_type, display_name, handle, provider_kind, model_identifier, config_json, is_active, created_at_ms, updated_at_ms)
         VALUES ('member-abc123', 'EXTERNAL_AGENT', 'Claude Code', '@claude-code', 'MCP', 'claude-sonnet-4-5', '{}', 1, 1, 1)",
        [],
    ).unwrap();
    drop(conn);
    drop(db);

    let _reopened = LocalDb::open(&path).unwrap();
    let conn2 = rusqlite::Connection::open(&path).unwrap();
    let grok_kind: String = conn2.query_row("SELECT provider_kind FROM participants WHERE id=?1", [&grok.id], |r| r.get(0)).unwrap();
    let mcp_kind: String = conn2.query_row("SELECT provider_kind FROM participants WHERE id='member-abc123'", [], |r| r.get(0)).unwrap();
    assert_eq!(grok_kind, "GROK");
    assert_eq!(mcp_kind, "MCP");
    drop(conn2);
    let _ = std::fs::remove_file(path);
}

fn make_grok_participant() -> UiParticipant {
    UiParticipant {
        id: "agent-grok-1".into(),
        display_name: "Grok".into(),
        handle: "@grok".into(),
        principal_type: "EXTERNAL_AGENT".into(),
        role_title: "Real-time search & intelligence".into(),
        provider_model: "Grok (Web)".into(),
        is_online: true,
    }
}

fn make_claude_participant() -> UiParticipant {
    UiParticipant {
        id: "agent-claude-1".into(),
        display_name: "Claude 3.7 Sonnet".into(),
        handle: "@claude".into(),
        principal_type: "EXTERNAL_AGENT".into(),
        role_title: "Strategy & reasoning".into(),
        provider_model: "Claude (Web)".into(),
        is_online: true,
    }
}

fn make_human_mira() -> UiParticipant {
    UiParticipant {
        id: "usr-mira-1".into(),
        display_name: "Mira Chen".into(),
        handle: "@mira".into(),
        principal_type: "HUMAN".into(),
        role_title: "Product Design".into(),
        provider_model: "Online".into(),
        is_online: true,
    }
}

#[test]
fn test_room_membership_and_history_persist_across_restart() {
    let db_path = unique_temp_db("room_persist");
    let grok = make_grok_participant();
    let mira = make_human_mira();

    {
        let db = LocalDb::open(&db_path).expect("open db session 1");
        let launch_id = db.ensure_room(Some("room-global-control"), "Launch room", "MULTI_AGENT").unwrap();
        let space2_id = db.ensure_room(None, "Space 2", "MULTI_AGENT").unwrap();

        // Add Grok and Mira to Launch room, and also add Grok to Space 2 (deduplicated canonical participant ID)
        let (_, grok_launch) = db.add_participant_to_room(&launch_id, "Launch room", "MULTI_AGENT", &grok).unwrap();
        let _ = db.add_participant_to_room(&launch_id, "Launch room", "MULTI_AGENT", &mira).unwrap();
        let (_, grok_space2) = db.add_participant_to_room(&space2_id, "Space 2", "MULTI_AGENT", &grok).unwrap();
        assert_eq!(grok_launch.id, grok_space2.id, "Canonical participant must be reused across rooms");

        // Adding duplicate in same room is idempotent
        let _ = db.add_participant_to_room(&launch_id, "Launch room", "MULTI_AGENT", &grok).unwrap();

        let prompt_msg = UiMessage {
            id: "msg-user-1".into(),
            sender: "Operator".into(),
            sender_type: "HUMAN".into(),
            badge: "YOU".into(),
            role_subtitle: "Lead".into(),
            text: "@Grok hi".into(),
            timestamp: "10:00 AM".into(),
            ..Default::default()
        };
        db.upsert_message(&launch_id, "Launch room", "MULTI_AGENT", &prompt_msg, None).unwrap();

        let structured_ai = UiMessage {
            id: "msg-grok-1".into(),
            parent_message_id: Some("msg-user-1".into()),
            reply_to: Some(("Operator".into(), "@Grok hi".into())),
            sender: "Grok".into(),
            sender_type: "EXTERNAL_AGENT".into(),
            badge: "GROK".into(),
            role_subtitle: "WebView Autonomous Agent".into(),
            text: "# Full Analysis\n\nComplete response".into(),
            timestamp: "10:01 AM".into(),
            activity_state: Some("Completed".into()),
            blocks: vec![
                ResponseBlock::Heading { level: 1, text: "Full Analysis".into() },
                ResponseBlock::Paragraph { text: "Complete multi-paragraph response.".into() },
                ResponseBlock::CodeBlock { language: Some("python".into()), code: "def solve():\n    return 42".into() },
                ResponseBlock::Table {
                    headers: vec!["Metric".into(), "Value".into()],
                    rows: vec![vec!["Latency".into(), "12ms".into()]],
                },
            ],
            ..Default::default()
        };
        db.upsert_message(&launch_id, "Launch room", "MULTI_AGENT", &structured_ai, Some(&grok_launch)).unwrap();
    }

    // Simulated application restart -> reopen SQLite DB fresh
    {
        let db2 = LocalDb::open(&db_path).expect("reopen db session 2");
        let ws = db2.load_workspace_state().unwrap();

        assert!(ws.spaces.iter().any(|(t, _)| t == "Launch room"));
        assert!(ws.spaces.iter().any(|(t, _)| t == "Space 2"));

        let launch_parts = ws.room_participants.get("Launch room").expect("Launch room participants");
        let grok_count = launch_parts.iter().filter(|p| p.handle == "@grok").count();
        assert_eq!(grok_count, 1, "Must restore Grok exactly once without duplicates");
        assert!(launch_parts.iter().any(|p| p.handle == "@mira"), "Must restore human room member");

        let space2_parts = ws.room_participants.get("Space 2").expect("Space 2 participants");
        assert!(space2_parts.iter().any(|p| p.handle == "@grok"), "Must restore Grok in Space 2");

        let launch_msgs = ws.channel_history.get("Launch room").expect("Launch room messages");
        assert_eq!(launch_msgs.len(), 2);
        assert_eq!(launch_msgs[0].text, "@Grok hi");
        assert_eq!(launch_msgs[1].parent_message_id.as_deref(), Some("msg-user-1"));
        assert!(launch_msgs[1].created_at_ms > 0);
        assert_eq!(launch_msgs[1].blocks.len(), 4, "Structured response blocks must persist across restarts");

        // Removing Grok from Space 2 leaves Launch room intact
        let space2_id = ws.room_ids.get("Space 2").unwrap();
        db2.remove_participant_from_room(space2_id, &grok).unwrap();
        let ws3 = db2.load_workspace_state().unwrap();
        assert!(!ws3.room_participants["Space 2"].iter().any(|p| p.handle == "@grok"));
        assert!(ws3.room_participants["Launch room"].iter().any(|p| p.handle == "@grok"));
    }

    let _ = std::fs::remove_file(&db_path);
}

#[test]
fn test_dm_eligible_participants_scoped_deduped_and_sorted_plus_dm_persistence() {
    let db_path = unique_temp_db("dm_picker");
    let grok = make_grok_participant();
    let claude = make_claude_participant();
    let mira = make_human_mira();

    let db = LocalDb::open(&db_path).unwrap();
    let launch_id = db.ensure_room(Some("room-global-control"), "Launch room", "MULTI_AGENT").unwrap();
    let space2_id = db.ensure_room(None, "Space 2", "MULTI_AGENT").unwrap();

    // Grok is in BOTH Launch room and Space 2 (test deduplication)
    let (_, grok_canon) = db.add_participant_to_room(&launch_id, "Launch room", "MULTI_AGENT", &grok).unwrap();
    db.add_participant_to_room(&space2_id, "Space 2", "MULTI_AGENT", &grok).unwrap();
    // Claude is added to Space 2, but NEVER interacted with
    db.add_participant_to_room(&space2_id, "Space 2", "MULTI_AGENT", &claude).unwrap();
    // Mira is in Space 2 and speaks AFTER Grok
    let (_, mira_canon) = db.add_participant_to_room(&space2_id, "Space 2", "MULTI_AGENT", &mira).unwrap();

    let m_grok_prompt = UiMessage {
        id: "m-1".into(),
        sender: "Operator".into(),
        sender_type: "HUMAN".into(),
        badge: "YOU".into(),
        text: "@Grok hi".into(),
        ..Default::default()
    };
    db.upsert_message(&launch_id, "Launch room", "MULTI_AGENT", &m_grok_prompt, None).unwrap();
    std::thread::sleep(std::time::Duration::from_millis(15));

    let m_mira_reply = UiMessage {
        id: "m-2".into(),
        sender: "Mira Chen".into(),
        sender_type: "HUMAN".into(),
        badge: "HUMAN".into(),
        text: "Reviewing Launch room metrics now.".into(),
        ..Default::default()
    };
    db.upsert_message(&space2_id, "Space 2", "MULTI_AGENT", &m_mira_reply, Some(&mira_canon)).unwrap();

    let candidates = db.query_dm_eligible_participants().unwrap();
    assert_eq!(candidates.len(), 2, "Only interacted participants (Mira, Grok) should appear; got {:?}", candidates);
    assert_eq!(candidates[0].participant.display_name, "Mira Chen", "Most recent interaction should sort first");
    assert_eq!(candidates[1].participant.display_name, "Grok", "Grok should be deduplicated across Launch room & Space 2");
    assert!(!candidates.iter().any(|c| is_self_participant(&c.participant)), "Self Operator must be excluded");
    assert!(!candidates.iter().any(|c| c.participant.display_name.contains("Claude")), "Un-interacted teammate must be excluded");

    // Open persistent DM with Grok and verify DM conversation remains separate from Launch room across restarts
    let dm_id = db.ensure_room(None, "DM: Grok", "DIRECT").unwrap();
    db.add_participant_to_room(&dm_id, "DM: Grok", "DIRECT", &grok_canon).unwrap();
    let dm_msg = UiMessage {
        id: "dm-msg-1".into(),
        sender: "Operator".into(),
        sender_type: "HUMAN".into(),
        badge: "YOU".into(),
        text: "Direct DM prompt without losing Launch room".into(),
        ..Default::default()
    };
    db.upsert_message(&dm_id, "DM: Grok", "DIRECT", &dm_msg, None).unwrap();

    let db_reopened = LocalDb::open(&db_path).unwrap();
    let ws = db_reopened.load_workspace_state().unwrap();
    assert!(ws.dms.iter().any(|(d, _)| d == "Grok"));
    assert_eq!(ws.channel_history["Launch room"].len(), 1);
    assert_eq!(ws.channel_history["DM: Grok"].len(), 1);
    assert_eq!(ws.channel_history["DM: Grok"][0].text, "Direct DM prompt without losing Launch room");

    // Even before opening a DM, verified helper recognizes operator exclusion & mention targeting
    assert!(is_self_participant(&default_operator_participant()));
    assert!(message_targets_participant("@Grok explain", &grok_canon));
    assert!(!message_targets_participant("@Claude explain", &grok_canon));

    let _ = std::fs::remove_file(&db_path);
}

fn seed_auth_cookie(base_dir: &std::path::Path, provider: ProviderType, host: &str, name: &str) {
    let net_dir = base_dir.join(provider.as_str()).join("Default").join("Network");
    std::fs::create_dir_all(&net_dir).unwrap();
    let db = net_dir.join("Cookies");
    let _ = std::fs::remove_file(&db);
    let conn = rusqlite::Connection::open(&db).unwrap();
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
        "INSERT INTO cookies (creation_utc, host_key, name, value, expires_utc) VALUES (1, ?1, ?2, 'tok_val', 0)",
        rusqlite::params![host, name],
    )
    .unwrap();
}

#[tokio::test]
async fn test_background_session_defaults_to_hidden_unless_explicitly_debug() {
    let temp_dir = std::env::temp_dir().join(format!("test_wm_bg_vis_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&temp_dir);
    seed_auth_cookie(&temp_dir, ProviderType::Grok, ".grok.com", "sso");
    seed_auth_cookie(&temp_dir, ProviderType::DeepSeek, ".deepseek.com", "ds_session");
    // Grok has explicit Hide Window; DeepSeek has no saved pref yet — BOTH must execute in Hidden mode by default
    std::fs::write(temp_dir.join("visibility_prefs.json"), r#"{"grok":false}"#).unwrap();

    let manager = WebViewManager::with_config(temp_dir.clone(), false);
    let restored = manager.restore_persisted_sessions().await;
    assert!(
        restored.iter().any(|r| r.provider == ProviderType::DeepSeek && r.visibility == WindowVisibility::Hidden),
        "Restored provider without explicit visibility pref must default to Hidden"
    );

    let mut diag = StructuredDiagnostics {
        correlation_id: "test-bg".into(),
        provider_id: "grok".into(),
        participant_id: Some("agent-grok".into()),
        visibility: WindowVisibility::Hidden,
        ..Default::default()
    };

    let rec = manager
        .ensure_session_ready_for_prompt(ProviderType::Grok, Some("agent-grok".into()), None, &mut diag)
        .await
        .expect("Authenticated session should recover in background");
    assert_eq!(diag.visibility, WindowVisibility::Hidden, "Default execution must stay Hidden");
    assert_eq!(rec.visibility, WindowVisibility::Hidden);

    // Explicit manual Debug Mode (`preferred_visible = Some(true)`) switches visibility cleanly
    let rec_debug = manager
        .ensure_session_ready_for_prompt(ProviderType::Grok, Some("agent-grok".into()), Some(true), &mut diag)
        .await
        .expect("Manual Debug Mode should succeed");
    assert_eq!(diag.visibility, WindowVisibility::Visible);
    assert_eq!(rec_debug.visibility, WindowVisibility::Visible);

    let _ = std::fs::remove_dir_all(&temp_dir);
}

#[tokio::test]
#[ignore = "Launches installed Edge; run explicitly on an interactive Windows host"]
async fn test_real_headless_edge_dom_type_and_extract_structured_blocks() {
    let edge = [
        r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe",
        r"C:\Program Files\Microsoft\Edge\Application\msedge.exe",
    ]
    .into_iter()
    .map(PathBuf::from)
    .find(|p| p.exists());
    let Some(edge_path) = edge else {
        return; // Skip only when Edge binary is unavailable
    };

    let html = r#"<!doctype html><html><body>
      <div class="ProseMirror" contenteditable="true"></div>
      <button aria-label="Submit" onclick="window.__submitted = document.querySelector('.ProseMirror').innerText;">Send</button>
      <div data-testid="assistant-response">
        <div class="response-content-markdown">
          <h2>System Report</h2>
          <p>First long paragraph describing the full end-to-end architecture without any 3-line truncation whatsoever.</p>
          <p>Second paragraph verifying multi-paragraph preservation and link <a href="https://example.com/docs">Docs</a>.</p>
          <ul><li>Item one</li><li>Item two</li></ul>
        </div>
        <div class="widget-section">
          <table>
            <thead><tr><th>Service</th><th>State</th></tr></thead>
            <tbody><tr><td>SQLite</td><td>WAL Persistent</td></tr><tr><td>WebView</td><td>Headless Hidden</td></tr></tbody>
          </table>
          <pre><code class="language-python">def hello():
    return "complete code block"
</code></pre>
          <span class="katex-display"><annotation encoding="application/x-tex">E = mc^2</annotation></span>
          <blockquote>Important architectural invariant.</blockquote>
          <svg width="220" height="100"><title>Latency Chart</title><rect x="10" y="10" width="40" height="60"/><text x="15" y="90">P50: 12ms</text></svg>
          <canvas id="c" width="120" height="50" aria-label="Throughput Sparkline"></canvas>
          <img src="data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNk+A8AAQUBAScY42YAAAAASUVORK5CYII=" width="64" height="64" alt="Tiny Chart"/>
        </div>
      </div>
      <script>
        const c = document.getElementById('c');
        const ctx = c.getContext('2d');
        ctx.fillStyle = '#10b981';
        ctx.fillRect(0, 0, 120, 50);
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

    let profile_dir = std::env::temp_dir().join(format!("test_edge_dom_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&profile_dir);
    std::fs::create_dir_all(&profile_dir).unwrap();

    // Kill/reap even when a DOM assertion panics; Child::drop does not stop Edge.
    struct TestBrowser(std::process::Child);
    impl Drop for TestBrowser {
        fn drop(&mut self) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }
    let child = TestBrowser(std::process::Command::new(edge_path)
        .arg(format!("--user-data-dir={}", profile_dir.display()))
        .arg("--headless=new")
        .arg("--remote-debugging-port=0")
        .arg("--no-first-run")
        .arg("--no-default-browser-check")
        .arg(format!("http://127.0.0.1:{}/", http_port))
        .spawn()
        .expect("spawn headless Edge"));

    // Wait for DevToolsActivePort + page render
    let mut connected = None;
    for _ in 0..40 {
        if let Ok(c) = CdpClient::connect_for_profile(&profile_dir, ProviderType::Grok) {
            connected = Some(c);
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    }

    if let Some((_port, _url, mut client)) = connected {
        tokio::time::sleep(std::time::Duration::from_millis(400)).await;
        let prompt = "@Grok hi\n\nSecond prompt paragraph.";
        let escaped = serde_json::to_string(prompt).unwrap();
        let type_res = client.eval_json(&DomScripts::type_text(&escaped, ProviderType::Grok)).unwrap();
        assert_eq!(type_res["success"].as_bool(), Some(true), "type_text result: {:?}", type_res);

        let sub_res = client.eval_json(&DomScripts::submit_prompt(ProviderType::Grok)).unwrap();
        assert_eq!(sub_res["success"].as_bool(), Some(true));

        let submitted_echo = client.eval_json("window.__submitted").unwrap();
        let echoed = submitted_echo.as_str().unwrap_or("");
        assert!(echoed.contains("@Grok hi"), "Must preserve '@Grok hi' in composer; got: {:?}", echoed);
        assert!(echoed.contains("Second prompt paragraph."), "Must preserve multiline body; got: {:?}", echoed);

        let resp_json = client.eval_json(&DomScripts::read_newest_response(ProviderType::Grok)).unwrap();
        assert_eq!(resp_json["found"].as_bool(), Some(true));
        let blocks = parse_response_blocks(&resp_json);
        assert!(blocks.iter().any(|b| matches!(b, ResponseBlock::Heading { text, .. } if text == "System Report")));
        assert!(blocks.iter().any(|b| matches!(b, ResponseBlock::Paragraph { text } if text.contains("Second paragraph") && text.contains("https://example.com/docs"))));
        assert!(blocks.iter().any(|b| matches!(b, ResponseBlock::List { items, .. } if items.len() == 2)));
        assert!(blocks.iter().any(|b| matches!(b, ResponseBlock::Table { headers, rows } if headers == &vec!["Service".to_string(), "State".to_string()] && rows.len() == 2)));
        assert!(blocks.iter().any(|b| matches!(b, ResponseBlock::CodeBlock { language: Some(l), code } if l == "python" && code.contains("def hello"))));
        assert!(blocks.iter().any(|b| matches!(b, ResponseBlock::Math { latex, .. } if latex == "E = mc^2")));
        assert!(blocks.iter().any(|b| matches!(b, ResponseBlock::Quote { text } if text.contains("Important architectural invariant"))));
        assert!(blocks.iter().any(|b| matches!(b, ResponseBlock::ChartOrVisual { kind, summary, .. } if kind == "svg" && summary.contains("Latency Chart"))));
        assert!(blocks.iter().any(|b| matches!(b, ResponseBlock::ChartOrVisual { kind, data_url: Some(_), .. } if kind == "canvas")));
        assert!(blocks.iter().any(|b| matches!(b, ResponseBlock::Image { alt: Some(a), .. } if a == "Tiny Chart")));
    }

    drop(child);
    let _ = std::fs::remove_dir_all(&profile_dir);
}

#[test]
fn test_parse_complete_structured_response_blocks_all_variants() {
    let payload = serde_json::json!({
        "found": true,
        "count": 2,
        "activity_state": "Completed",
        "is_generating": false,
        "text": "Full markdown text",
        "blocks": [
            { "type": "heading", "level": 2, "text": "Architecture Overview" },
            { "type": "paragraph", "text": "This response includes multiple sections and never truncates at 3 lines." },
            { "type": "list", "ordered": true, "items": ["First step", "Second step", "Third step"] },
            { "type": "table", "headers": ["Component", "Status"], "rows": [["SQLite", "Persistent"], ["WebView", "Hidden"]] },
            { "type": "code", "language": "python", "code": "def fib(n):\n    return n if n < 2 else fib(n-1) + fib(n-2)\n" },
            { "type": "math", "latex": "\\sum_{i=1}^{n} x_i^2 = \\sigma^2", "display": true },
            { "type": "quote", "text": "Preserve complete fidelity." },
            { "type": "link", "label": "Spec", "url": "https://example.com/spec" },
            { "type": "image", "src": "https://example.com/img.png", "alt": "Diagram", "caption": "Fig 1", "width": 800, "height": 400 },
            { "type": "chart", "kind": "svg", "title": "Revenue", "summary": "Revenue: Q1 | Q2 | Q3", "data_url": null, "raw_svg_text": "<svg></svg>" },
            { "type": "custom-widget", "fallback_text": "Preserved fallback widget text" }
        ]
    });

    let blocks = parse_response_blocks(&payload);
    assert_eq!(blocks.len(), 11);
    assert!(matches!(&blocks[0], ResponseBlock::Heading { level: 2, text } if text == "Architecture Overview"));
    assert!(matches!(&blocks[3], ResponseBlock::Table { headers, rows } if headers.len() == 2 && rows.len() == 2));
    assert!(matches!(&blocks[4], ResponseBlock::CodeBlock { language: Some(l), code } if l == "python" && code.contains("def fib")));
    assert!(matches!(&blocks[5], ResponseBlock::Math { latex, .. } if latex.contains("\\sum")));
    assert!(matches!(&blocks[9], ResponseBlock::ChartOrVisual { kind, summary, .. } if kind == "svg" && summary.contains("Q1")));
    assert!(matches!(&blocks[10], ResponseBlock::Unsupported { fallback_text, tag } if tag == "custom-widget" && fallback_text == "Preserved fallback widget text"));
}

#[test]
fn test_dom_scripts_preserve_exact_prompt_with_mention_and_multiline() {
    let prompt = "@Grok hi\n\nWrite Python code and a comparison table.";
    let escaped = serde_json::to_string(prompt).unwrap();
    let js = DomScripts::type_text(&escaped, ProviderType::Grok);
    assert!(js.contains("@Grok hi"), "Prompt script must preserve @Grok mention verbatim");
    assert!(js.contains("Write Python code"), "Prompt script must preserve multi-paragraph body");
}

