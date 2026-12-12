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
    assert!((56.0..=64.0).contains(&theme::HEADER_HEIGHT));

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
    assert_eq!(old.appearance, Appearance::Dark);
    assert_eq!(old.theme_palette, ThemePalette::MidnightViolet);
    assert_eq!(old.workspace_mode, global_chat_frontend::types::WorkspaceMode::ChatRoom);
    assert!(!old.left_sidebar_rail);
    assert!(!old.personal_collapsed);
    assert_eq!((old.left_width, old.right_width), (240, 300));
    assert_eq!(visible_panels(720., true, true, 240., 300.), (true, false));
    assert_eq!(visible_panels(1260., true, true, 340., 420.), (true, true));
    assert_eq!(visible_panels(500., true, false, LEFT_SIDEBAR_RAIL_WIDTH, 300.), (true, false));
    apply_appearance(Appearance::Dark, gpui::WindowAppearance::Light);
    for (pal, exp_bg, exp_sb, exp_sec, exp_el, exp_acc) in [
        (ThemePalette::MidnightViolet, 0x101016, 0x171720, 0x1d1d29, 0x252536, 0x8B7CFF),
        (ThemePalette::GraphiteTeal, 0x101617, 0x172022, 0x1d292b, 0x263436, 0x36C6B0),
        (ThemePalette::ArcticBlue, 0x10141C, 0x171D29, 0x1d2635, 0x273347, 0x579BFF),
        (ThemePalette::ObsidianAmber, 0x141311, 0x1C1A17, 0x25221d, 0x302A22, 0xD9A441),
    ] {
        apply_theme_palette(pal);
        apply_accent(pal.default_accent());
        assert_eq!(BG_CANVAS(), exp_bg);
        assert_eq!(BG_SIDEBAR_LEFT(), exp_sb);
        assert_eq!(BG_CARD_SUBTLE(), exp_sec);
        assert_eq!(BG_ELEVATED(), exp_el);
        assert_eq!(ACCENT_PRIMARY(), exp_acc);
        assert!(contrast_ratio(INK_PRIMARY(), BG_CANVAS()) >= 12.0);
        assert!(contrast_ratio(INK_MUTED(), BG_SIDEBAR_LEFT()) >= 4.5);
        assert!(contrast_ratio(ACCENT_ON_PRIMARY(), ACCENT_PRIMARY()) >= 4.5);
    }
    apply_theme_palette(ThemePalette::MidnightViolet);
    apply_accent(AccentColor::Violet);
    assert_eq!(BG_CANVAS(), 0x101016);
    assert_eq!(INK_PRIMARY(), 0xf5f3ff);
    assert_eq!(PANEL_HAIRLINE(), 0xffffff12);
    apply_appearance(Appearance::System, gpui::WindowAppearance::Dark);
    assert!(is_dark());
    apply_appearance(Appearance::Light, gpui::WindowAppearance::Dark);
    assert_eq!(BG_CANVAS(), 0xffffff);
    assert_eq!(PANEL_HAIRLINE(), 0x00000014);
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

    use global_chat_frontend::components::composer::{
        composer_perimeter_point, composer_perimeter_point_and_inward_normal,
    };
    let (w, h, r) = (740.0f32, 92.0f32, 16.0f32);
    let p0 = composer_perimeter_point(w, h, r, 0.0);
    let p1 = composer_perimeter_point(w, h, r, 1.0);
    assert!((p0.0 - r).abs() < 1e-3 && p0.1.abs() < 1e-3);
    assert!((p0.0 - p1.0).abs() < 1e-3 && (p0.1 - p1.1).abs() < 1e-3);
    for step in 0..=32 {
        let t = step as f32 / 32.0;
        let ((x, y), (nx, ny)) = composer_perimeter_point_and_inward_normal(w, h, r, t);
        assert!(x >= -1e-3 && x <= w + 1e-3, "x out of bounds at t={t}: {x}");
        assert!(y >= -1e-3 && y <= h + 1e-3, "y out of bounds at t={t}: {y}");
        let norm_len = (nx * nx + ny * ny).sqrt();
        assert!((norm_len - 1.0).abs() < 1e-3, "normal not unit at t={t}: {norm_len}");
        let ix = x + nx * 2.0;
        let iy = y + ny * 2.0;
        assert!(ix > 0.0 && ix < w && iy > 0.0 && iy < h, "inward step escaped box at t={t}: ({ix}, {iy})");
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
    assert_eq!(CHAT_USER_BUBBLE_BG(), 0x1d1d29);
    assert_eq!(CHAT_USER_BUBBLE_RIM(), 0xffffff14);

    apply_appearance(Appearance::Light, gpui::WindowAppearance::Light);
    assert_eq!(CHAT_USER_BUBBLE_BG(), 0xf2f3f6);
}

