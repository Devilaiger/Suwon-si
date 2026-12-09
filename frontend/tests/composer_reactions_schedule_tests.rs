use std::path::PathBuf;
use global_chat_frontend::actions::resolve_submission_targets;
use global_chat_frontend::attachments::{
    format_bytes, is_supported_extension, stage_clipboard_image, validate_and_stage_file,
    validate_magic_bytes,
};
use global_chat_frontend::components::composer_editor::ComposerBuffer;
use global_chat_frontend::persistence::{
    default_operator_participant, load_window_bounds_from_path, save_window_bounds_to_path,
    validate_window_bounds_against_monitors, LocalDb, PersistedWindowBounds,
};
use global_chat_frontend::time::{
    default_schedule_date_time, format_local_ms, local_timezone_label, parse_local_schedule_ms,
};
use global_chat_frontend::types::{ComposerAttachment, ScheduledMessageRecord, UiMessage, UiParticipant};

fn unique_temp_dir(name: &str) -> PathBuf {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("gc_feat_test_{}_{}_{}", name, std::process::id(), nanos));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn participant(id: &str, name: &str, handle: &str, kind: &str, model: &str) -> UiParticipant {
    UiParticipant {
        id: id.into(),
        display_name: name.into(),
        handle: handle.into(),
        principal_type: kind.into(),
        role_title: if kind == "HUMAN" { "Member" } else { "AI Agent" }.into(),
        provider_model: model.into(),
        is_online: true,
    }
}

#[test]
fn test_recipient_routing_everyone_individual_multi_and_ordinary_messages() {
    let op = default_operator_participant();
    let mira = participant("usr-mira", "Mira Chen", "@mira", "HUMAN", "Online");
    let grok = participant("ai-grok", "Grok", "@grok", "EXTERNAL_AGENT", "Grok (Web)");
    let claude = participant("ai-claude", "Claude", "@claude", "PRIMARY_AI", "Claude (Web)");
    let room_members = vec![op.clone(), mira.clone(), grok.clone(), claude.clone()];

    // Scenario 1: Everyone in room selects all AIs added to current room and never unadded catalog models
    let res_everyone = resolve_submission_targets(
        &room_members,
        &[],
        "Launch room",
        true,
        &[],
        "Status check for launch",
    );
    assert!(res_everyone.is_everyone);
    assert_eq!(res_everyone.recipient_labels, vec!["@everyone".to_string()]);
    let ai_ids: Vec<&str> = res_everyone.target_ais.iter().map(|a| a.id.as_str()).collect();
    assert_eq!(ai_ids, vec!["ai-grok", "ai-claude"]);
    assert!(!ai_ids.contains(&"ai-deepseek"));
    assert!(!ai_ids.contains(&"ai-kimi"));

    // Scenario 2a: Individual AI selected by structured chip ID
    let res_single = resolve_submission_targets(
        &room_members,
        &[],
        "Launch room",
        false,
        &["ai-grok".into()],
        "Summarize latest commits",
    );
    assert!(!res_single.is_everyone);
    assert_eq!(res_single.target_ais.len(), 1);
    assert_eq!(res_single.target_ais[0].id, "ai-grok");
    assert_eq!(res_single.recipient_labels, vec!["Grok".to_string()]);

    // Scenario 2b: Multi-recipient (multiple AIs + human) selected simultaneously
    let res_multi = resolve_submission_targets(
        &room_members,
        &[],
        "Launch room",
        false,
        &["ai-grok".into(), "ai-claude".into(), "usr-mira".into()],
        "Compare tradeoffs",
    );
    assert_eq!(res_multi.target_ais.len(), 2);
    assert_eq!(res_multi.recipient_labels, vec!["Grok", "Claude", "Mira Chen"]);

    // Scenario 4 / Case E: Ordinary room message without recipients -> zero AI routing
    let res_ordinary = resolve_submission_targets(
        &room_members,
        &[],
        "Launch room",
        false,
        &[],
        "Sounds good team, see you at 3pm.",
    );
    assert!(res_ordinary.target_ais.is_empty());
    assert!(res_ordinary.recipient_labels.is_empty());

    // Unadded catalog AI mentioned inline must NOT route
    let res_unadded = resolve_submission_targets(
        &room_members,
        &[],
        "Launch room",
        false,
        &[],
        "@DeepSeek check this",
    );
    assert!(res_unadded.target_ais.is_empty());

    // Direct Message room routes cleanly to the DM AI
    let dm_parts = vec![op, grok];
    let res_dm = resolve_submission_targets(&dm_parts, &[("Grok".into(), true)], "DM: Grok", false, &[], "hi");
    assert_eq!(res_dm.target_ais.len(), 1);
    assert_eq!(res_dm.target_ais[0].id, "ai-grok");
}

