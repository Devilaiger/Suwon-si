use gpui::{point, px, size, Bounds, Size};

use global_chat_frontend::components::messages::{
    parse_inline_spans, parse_markdown_to_blocks, resolve_ai_card_theme,
};
use global_chat_frontend::components::sidebar::dm_avatar_letter;
use global_chat_frontend::file_preview::{classify_code_line_kind, CodeLineKind};
use global_chat_frontend::overlay_layout::{compute_point_menu_placement, compute_popup_placement};
use global_chat_frontend::theme;
use global_chat_frontend::types::ResponseBlock;

#[test]
fn test_markdown_parser_handles_headings_lists_code_tables_and_streaming_fences() {
    let md = "\
### Deployment Plan

Here is **step one** with `cargo check`:

- First item
* Second item

1. Build binary
2. Capture visual check

> Verify loopback-only bindings.

| Metric | Target |
| --- | --- |
| Frame Budget | 120 FPS |

```rust
// check theme token
pub fn verify() -> u32 {
    0x1b4332
}
```

$$E = mc^2$$

```python
def streaming_incomplete():";

    let blocks = parse_markdown_to_blocks(md);
    assert!(matches!(blocks.first(), Some(ResponseBlock::Heading { level: 3, text }) if text == "Deployment Plan"));
    assert!(blocks.iter().any(|b| matches!(b, ResponseBlock::List { ordered: false, items } if items == &vec!["First item".to_string(), "Second item".to_string()])));
    assert!(blocks.iter().any(|b| matches!(b, ResponseBlock::List { ordered: true, items } if items.len() == 2 && items[0].contains("Build binary"))));
    assert!(blocks.iter().any(|b| matches!(b, ResponseBlock::Quote { text } if text.contains("loopback"))));
    assert!(blocks.iter().any(|b| matches!(b, ResponseBlock::Table { headers, rows } if headers == &vec!["Metric".to_string(), "Target".to_string()] && rows[0] == vec!["Frame Budget".to_string(), "120 FPS".to_string()])));
    assert!(blocks.iter().any(|b| matches!(b, ResponseBlock::CodeBlock { language: Some(l), code } if l == "rust" && code.contains("0x1b4332"))));
    assert!(blocks.iter().any(|b| matches!(b, ResponseBlock::Math { display: true, latex } if latex == "E = mc^2")));
    assert!(blocks.iter().any(|b| matches!(b, ResponseBlock::CodeBlock { language: Some(l), code } if l == "python" && code.contains("streaming_incomplete"))));
}

#[test]
fn test_inline_markdown_spans_preserve_utf8_boundaries_and_ranges() {
    let (cleaned, spans) = parse_inline_spans("🚀 **Launch** `v2.1` — prêt **go**");
    assert_eq!(cleaned, "🚀 Launch v2.1 — prêt go");
    assert_eq!(spans.len(), 3);
    assert_eq!(&cleaned[spans[0].0.clone()], "Launch");
    assert_eq!(&cleaned[spans[1].0.clone()], "v2.1");
    assert_eq!(&cleaned[spans[2].0.clone()], "go");

    // Unclosed delimiters must render safely as plain text without panicking
    let (raw_clean, raw_spans) = parse_inline_spans("unclosed `tick and **bold");
    assert_eq!(raw_clean, "unclosed `tick and **bold");
    assert!(raw_spans.is_empty());
}

#[test]
fn test_dm_avatar_letter_uses_contact_initial_never_hardcoded_d() {
    assert_eq!(dm_avatar_letter("Grok"), "G");
    assert_eq!(dm_avatar_letter("Mira Chen"), "M");
    assert_eq!(dm_avatar_letter("  claude"), "C");
    assert_eq!(dm_avatar_letter(""), "?");
}

#[test]
fn test_theme_tokens_and_ai_card_palettes_stay_refined_and_responsive() {
    assert_eq!(theme::ACCENT_PRIMARY(), 0x514691);
    assert_eq!(theme::BG_CANVAS(), 0xffffff);
    assert!(theme::LEFT_SIDEBAR_COMPACT < theme::LEFT_SIDEBAR_WIDTH);
    assert!(theme::RIGHT_SIDEBAR_COMPACT < theme::RIGHT_SIDEBAR_WIDTH);
    assert!(theme::HEADER_HEIGHT <= 56.0);

    let (glyph, _bg, _fg, _border, _dot, label, _pbg, _pfg, card_bg) =
        resolve_ai_card_theme("Grok", "GROK", None);
    assert_eq!(glyph, "✕");
    assert_eq!(label, "GROK");
    assert_eq!(card_bg, gpui::rgb(theme::BG_CANVAS()));

    let (fail_glyph, _, _, _, _, fail_label, _, _, _) =
        resolve_ai_card_theme("Grok", "", Some("Failed"));
    assert_eq!(fail_glyph, "⚠");
    assert_eq!(fail_label, "DELIVERY FAILED");

    let (sys_glyph, _, _, _, _, sys_label, _, _, _) =
        resolve_ai_card_theme("System", "LOCAL RIG", None);
    assert_eq!(sys_glyph, "⚙");
    assert_eq!(sys_label, "LOCAL RIG");
}