#[test]
fn every_theme_preserves_wcag_contrast_and_distinct_pills() {
    use global_chat_frontend::components::messages::agent_identity_palette;
    use global_chat_frontend::theme::{
        apply_appearance, contrast_ratio, Appearance, ACCENT_INK, ACCENT_ON_PRIMARY,
        ACCENT_PRIMARY, ACCENT_SOFT_BG, BG_CALLOUT, BG_CANVAS, BG_ELEVATED, BG_SIDEBAR_LEFT,
        BG_SUBTLE, BG_TOAST, CHAT_USER_BUBBLE_BG, INK_BODY, INK_MUTED, INK_PRIMARY,
        INK_SECONDARY, INK_SUBTLE, INK_TOAST, STATUS_DANGER_BG, STATUS_DANGER_INK,
        STATUS_INFO_BG, STATUS_INFO_INK, STATUS_READY_BG, STATUS_READY_INK, STATUS_WARN_BG,
        STATUS_WARN_INK,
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
            ("ACCENT_ON_PRIMARY", ACCENT_ON_PRIMARY(), "ACCENT_PRIMARY", ACCENT_PRIMARY()),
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

#[test]
fn agent_live_state_and_personal_collapsed_contracts() {
    use global_chat_frontend::components::sidebar::{agent_live_state, AgentLiveState};
    use global_chat_frontend::persistence::PersistedUiPrefs;
    use global_chat_frontend::types::{UiMessage, UiParticipant};

    let p_online = UiParticipant {
        id: "ai-grok".into(),
        display_name: "Grok".into(),
        handle: "@grok".into(),
        principal_type: "EXTERNAL_AGENT".into(),
        is_online: true,
        ..Default::default()
    };
    let p_offline = UiParticipant {
        id: "ai-off".into(),
        display_name: "OfflineBot".into(),
        handle: "@off".into(),
        principal_type: "EXTERNAL_AGENT".into(),
        is_online: false,
        ..Default::default()
    };
    assert_eq!(agent_live_state(&p_online, &[]), AgentLiveState::Online);
    assert_eq!(agent_live_state(&p_offline, &[]), AgentLiveState::Offline);

    let thinking_msg = UiMessage {
        id: "m1".into(),
        sender: "Grok".into(),
        sender_type: "EXTERNAL_AGENT".into(),
        activity_state: Some("Thinking".into()),
        ..Default::default()
    };
    assert_eq!(agent_live_state(&p_online, &[thinking_msg]), AgentLiveState::Thinking);

    let responding_msg = UiMessage {
        id: "m2".into(),
        sender: "Grok".into(),
        sender_type: "EXTERNAL_AGENT".into(),
        activity_state: Some("Generating".into()),
        ..Default::default()
    };
    assert_eq!(agent_live_state(&p_online, &[responding_msg]), AgentLiveState::Responding);

    let prefs = PersistedUiPrefs {
        personal_collapsed: true,
        ..Default::default()
    };
    let json = serde_json::to_string(&prefs).unwrap();
    let roundtrip: PersistedUiPrefs = serde_json::from_str(&json).unwrap();
    assert!(roundtrip.personal_collapsed);
    assert_eq!(roundtrip.appearance, theme::Appearance::Dark);
}

#[test]
fn room_markdown_export_formats_clean_transcript() {
    use global_chat_frontend::state::GlobalChatApp;
    use global_chat_frontend::types::UiMessage;

    let msgs = vec![
        UiMessage {
            id: "u1".into(),
            sender: "Operator".into(),
            sender_type: "HUMAN".into(),
            timestamp: "10:00 AM".into(),
            text: "Compare two approaches".into(),
            edited_at_ms: Some(123456),
            ..Default::default()
        },
        UiMessage {
            id: "s1".into(),
            sender: "System".into(),
            sender_type: "SYSTEM".into(),
            timestamp: "10:00 AM".into(),
            text: "Internal routing notice".into(),
            ..Default::default()
        },
        UiMessage {
            id: "a1".into(),
            sender: "Grok".into(),
            sender_type: "EXTERNAL_AGENT".into(),
            timestamp: "10:01 AM".into(),
            text: "Option A vs Option B".into(),
            ..Default::default()
        },
    ];
    let md = GlobalChatApp::format_room_transcript_markdown("Launch room", &msgs);
    assert!(md.starts_with("# Launch room"));
    assert!(md.contains("### Operator · 10:00 AM (edited)"));
    assert!(md.contains("Compare two approaches"));
    assert!(!md.contains("Internal routing notice"));
    assert!(md.contains("### Grok · 10:01 AM"));
    assert!(md.contains("Option A vs Option B"));
}

#[test]
fn embedded_monochrome_svg_icons_load_valid_svg() {
    use gpui::AssetSource;
    let assets = global_chat_frontend::icons::ControlAssets;
    for icon in [
        "search", "inbox", "bookmark", "settings", "plus", "attach", "mention",
        "voice", "clock", "send", "more", "cube", "chevron_down", "emoji_face",
        "volume_off", "reply", "copy", "refresh", "edit", "thread", "moon", "sun", "sparkles",
        "sparkles_cluster", "compare",
        "palette", "book", "code", "compass", "layers", "trash", "pin", "filter", "file", "history",
        "panel_right", "chevron_left", "chevron_right", "menu", "stop", "close", "hash", "rocket",
    ] {
        let bytes = assets
            .load(icon)
            .expect("icon load should succeed")
            .unwrap_or_else(|| panic!("missing embedded icon: {icon}"));
        let svg_text = std::str::from_utf8(&bytes).expect("valid utf8 svg");
        assert!(svg_text.starts_with("<svg ") && svg_text.ends_with("</svg>"));
    }
}

#[test]
fn every_accent_and_theme_preserves_wcag_contrast() {
    use global_chat_frontend::theme::{
        apply_accent, apply_appearance, contrast_ratio, AccentColor, Appearance, ACCENT_INK,
        ACCENT_ON_PRIMARY, ACCENT_PRIMARY, ACCENT_SOFT_BG,
    };

    let modes = [
        (Appearance::Light, gpui::WindowAppearance::Light, "Light"),
        (Appearance::Dark, gpui::WindowAppearance::Dark, "Dark"),
        (Appearance::Midnight, gpui::WindowAppearance::Dark, "Midnight"),
        (Appearance::HighContrast, gpui::WindowAppearance::Dark, "HighContrast"),
    ];

    for acc in AccentColor::ALL {
        apply_accent(acc);
        for (mode, sys, label) in modes {
            apply_appearance(mode, sys);
            let primary_ratio = contrast_ratio(ACCENT_ON_PRIMARY(), ACCENT_PRIMARY());
            assert!(
                primary_ratio >= 4.5,
                "[{label} / {:?}] Low ACCENT_ON_PRIMARY contrast: {primary_ratio:.2}:1",
                acc
            );
            let soft_ratio = contrast_ratio(ACCENT_INK(), ACCENT_SOFT_BG());
            assert!(
                soft_ratio >= 4.5,
                "[{label} / {:?}] Low ACCENT_INK-on-ACCENT_SOFT_BG contrast: {soft_ratio:.2}:1",
                acc
            );
        }
    }

    apply_accent(AccentColor::Violet);
    apply_appearance(Appearance::Light, gpui::WindowAppearance::Light);
}

#[test]
fn greeting_relative_age_and_prompt_library_contracts() {
    use global_chat_frontend::persistence::PersistedUiPrefs;
    use global_chat_frontend::state::GlobalChatApp;
    use global_chat_frontend::time::{compact_relative_age, current_greeting_for, time_of_day_greeting};
    use global_chat_frontend::types::SavedPromptTemplate;

    assert_eq!(time_of_day_greeting(8), "Good morning");
    assert_eq!(time_of_day_greeting(14), "Good afternoon");
    assert_eq!(time_of_day_greeting(21), "Good evening");
    assert!(current_greeting_for("").ends_with(", Operator"));
    assert!(current_greeting_for("Ada").ends_with(", Ada"));

    let now = 1_700_000_000_000i64;
    assert_eq!(compact_relative_age(0, now), None);
    assert_eq!(compact_relative_age(now - 10_000, now).as_deref(), Some("now"));
    assert_eq!(compact_relative_age(now - 300_000, now).as_deref(), Some("5m"));
    assert_eq!(compact_relative_age(now - 7_200_000, now).as_deref(), Some("2h"));
    assert_eq!(compact_relative_age(now - 90_000_000, now).as_deref(), Some("1d"));
    assert_eq!(compact_relative_age(now - 300_000_000, now).as_deref(), Some("3d"));

    let builtins = GlobalChatApp::builtin_prompt_templates();
    for cat in ["Summary", "Code", "Design", "Research"] {
        assert!(
            builtins.iter().any(|t| t.category == cat && t.is_builtin),
            "expected builtin template in category {cat}"
        );
    }

    let prefs = PersistedUiPrefs {
        accent: theme::AccentColor::Emerald,
        saved_prompts: vec![SavedPromptTemplate {
            id: "custom-1".into(),
            title: "My audit".into(),
            category: "Custom".into(),
            prompt: "Audit my PR".into(),
            is_builtin: false,
            created_at_ms: now,
        }],
        ..Default::default()
    };
    let json = serde_json::to_string(&prefs).unwrap();
    let roundtrip: PersistedUiPrefs = serde_json::from_str(&json).unwrap();
    assert_eq!(roundtrip.accent, theme::AccentColor::Emerald);
    assert_eq!(roundtrip.saved_prompts.len(), 1);
    assert_eq!(roundtrip.saved_prompts[0].title, "My audit");
}

#[test]
fn sidebar_space_filter_pin_ordering_and_draft_badges() {
    use std::collections::HashMap;
    use global_chat_frontend::components::sidebar::{filter_and_order_spaces, room_has_unsent_draft};
    use global_chat_frontend::types::{ComposerAttachment, RoomMetadata, SpaceFilter};

    let rooms = vec![
        ("Launch room".to_string(), None),
        ("Space 2".to_string(), Some(3)),
        ("Design".to_string(), None),
    ];
    let mut meta = HashMap::new();
    meta.insert(
        "Design".to_string(),
        RoomMetadata {
            is_pinned: true,
            ..Default::default()
        },
    );

    let ordered = filter_and_order_spaces(&rooms, &meta, SpaceFilter::All);
    let names: Vec<&str> = ordered.iter().map(|(_, n, _)| n.as_str()).collect();
    assert_eq!(names, vec!["Design", "Launch room", "Space 2"]);

    let pinned_only = filter_and_order_spaces(&rooms, &meta, SpaceFilter::Pinned);
    assert_eq!(pinned_only.len(), 1);
    assert_eq!(pinned_only[0].1, "Design");

    let unread_only = filter_and_order_spaces(&rooms, &meta, SpaceFilter::Unread);
    assert_eq!(unread_only.len(), 1);
    assert_eq!(unread_only[0].1, "Space 2");

    assert_eq!(SpaceFilter::All.next(), SpaceFilter::Pinned);
    assert_eq!(SpaceFilter::Pinned.next(), SpaceFilter::Unread);
    assert_eq!(SpaceFilter::Unread.next(), SpaceFilter::All);

    let mut text_drafts = HashMap::new();
    text_drafts.insert("Space 2".to_string(), "draft note".to_string());
    text_drafts.insert("Blank".to_string(), "   ".to_string());
    let mut att_drafts = HashMap::new();
    att_drafts.insert(
        "Design".to_string(),
        vec![ComposerAttachment {
            id: "a1".into(),
            ..Default::default()
        }],
    );

    assert!(room_has_unsent_draft("Space 2", false, "", 0, &text_drafts, &att_drafts));
    assert!(room_has_unsent_draft("Design", false, "", 0, &text_drafts, &att_drafts));
    assert!(!room_has_unsent_draft("Blank", false, "", 0, &text_drafts, &att_drafts));
    assert!(!room_has_unsent_draft("Launch room", false, "", 0, &text_drafts, &att_drafts));
    assert!(room_has_unsent_draft("Launch room", true, "typing", 0, &text_drafts, &att_drafts));
}

#[test]
fn chat_lists_archive_and_persistence_contracts() {
    use std::collections::{HashMap, HashSet};
    use global_chat_frontend::components::sidebar::filter_and_order_spaces_for_list;
    use global_chat_frontend::persistence::PersistedUiPrefs;
    use global_chat_frontend::types::{ChatListDef, RoomMetadata, SpaceFilter};

    let rooms = vec![
        ("Launch room".to_string(), None),
        ("Backend".to_string(), Some(2)),
        ("Old Sprint".to_string(), None),
    ];
    let mut meta = HashMap::new();
    meta.insert("Launch room".to_string(), RoomMetadata { is_pinned: true, ..Default::default() });

    let mut tags = HashMap::new();
    tags.insert("Backend".to_string(), vec!["code".to_string()]);

    let mut archived = HashSet::new();
    archived.insert("Old Sprint".to_string());

    let normal = filter_and_order_spaces_for_list(&rooms, &meta, SpaceFilter::All, None, &tags, &archived);
    assert_eq!(normal.iter().map(|(_, n, _)| n.as_str()).collect::<Vec<_>>(), vec!["Launch room", "Backend"]);

    let code = filter_and_order_spaces_for_list(&rooms, &meta, SpaceFilter::All, Some("code"), &tags, &archived);
    assert_eq!(code.iter().map(|(_, n, _)| n.as_str()).collect::<Vec<_>>(), vec!["Backend"]);

    let fav = filter_and_order_spaces_for_list(&rooms, &meta, SpaceFilter::All, Some("favorites"), &tags, &archived);
    assert_eq!(fav.iter().map(|(_, n, _)| n.as_str()).collect::<Vec<_>>(), vec!["Launch room"]);

    let arch = filter_and_order_spaces_for_list(&rooms, &meta, SpaceFilter::All, Some("archived"), &tags, &archived);
    assert_eq!(arch.iter().map(|(_, n, _)| n.as_str()).collect::<Vec<_>>(), vec!["Old Sprint"]);

    let prefs = PersistedUiPrefs {
        custom_chat_lists: vec![ChatListDef {
            id: "list-1".into(),
            name: "Design".into(),
            color_hex: 0x0ea5e9,
            is_builtin: false,
        }],
        room_list_tags: tags,
        archived_rooms: vec!["Old Sprint".into()],
        ..Default::default()
    };
    let json = serde_json::to_string(&prefs).unwrap();
    let roundtrip: PersistedUiPrefs = serde_json::from_str(&json).unwrap();
    assert_eq!(roundtrip.custom_chat_lists.len(), 1);
    assert_eq!(roundtrip.custom_chat_lists[0].name, "Design");
    assert_eq!(roundtrip.archived_rooms, vec!["Old Sprint".to_string()]);
}

#[test]
fn room_control_center_contracts_and_folder_context_ingestion() {
    let room_menu = include_str!("../src/components/overlays.rs");
    assert!(room_menu.contains("rcm-stop-all"));
    assert!(room_menu.contains("BackendCommand::EmergencyStop"));
    use global_chat_frontend::attachments::collect_supported_files_from_paths;
    use global_chat_frontend::persistence::{LocalDb, PersistedUiPrefs};
    use global_chat_frontend::types::{
        AgentRoomConfig, ComposerAttachment, MemberPermissions, MemberRole, RoomMetadata, SharedContextSort,
    };

    // 1. RoomMetadata roles, permissions, agent configs, and context exclusion roundtrip
    let mut meta = RoomMetadata::default();
    assert!(meta.collaborative_mode);
    assert!(meta.shared_memory_enabled);
    meta.collaborative_mode = false;
    meta.shared_memory_enabled = false;
    meta.member_roles.insert("usr-2".into(), MemberRole::Admin);
    meta.member_permissions.insert(
        "usr-2".into(),
        MemberPermissions {
            can_invite: true,
            can_upload_context: true,
            can_configure_agents: false,
        },
    );
    meta.agent_configs.insert(
        "ai-1".into(),
        AgentRoomConfig {
            enabled: false,
            is_default: true,
            priority: 10,
            custom_instructions: "Be concise".into(),
            assigned_task: "Review SQL".into(),
            memory_enabled: false,
            shared_context_access: false,
        },
    );
    meta.excluded_context_file_ids.push("file-9".into());
    meta.file_allowed_agents.insert("file-2".into(), vec!["ai-1".into()]);

    let meta_json = serde_json::to_string(&meta).unwrap();
    let meta_rt: RoomMetadata = serde_json::from_str(&meta_json).unwrap();
    assert!(!meta_rt.collaborative_mode);
    assert!(!meta_rt.shared_memory_enabled);
    assert_eq!(meta_rt.member_roles.get("usr-2"), Some(&MemberRole::Admin));
    assert!(!meta_rt.member_permissions.get("usr-2").unwrap().can_configure_agents);
    let ai_cfg = meta_rt.agent_configs.get("ai-1").unwrap();
    assert!(!ai_cfg.enabled);
    assert!(ai_cfg.is_default);
    assert_eq!(ai_cfg.priority, 10);
    assert_eq!(ai_cfg.custom_instructions, "Be concise");
    assert_eq!(ai_cfg.assigned_task, "Review SQL");
    assert!(!ai_cfg.memory_enabled);
    assert!(!ai_cfg.shared_context_access);
    assert_eq!(meta_rt.excluded_context_file_ids, vec!["file-9".to_string()]);
    assert_eq!(meta_rt.file_allowed_agents.get("file-2").unwrap(), &vec!["ai-1".to_string()]);
    assert!(meta_rt.allows_context_file_for_agent("file-2", "ai-1"));
    assert!(!meta_rt.allows_context_file_for_agent("file-2", "ai-2"));
    assert!(meta_rt.allows_context_file_for_agent("file-without-overrides", "ai-1"));
    meta.file_allowed_agents.insert("file-2".into(), Vec::new());
    assert!(!meta.allows_context_file_for_agent("file-2", "ai-1"));

    // 2. PersistedUiPrefs collapsible sections & SharedContextSort roundtrip
    let prefs = PersistedUiPrefs {
        people_collapsed: true,
        roster_collapsed: true,
        shared_context_collapsed: false,
        shared_context_sort_mode: SharedContextSort::FileType,
        ..Default::default()
    };
    let prefs_rt: PersistedUiPrefs = serde_json::from_str(&serde_json::to_string(&prefs).unwrap()).unwrap();
    assert!(prefs_rt.people_collapsed);
    assert!(prefs_rt.roster_collapsed);
    assert!(!prefs_rt.shared_context_collapsed);
    assert_eq!(prefs_rt.shared_context_sort_mode, SharedContextSort::FileType);

    // 3. SQLite Shared Context rename persistence + folder file walker
    let tmp_dir = std::env::temp_dir().join(format!("gc_room_cc_test_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp_dir);
    std::fs::create_dir_all(tmp_dir.join("nested")).unwrap();
    std::fs::write(tmp_dir.join("notes.md"), b"# Notes\n").unwrap();
    std::fs::write(tmp_dir.join("nested").join("code.rs"), b"fn main() {}\n").unwrap();
    std::fs::write(tmp_dir.join("nested").join("skip.exe"), b"MZ").unwrap();
    std::fs::write(tmp_dir.join("nested").join(".local-settings.json"), b"{}").unwrap();

    let walked = collect_supported_files_from_paths(&[tmp_dir.clone()], 50);
    assert_eq!(walked.len(), 2);

    let db_path = tmp_dir.join("test_room_cc.db");
    let db = LocalDb::open(&db_path).unwrap();
    let att = ComposerAttachment {
        id: "sc-att-rename-1".into(),
        filename: "notes.md".into(),
        mime_type: "text/markdown".into(),
        ext: "md".into(),
        is_image: false,
        byte_size: 8,
        local_path: tmp_dir.join("notes.md").to_string_lossy().to_string(),
        ..Default::default()
    };
    db.register_shared_context_attachment("room-global-control", "MULTI_AGENT", "", "usr-1", "Operator", &att).unwrap();
    db.rename_shared_context_item("room-global-control", "sc-att-rename-1", "architecture.md").unwrap();
    let loaded = db.load_room_shared_context("room-global-control", "MULTI_AGENT").unwrap();
    assert_eq!(loaded.len(), 1);
    assert_eq!(loaded[0].filename, "architecture.md");
    let conn = rusqlite::Connection::open(&db_path).unwrap();
    conn.execute(
        "UPDATE rooms SET metadata_json = ?1 WHERE id = 'room-global-control'",
        [r#"{"owner_id":"fixture-owner","file_allowed_agents":{"old-file":["ai-1"]}}"#],
    ).unwrap();
    db.save_room_metadata("room-global-control", &meta).unwrap();
    let raw: String = conn.query_row(
        "SELECT metadata_json FROM rooms WHERE id = 'room-global-control'", [], |row| row.get(0),
    ).unwrap();
    let stored: serde_json::Value = serde_json::from_str(&raw).unwrap();
    assert_eq!(stored["owner_id"], "fixture-owner");
    assert!(stored["file_allowed_agents"].get("old-file").is_none());
    assert_eq!(stored["file_allowed_agents"]["file-2"], serde_json::json!([]));
    drop(conn);

    let _ = std::fs::remove_dir_all(&tmp_dir);
}

#[test]
fn workspace_mode_labels_and_persistence_roundtrip() {
    use global_chat_frontend::persistence::{
        load_ui_prefs_from_path, save_ui_prefs_to_path, PersistedUiPrefs,
    };
    use global_chat_frontend::types::WorkspaceMode;

    assert_eq!(WorkspaceMode::default(), WorkspaceMode::ChatRoom);
    assert_eq!(WorkspaceMode::Harness.label(), "Harness");
    assert_eq!(WorkspaceMode::ChatRoom.label(), "Chat room");

    let tmp_dir = std::env::temp_dir().join(format!(
        "global_chat_ws_mode_test_{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&tmp_dir);
    let prefs_path = tmp_dir.join("prefs.json");
    let saved = PersistedUiPrefs {
        workspace_mode: WorkspaceMode::Harness,
        ..Default::default()
    };
    save_ui_prefs_to_path(&prefs_path, &saved).unwrap();
    let loaded = load_ui_prefs_from_path(&prefs_path).unwrap();
    assert_eq!(loaded.workspace_mode, WorkspaceMode::Harness);
    let _ = std::fs::remove_dir_all(&tmp_dir);
}

#[test]
fn sidebar_glass_tokens_easing_slide_state_and_overlay_breakpoints() {
    use global_chat_frontend::theme::{
        apply_appearance, apply_theme_palette, can_dock_sidebars, contrast_ratio,
        sidebar_edge_shadow, sidebar_smooth_ease, Appearance, ThemePalette, BG_CANVAS,
        INK_PRIMARY, INK_SECONDARY, LEFT_SIDEBAR_WIDTH, RIGHT_SIDEBAR_WIDTH, SIDEBAR_GLASS_RIM,
        SIDEBAR_LEFT_GLASS, SIDEBAR_RIGHT_GLASS, SIDEBAR_SEPARATOR, SIDEBAR_SLIDE_MS,
    };
    use global_chat_frontend::types::SidebarSlideState;
    use std::time::{Duration, Instant};

    // 1. Cubic-bezier easing monotonicity and bounds [0, 1]
    assert_eq!(sidebar_smooth_ease(-0.5), 0.0);
    assert_eq!(sidebar_smooth_ease(0.0), 0.0);
    assert_eq!(sidebar_smooth_ease(1.0), 1.0);
    assert_eq!(sidebar_smooth_ease(1.5), 1.0);
    let mut prev = 0.0f32;
    for i in 1..=20 {
        let t = (i as f32) / 20.0;
        let y = sidebar_smooth_ease(t);
        assert!(y >= prev - 1e-6 && y <= 1.0 + 1e-6, "non-monotonic ease at t={t}: {y} < {prev}");
        prev = y;
    }
    assert!(sidebar_smooth_ease(0.5) > 0.70, "expected smooth ease-out curve at t=0.5");

    // 2. Bidirectional sliding state, interruption, and reduced-motion snap
    let mut slide = SidebarSlideState::settled(LEFT_SIDEBAR_WIDTH);
    assert_eq!(slide.value, LEFT_SIDEBAR_WIDTH);
    assert!(!slide.step_at(Instant::now(), SIDEBAR_SLIDE_MS, false));

    slide.set_target(0.0, false);
    let t0 = slide.start.expect("slide timer started");
    let mid_active = slide.step_at(t0 + Duration::from_millis(150), SIDEBAR_SLIDE_MS, false);
    assert!(mid_active);
    let mid_val = slide.value;
    assert!(mid_val > 0.0 && mid_val < LEFT_SIDEBAR_WIDTH * 0.4, "mid_val={mid_val}");

    // Reversing direction mid-flight must start smoothly from current value (no jump)
    slide.set_target(LEFT_SIDEBAR_WIDTH, false);
    assert!((slide.from - mid_val).abs() < 1e-4);
    let t1 = slide.start.expect("reverse timer started");
    let settled_done = !slide.step_at(t1 + Duration::from_millis(SIDEBAR_SLIDE_MS + 10), SIDEBAR_SLIDE_MS, false);
    assert!(settled_done);
    assert_eq!(slide.value, LEFT_SIDEBAR_WIDTH);

    slide.set_target(0.0, true);
    assert!(slide.start.is_none());
    assert_eq!(slide.value, 0.0);

    // 3. Dock vs overlay-drawer breakpoints preserve conversation minimum width
    assert_eq!(can_dock_sidebars(1280.0, true, LEFT_SIDEBAR_WIDTH, RIGHT_SIDEBAR_WIDTH), (true, true));
    assert_eq!(can_dock_sidebars(760.0, true, LEFT_SIDEBAR_WIDTH, RIGHT_SIDEBAR_WIDTH), (true, false));
    assert_eq!(can_dock_sidebars(500.0, true, LEFT_SIDEBAR_WIDTH, RIGHT_SIDEBAR_WIDTH), (false, false));

    // 4. Translucent frosted glass surfaces keep high text contrast & subtle rim hairlines
    fn composite_glass(rgba: u32, bg: u32) -> u32 {
        let a = ((rgba & 0xff) as f32) / 255.0;
        let ch = |shift: u32| -> u32 {
            let fg_c = ((rgba >> (shift + 8)) & 0xff) as f32;
            let bg_c = ((bg >> shift) & 0xff) as f32;
            (fg_c * a + bg_c * (1.0 - a)).round().clamp(0.0, 255.0) as u32
        };
        (ch(16) << 16) | (ch(8) << 8) | ch(0)
    }

    for (app, pal_opt, label) in [
        (Appearance::Dark, Some(ThemePalette::MidnightViolet), "MidnightViolet"),
        (Appearance::Dark, Some(ThemePalette::GraphiteTeal), "GraphiteTeal"),
        (Appearance::Dark, Some(ThemePalette::ArcticBlue), "ArcticBlue"),
        (Appearance::Dark, Some(ThemePalette::ObsidianAmber), "ObsidianAmber"),
        (Appearance::Light, None, "Light"),
        (Appearance::Midnight, None, "Midnight"),
        (Appearance::HighContrast, None, "HighContrast"),
    ] {
        apply_appearance(app, gpui::WindowAppearance::Dark);
        if let Some(p) = pal_opt {
            apply_theme_palette(p);
        }
        let left_eff = composite_glass(SIDEBAR_LEFT_GLASS(), BG_CANVAS());
        let right_eff = composite_glass(SIDEBAR_RIGHT_GLASS(), BG_CANVAS());
        assert!(contrast_ratio(INK_PRIMARY(), left_eff) >= 10.0, "{label} left glass INK_PRIMARY contrast");
        assert!(contrast_ratio(INK_PRIMARY(), right_eff) >= 10.0, "{label} right glass INK_PRIMARY contrast");
        assert!(contrast_ratio(INK_SECONDARY(), left_eff) >= 4.5, "{label} left glass INK_SECONDARY contrast");
        let rim_alpha = SIDEBAR_GLASS_RIM() & 0xff;
        let sep_alpha = SIDEBAR_SEPARATOR() & 0xff;
        assert!(rim_alpha > 0 && rim_alpha <= 0x40, "{label} unexpected rim alpha {rim_alpha:#x}");
        assert!(sep_alpha > 0 && sep_alpha <= 0x40, "{label} unexpected sep alpha {sep_alpha:#x}");
        assert_eq!(sidebar_edge_shadow(true).len(), 2);
        assert_eq!(sidebar_edge_shadow(false).len(), 2);
    }
    apply_appearance(Appearance::Dark, gpui::WindowAppearance::Dark);
    apply_theme_palette(ThemePalette::MidnightViolet);
}