#[test]
fn test_mention_routing_edge_cases_mcp_separation_and_duplicate_names() {
    use global_chat_frontend::actions::find_ambiguous_mention;
    use global_chat_frontend::persistence::is_external_mcp_participant;

    let op = default_operator_participant();
    let grok = participant("ai-grok", "Grok", "@grok", "PRIMARY_AI", "Grok (Web)");
    let mcp_claude = participant("agent-abc", "Claude Code", "@claude-code", "EXTERNAL_AGENT", "MCP · claude-sonnet-4-5");
    let observer_ai = UiParticipant {
        role_title: "OBSERVER".into(),
        ..participant("ai-obs", "Watcher", "@watcher", "EXTERNAL_AGENT", "Local")
    };
    let rev1 = participant("agent-rev-1", "Reviewer", "@reviewer-1", "EXTERNAL_AGENT", "MCP");
    let rev2 = participant("agent-rev-2", "Reviewer", "@reviewer-2", "EXTERNAL_AGENT", "MCP");
    let members = vec![op, grok, mcp_claude.clone(), observer_ai, rev1, rev2];

    // MCP agents stay distinct even when display name / model string contains a Web provider name
    assert!(is_external_mcp_participant(&mcp_claude));
    // Built-in Web agents with an "agent-..." ID must NEVER be misclassified as MCP
    let web_grok_agent_id = participant("agent-18eb6ba3698b1e20", "Grok", "@grok", "EXTERNAL_AGENT", "Grok (Web)");
    assert!(!is_external_mcp_participant(&web_grok_agent_id));
    let real_mcp_grok = participant("member-1234", "Grok", "@grok-mcp", "EXTERNAL_AGENT", "MCP · grok-code");
    assert!(is_external_mcp_participant(&real_mcp_grok));

    // Code blocks, inline backticks, quotes, email addresses, and substring suffixes must not route
    let no_trigger = concat!(
        "```\n@everyone @grok @claude-code\n```\n",
        "> @grok please check `@everyone`\n",
        "Contact ops@grok.com or @grok-2 for details."
    );
    let res_code = resolve_submission_targets(&members, &[], "Launch room", false, &[], no_trigger);
    assert!(res_code.target_ais.is_empty());

    // @everyone excludes HUMANs and OBSERVER AIs
    let res_all = resolve_submission_targets(&members, &[], "Launch room", true, &[], "status");
    let ids: Vec<&str> = res_all.target_ais.iter().map(|p| p.id.as_str()).collect();
    assert!(!ids.contains(&"ai-obs"));
    assert!(ids.contains(&"ai-grok"));
    assert!(ids.contains(&"agent-abc"));

    // Ambiguous bare duplicate display name is flagged and does not route blindly
    assert_eq!(find_ambiguous_mention(&members, "ask @Reviewer to inspect"), Some("reviewer".into()));
    let res_ambig = resolve_submission_targets(&members, &[], "Launch room", false, &[], "ask @Reviewer");
    assert!(res_ambig.target_ais.is_empty());

    // Explicit unique handle disambiguates duplicate display names cleanly
    assert_eq!(find_ambiguous_mention(&members, "ask @reviewer-2 to inspect"), None);
    let res_handle = resolve_submission_targets(&members, &[], "Launch room", false, &[], "ask @reviewer-2");
    assert_eq!(res_handle.target_ais.iter().map(|p| p.id.as_str()).collect::<Vec<_>>(), vec!["agent-rev-2"]);
}