#[test]
fn test_code_syntax_classifier_and_narrow_viewport_popover_clamping() {
    assert_eq!(classify_code_line_kind("// comment", "rust"), CodeLineKind::Comment);
    assert_eq!(classify_code_line_kind("pub fn main() {", "rust"), CodeLineKind::Keyword);
    assert_eq!(classify_code_line_kind("  \"model\": \"qwen\"", "json"), CodeLineKind::KeyValue);
    assert_eq!(classify_code_line_kind("  x + 1", "rust"), CodeLineKind::Normal);

    let narrow_vp = Size {
        width: px(760.0),
        height: px(600.0),
    };
    let anchor = Bounds {
        origin: point(px(710.0), px(46.0)),
        size: size(px(120.0), px(28.0)),
    };
    let placed = compute_popup_placement(anchor, 276.0, 300.0, narrow_vp, false, 8.0);
    assert!(f32::from(placed.position.x) >= 8.0);
    assert!(f32::from(placed.max_width) <= 744.0);

    let pt = compute_point_menu_placement(point(px(750.0), px(590.0)), 220.0, 180.0, narrow_vp, false, 8.0);
    assert!(f32::from(pt.position.x) <= 752.0);
    assert!(f32::from(pt.max_height) <= 584.0);
}

#[test]
fn test_responsive_modal_clamping_and_platform_shortcut() {
    assert_eq!(theme::modal_width(720.0, 720.0), 688.0);
    assert_eq!(theme::modal_width(500.0, 720.0), 468.0);
    assert_eq!(theme::modal_width(1440.0, 720.0), 720.0);
    assert_eq!(theme::modal_max_height(520.0, 690.0), 480.0);
    assert_eq!(theme::modal_max_height(900.0, 690.0), 690.0);

    #[cfg(not(target_os = "macos"))]
    assert_eq!(theme::platform_search_shortcut(), "Ctrl+K");
    #[cfg(target_os = "macos")]
    assert_eq!(theme::platform_search_shortcut(), "⌘K");
}

#[test]
fn test_persisted_ui_prefs_and_multi_monitor_edge_bounds() {
    use global_chat_frontend::persistence::{
        load_ui_prefs_from_path, save_ui_prefs_to_path, validate_window_bounds_against_monitors,
        PersistedUiPrefs, PersistedWindowBounds,
    };

    let tmp_dir = std::env::temp_dir().join(format!(
        "global_chat_ui_prefs_test_{}",
        std::process::id()
    ));
    let _ = std::fs::create_dir_all(&tmp_dir);
    let prefs_path = tmp_dir.join("ui_prefs.json");
    let _ = std::fs::remove_file(&prefs_path);

    let saved = PersistedUiPrefs {
        left_sidebar_open: false,
        right_sidebar_open: false,
        appearance: theme::Appearance::Dark,
        left_width: 310, right_width: 380, density: 2,
        room_drafts: [("Launch room".into(), "An unsent draft".into())].into(),
        reduced_motion: true,
        ..Default::default()
    };
    save_ui_prefs_to_path(&prefs_path, &saved).unwrap();
    // Windows must replace the existing file without a partially-written JSON value.
    save_ui_prefs_to_path(&prefs_path, &saved).unwrap();
    let loaded = load_ui_prefs_from_path(&prefs_path).unwrap();
    assert_eq!(loaded, saved);
    let _ = std::fs::remove_dir_all(&tmp_dir);

    let monitors = vec![(0.0, 0.0, 2560.0, 1080.0), (2560.0, 0.0, 1920.0, 1080.0)];

    // Left DWM shadow edge + top monitor edge remains valid
    let edge = PersistedWindowBounds {
        x: -7.0,
        y: 0.0,
        width: 1200.0,
        height: 800.0,
        maximized: false,
    };
    assert_eq!(validate_window_bounds_against_monitors(&edge, &monitors), Some(edge));

    // Secondary monitor position preserved when secondary display is present
    let second_mon = PersistedWindowBounds {
        x: 2700.0,
        y: 120.0,
        width: 1200.0,
        height: 820.0,
        maximized: false,
    };
    assert_eq!(
        validate_window_bounds_against_monitors(&second_mon, &monitors),
        Some(second_mon.clone())
    );

    // Disconnected secondary monitor safely recentered onto primary monitor
    let primary_only = vec![(0.0, 0.0, 2560.0, 1080.0)];
    let recovered = validate_window_bounds_against_monitors(&second_mon, &primary_only).unwrap();
    assert!(recovered.x >= 0.0 && recovered.x + recovered.width <= 2560.0);
    assert!(recovered.y >= 0.0 && recovered.y + recovered.height <= 1080.0);
}