#[test]
fn test_attachment_validation_magic_bytes_isolation_and_clipboard_staging() {
    let dir = unique_temp_dir("attachments");
    let stage_dir = dir.join("staged");

    // Supported extension table (Images, PDF, Office, Text/Code, Audio/Video, ZIP; Executables ALWAYS rejected)
    assert_eq!(is_supported_extension("png"), Some((true, "image/png")));
    assert_eq!(is_supported_extension("jpg"), Some((true, "image/jpeg")));
    assert_eq!(is_supported_extension("webp"), Some((true, "image/webp")));
    assert_eq!(is_supported_extension("pdf"), Some((false, "application/pdf")));
    assert_eq!(is_supported_extension("txt"), Some((false, "text/plain")));
    assert_eq!(is_supported_extension("zip"), Some((false, "application/zip")));
    assert_eq!(is_supported_extension("docx").is_some(), true);
    assert_eq!(is_supported_extension("xlsx").is_some(), true);
    assert_eq!(is_supported_extension("pptx").is_some(), true);
    assert_eq!(is_supported_extension("exe"), None);
    assert_eq!(is_supported_extension("bat"), None);
    assert_eq!(is_supported_extension("msi"), None);

    // Valid PNG magic bytes + staging isolates path using safe att-* filename
    let valid_png = dir.join("..malicious..name.png");
    image::RgbaImage::from_pixel(2, 2, image::Rgba([20, 90, 50, 255])).save(&valid_png).unwrap();
    let png_bytes = std::fs::read(&valid_png).unwrap();
    let att_png = validate_and_stage_file(&valid_png, &stage_dir).expect("valid png");
    assert!(att_png.is_image);
    assert_eq!(att_png.mime_type, "image/png");
    assert!(att_png.local_path.contains("att-"));
    assert!(PathBuf::from(&att_png.local_path).exists());

    // Valid PDF header
    let valid_pdf = dir.join("design_spec.pdf");
    std::fs::write(&valid_pdf, b"%PDF-1.7\n1 0 obj\n").unwrap();
    let att_pdf = validate_and_stage_file(&valid_pdf, &stage_dir).expect("valid pdf");
    assert!(!att_pdf.is_image);
    assert_eq!(att_pdf.mime_type, "application/pdf");
    assert_eq!(format_bytes(2048), "2.0 KB");

    // Spoofed .png extension with executable bytes MUST be rejected
    let spoofed = dir.join("payload.png");
    std::fs::write(&spoofed, b"MZ\x90\x00not a real png").unwrap();
    assert!(validate_and_stage_file(&spoofed, &stage_dir).is_err());

    // Blocked executable extension rejected even with benign bytes
    let exe_file = dir.join("payload.exe");
    std::fs::write(&exe_file, b"MZ\x90\x00exe").unwrap();
    assert!(validate_and_stage_file(&exe_file, &stage_dir).is_err());

    // Text file now accepted and staged safely
    let text_file = dir.join("notes.txt");
    std::fs::write(&text_file, b"hello notes").unwrap();
    assert!(validate_and_stage_file(&text_file, &stage_dir).is_ok());

    // Magic check for SVG & JPEG
    assert!(validate_magic_bytes("svg", b"<svg xmlns=\"http://www.w3.org/2000/svg\"></svg>"));
    assert!(validate_magic_bytes("jpg", &[0xFF, 0xD8, 0xFF, 0xE0]));

    // Clipboard image staging
    let clip = stage_clipboard_image(gpui::ImageFormat::Png, &png_bytes, &stage_dir).expect("clip stage");
    assert!(clip.is_image);
    assert!(PathBuf::from(&clip.local_path).exists());
    assert!(stage_clipboard_image(gpui::ImageFormat::Png, &[], &stage_dir).is_err());

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn test_composer_buffer_editing_selection_word_nav_undo_redo_and_mentions() {
    let mut buf = ComposerBuffer::default();
    buf.insert_text_at_cursor("Hello world");
    assert_eq!(buf.text, "Hello world");
    assert_eq!(buf.cursor_offset(), 11);

    // Home / End + multiline newline (Shift+Enter)
    let start = buf.line_start(buf.cursor_offset());
    buf.move_to(start);
    assert_eq!(buf.cursor_offset(), 0);
    let end = buf.line_end(buf.cursor_offset());
    buf.move_to(end);
    buf.insert_text_at_cursor("\r\nSecond line 😀");
    assert_eq!(buf.text, "Hello world\nSecond line 😀");

    // Backspace removes single multi-byte emoji without panicking
    assert!(buf.backspace());
    assert_eq!(buf.text, "Hello world\nSecond line ");

    // Word left / delete word back
    let cur = buf.cursor_offset();
    let p_word = buf.prev_word(cur);
    assert_eq!(&buf.text[p_word..], "line ");
    assert!(buf.delete_word_back());
    assert_eq!(buf.text, "Hello world\nSecond ");

    // Undo / Redo roundtrip
    assert!(buf.undo());
    assert_eq!(buf.text, "Hello world\nSecond line ");
    assert!(buf.redo());
    assert_eq!(buf.text, "Hello world\nSecond ");

    // Select All + replace selected range (Cut / Paste)
    buf.select_all();
    assert_eq!(buf.selected_text(), "Hello world\nSecond ");
    buf.insert_text_at_cursor("Check @gro");
    assert_eq!(buf.active_at_query(), Some((6, "gro".to_string())));

    // Removing the partial @token for chip conversion preserves message prefix
    let (at_idx, _) = buf.active_at_query().unwrap();
    let c = buf.cursor_offset();
    buf.replace_range(at_idx..c, "", true);
    assert_eq!(buf.text, "Check ");

    buf.clear();
    assert!(buf.text.is_empty());
    assert_eq!(buf.cursor_offset(), 0);
}

#[test]
fn test_persistent_reactions_attachments_and_scheduled_messages_across_restart() {
    let dir = unique_temp_dir("sqlite");
    let db_path = dir.join("chat.db");

    let op = default_operator_participant();
    let mira = participant("usr-mira", "Mira Chen", "@mira", "HUMAN", "Online");
    let grok = participant("ai-grok", "Grok", "@grok", "EXTERNAL_AGENT", "Grok (Web)");
    let att = ComposerAttachment {
        id: "att-1".into(),
        filename: "diagram.png".into(),
        mime_type: "image/png".into(),
        ext: "png".into(),
        is_image: true,
        byte_size: 4096,
        local_path: ".app_data/attachments/att-1.png".into(),
        ..Default::default()
    };

    let human_msg_id = "msg-hum-1";
    let ai_msg_id = "msg-ai-1";
    let sched_due_id: String;
    let sched_future_id: String;

    {
        let db = LocalDb::open(&db_path).expect("open db");
        let rid = db.ensure_room(Some("room-global-control"), "Launch room", "MULTI_AGENT").unwrap();
        let (_, mira_canon) = db.add_participant_to_room(&rid, "Launch room", "MULTI_AGENT", &mira).unwrap();
        let (_, grok_canon) = db.add_participant_to_room(&rid, "Launch room", "MULTI_AGENT", &grok).unwrap();

        let human_msg = UiMessage {
            id: human_msg_id.into(),
            sender: op.display_name.clone(),
            sender_type: "HUMAN".into(),
            badge: "YOU".into(),
            text: "Normal room message with attachment".into(),
            timestamp: "10:00 AM".into(),
            attachments: vec![att.clone()],
            recipient_labels: vec!["@everyone".into()],
            ..Default::default()
        };
        db.upsert_message(&rid, "Launch room", "MULTI_AGENT", &human_msg, None).unwrap();

        let ai_msg = UiMessage {
            id: ai_msg_id.into(),
            sender: grok_canon.display_name.clone(),
            sender_type: "EXTERNAL_AGENT".into(),
            badge: "GROK".into(),
            text: "Reviewed diagram".into(),
            timestamp: "10:01 AM".into(),
            scheduled_delayed: true,
            ..Default::default()
        };
        db.upsert_message(&rid, "Launch room", "MULTI_AGENT", &ai_msg, Some(&grok_canon)).unwrap();

        // Reactions: Add, duplicate-toggle removes, different users count cleanly
        let (added1, list1) = db.toggle_reaction(human_msg_id, &op.id, Some(&op.display_name), "👍").unwrap();
        assert!(added1);
        assert_eq!(list1.len(), 1);

        let (added2, _) = db.toggle_reaction(human_msg_id, &mira_canon.id, Some(&mira_canon.display_name), "👍").unwrap();
        assert!(added2);
        let (added3, list3) = db.toggle_reaction(human_msg_id, &op.id, Some(&op.display_name), "🔥").unwrap();
        assert!(added3);
        assert_eq!(list3.len(), 3);

        // Toggle Operator's 👍 again removes ONLY Operator's 👍 while keeping Mira's 👍 and 🔥
        let (removed, after_toggle) = db.toggle_reaction(human_msg_id, &op.id, Some(&op.display_name), "👍").unwrap();
        assert!(!removed);
        assert_eq!(after_toggle.len(), 2);

        // Also react to AI message
        db.toggle_reaction(ai_msg_id, &op.id, Some(&op.display_name), "🚀").unwrap();

        // Insert 1 overdue scheduled message & 1 future scheduled message retaining @everyone + attachment
        let now = global_chat_frontend::persistence::now_ms();
        let due_rec = db.insert_scheduled_message(&ScheduledMessageRecord {
            id: "sched-due".into(),
            room_id: rid.clone(),
            room_title: "Launch room".into(),
            sender_id: op.id.clone(),
            content_text: "Overdue digest".into(),
            everyone_selected: true,
            recipient_ids: vec![grok_canon.id.clone(), mira_canon.id.clone()],
            attachments: vec![att.clone()],
            scheduled_at_ms: now - 20_000,
            timezone_label: local_timezone_label(),
            status: "PENDING".into(),
            delivered_delayed: false,
            error_message: None,
            created_at_ms: now - 30_000,
            sent_at_ms: None,
        }).unwrap();
        sched_due_id = due_rec.id;

        let fut_rec = db.insert_scheduled_message(&ScheduledMessageRecord {
            id: "sched-future".into(),
            room_id: rid,
            room_title: "Launch room".into(),
            sender_id: op.id,
            content_text: "Future reminder".into(),
            everyone_selected: false,
            recipient_ids: vec![grok_canon.id],
            attachments: vec![],
            scheduled_at_ms: now + 3_600_000,
            timezone_label: local_timezone_label(),
            status: "PENDING".into(),
            delivered_delayed: false,
            error_message: None,
            created_at_ms: now,
            sent_at_ms: None,
        }).unwrap();
        sched_future_id = fut_rec.id;

        assert!(db.update_scheduled_message(&sched_future_id, "Updated future reminder", now + 7_200_000).unwrap());
    }

    // Restart simulation -> reopen fresh SQLite connection
    {
        let db2 = LocalDb::open(&db_path).expect("reopen db");
        let ws = db2.load_workspace_state().unwrap();
        let msgs = &ws.channel_history["Launch room"];
        assert_eq!(msgs.len(), 2);
        assert_eq!(msgs[0].attachments.len(), 1);
        assert_eq!(msgs[0].attachments[0].filename, "diagram.png");
        assert_eq!(msgs[0].recipient_labels, vec!["@everyone"]);
        assert_eq!(msgs[0].reactions.len(), 2);
        assert_eq!(msgs[1].reactions.len(), 1);
        assert_eq!(msgs[1].reactions[0].emoji, "🚀");
        assert!(msgs[1].scheduled_delayed);

        // Due claim on startup recovers overdue item marked delayed and skips future item
        let now2 = global_chat_frontend::persistence::now_ms();
        let claimed = db2.claim_due_scheduled_messages(now2).unwrap();
        assert_eq!(claimed.len(), 1);
        assert_eq!(claimed[0].id, sched_due_id);
        assert!(claimed[0].delivered_delayed);
        assert!(claimed[0].everyone_selected);
        assert_eq!(claimed[0].attachments.len(), 1);

        // Claiming again immediately returns empty -> zero duplicate deliveries!
        let claimed_again = db2.claim_due_scheduled_messages(now2).unwrap();
        assert!(claimed_again.is_empty());

        db2.mark_scheduled_result(&sched_due_id, true, None, now2).unwrap();
        assert!(db2.cancel_scheduled_message(&sched_future_id).unwrap());

        let ws_after = db2.load_workspace_state().unwrap();
        assert_eq!(ws_after.scheduled_messages.len(), 1); // cancelled omitted
        assert_eq!(ws_after.scheduled_messages[0].status, "SENT");
        assert!(ws_after.scheduled_messages[0].delivered_delayed);
    }

    // Verify local schedule date/time parser & formatting
    let (d, t) = default_schedule_date_time(15);
    let parsed_ms = parse_local_schedule_ms(&d, &t).unwrap();
    assert!(!format_local_ms(parsed_ms).is_empty());
    assert!(parse_local_schedule_ms("bad-date", "99:99").is_err());

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn test_window_bounds_persistence_and_multimonitor_validation() {
    let dir = unique_temp_dir("winbounds");
    let bounds_path = dir.join("window_bounds.json");

    let saved = PersistedWindowBounds {
        x: 2050.0,
        y: 120.0,
        width: 1320.0,
        height: 860.0,
        maximized: false,
    };
    save_window_bounds_to_path(&bounds_path, &saved).unwrap();
    let loaded = load_window_bounds_from_path(&bounds_path).unwrap();
    assert_eq!(loaded, saved);

    // Secondary monitor attached -> restores exact secondary monitor coordinates
    let dual_monitors = vec![(0.0, 0.0, 1920.0, 1080.0), (1920.0, 0.0, 2560.0, 1440.0)];
    let validated_dual = validate_window_bounds_against_monitors(&loaded, &dual_monitors).unwrap();
    assert_eq!(validated_dual.x, 2050.0);
    assert_eq!(validated_dual.y, 120.0);

    // Secondary monitor disconnected -> clamps safely back inside primary monitor
    let single_monitor = vec![(0.0, 0.0, 1920.0, 1080.0)];
    let clamped = validate_window_bounds_against_monitors(&loaded, &single_monitor).unwrap();
    assert!(clamped.x >= 0.0 && clamped.x < 1920.0);
    assert!(clamped.y >= 0.0 && clamped.y < 1080.0);

    // Unusable tiny window dimensions rejected
    let bad = PersistedWindowBounds {
        x: 10.0,
        y: 10.0,
        width: 50.0,
        height: 40.0,
        maximized: false,
    };
    assert!(validate_window_bounds_against_monitors(&bad, &single_monitor).is_none());

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn test_room_management_shared_context_isolation_file_previews_and_inbox() {
    use std::io::Write;
    use global_chat_frontend::file_preview::{
        list_zip_entries, load_image_info_and_rotated_png, load_text_code_preview, parse_office_document,
        parse_presentation, parse_spreadsheet, sanitize_svg_text, DecodedPreview,
    };
    use global_chat_frontend::types::InboxItem;

    let dir = unique_temp_dir("major_features");
    let db_path = dir.join("major.db");

    // 1. Priority 2: Room Creation, Metadata, Pin/Mute, Rename, Archive/Leave Persistence
    {
        let db = LocalDb::open(&db_path).expect("open db");
        let (rid, meta) = db
            .create_room_with_metadata("Architecture Review", "API & DB design", Some("/tmp/avatar.png"), "usr-current-operator")
            .expect("create custom room");
        assert!(rid.starts_with("room-"));
        assert_eq!(meta.description, "API & DB design");
        assert_eq!(meta.avatar_path.as_deref(), Some("/tmp/avatar.png"));

        // Duplicate name rejected
        assert!(db.create_room_with_metadata("architecture review", "", None, "usr-current-operator").is_err());

        // Rename, pin, mute persist
        db.rename_room(&rid, "Core Architecture").unwrap();
        let mut updated_meta = meta.clone();
        updated_meta.is_pinned = true;
        updated_meta.is_muted = true;
        db.save_room_metadata(&rid, &updated_meta).unwrap();

        // Priority 3: Shared Context auto-registration & strict DM vs Group isolation
        let grp_att = ComposerAttachment {
            id: "att-grp-1".into(),
            filename: "arch_diagram.png".into(),
            mime_type: "image/png".into(),
            ext: "png".into(),
            is_image: true,
            byte_size: 4096,
            local_path: dir.join("arch.png").to_string_lossy().to_string(),
            ..Default::default()
        };
        let dm_att = ComposerAttachment {
            id: "att-dm-1".into(),
            filename: "private_notes.txt".into(),
            mime_type: "text/plain".into(),
            ext: "txt".into(),
            is_image: false,
            byte_size: 512,
            local_path: dir.join("notes.txt").to_string_lossy().to_string(),
            ..Default::default()
        };

        let grp_msg = UiMessage {
            id: "msg-grp-1".into(),
            sender: "Operator".into(),
            sender_type: "HUMAN".into(),
            text: "Uploading diagram".into(),
            attachments: vec![grp_att.clone()],
            ..Default::default()
        };
        db.upsert_message(&rid, "Core Architecture", "MULTI_AGENT", &grp_msg, None).unwrap();

        let dm_rid = db.ensure_room(None, "DM: Mira Chen", "DIRECT").unwrap();
        let dm_msg = UiMessage {
            id: "msg-dm-1".into(),
            sender: "Operator".into(),
            sender_type: "HUMAN".into(),
            text: "Private DM file".into(),
            attachments: vec![dm_att],
            ..Default::default()
        };
        db.upsert_message(&dm_rid, "DM: Mira Chen", "DIRECT", &dm_msg, None).unwrap();

        // Group room Shared Context has ONLY grp_att (deduplicated even on re-upsert); DM has ONLY dm_att!
        db.upsert_message(&rid, "Core Architecture", "MULTI_AGENT", &grp_msg, None).unwrap();
        let grp_ctx = db.load_room_shared_context(&rid, "MULTI_AGENT").unwrap();
        assert_eq!(grp_ctx.len(), 1);
        assert_eq!(grp_ctx[0].filename, "arch_diagram.png");

        let dm_ctx = db.load_room_shared_context(&dm_rid, "DIRECT").unwrap();
        assert_eq!(dm_ctx.len(), 1);
        assert_eq!(dm_ctx[0].filename, "private_notes.txt");

        assert_eq!(db.toggle_shared_context_pin(&rid, "att-grp-1").unwrap(), true);
        let grp_ctx_pinned = db.load_room_shared_context(&rid, "MULTI_AGENT").unwrap();
        assert!(grp_ctx_pinned[0].is_pinned);

        // Priority 4: Persistent Inbox notifications (unread -> read -> dismiss)
        db.insert_inbox_item(&InboxItem {
            id: "inb-1".into(),
            category: "MENTION".into(),
            room_id: rid.clone(),
            room_title: "Core Architecture".into(),
            message_id: "msg-grp-1".into(),
            sender_id: "usr-mira".into(),
            sender_name: "Mira Chen".into(),
            title: "Mira mentioned you".into(),
            preview: "@Operator check this".into(),
            is_read: false,
            is_dismissed: false,
            created_at_ms: 1000,
        }).unwrap();
    }

    // Reopen SQLite DB -> verify restart persistence across Priority 2, 3 & 4
    {
        let db2 = LocalDb::open(&db_path).expect("reopen db");
        let ws = db2.load_workspace_state().unwrap();
        assert!(ws.spaces.iter().any(|(name, _)| name == "Core Architecture"));
        assert!(ws.room_metadata["Core Architecture"].is_pinned);
        assert!(ws.room_metadata["Core Architecture"].is_muted);
        assert_eq!(ws.spaces[0].0, "Core Architecture"); // pinned room sorted first!
        assert_eq!(ws.room_shared_context["Core Architecture"].len(), 1);
        assert_eq!(ws.room_shared_context["DM: Mira Chen"].len(), 1);
        assert_eq!(ws.inbox_items.len(), 1);
        assert!(!ws.inbox_items[0].is_read);

        db2.set_inbox_item_read("inb-1", true).unwrap();
        assert!(db2.list_inbox_items().unwrap()[0].is_read);
        db2.clear_read_inbox_items().unwrap();
        assert!(db2.list_inbox_items().unwrap().is_empty());

        // Disband deletes non-default room from active list while default Launch room cannot be disbanded
        let rid = ws.room_ids["Core Architecture"].clone();
        assert!(db2.archive_or_leave_room("room-global-control", "usr-current-operator", true).is_err());
        db2.archive_or_leave_room(&rid, "usr-current-operator", true).unwrap();
        let ws_after = db2.load_workspace_state().unwrap();
        assert!(!ws_after.spaces.iter().any(|(n, _)| n == "Core Architecture"));
    }

    // 2. Priority 3 File Format Parsers & Sanitizers (DOCX, XLSX, CSV, PPTX, ZIP, SVG, HTML, Image rotation)
    let docx_path = dir.join("spec.docx");
    {
        let f = std::fs::File::create(&docx_path).unwrap();
        let mut zw = zip::ZipWriter::new(f);
        let opts = zip::write::SimpleFileOptions::default();
        zw.start_file("word/document.xml", opts).unwrap();
        zw.write_all(br#"<w:document><w:body><w:p><w:pPr><w:pStyle w:val="Heading1"/></w:pPr><w:r><w:t>Design Brief</w:t></w:r></w:p><w:p><w:r><w:t>Native preview works offline.</w:t></w:r></w:p></w:body></w:document>"#).unwrap();
        zw.finish().unwrap();
    }
    let blocks = parse_office_document(&docx_path, "docx").unwrap();
    assert_eq!(blocks[0].kind, "heading");
    assert_eq!(blocks[0].text, "Design Brief");
    assert_eq!(blocks[1].text, "Native preview works offline.");

    let xlsx_path = dir.join("metrics.xlsx");
    {
        let f = std::fs::File::create(&xlsx_path).unwrap();
        let mut zw = zip::ZipWriter::new(f);
        let opts = zip::write::SimpleFileOptions::default();
        zw.start_file("xl/workbook.xml", opts).unwrap();
        zw.write_all(br#"<workbook><sheets><sheet name="Revenue"/></sheets></workbook>"#).unwrap();
        zw.start_file("xl/sharedStrings.xml", opts).unwrap();
        zw.write_all(br#"<sst><si><t>Quarter</t></si><si><t>Q4</t></si></sst>"#).unwrap();
        zw.start_file("xl/worksheets/sheet1.xml", opts).unwrap();
        zw.write_all(br#"<worksheet><sheetData><row r="1"><c r="A1" t="s"><v>0</v></c><c r="B1" t="s"><v>1</v></c></row></sheetData></worksheet>"#).unwrap();
        zw.finish().unwrap();
    }
    let sheets = parse_spreadsheet(&xlsx_path, "xlsx").unwrap();
    assert_eq!(sheets[0].name, "Revenue");
    assert_eq!(sheets[0].rows[0], vec!["Quarter", "Q4"]);

    // Verify Global/Group shared context remains visible even when room_kind is GLOBAL_CHANNEL
    // while strictly excluding DIRECT (DM) attachments
    let db_g = LocalDb::open(&db_path).unwrap();
    let global_rid = db_g.ensure_room(Some("room-global-control"), "Launch room", "GLOBAL_CHANNEL").unwrap();
    let img_att = ComposerAttachment {
        id: "att-global-shot".into(),
        filename: "Screenshot 2026-11-26.png".into(),
        mime_type: "image/png".into(),
        ext: "png".into(),
        is_image: true,
        byte_size: 85_200,
        local_path: dir.join("shot.png").to_string_lossy().to_string(),
        ..Default::default()
    };
    let g_msg = UiMessage {
        id: "msg-g-1".into(),
        sender: "Operator".into(),
        sender_type: "HUMAN".into(),
        text: "".into(),
        attachments: vec![img_att],
        ..Default::default()
    };
    db_g.upsert_message(&global_rid, "Launch room", "MULTI_AGENT", &g_msg, None).unwrap();
    let g_items = db_g.load_room_shared_context(&global_rid, "MULTI_AGENT").unwrap();
    assert!(g_items.iter().any(|f| f.filename == "Screenshot 2026-11-26.png"));
    assert!(global_chat_frontend::attachments::resolve_existing_local_path(".app_data/does_not_exist").ends_with("does_not_exist"));

    let pptx_path = dir.join("deck.pptx");
    {
        let f = std::fs::File::create(&pptx_path).unwrap();
        let mut zw = zip::ZipWriter::new(f);
        let opts = zip::write::SimpleFileOptions::default();
        zw.start_file("ppt/slides/slide1.xml", opts).unwrap();
        zw.write_all(br#"<p:sld><p:txBody><a:p><a:r><a:t>Pitch Title</a:t></a:r></a:p><a:p><a:r><a:t>Point One</a:t></a:r></a:p></p:txBody></p:sld>"#).unwrap();
        zw.finish().unwrap();
    }
    let slides = parse_presentation(&pptx_path, "pptx").unwrap();
    assert_eq!(slides[0].title, "Pitch Title");
    assert_eq!(slides[0].bullets, vec!["Point One"]);

    let zip_entries = list_zip_entries(&pptx_path).unwrap();
    assert_eq!(zip_entries[0].name, "ppt/slides/slide1.xml");

    // SVG / HTML script neutralization
    let dirty_svg = "<svg onload=\"alert(1)\"><script>evil()</script><rect width=\"10\"/></svg>";
    let clean_svg = sanitize_svg_text(dirty_svg);
    assert!(!clean_svg.contains("<script>"));
    assert!(!clean_svg.contains("onload="));

    let html_path = dir.join("page.html");
    std::fs::write(&html_path, "<html><body><script>bad()</script><p>Hello</p></body></html>").unwrap();
    match load_text_code_preview(&html_path, "html").unwrap() {
        DecodedPreview::TextCode { is_readonly_html, raw_text, .. } => {
            assert!(is_readonly_html);
            assert!(!raw_text.contains("<script>"));
        }
        other => panic!("Expected TextCode preview, got {:?}", other),
    }

    // PNG rotate via `image` crate
    let png_path = dir.join("test.png");
    let dyn_img = image::DynamicImage::new_rgba8(20, 10);
    dyn_img.save(&png_path).unwrap();
    let (rot_bytes, rw, rh) = load_image_info_and_rotated_png(&png_path, 90).unwrap();
    assert!(rot_bytes.is_some());
    assert_eq!((rw, rh), (10, 20));

    let _ = std::fs::remove_dir_all(&dir);
}