#[test]
fn appearance_and_sidebar_fit_preserve_legacy_preferences() {
    use global_chat_frontend::{theme::*, persistence::PersistedUiPrefs};
    let old: PersistedUiPrefs = serde_json::from_str(r#"{"left_sidebar_open":false,"right_sidebar_open":true}"#).unwrap();
    assert_eq!(old.appearance, Appearance::System);
    assert_eq!((old.left_width, old.right_width), (240, 300));
    assert_eq!(visible_panels(720., true, true, 240., 300.), (true, false));
    assert_eq!(visible_panels(1260., true, true, 340., 420.), (true, true));
    apply_appearance(Appearance::Dark, gpui::WindowAppearance::Light);
    assert_eq!(BG_CANVAS(), 0x19191e);
    assert_eq!(INK_PRIMARY(), 0xf5f4fa);
    apply_appearance(Appearance::System, gpui::WindowAppearance::Dark);
    assert!(is_dark());
    apply_appearance(Appearance::Light, gpui::WindowAppearance::Dark);
    assert_eq!(BG_CANVAS(), 0xffffff);
}

#[test]
fn conversation_search_matches_date_person_and_attachment() {
    use global_chat_frontend::{components::messages::message_matches, types::{UiMessage, ComposerAttachment}};
    let m = UiMessage { sender: "Teammate".into(), text: "A report".into(), created_at_ms: 1795953600000,
        attachments: vec![ComposerAttachment { filename: "Budget.xlsx".into(), ..Default::default() }], ..Default::default() };
    assert!(message_matches(&m, "TEAMMATE"));
    assert!(message_matches(&m, "budget.xlsx"));
    assert!(message_matches(&m, "2026-11-29"));
    assert!(!message_matches(&m, "missing query"));
}

#[test]
fn grok_leading_label_is_presented_once_without_modifying_answer() {
    use global_chat_frontend::{components::messages::without_repeated_provider_heading, types::ResponseBlock};
    let blocks = vec![ResponseBlock::Heading { level: 2, text: "Grok".into() }, ResponseBlock::Paragraph { text: "Ask Grok about this".into() }];
    assert_eq!(without_repeated_provider_heading("Grok", &blocks).len(), 1);
    assert_eq!(without_repeated_provider_heading("Operator", &blocks).len(), 2);
    assert_eq!(without_repeated_provider_heading("Grok", &blocks[..1]).len(), 1);
    assert_eq!(blocks.len(), 2);
}

#[test]
fn composer_tray_status_and_placeholders_reflect_real_room_state() {
    use global_chat_frontend::components::composer::{
        composer_placeholder_for_room, summarize_composer_tray_status,
    };
    use global_chat_frontend::theme::{
        apply_appearance, Appearance, COMPOSER_CARD_BG, COMPOSER_TRAY_BG,
    };

    assert_eq!(
        composer_placeholder_for_room("Launch room"),
        "Message Launch room, or @ an agent"
    );
    assert_eq!(
        composer_placeholder_for_room("DM: Grok"),
        "Ask Grok, or @ an agent"
    );

    assert_eq!(
        summarize_composer_tray_status(false, "Connecting to local backend…", None, 0, &["Grok"], "Launch room"),
        ("Connecting".into(), "Connecting to local backend…".into())
    );
    assert_eq!(
        summarize_composer_tray_status(true, "", None, 0, &["LM Studio", "Grok", "Claude", "Gemini"], "Launch room"),
        ("4 connected".into(), "Room can route to LM Studio, Grok and 2 more".into())
    );
    assert_eq!(
        summarize_composer_tray_status(true, "", Some("Grok is responding..."), 1, &["Grok"], "Launch room"),
        ("1 working".into(), "Grok is responding...".into())
    );
    assert_eq!(
        summarize_composer_tray_status(true, "", None, 0, &[], "Launch room"),
        ("0 connected".into(), "Add an AI teammate or @mention in #Launch room".into())
    );

    apply_appearance(Appearance::Dark, gpui::WindowAppearance::Light);
    assert_ne!(COMPOSER_CARD_BG(), COMPOSER_TRAY_BG());
    apply_appearance(Appearance::Light, gpui::WindowAppearance::Dark);
    assert_ne!(COMPOSER_CARD_BG(), COMPOSER_TRAY_BG());

    use global_chat_frontend::components::composer::composer_perimeter_point;
    let (w, h, r) = (740.0f32, 92.0f32, 16.0f32);
    let p0 = composer_perimeter_point(w, h, r, 0.0);
    let p1 = composer_perimeter_point(w, h, r, 1.0);
    assert!((p0.0 - r).abs() < 1e-3 && p0.1.abs() < 1e-3);
    assert!((p0.0 - p1.0).abs() < 1e-3 && (p0.1 - p1.1).abs() < 1e-3);
    for step in 0..=32 {
        let t = step as f32 / 32.0;
        let (x, y) = composer_perimeter_point(w, h, r, t);
        assert!(x >= -1e-3 && x <= w + 1e-3, "x out of bounds at t={t}: {x}");
        assert!(y >= -1e-3 && y <= h + 1e-3, "y out of bounds at t={t}: {y}");
    }
}

#[test]
fn chat_timeline_editorial_pills_handoffs_and_dark_theme_contracts() {
    use global_chat_frontend::components::messages::{
        agent_identity_palette, extract_handoff_banner, format_mention_pill,
        is_self_chat_sender, should_show_role_subtitle, split_leading_mention_prefix,
    };
    use global_chat_frontend::theme::{
        apply_appearance, Appearance, CHAT_USER_BUBBLE_BG, CHAT_USER_BUBBLE_RIM,
    };
    use global_chat_frontend::types::{UiMessage, UiParticipant};

    assert_eq!(format_mention_pill("@everyone"), "@everyone");
    assert_eq!(format_mention_pill("Grok"), "@Grok");
    assert_eq!(
        split_leading_mention_prefix("@Grok hi there", &["Grok".into()]),
        "hi there"
    );
    assert_eq!(
        split_leading_mention_prefix("@everyone   check this", &["@everyone".into()]),
        "check this"
    );
    assert_eq!(
        split_leading_mention_prefix("plain message", &["Grok".into()]),
        "plain message"
    );

    let self_msg = UiMessage {
        id: "m-user".into(),
        sender: "Operator".into(),
        sender_type: "HUMAN".into(),
        badge: "YOU".into(),
        ..Default::default()
    };
    let remote_human = UiParticipant {
        id: "usr-remote-1".into(),
        display_name: "Mira Chen".into(),
        handle: "@mira".into(),
        principal_type: "HUMAN".into(),
        ..Default::default()
    };
    let remote_msg = UiMessage {
        id: "m-mira".into(),
        sender: "Mira Chen".into(),
        sender_type: "HUMAN".into(),
        badge: "HUMAN".into(),
        ..Default::default()
    };
    assert!(is_self_chat_sender(&[remote_human.clone()], &self_msg));
    assert!(!is_self_chat_sender(&[remote_human], &remote_msg));

    assert!(should_show_role_subtitle("Research", "PERPLEXITY", "Finds and reads sources"));
    assert!(!should_show_role_subtitle("Grok", "GROK", "Grok"));
    assert!(!should_show_role_subtitle("Grok", "GROK", "GROK"));

    let research_msg = UiMessage {
        id: "m-res".into(),
        sender: "Research".into(),
        sender_type: "EXTERNAL_AGENT".into(),
        ..Default::default()
    };
    let analyst_msg = UiMessage {
        id: "m-ana".into(),
        sender: "Analyst".into(),
        sender_type: "EXTERNAL_AGENT".into(),
        parent_message_id: Some("m-res".into()),
        reply_to: Some(("Research".into(), "size the top three by revenue".into())),
        ..Default::default()
    };
    let handoff = extract_handoff_banner(Some(&research_msg), &analyst_msg).expect("handoff expected");
    assert_eq!(handoff.0, "Research");
    assert_eq!(handoff.1, "Analyst");
    assert_eq!(handoff.2.as_deref(), Some("size the top three by revenue"));

    apply_appearance(Appearance::Dark, gpui::WindowAppearance::Dark);
    let (bg_d, _, bd_d, _) = agent_identity_palette("Claude", "CLAUDE");
    assert_ne!(bg_d, 0xfbf0eb, "dark mode must use muted obsidian squircle tint");
    assert_ne!(bd_d, 0xf3dacf);
    assert_eq!(CHAT_USER_BUBBLE_BG(), 0x2c2c33);
    assert_eq!(CHAT_USER_BUBBLE_RIM(), 0xffffff1c);

    apply_appearance(Appearance::Light, gpui::WindowAppearance::Light);
    assert_eq!(CHAT_USER_BUBBLE_BG(), 0xf2f3f6);
}

#[test]
fn every_theme_preserves_wcag_contrast_and_distinct_pills() {
    use global_chat_frontend::components::messages::agent_identity_palette;
    use global_chat_frontend::theme::{
        apply_appearance, contrast_ratio, Appearance, ACCENT_INK, ACCENT_PRIMARY, ACCENT_SOFT_BG,
        BG_CALLOUT, BG_CANVAS, BG_ELEVATED, BG_SIDEBAR_LEFT, BG_SUBTLE, BG_TOAST,
        CHAT_USER_BUBBLE_BG, INK_BODY, INK_MUTED, INK_PRIMARY, INK_SECONDARY, INK_SUBTLE,
        INK_TOAST, STATUS_DANGER_BG, STATUS_DANGER_INK, STATUS_INFO_BG, STATUS_INFO_INK,
        STATUS_READY_BG, STATUS_READY_INK, STATUS_WARN_BG, STATUS_WARN_INK,
    };

    let configs = [
        (Appearance::Light, gpui::WindowAppearance::Light, "Light"),
        (Appearance::Dark, gpui::WindowAppearance::Dark, "Dark"),
        (Appearance::Midnight, gpui::WindowAppearance::Dark, "Midnight"),
        (Appearance::HighContrast, gpui::WindowAppearance::Dark, "HighContrast"),
        (Appearance::System, gpui::WindowAppearance::Light, "System(Light)"),
        (Appearance::System, gpui::WindowAppearance::Dark, "System(Dark)"),
    ];

    for (mode, sys, label) in configs {
        apply_appearance(mode, sys);

        for (fg_name, fg, bg_name, bg) in [
            ("INK_PRIMARY", INK_PRIMARY(), "BG_CANVAS", BG_CANVAS()),
            ("INK_BODY", INK_BODY(), "BG_CANVAS", BG_CANVAS()),
            ("INK_SECONDARY", INK_SECONDARY(), "BG_ELEVATED", BG_ELEVATED()),
            ("INK_MUTED", INK_MUTED(), "BG_CANVAS", BG_CANVAS()),
            ("INK_SUBTLE", INK_SUBTLE(), "BG_CANVAS", BG_CANVAS()),
            ("INK_PRIMARY", INK_PRIMARY(), "CHAT_USER_BUBBLE_BG", CHAT_USER_BUBBLE_BG()),
            ("INK_SUBTLE", INK_SUBTLE(), "BG_SIDEBAR_LEFT", BG_SIDEBAR_LEFT()),
            ("INK_PRIMARY", INK_PRIMARY(), "BG_CALLOUT", BG_CALLOUT()),
            ("INK_PRIMARY", INK_PRIMARY(), "BG_SUBTLE", BG_SUBTLE()),
            ("ACCENT_INK", ACCENT_INK(), "ACCENT_SOFT_BG", ACCENT_SOFT_BG()),
            ("STATUS_READY_INK", STATUS_READY_INK(), "STATUS_READY_BG", STATUS_READY_BG()),
            ("STATUS_INFO_INK", STATUS_INFO_INK(), "STATUS_INFO_BG", STATUS_INFO_BG()),
            ("STATUS_WARN_INK", STATUS_WARN_INK(), "STATUS_WARN_BG", STATUS_WARN_BG()),
            ("STATUS_DANGER_INK", STATUS_DANGER_INK(), "STATUS_DANGER_BG", STATUS_DANGER_BG()),
            ("INK_TOAST", INK_TOAST(false), "BG_TOAST", BG_TOAST(false)),
            ("INK_TOAST(err)", INK_TOAST(true), "BG_TOAST(err)", BG_TOAST(true)),
            ("white", 0xffffff, "ACCENT_PRIMARY", ACCENT_PRIMARY()),
        ] {
            let ratio = contrast_ratio(fg, bg);
            assert!(
                ratio >= 4.5,
                "[{label}] Low contrast {ratio:.2}:1 between {fg_name} (0x{fg:06x}) and {bg_name} (0x{bg:06x})"
            );
        }

        for agent in ["Grok", "LM Studio", "Claude", "Gemini", "GPT", "Perplexity", "@everyone"] {
            let (p_bg, p_fg, p_bd, _) = agent_identity_palette(agent, agent);
            let pill_contrast = contrast_ratio(p_fg, p_bg);
            assert!(
                pill_contrast >= 4.5,
                "[{label}] Low pill text contrast {pill_contrast:.2}:1 for {agent} (fg=0x{p_fg:06x}, bg=0x{p_bg:06x})"
            );
            assert_ne!(
                p_bg,
                CHAT_USER_BUBBLE_BG(),
                "[{label}] Recipient pill bg for {agent} must differ visibly from user bubble bg"
            );
            let bubble_sep = contrast_ratio(p_bd, CHAT_USER_BUBBLE_BG());
            assert!(
                bubble_sep >= 1.45,
                "[{label}] Pill border too faint ({bubble_sep:.2}:1) for {agent} on bubble"
            );
        }
    }

    apply_appearance(Appearance::Light, gpui::WindowAppearance::Light);
}

#[test]
fn stitch_glass_invite_and_mcp_setup_contracts() {
    use global_chat_frontend::components::mcp_setup::{
        config_format_label, configuration, destination, highlight_mcp_config_spans, CLIENTS,
    };
    use global_chat_frontend::theme::{apply_appearance, contrast_ratio, is_dark, Appearance};

    let sample_conn = serde_json::json!({
        "participant_name": "Codex",
        "server_url": "http://127.0.0.1:8765"
    });

    for (idx, _name) in CLIENTS.iter().enumerate() {
        assert_eq!(config_format_label(idx), if idx == 0 { "TOML" } else { "JSON" });
        let dest = destination(idx);
        assert!(!dest.is_empty());
        if idx == 0 {
            let (left, right) = dest.split_once(" → ").expect("Codex destination uses arrow separator");
            assert_eq!(left, "User config.toml");
            assert_eq!(right, "mcp_servers");
        }

        let preview = configuration(idx, &sample_conn, false);
        for dark in [true, false] {
            let spans = highlight_mcp_config_spans(&preview, dark);
            assert!(!spans.is_empty(), "Expected syntax spans for client index {idx} (dark={dark})");
            let mut prev_end = 0usize;
            for (range, style) in &spans {
                assert!(range.start < range.end && range.end <= preview.len());
                assert!(preview.is_char_boundary(range.start) && preview.is_char_boundary(range.end));
                assert!(range.start >= prev_end, "Overlapping/out-of-order span {:?}", range);
                assert!(style.color.is_some());
                prev_end = range.end;
            }
        }
    }

    // Verify Stitch Glass syntax & pill token contrast for both Light and Dark glass wells
    for (fg, bg, label) in [
        (0xa5b4fc_u32, 0x0c0e18_u32, "Dark code key"),
        (0x6ee7b7_u32, 0x0c0e18_u32, "Dark code string"),
        (0x94a3b8_u32, 0x0c0e18_u32, "Dark code muted"),
        (0x4f46e5_u32, 0xf8fafc_u32, "Light code key"),
        (0x047857_u32, 0xf8fafc_u32, "Light code string"),
        (0x64748b_u32, 0xf8fafc_u32, "Light code muted"),
        (0xffffff_u32, 0x5b54e8_u32, "Dark active pill"),
        (0xffffff_u32, 0x4f46e5_u32, "Light active pill"),
        (0xc7d2fe_u32, 0x1e2038_u32, "Dark badge text"),
        (0x4338ca_u32, 0xeef2ff_u32, "Light badge text"),
    ] {
        let ratio = contrast_ratio(fg, bg);
        assert!(
            ratio >= 4.5,
            "[{label}] Contrast {ratio:.2}:1 below 4.5:1 (fg=0x{fg:06x}, bg=0x{bg:06x})"
        );
    }

    apply_appearance(Appearance::Dark, gpui::WindowAppearance::Dark);
    assert!(is_dark());
    apply_appearance(Appearance::Light, gpui::WindowAppearance::Light);
    assert!(!is_dark());
}
