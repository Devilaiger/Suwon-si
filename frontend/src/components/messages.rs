use gpui::{prelude::*, *};
use std::ops::Range;
use std::path::PathBuf;
use std::time::Duration;

use crate::components::composer_editor::simple_tooltip;
use crate::file_preview::{classify_code_line_kind, CodeLineKind};
use crate::state::GlobalChatApp;
use crate::theme::*;
use crate::time::*;
use crate::types::*;

/// The native sender header already supplies this leading provider label.
/// Keep stored content intact, and never remove mentions inside the answer.
pub fn without_repeated_provider_heading<'a>(sender: &str, blocks: &'a [ResponseBlock]) -> &'a [ResponseBlock] {
    if sender.eq_ignore_ascii_case("Grok") && blocks.len() > 1
        && matches!(&blocks[0], ResponseBlock::Heading { level: 2, text } if text.trim() == "Grok") {
        &blocks[1..]
    } else {
        blocks
    }
}

/// Shared high-contrast palette `(bg, fg, border, accent)` matching AI squircles and inline `@Recipient` pills
/// across Light, Dark, Midnight, and HighContrast themes.
pub fn agent_identity_palette(sender: &str, badge: &str) -> (u32, u32, u32, u32) {
    let b_up = badge.trim().to_ascii_uppercase();
    let s_low = sender.trim().to_ascii_lowercase();
    let mode = crate::theme::resolved_theme();

    if s_low.contains("research")
        || matches!(
            b_up.as_str(),
            "DEEPSEEK" | "PERPLEXITY" | "QWEN" | "KIMI" | "MISTRAL" | "GENSPARK" | "METAAI" | "ZAIGLM"
        )
        || s_low.contains("deepseek")
        || s_low.contains("perplexity")
        || s_low.contains("qwen")
    {
        return match mode {
            crate::theme::ResolvedTheme::Light => (0xd1f4eb, 0x0b5349, 0x7fd4bf, 0x0f766e),
            crate::theme::ResolvedTheme::Dark => (0x1e3f3a, 0x7ee8cf, 0x356e65, 0x56c7ae),
            crate::theme::ResolvedTheme::Midnight => (0x163632, 0x8af0d8, 0x2f6b63, 0x5eead4),
            crate::theme::ResolvedTheme::HighContrast => (0x13423b, 0xb8fff0, 0x5eead4, 0x5eead4),
        };
    }
    if s_low == "claude" || s_low == "atlas" || b_up == "CLAUDE" {
        return match mode {
            crate::theme::ResolvedTheme::Light => (0xfce0d6, 0x8a2c12, 0xedb09c, 0xc85a3b),
            crate::theme::ResolvedTheme::Dark => (0x462b25, 0xffbaa1, 0x75473c, 0xe08b6f),
            crate::theme::ResolvedTheme::Midnight => (0x3d221d, 0xffc6b0, 0x754137, 0xf29c7e),
            crate::theme::ResolvedTheme::HighContrast => (0x4d2218, 0xffded1, 0xff9b7a, 0xff9b7a),
        };
    }
    if s_low == "gemini" || s_low == "orbit" || b_up == "GEMINI" {
        return match mode {
            crate::theme::ResolvedTheme::Light => (0xdbeafe, 0x1e40af, 0x93c5fd, 0x2563eb),
            crate::theme::ResolvedTheme::Dark => (0x223854, 0x9bd0ff, 0x3b6291, 0x60a5fa),
            crate::theme::ResolvedTheme::Midnight => (0x1b2f4a, 0xa8d8ff, 0x396094, 0x60a5fa),
            crate::theme::ResolvedTheme::HighContrast => (0x173761, 0xd4ebff, 0x7ab8ff, 0x93c5fd),
        };
    }
    if matches!(s_low.as_str(), "gpt" | "nova" | "chatgpt" | "writer")
        || matches!(b_up.as_str(), "GPT" | "CHATGPT" | "OPENAI")
    {
        return match mode {
            crate::theme::ResolvedTheme::Light => (0xe5e0fc, 0x412ea3, 0xbdb0f5, 0x6d28d9),
            crate::theme::ResolvedTheme::Dark => (0x3b3763, 0xd4cdff, 0x5e589c, 0xa396f8),
            crate::theme::ResolvedTheme::Midnight => (0x312d57, 0xdcd6ff, 0x5c549e, 0xa799fa),
            crate::theme::ResolvedTheme::HighContrast => (0x3a3275, 0xeeeaff, 0xa799fa, 0xbdb3ff),
        };
    }
    if s_low.contains("grok") || b_up == "GROK" {
        return match mode {
            crate::theme::ResolvedTheme::Light => (0xdde1eb, 0x1a202c, 0xabb3c7, 0x475569),
            crate::theme::ResolvedTheme::Dark => (0x3f414f, 0xf4f5fa, 0x64677d, 0xc2c6d9),
            crate::theme::ResolvedTheme::Midnight => (0x313545, 0xf8fafc, 0x5d647f, 0xcbd5e1),
            crate::theme::ResolvedTheme::HighContrast => (0x343847, 0xffffff, 0xa5acc2, 0xffffff),
        };
    }
    if s_low == "@everyone" || s_low == "everyone" {
        return match mode {
            crate::theme::ResolvedTheme::Light => (0xe6e0fe, 0x47238a, 0xbeaef7, 0x6d28d9),
            crate::theme::ResolvedTheme::Dark => (0x3b3660, 0xdcd6ff, 0x625a9e, 0xa78bfa),
            crate::theme::ResolvedTheme::Midnight => (0x322d54, 0xe3deff, 0x6258a6, 0xb19eff),
            crate::theme::ResolvedTheme::HighContrast => (0x3c3473, 0xf2eeff, 0xb19eff, 0xc4b5fd),
        };
    }
    // Warm amber/gold for LM Studio, Analyst, and local models
    match mode {
        crate::theme::ResolvedTheme::Light => (0xfde6b8, 0x6b3b04, 0xe5b762, 0xb45309),
        crate::theme::ResolvedTheme::Dark => (0x44361d, 0xf7d27c, 0x735b31, 0xe2ad4c),
        crate::theme::ResolvedTheme::Midnight => (0x3a2d15, 0xfad989, 0x735929, 0xebb652),
        crate::theme::ResolvedTheme::HighContrast => (0x4d3a12, 0xffe8a3, 0xedc05c, 0xf6cf78),
    }
}

/// Normalizes a recipient display label into an `@mention` pill label without doubling `@`.
pub fn format_mention_pill(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.starts_with('@') {
        trimmed.to_string()
    } else if trimmed.is_empty() {
        "@teammate".to_string()
    } else {
        format!("@{trimmed}")
    }
}

/// Strips redundant leading `@recipient` tokens from bubble body copy when recipient pills render inline.
pub fn split_leading_mention_prefix(text: &str, recipient_labels: &[String]) -> String {
    if recipient_labels.is_empty() {
        return text.to_string();
    }
    let mut rest = text.trim_start();
    loop {
        let mut matched = false;
        for label in recipient_labels {
            let clean = label.trim().trim_start_matches('@');
            if clean.is_empty() {
                continue;
            }
            let mention = format!("@{clean}");
            let rest_lower = rest.to_ascii_lowercase();
            let mention_lower = mention.to_ascii_lowercase();
            if rest_lower.starts_with(&mention_lower) {
                let after = &rest[mention.len()..];
                if after.is_empty() || after.starts_with(|c: char| c.is_whitespace() || matches!(c, ',' | ':' | ';')) {
                    rest = after.trim_start_matches(|c: char| c.is_whitespace() || matches!(c, ',' | ':'));
                    matched = true;
                    break;
                }
            }
        }
        if !matched {
            break;
        }
    }
    rest.to_string()
}

/// Detects an explicit AI-to-AI handoff transition between consecutive messages or a handoff system notice.
pub fn extract_handoff_banner(prev_opt: Option<&UiMessage>, msg: &UiMessage) -> Option<(String, String, Option<String>)> {
    if msg.sender_type == "SYSTEM" && msg.badge.eq_ignore_ascii_case("HANDOFF") {
        if let (Some((_, from)), Some((_, to))) = (
            msg.items.iter().find(|(k, _)| k.eq_ignore_ascii_case("from")),
            msg.items.iter().find(|(k, _)| k.eq_ignore_ascii_case("to")),
        ) {
            let note = msg.text.trim();
            return Some((
                from.clone(),
                to.clone(),
                (!note.is_empty()).then(|| note.to_string()),
            ));
        }
    }
    let prev = prev_opt?;
    let prev_is_ai = prev.sender_type != "HUMAN" && prev.sender_type != "SYSTEM";
    let cur_is_ai = msg.sender_type != "HUMAN" && msg.sender_type != "SYSTEM";
    if !prev_is_ai || !cur_is_ai || prev.sender == msg.sender {
        return None;
    }
    let parent_matches = msg
        .parent_message_id
        .as_deref()
        .map(str::trim)
        .filter(|id| !id.is_empty())
        == Some(prev.id.as_str());
    let reply_matches = msg
        .reply_to
        .as_ref()
        .map(|(sender, _)| sender.eq_ignore_ascii_case(&prev.sender))
        .unwrap_or(false);
    let recipient_matches = prev
        .recipient_labels
        .iter()
        .any(|r| r.trim().trim_start_matches('@').eq_ignore_ascii_case(&msg.sender));
    if !(parent_matches || reply_matches || recipient_matches) {
        return None;
    }
    let note = msg
        .reply_to
        .as_ref()
        .map(|(_, body)| body.trim())
        .filter(|s| !s.is_empty())
        .map(|s| s.chars().take(72).collect::<String>());
    Some((prev.sender.clone(), msg.sender.clone(), note))
}

/// Resolves restrained avatar monogram/colors and authoritative badge label for AI / System / Error cards.
pub fn resolve_ai_card_theme(
    sender: &str,
    badge: &str,
    activity_state: Option<&str>,
) -> (&'static str, Rgba, Rgba, Rgba, Rgba, String, Rgba, Rgba, Rgba) {
    let b_up = badge.trim().to_uppercase();
    let s_low = sender.to_lowercase();
    let is_failed = activity_state == Some("Failed")
        || matches!(
            b_up.as_str(),
            "DELIVERY FAILED" | "REAUTH REQUIRED" | "LOCAL ERROR" | "FAILED" | "ERROR"
        );
    if is_failed {
        let label = if b_up.is_empty() {
            "DELIVERY FAILED".to_string()
        } else {
            b_up
        };
        return (
            "⚠",
            rgb(STATUS_DANGER_BG()),
            rgb(0xdc2626),
            rgb(STATUS_DANGER_BORDER()),
            rgb(0xef4444),
            label,
            rgb(crate::theme::STATUS_DANGER_BG()),
            rgb(crate::theme::STATUS_DANGER_INK()),
            rgb(STATUS_DANGER_BG()),
        );
    }
    if s_low == "system" || b_up == "SYSTEM" {
        return (
            "⚙",
            rgb(BG_SUBTLE()),
            rgb(INK_SECONDARY()),
            rgb(BORDER_SUBTLE()),
            rgb(INK_SUBTLE()),
            if b_up.is_empty() { "SYSTEM".into() } else { b_up },
            rgb(BG_SUBTLE()),
            rgb(INK_SECONDARY()),
            rgb(BG_CARD_SUBTLE()),
        );
    }
    let (bg_hex, fg_hex, bd_hex, acc_hex) = agent_identity_palette(sender, badge);
    if sender == "Claude" || sender == "Atlas" {
        return (
            "*",
            rgb(bg_hex),
            rgb(fg_hex),
            rgb(bd_hex),
            rgb(acc_hex),
            if b_up.is_empty() || b_up == "AI" { "STRATEGY".into() } else { b_up },
            rgb(bg_hex),
            rgb(fg_hex),
            rgb(BG_CANVAS()),
        );
    }
    if sender == "Gemini" || sender == "Orbit" {
        return (
            "✦",
            rgb(bg_hex),
            rgb(fg_hex),
            rgb(bd_hex),
            rgb(acc_hex),
            if b_up.is_empty() || b_up == "AI" { "EXPLORATION".into() } else { b_up },
            rgb(bg_hex),
            rgb(fg_hex),
            rgb(BG_CANVAS()),
        );
    }
    if sender == "GPT" || sender == "Nova" || sender == "ChatGPT" {
        return (
            "⬡",
            rgb(bg_hex),
            rgb(fg_hex),
            rgb(bd_hex),
            rgb(acc_hex),
            if b_up.is_empty() || b_up == "AI" { "SYNTHESIS".into() } else { b_up },
            rgb(bg_hex),
            rgb(fg_hex),
            rgb(BG_CANVAS()),
        );
    }
    if s_low.contains("grok") || b_up == "GROK" {
        return (
            "✕",
            rgb(bg_hex),
            rgb(fg_hex),
            rgb(bd_hex),
            rgb(acc_hex),
            if b_up.is_empty() { "GROK".into() } else { b_up },
            rgb(bg_hex),
            rgb(fg_hex),
            rgb(BG_CANVAS()),
        );
    }
    if matches!(
        b_up.as_str(),
        "DEEPSEEK" | "PERPLEXITY" | "QWEN" | "KIMI" | "MISTRAL" | "GENSPARK" | "METAAI" | "ZAIGLM"
    ) {
        return (
            "🌐",
            rgb(bg_hex),
            rgb(fg_hex),
            rgb(bd_hex),
            rgb(acc_hex),
            b_up,
            rgb(bg_hex),
            rgb(fg_hex),
            rgb(BG_CANVAS()),
        );
    }
    let label = if b_up.is_empty() { "LOCAL RIG".into() } else { b_up };
    (
        "⚡",
        rgb(bg_hex),
        rgb(fg_hex),
        rgb(bd_hex),
        rgb(acc_hex),
        label,
        rgb(bg_hex),
        rgb(fg_hex),
        rgb(BG_CANVAS()),
    )
}

/// Parses inline `**bold**` and `` `code` `` runs into cleaned display text + GPUI `HighlightStyle` spans.
pub fn parse_inline_spans(input: &str) -> (String, Vec<(Range<usize>, HighlightStyle)>) {
    let mut cleaned = String::with_capacity(input.len());
    let mut highlights: Vec<(Range<usize>, HighlightStyle)> = Vec::new();
    let mut i = 0usize;
    let bytes = input.as_bytes();

    while i < bytes.len() {
        // Inline code: `...`
        if bytes[i] == b'`' && !(i + 1 < bytes.len() && bytes[i + 1] == b'`') {
            if let Some(rel_end) = input[i + 1..].find('`') {
                let inner = &input[i + 1..i + 1 + rel_end];
                if !inner.is_empty() && !inner.contains('\n') {
                    let start = cleaned.len();
                    cleaned.push_str(inner);
                    let end = cleaned.len();
                    highlights.push((
                        start..end,
                        HighlightStyle {
                            color: Some(rgb(INK_PRIMARY()).into()),
                            background_color: Some(rgb(BG_SUBTLE()).into()),
                            font_weight: Some(FontWeight::MEDIUM),
                            ..Default::default()
                        },
                    ));
                    i += rel_end + 2;
                    continue;
                }
            }
        }
        // Bold: **...**
        if input[i..].starts_with("**") {
            if let Some(rel_end) = input[i + 2..].find("**") {
                let inner = &input[i + 2..i + 2 + rel_end];
                if !inner.is_empty() && !inner.contains('\n') {
                    let start = cleaned.len();
                    cleaned.push_str(inner);
                    let end = cleaned.len();
                    highlights.push((
                        start..end,
                        HighlightStyle {
                            color: Some(rgb(INK_PRIMARY()).into()),
                            font_weight: Some(FontWeight::SEMIBOLD),
                            ..Default::default()
                        },
                    ));
                    i += rel_end + 4;
                    continue;
                }
            }
        }
        let ch = input[i..].chars().next().unwrap();
        cleaned.push(ch);
        i += ch.len_utf8();
    }

    (cleaned, highlights)
}

fn render_rich_inline_text(input: &str, text_hex: u32, small: bool) -> AnyElement {
    let (cleaned, highlights) = parse_inline_spans(input);

    let mut d = div().text_color(rgb(text_hex));
    d = if small { d.text_xs() } else { d.text_sm() };
    if highlights.is_empty() {
        d.child(cleaned).into_any_element()
    } else {
        d.child(StyledText::new(cleaned).with_highlights(highlights))
            .into_any_element()
    }
}

/// Converts plain Markdown message text into structured `ResponseBlock`s when DOM blocks aren't pre-populated.
pub fn parse_markdown_to_blocks(raw: &str) -> Vec<ResponseBlock> {
    let mut blocks = Vec::new();
    let lines: Vec<&str> = raw.lines().collect();
    let mut idx = 0usize;
    let mut para_acc: Vec<String> = Vec::new();

    let flush_para = |acc: &mut Vec<String>, out: &mut Vec<ResponseBlock>| {
        if !acc.is_empty() {
            let joined = acc.join("\n").trim().to_string();
            acc.clear();
            if !joined.is_empty() {
                out.push(ResponseBlock::Paragraph { text: joined });
            }
        }
    };

    while idx < lines.len() {
        let line = lines[idx];
        let trimmed = line.trim();

        if trimmed.is_empty() {
            flush_para(&mut para_acc, &mut blocks);
            idx += 1;
            continue;
        }

        // Fenced code block
        if let Some(fence_rest) = trimmed.strip_prefix("```") {
            flush_para(&mut para_acc, &mut blocks);
            let lang = fence_rest.trim().to_string();
            idx += 1;
            let mut code_lines = Vec::new();
            while idx < lines.len() && !lines[idx].trim_start().starts_with("```") {
                code_lines.push(lines[idx]);
                idx += 1;
            }
            if idx < lines.len() {
                idx += 1;
            }
            blocks.push(ResponseBlock::CodeBlock {
                language: if lang.is_empty() { None } else { Some(lang) },
                code: code_lines.join("\n"),
            });
            continue;
        }

        // Math block $$ ... $$
        if trimmed.starts_with("$$") {
            flush_para(&mut para_acc, &mut blocks);
            if trimmed.len() > 4 && trimmed.ends_with("$$") {
                blocks.push(ResponseBlock::Math {
                    latex: trimmed[2..trimmed.len() - 2].trim().to_string(),
                    display: true,
                });
                idx += 1;
                continue;
            }
            idx += 1;
            let mut math_lines = Vec::new();
            while idx < lines.len() && !lines[idx].trim().ends_with("$$") {
                math_lines.push(lines[idx]);
                idx += 1;
            }
            if idx < lines.len() {
                let tail = lines[idx].trim().trim_end_matches("$$").trim();
                if !tail.is_empty() {
                    math_lines.push(tail);
                }
                idx += 1;
            }
            blocks.push(ResponseBlock::Math {
                latex: math_lines.join("\n").trim().to_string(),
                display: true,
            });
            continue;
        }

        // Heading (# .. ######)
        let hash_count = trimmed.chars().take_while(|&c| c == '#').count();
        if (1..=6).contains(&hash_count) && trimmed[hash_count..].starts_with(' ') {
            flush_para(&mut para_acc, &mut blocks);
            let htxt = trimmed[hash_count..].trim().to_string();
            if !htxt.is_empty() {
                blocks.push(ResponseBlock::Heading {
                    level: hash_count as u8,
                    text: htxt,
                });
            }
            idx += 1;
            continue;
        }

        // Pipe table
        if trimmed.starts_with('|')
            && trimmed.ends_with('|')
            && idx + 1 < lines.len()
            && lines[idx + 1].trim().starts_with('|')
            && lines[idx + 1].contains('-')
        {
            flush_para(&mut para_acc, &mut blocks);
            let split_cells = |row: &str| -> Vec<String> {
                row.trim()
                    .trim_matches('|')
                    .split('|')
                    .map(|c| c.trim().to_string())
                    .collect()
            };
            let headers = split_cells(trimmed);
            idx += 2; // skip header & separator row
            let mut rows = Vec::new();
            while idx < lines.len() {
                let r = lines[idx].trim();
                if !r.starts_with('|') {
                    break;
                }
                rows.push(split_cells(r));
                idx += 1;
            }
            blocks.push(ResponseBlock::Table { headers, rows });
            continue;
        }

        // Quote (> ...)
        if let Some(qrest) = trimmed.strip_prefix("> ") {
            flush_para(&mut para_acc, &mut blocks);
            let mut q_lines = vec![qrest.to_string()];
            idx += 1;
            while idx < lines.len() {
                if let Some(next_q) = lines[idx].trim().strip_prefix("> ") {
                    q_lines.push(next_q.to_string());
                    idx += 1;
                } else {
                    break;
                }
            }
            blocks.push(ResponseBlock::Quote {
                text: q_lines.join("\n"),
            });
            continue;
        }

        // Bullet or Ordered List
        let is_bullet = trimmed.starts_with("- ") || trimmed.starts_with("* ") || trimmed.starts_with("• ");
        let ord_dot = trimmed.find(". ").filter(|&pos| {
            pos > 0 && pos <= 3 && trimmed[..pos].chars().all(|c| c.is_ascii_digit())
        });
        if is_bullet || ord_dot.is_some() {
            flush_para(&mut para_acc, &mut blocks);
            let ordered = ord_dot.is_some();
            let mut items = Vec::new();
            while idx < lines.len() {
                let cur = lines[idx].trim();
                if ordered {
                    if let Some(p) = cur.find(". ").filter(|&pos| pos > 0 && pos <= 3 && cur[..pos].chars().all(|c| c.is_ascii_digit())) {
                        items.push(cur[p + 2..].trim().to_string());
                        idx += 1;
                        continue;
                    }
                } else if cur.starts_with("- ") || cur.starts_with("* ") || cur.starts_with("• ") {
                    items.push(cur[2..].trim().to_string());
                    idx += 1;
                    continue;
                }
                break;
            }
            if !items.is_empty() {
                blocks.push(ResponseBlock::List { ordered, items });
            }
            continue;
        }

        para_acc.push(line.to_string());
        idx += 1;
    }

    flush_para(&mut para_acc, &mut blocks);
    blocks
}

impl GlobalChatApp {
    fn decode_base64_simple(input: &str) -> Option<Vec<u8>> {
        fn val(b: u8) -> Option<u8> {
            match b {
                b'A'..=b'Z' => Some(b - b'A'),
                b'a'..=b'z' => Some(b - b'a' + 26),
                b'0'..=b'9' => Some(b - b'0' + 52),
                b'+' | b'-' => Some(62),
                b'/' | b'_' => Some(63),
                _ => None,
            }
        }
        let cleaned: Vec<u8> = input
            .bytes()
            .filter(|b| !b.is_ascii_whitespace() && *b != b'=')
            .collect();
        let mut out = Vec::with_capacity(cleaned.len() * 3 / 4);
        let mut i = 0;
        while i + 1 < cleaned.len() {
            let b0 = val(cleaned[i])?;
            let b1 = val(cleaned[i + 1])?;
            out.push((b0 << 2) | (b1 >> 4));
            if i + 2 < cleaned.len() {
                let b2 = val(cleaned[i + 2])?;
                out.push((b1 << 4) | (b2 >> 2));
                if i + 3 < cleaned.len() {
                    let b3 = val(cleaned[i + 3])?;
                    out.push((b2 << 6) | b3);
                }
            }
            i += 4;
        }
        Some(out)
    }

    fn cache_raster_data_url(data_url: &str) -> Option<std::path::PathBuf> {
        let (mime_part, b64_part) = data_url.strip_prefix("data:")?.split_once(";base64,")?;
        let ext = match mime_part.to_lowercase().as_str() {
            "image/png" => "png",
            "image/jpeg" | "image/jpg" => "jpg",
            "image/webp" => "webp",
            "image/gif" => "gif",
            _ => return None,
        };
        let bytes = Self::decode_base64_simple(b64_part)?;
        use std::hash::{Hash, Hasher};
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        bytes.hash(&mut hasher);
        let dir = std::path::PathBuf::from(".app_data/media");
        let _ = std::fs::create_dir_all(&dir);
        let file_path = dir.join(format!("vis_{:016x}.{}", hasher.finish(), ext));
        if !file_path.exists() {
            let _ = std::fs::write(&file_path, &bytes);
        }
        Some(file_path)
    }

    fn cache_svg_preview_file(raw_svg: &str) -> Option<std::path::PathBuf> {
        use std::hash::{Hash, Hasher};
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        raw_svg.hash(&mut hasher);
        let dir = std::path::PathBuf::from(".app_data/media");
        let _ = std::fs::create_dir_all(&dir);
        let file_path = dir.join(format!("chart_{:016x}.svg", hasher.finish()));
        if !file_path.exists() {
            let _ = std::fs::write(&file_path, raw_svg);
        }
        Some(file_path)
    }

    fn render_response_blocks(
        &self,
        m_idx: usize,
        blocks: &[ResponseBlock],
        cx: &mut Context<Self>,
    ) -> Div {
        let mut container = div().flex().flex_col().gap_2().min_w(px(0.0));
        for (b_idx, block) in blocks.iter().enumerate() {
            let uid = m_idx * 10000 + b_idx;
            match block {
                ResponseBlock::Heading { level, text } => {
                    let is_top = *level <= 2;
                    container = container.child(
                        div()
                            .pt_1()
                            .font_weight(FontWeight::BOLD)
                            .text_color(rgb(INK_PRIMARY()))
                            .when(is_top, |d| d.text_base())
                            .when(!is_top, |d| d.text_sm())
                            .child(text.clone()),
                    );
                }
                ResponseBlock::Paragraph { text } => {
                    container = container.child(render_rich_inline_text(text, INK_BODY(), false));
                }
                ResponseBlock::List { ordered, items } => {
                    container = container.child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .pl_1()
                            .children(items.iter().enumerate().map(|(i_idx, item)| {
                                let marker = if *ordered {
                                    format!("{}.", i_idx + 1)
                                } else {
                                    "•".to_string()
                                };
                                div()
                                    .id(("blk-li", uid * 100 + i_idx))
                                    .flex()
                                    .items_start()
                                    .gap_2()
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(rgb(INK_MUTED()))
                                            .pt_0p5()
                                            .min_w(px(if *ordered { 16.0 } else { 10.0 }))
                                            .flex_shrink_0()
                                            .child(marker),
                                    )
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w(px(0.0))
                                            .child(render_rich_inline_text(item, INK_BODY(), false)),
                                    )
                            })),
                    );
                }
                ResponseBlock::Table { headers, rows } => {
                    let col_count = headers.len().max(rows.first().map(|r| r.len()).unwrap_or(1)).max(1);
                    let table_min_w = (col_count as f32 * 130.0).max(320.0);
                    container = container.child(
                        div()
                            .id(("blk-tbl-scroll", uid))
                            .w_full()
                            .overflow_x_scroll()
                            .rounded_lg()
                            .border_1()
                            .border_color(rgb(BORDER_DEFAULT()))
                            .bg(rgb(BG_CANVAS()))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .min_w(px(table_min_w))
                                    .when(!headers.is_empty(), |tbl| {
                                        tbl.child(
                                            div()
                                                .flex()
                                                .flex_row()
                                                .bg(rgb(BG_SIDEBAR_LEFT()))
                                                .border_b_1()
                                                .border_color(rgb(BORDER_DEFAULT()))
                                                .children(headers.iter().enumerate().map(|(c_idx, h)| {
                                                    div()
                                                        .id(("tbl-hdr", uid * 100 + c_idx))
                                                        .flex_1()
                                                        .min_w(px(110.0))
                                                        .px_3()
                                                        .py_1p5()
                                                        .text_xs()
                                                        .font_weight(FontWeight::SEMIBOLD)
                                                        .text_color(rgb(INK_PRIMARY()))
                                                        .child(h.clone())
                                                })),
                                        )
                                    })
                                    .children(rows.iter().enumerate().map(|(r_idx, row)| {
                                        let row_bg = if r_idx % 2 == 1 { rgb(BG_CARD_SUBTLE()) } else { rgb(BG_CANVAS()) };
                                        div()
                                            .id(("tbl-row", uid * 100 + r_idx))
                                            .flex()
                                            .flex_row()
                                            .bg(row_bg)
                                            .border_b_1()
                                            .border_color(rgb(BORDER_HAIRLINE()))
                                            .children(row.iter().enumerate().map(|(c_idx, cell)| {
                                                div()
                                                    .id(("tbl-cell", (uid * 100 + r_idx) * 20 + c_idx))
                                                    .flex_1()
                                                    .min_w(px(110.0))
                                                    .px_3()
                                                    .py_1p5()
                                                    .text_xs()
                                                    .text_color(rgb(INK_SECONDARY()))
                                                    .child(cell.clone())
                                            }))
                                    })),
                            ),
                    );
                }
                ResponseBlock::CodeBlock { language, code } => {
                    let lang_lower = language.as_deref().unwrap_or("text").to_lowercase();
                    let lang_label = language.as_deref().unwrap_or("CODE").to_uppercase();
                    let raw_code = code.clone();
                    let lines: Vec<String> = code.lines().map(|l| l.to_string()).collect();

                    container = container.child(
                        div()
                            .id(("blk-code", uid))
                            .flex()
                            .flex_col()
                            .w_full()
                            .rounded_lg()
                            .border_1()
                            .border_color(rgb(CODE_BORDER))
                            .bg(rgb(CODE_BG))
                            .overflow_hidden()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .px_3()
                                    .py_1p5()
                                    .bg(rgb(CODE_HEADER_BG))
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(rgb(CODE_MUTED))
                                            .child(lang_label),
                                    )
                                    .child(
                                        div()
                                            .id(("btn-copy-code", uid))
                                            .cursor_pointer()
                                            .px_2()
                                            .py_0p5()
                                            .rounded_md()
                                            .bg(rgb(CODE_BG))
                                            .hover(|s| s.bg(rgb(CODE_BORDER)))
                                            .text_xs()
                                            .text_color(rgb(CODE_TEXT))
                                            .child("Copy")
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                cx.write_to_clipboard(gpui::ClipboardItem::new_string(raw_code.clone()));
                                                this.set_toast("Copied code block to clipboard");
                                                cx.notify();
                                            })),
                                    ),
                            )
                            .child(
                                div()
                                    .id(("blk-code-scroll", uid))
                                    .w_full()
                                    .overflow_x_scroll()
                                    .p_3()
                                    .flex()
                                    .flex_col()
                                    .gap_0p5()
                                    .children(lines.into_iter().enumerate().map(|(l_idx, line)| {
                                        let color_hex = match classify_code_line_kind(&line, &lang_lower) {
                                            CodeLineKind::Comment => CODE_COMMENT,
                                            CodeLineKind::Keyword => CODE_KEYWORD,
                                            CodeLineKind::KeyValue => CODE_KEYVALUE,
                                            CodeLineKind::Heading => CODE_HEADING,
                                            CodeLineKind::Normal => CODE_TEXT,
                                        };
                                        div()
                                            .id(("code-ln", uid * 2000 + l_idx))
                                            .when(matches!(lang_lower.as_str(), "diff" | "patch"), |row| {
                                                if line.starts_with("+") && !line.starts_with("+++") { row.bg(rgb(0x254436)) }
                                                else if line.starts_with("-") && !line.starts_with("---") { row.bg(rgb(0x502e39)) }
                                                else { row }
                                            })
                                            .whitespace_nowrap()
                                            .text_xs()
                                            .text_color(rgb(color_hex))
                                            .child(if line.is_empty() { " ".to_string() } else { line })
                                    })),
                            ),
                    );
                }
                ResponseBlock::Math { latex, display: _ } => {
                    let tex_copy = latex.clone();
                    container = container.child(
                        div()
                            .id(("blk-math", uid))
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .px_3()
                            .py_2()
                            .rounded_lg()
                            .bg(rgb(MATH_BG()))
                            .border_1()
                            .border_color(rgb(MATH_BORDER()))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .min_w(px(0.0))
                                    .child(compact_badge("ƒ(x)", BG_SUBTLE(), MATH_INK(), Some(MATH_BORDER())))
                                    .child(
                                        div()
                                            .text_sm()
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(rgb(MATH_INK()))
                                            .child(latex.clone()),
                                    ),
                            )
                            .child(
                                div()
                                    .id(("btn-copy-math", uid))
                                    .cursor_pointer()
                                    .text_xs()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(rgb(ACCENT_INK()))
                                    .hover(|s| s.text_color(rgb(ACCENT_PRIMARY())))
                                    .child("Copy")
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        cx.write_to_clipboard(gpui::ClipboardItem::new_string(tex_copy.clone()));
                                        this.set_toast("Copied math formula");
                                        cx.notify();
                                    })),
                            ),
                    );
                }
                ResponseBlock::Quote { text } => {
                    container = container.child(
                        div()
                            .border_l_2()
                            .border_color(rgb(BORDER_STRONG()))
                            .pl_3()
                            .py_0p5()
                            .text_sm()
                            .text_color(rgb(INK_SECONDARY()))
                            .child(text.clone()),
                    );
                }
                ResponseBlock::Link { label, url } => {
                    let u_copy = url.clone();
                    container = container.child(
                        div()
                            .id(("blk-link", uid))
                            .cursor_pointer()
                            .px_2p5()
                            .py_1()
                            .rounded_md()
                            .bg(rgb(STATUS_INFO_BG()))
                            .border_1()
                            .border_color(rgb(STATUS_INFO_BORDER()))
                            .text_xs()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(rgb(STATUS_INFO_INK()))
                            .truncate()
                            .child(format!("↗ {} ({})", label, url))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                cx.write_to_clipboard(gpui::ClipboardItem::new_string(u_copy.clone()));
                                this.set_toast(format!("Copied URL: {}", u_copy));
                                cx.notify();
                            })),
                    );
                }
                ResponseBlock::Image { src, alt, caption, .. } => {
                    let cached = Self::cache_raster_data_url(src);
                    let src_copy = src.clone();
                    container = container.child(
                        div()
                            .id(("blk-img", uid))
                            .flex()
                            .flex_col()
                            .gap_1p5()
                            .p_2()
                            .rounded_lg()
                            .bg(rgb(BG_CARD_SUBTLE()))
                            .border_1()
                            .border_color(rgb(BORDER_SUBTLE()))
                            .when_some(cached, |card, path| {
                                card.child(gpui::img(path).max_w(px(460.0)).rounded_md())
                            })
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .gap_2()
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(rgb(INK_MUTED()))
                                            .truncate()
                                            .child(caption.as_deref().or(alt.as_deref()).unwrap_or("Image Attachment").to_string()),
                                    )
                                    .child(
                                        div()
                                            .id(("btn-copy-img-src", uid))
                                            .cursor_pointer()
                                            .flex_shrink_0()
                                            .text_xs()
                                            .text_color(rgb(STATUS_INFO_INK()))
                                            .child("Copy URI")
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                cx.write_to_clipboard(gpui::ClipboardItem::new_string(src_copy.clone()));
                                                this.set_toast("Copied image source URI");
                                                cx.notify();
                                            })),
                                    ),
                            ),
                    );
                }
                ResponseBlock::ChartOrVisual { kind, title, summary, data_url, raw_svg_text } => {
                    let cached_raster = data_url.as_deref().and_then(Self::cache_raster_data_url);
                    let cached_svg = raw_svg_text.as_deref().and_then(Self::cache_svg_preview_file);
                    let preview_path = cached_svg.clone().or_else(|| cached_raster.clone());
                    container = container.child(
                        div()
                            .id(("blk-chart", uid))
                            .flex()
                            .flex_col()
                            .gap_1p5()
                            .p_2p5()
                            .rounded_lg()
                            .bg(rgb(BG_CARD_SUBTLE()))
                            .border_1()
                            .border_color(rgb(BORDER_SUBTLE()))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(rgb(INK_PRIMARY()))
                                            .child(format!(
                                                "{} ({})",
                                                title.as_deref().unwrap_or("Generated Chart / Visual"),
                                                kind.to_uppercase()
                                            )),
                                    )
                                    .when_some(preview_path, |hdr, path| {
                                        let p_str = path.to_string_lossy().to_string();
                                        hdr.child(
                                            div()
                                                .id(("btn-open-chart", uid))
                                                .cursor_pointer()
                                                .px_2()
                                                .py_0p5()
                                                .rounded_md()
                                                .bg(rgb(BG_CANVAS()))
                                                .border_1()
                                                .border_color(rgb(BORDER_SUBTLE()))
                                                .text_xs()
                                                .text_color(rgb(INK_SECONDARY()))
                                                .child("Open Visual")
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    #[cfg(target_os = "windows")]
                                                    let _ = std::process::Command::new("cmd")
                                                        .args(["/C", "start", "", &p_str])
                                                        .spawn();
                                                    this.set_toast(format!("Opened visual: {}", p_str));
                                                    cx.notify();
                                                })),
                                        )
                                    }),
                            )
                            .when_some(cached_raster, |card, path| {
                                card.child(gpui::img(path).max_w(px(480.0)).rounded_md())
                            })
                            .child(div().text_xs().text_color(rgb(INK_MUTED())).child(summary.clone())),
                    );
                }
                ResponseBlock::Attachment { name, url, mime } => {
                    container = container.child(
                        div()
                            .px_2p5()
                            .py_1p5()
                            .rounded_md()
                            .bg(rgb(BG_SUBTLE()))
                            .text_xs()
                            .text_color(rgb(INK_SECONDARY()))
                            .child(format!(
                                "📎 {} {}{}",
                                name,
                                mime.as_deref().unwrap_or(""),
                                url.as_deref().map(|u| format!(" ({})", u)).unwrap_or_default()
                            )),
                    );
                }
                ResponseBlock::Unsupported { fallback_text, .. } => {
                    container = container.child(
                        div()
                            .text_sm()
                            .text_color(rgb(INK_BODY()))
                            .child(fallback_text.clone()),
                    );
                }
            }
        }
        container
    }

    fn render_hover_action_bar(&self, m_idx: usize, msg: &UiMessage, always_show: bool, grp: SharedString, cx: &mut Context<Self>) -> impl IntoElement {
        let msg_id_react = msg.id.clone();
        let reply_id = msg.id.clone();
        let thread_id = msg.id.clone();
        let edit_id = msg.id.clone();
        let regen_id = msg.id.clone();
        let s_rep = msg.sender.clone();
        let t_rep = msg.text.clone();
        let t_copy = msg.text.clone();
        let is_self_human = is_self_chat_sender(&self.participants, msg);
        let is_in_flight = matches!(
            msg.activity_state.as_deref(),
            Some(
                "Thinking"
                    | "Searching"
                    | "Processing"
                    | "Generating"
                    | "Queued"
                    | "CheckingCapabilities"
                    | "PreparingAttachment"
                    | "Uploading"
                    | "AttachmentAccepted"
            )
        );
        let can_regenerate = msg.sender_type != "HUMAN"
            && msg.sender_type != "SYSTEM"
            && !is_in_flight
            && msg.retry_meta.is_some();
        let picker_active = self.reaction_picker_msg_id.as_deref() == Some(msg.id.as_str());
        let menu_active = self.active_msg_menu == Some(m_idx);
        let visible_now = always_show || picker_active || menu_active;

        let keyboard_id = msg.id.clone();
        let keyboard_sender = msg.sender.clone();
        let keyboard_text = msg.text.clone();
        let mut bar = div()
            .id(("msg-hover-bar", m_idx))
            .focusable().tab_stop(true)
            .focus(|s| s.opacity(1.0).bg(rgb(BG_ACTIVE_ROW())))
            .tooltip(simple_tooltip("Keyboard: R reply, C copy, Enter more actions"))
            .on_key_down(cx.listener(move |this, event: &KeyDownEvent, window, cx| {
                match event.keystroke.key.as_str() {
                    "r" => {
                        this.replying_to = Some((keyboard_sender.clone(), keyboard_text.clone()));
                        this.replying_to_id = Some(keyboard_id.clone());
                        window.focus(&this.composer_editor.read(cx).focus_handle);
                    }
                    "c" => { cx.write_to_clipboard(ClipboardItem::new_string(keyboard_text.clone())); this.set_toast("Copied message"); }
                    "enter" | "space" => {
                        this.active_msg_menu = Some(m_idx);
                        this.overlay_anchor = point(px(240.), px(160.));
                    }
                    _ => return,
                }
                cx.stop_propagation(); cx.notify();
            }))
            .flex()
            .items_center()
            .gap_0p5()
            .px_1()
            .py_0p5()
            .rounded_lg()
            .bg(rgb(BG_CANVAS()))
            .border_1()
            .border_color(rgb(BORDER_SUBTLE()))
            .shadow_xs()
            .flex_shrink_0();

        if !visible_now {
            bar = bar.opacity(0.0).group_hover(grp, |s| s.opacity(1.0));
        }

        let hover_ts = short_time_only(&msg.timestamp);
        if !hover_ts.trim().is_empty() {
            bar = bar.child(
                div()
                    .px_1p5()
                    .text_size(px(10.0))
                    .text_color(rgb(INK_SUBTLE()))
                    .whitespace_nowrap()
                    .child(hover_ts),
            );
        }

        bar.child(
            div()
                .id(("msg-act-react", m_idx))
                .tooltip(simple_tooltip("React"))
                .cursor_pointer()
                .px_1p5()
                .py_1()
                .rounded_md()
                .hover(|s| s.bg(rgb(BG_SUBTLE())))
                .flex()
                .items_center()
                .justify_center()
                .child(monochrome_smiley_icon(INK_MUTED()))
                .on_click(cx.listener(move |this, ev: &ClickEvent, _, cx| {
                    let should_open = this.should_reopen_after_click(
                        ev,
                        this.reaction_picker_msg_id.as_deref() == Some(msg_id_react.as_str()),
                        |s| s.reaction_picker_msg_id.as_deref() == Some(msg_id_react.as_str()),
                    );
                    this.dismiss_all_floating_overlays();
                    if should_open {
                        this.overlay_anchor = ev.position();
                        this.reaction_picker_msg_id = Some(msg_id_react.clone());
                    }
                    cx.notify();
                })),
        )
        .child(
            div()
                .id(("msg-act-reply", m_idx))
                .tooltip(simple_tooltip("Reply"))
                .cursor_pointer()
                .px_1p5()
                .py_1()
                .rounded_md()
                .hover(|s| s.bg(rgb(BG_SUBTLE())))
                .flex()
                .items_center()
                .justify_center()
                .child(crate::icons::control_icon("reply").size(px(13.0)).text_color(rgb(INK_MUTED())))
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.replying_to = Some((s_rep.clone(), t_rep.clone()));
                    this.replying_to_id = Some(reply_id.clone());
                    this.dismiss_all_floating_overlays();
                    this.active_input_field = ActiveInputField::ChatMessage;
                    let fh = this.composer_editor.read(cx).focus_handle.clone();
                    window.focus(&fh);
                    cx.notify();
                })),
        )
        .child(
            div()
                .id(("msg-act-thread", m_idx))
                .tooltip(simple_tooltip("Open in thread"))
                .cursor_pointer()
                .px_1p5()
                .py_1()
                .rounded_md()
                .hover(|s| s.bg(rgb(BG_SUBTLE())))
                .flex()
                .items_center()
                .justify_center()
                .child(crate::icons::control_icon("thread").size(px(13.0)).text_color(rgb(INK_MUTED())))
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.dismiss_all_floating_overlays();
                    this.open_thread_for_message(&thread_id, cx);
                    let fh = this.thread_editor.read(cx).focus_handle.clone();
                    window.focus(&fh);
                })),
        )
        .child(
            div()
                .id(("msg-act-copy", m_idx))
                .tooltip(simple_tooltip("Copy"))
                .cursor_pointer()
                .px_1p5()
                .py_1()
                .rounded_md()
                .hover(|s| s.bg(rgb(BG_SUBTLE())))
                .flex()
                .items_center()
                .justify_center()
                .child(crate::icons::control_icon("copy").size(px(13.0)).text_color(rgb(INK_MUTED())))
                .on_click(cx.listener(move |this, _, _, cx| {
                    cx.write_to_clipboard(gpui::ClipboardItem::new_string(t_copy.clone()));
                    this.set_toast("Copied message to clipboard");
                    cx.notify();
                })),
        )
        .when(is_self_human, |bar| {
            bar.child(
                div()
                    .id(("msg-act-edit", m_idx))
                    .tooltip(simple_tooltip("Edit message"))
                    .cursor_pointer()
                    .px_1p5()
                    .py_1()
                    .rounded_md()
                    .hover(|s| s.bg(rgb(BG_SUBTLE())))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(crate::icons::control_icon("edit").size(px(13.0)).text_color(rgb(INK_MUTED())))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.dismiss_all_floating_overlays();
                        this.begin_edit_message(&edit_id, cx);
                        let fh = this.composer_editor.read(cx).focus_handle.clone();
                        window.focus(&fh);
                    })),
            )
        })
        .when(can_regenerate, |bar| {
            bar.child(
                div()
                    .id(("msg-act-regen", m_idx))
                    .tooltip(simple_tooltip("Regenerate response"))
                    .cursor_pointer()
                    .px_1p5()
                    .py_1()
                    .rounded_md()
                    .hover(|s| s.bg(rgb(BG_SUBTLE())))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(crate::icons::control_icon("refresh").size(px(13.0)).text_color(rgb(INK_MUTED())))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.dismiss_all_floating_overlays();
                        this.retry_or_continue_ai_message(&regen_id, false, false, false, false, cx);
                    })),
            )
        })
        .child(
            div()
                .id(("msg-act-more", m_idx))
                .tooltip(simple_tooltip("More actions"))
                .cursor_pointer()
                .px_1p5()
                .py_1()
                .rounded_md()
                .hover(|s| s.bg(rgb(BG_SUBTLE())))
                .flex()
                .items_center()
                .justify_center()
                .child(crate::icons::control_icon("more").size(px(13.0)).text_color(rgb(INK_MUTED())))
                .on_click(cx.listener({
                    let m = m_idx;
                    move |this, ev: &ClickEvent, _, cx| {
                        let should_open = this.should_reopen_after_click(
                            ev,
                            this.active_msg_menu == Some(m),
                            |s| s.active_msg_menu == Some(m),
                        );
                        this.dismiss_all_floating_overlays();
                        if should_open {
                            this.overlay_anchor = ev.position();
                            this.active_msg_menu = Some(m);
                        }
                        cx.notify();
                    }
                })),
        )
    }

    fn render_ai_card_body(
        &self,
        m_idx: usize,
        msg: &UiMessage,
        _accent_color: Rgba,
        subtle_bg: Rgba,
        _grp: SharedString,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let is_debug = self.browser_debug_mode;
        let is_failed = matches!(
            msg.activity_state.as_deref(),
            Some("Failed" | "Interrupted" | "Cancelled" | "Unsupported" | "RetryRequired")
        );
        let is_in_flight = matches!(
            msg.activity_state.as_deref(),
            Some(
                "Thinking"
                    | "Searching"
                    | "Processing"
                    | "Generating"
                    | "Queued"
                    | "CheckingCapabilities"
                    | "PreparingAttachment"
                    | "Uploading"
                    | "AttachmentAccepted"
            )
        );
        let has_diagnostics = !msg.items.is_empty()
            || msg.card_title.is_some()
            || msg.footer_note.is_some()
            || msg.generation_id.is_some() || !msg.role_subtitle.is_empty() || msg.provider_metadata.is_some();
        let thinking_open = self.expanded_thinking_messages.contains(&msg.id);
        let tools_open = self.expanded_tool_messages.contains(&msg.id);

        let mut body = div()
            .id(("ai-body-card", m_idx))
            .ml(px(34.0))
            .flex()
            .flex_col()
            .gap_1p5();

        if is_failed {
            body = body
                .p_3()
                .rounded_xl()
                .bg(subtle_bg)
                .border_1()
                .border_color(rgb(STATUS_DANGER_BORDER()))
                .border_l_2();
        } else {
            // Editorial open-canvas reply directly on BG_CANVAS (matches Reference 1-3 cleanly without boxed card chrome)
            body = body.pt_0p5();
        }

        if let Some(act) = &msg.activity_state {
            if is_in_flight {
                let (bg_a, fg_a, icon_a) = match act.as_str() {
                    "Queued" => (rgb(BG_SUBTLE()), rgb(INK_SECONDARY()), "⏸"),
                    "Uploading" | "PreparingAttachment" => (rgb(STATUS_INFO_BG()), rgb(STATUS_INFO_INK()), "⬆"),
                    "AttachmentAccepted" => (rgb(ACCENT_SOFT_BG()), rgb(ACCENT_INK()), "✓"),
                    _ => (rgb(BG_CARD_SUBTLE()), rgb(ACCENT_INK()), "●"),
                };
                let pill = div()
                    .id(("act-pill", m_idx))
                    .flex()
                    .items_center()
                    .gap_1p5()
                    .px_2()
                    .py_0p5()
                    .rounded_md()
                    .bg(bg_a)
                    .border_1()
                    .border_color(rgb(BORDER_HAIRLINE()))
                    .text_xs()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(fg_a)
                    .child(format!("{} {}...", icon_a, act));

                let pill_el: AnyElement = if !self.reduced_motion
                    && matches!(act.as_str(), "Thinking" | "Searching" | "Generating" | "Uploading")
                {
                    pill.with_animation(
                        ("act-pulse", m_idx),
                        Animation::new(Duration::from_millis(THINKING_PULSE_MS))
                            .repeat()
                            .with_easing(pulsating_between(0.55, 1.0)),
                        |el, op| el.opacity(op),
                    )
                    .into_any_element()
                } else {
                    pill.into_any_element()
                };
                let mut status_row = div().flex().items_center().gap_2().child(pill_el);
                if let Some(ref gen_id) = msg.generation_id {
                    let is_local_in_flight = msg
                        .retry_meta
                        .as_ref()
                        .map(|rm| rm.target_kind == "LOCAL")
                        .unwrap_or(false);
                    if is_local_in_flight {
                        let stop_mid = msg.id.clone();
                        let stop_gid = gen_id.clone();
                        status_row = status_row.child(
                            div()
                                .id(("btn-stop-gen", m_idx))
                                .cursor_pointer()
                                .px_2()
                                .py_0p5()
                                .rounded_md()
                                .bg(rgb(STATUS_DANGER_BG()))
                                .border_1()
                                .border_color(rgb(STATUS_DANGER_BORDER()))
                                .hover(|s| s.bg(rgb(crate::theme::STATUS_DANGER_BG())))
                                .text_xs()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(rgb(STATUS_DANGER_INK()))
                                .child("■ Stop")
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    if let Some(tx) = &this.cmd_tx {
                                        let _ = tx.try_send(BackendCommand::CancelLocalGeneration {
                                            message_id: stop_mid.clone(),
                                            generation_id: stop_gid.clone(),
                                        });
                                    }
                                    this.set_toast("Stopping generation...");
                                    cx.notify();
                                })),
                        );
                    }
                }
                body = body.child(status_row);
            }
        }

        if msg.context_refreshed {
            body = body.child(
                div()
                    .px_2p5()
                    .py_1()
                    .rounded_md()
                    .bg(rgb(STATUS_INFO_BG()))
                    .border_1()
                    .border_color(rgb(STATUS_INFO_BORDER()))
                    .text_xs()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(rgb(STATUS_INFO_INK()))
                    .child("⟳ Context refreshed. Previous conversation preserved."),
            );
        }

        // Separate collapsible Thinking section (populated strictly from provider reasoning channels,
        // completely isolated from Final Response Markdown below).
        if let Some(ref raw_thinking) = msg.thinking_content {
            let trimmed_think = raw_thinking.trim();
            if !trimmed_think.is_empty() {
                let think_toggle_id = msg.id.clone();
                let is_thinking_active = is_in_flight && msg.generation_status.as_deref() == Some("thinking");
                let think_chars = trimmed_think.chars().count();
                let think_label = if is_thinking_active {
                    format!("{} Thinking ({} chars)...", if thinking_open { "▾" } else { "▸" }, think_chars)
                } else {
                    format!("{} Thinking ({} chars)", if thinking_open { "▾" } else { "▸" }, think_chars)
                };
                body = body.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(
                            div()
                                .id(("btn-toggle-thinking", m_idx))
                                .cursor_pointer()
                                .flex()
                                .items_center()
                                .gap_1p5()
                                .py_0p5()
                                .text_xs()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(rgb(INK_SUBTLE()))
                                .hover(|s| s.text_color(rgb(INK_SECONDARY())))
                                .child(think_label)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    if !this.expanded_thinking_messages.remove(&think_toggle_id) {
                                        this.expanded_thinking_messages.insert(think_toggle_id.clone());
                                    }
                                    cx.notify();
                                })),
                        )
                        .when(thinking_open, |panel| {
                            panel.child(
                                div()
                                    .ml_1()
                                    .pl_2p5()
                                    .border_l_2()
                                    .border_color(rgb(BORDER_SUBTLE()))
                                    .py_0p5()
                                    .text_xs()
                                    .text_color(rgb(INK_MUTED()))
                                    .child(trimmed_think.to_string()),
                            )
                        }),
                );
            }
        }

        // Separate collapsible Tool Call / Tool Result activity strip when structured tool events exist
        for (index, tool) in msg.tools.iter().enumerate() {
            body = body.child(div().id(("tool-run", index)).rounded_lg().border_1()
                .border_color(rgb(BORDER_SUBTLE())).bg(rgb(BG_CARD_SUBTLE())).px_3().py_2()
                .flex().flex_col().gap_1()
                .child(div().text_xs().text_color(rgb(INK_MUTED())).child(format!("{} · {}", tool.risk_tier, tool.state)))
                .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).child(tool.name.clone()))
                .when_some(tool.output.as_ref(), |card, output| card.child(div().id(("tool-output", index)).max_h(px(140.)).overflow_y_scroll().text_xs().child(output.clone()))));
        }
        if !msg.tool_calls_info.is_empty() || !msg.tool_results_info.is_empty() {
            let tool_toggle_id = msg.id.clone();
            let tc_count = msg.tool_calls_info.len();
            let tr_count = msg.tool_results_info.len();
            body = body.child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .rounded_lg()
                    .bg(rgb(BG_SUBTLE()))
                    .border_1()
                    .border_color(rgb(BORDER_SUBTLE()))
                    .p_2()
                    .child(
                        div()
                            .id(("btn-toggle-tools", m_idx))
                            .cursor_pointer()
                            .flex()
                            .items_center()
                            .justify_between()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(INK_SECONDARY()))
                            .child(format!(
                                "{} Tool activity ({} call{}, {} result{})",
                                if tools_open { "▾" } else { "▸" },
                                tc_count,
                                if tc_count == 1 { "" } else { "s" },
                                tr_count,
                                if tr_count == 1 { "" } else { "s" },
                            ))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if !this.expanded_tool_messages.remove(&tool_toggle_id) {
                                    this.expanded_tool_messages.insert(tool_toggle_id.clone());
                                }
                                cx.notify();
                            })),
                    )
                    .when(tools_open, |panel| {
                        let mut list = div().flex().flex_col().gap_1().pt_1().border_t_1().border_color(rgb(BORDER_HAIRLINE()));
                        for (t_i, tc) in msg.tool_calls_info.iter().enumerate() {
                            list = list.child(
                                div()
                                    .id(("tc-row", m_idx * 50 + t_i))
                                    .text_xs()
                                    .text_color(rgb(INK_BODY()))
                                    .child(format!("• {}({}) [{}]", tc.name, tc.arguments, tc.status)),
                            );
                        }
                        for (r_i, tr) in msg.tool_results_info.iter().enumerate() {
                            list = list.child(
                                div()
                                    .id(("tr-row", m_idx * 50 + r_i))
                                    .text_xs()
                                    .text_color(rgb(INK_SECONDARY()))
                                    .child(format!("↳ {}: {}", tr.name, tr.content)),
                            );
                        }
                        panel.child(list)
                    }),
            );
        }

        // Rich Markdown & structured blocks (Final Response section — strictly isolated from Thinking)
        if !msg.blocks.is_empty() {
            body = body.child(self.render_response_blocks(m_idx, without_repeated_provider_heading(&msg.sender, &msg.blocks), cx));
        } else {
            let trimmed = msg.text.trim();
            let suppress_placeholder = (is_in_flight || msg.thinking_content.is_some()) && trimmed.starts_with("● ");
            if !suppress_placeholder && !trimmed.is_empty() {
                let parsed = parse_markdown_to_blocks(trimmed);
                let use_blocks = parsed.len() > 1
                    || parsed
                        .first()
                        .map(|b| !matches!(b, ResponseBlock::Paragraph { .. }))
                        .unwrap_or(false);
                if use_blocks {
                    body = body.child(self.render_response_blocks(m_idx, without_repeated_provider_heading(&msg.sender, &parsed), cx));
                } else {
                    let display_str = if is_in_flight && msg.activity_state.as_deref() == Some("Generating") {
                        format!("{} ▌", trimmed)
                    } else {
                        trimmed.to_string()
                    };
                    body = body.child(render_rich_inline_text(&display_str, INK_BODY(), false));
                }
            } else if !is_in_flight && msg.thinking_content.is_some() && trimmed.is_empty() {
                body = body.child(
                    div()
                        .text_xs()
                        .text_color(rgb(INK_MUTED()))
                        .child("Model finished reasoning without returning a final answer."),
                );
            }
        }

        // Show failure footer note when failed or interrupted (useful recovery guidance)
        if is_failed {
            if let Some(footer_text) = &msg.footer_note {
                body = body.child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(rgb(STATUS_WARN_INK()))
                        .child(footer_text.clone()),
                );
            }
        }

        // Expandable "Execution details" drawer: collapsed by default in Normal mode for calm readability,
        // expandable on demand at any time or auto-revealed when Debug Mode is enabled.
        if has_diagnostics {
            let toggle_id = msg.id.clone();
            let show_panel = self.expanded_msg_details.contains(&msg.id)
                || (is_debug && !self.expanded_msg_details.contains(&format!("__hide_{}", msg.id)));
            let exec_btn = div()
                .id(("btn-exec-details", m_idx))
                .cursor_pointer()
                .flex()
                .items_center()
                .gap_1()
                .py_0p5()
                .text_xs()
                .font_weight(FontWeight::MEDIUM)
                .text_color(rgb(INK_SUBTLE()))
                .hover(|s| s.text_color(rgb(INK_PRIMARY())))
                .child(if show_panel { "▾ Hide execution details" } else { "▸ Execution details" })
                .on_click(cx.listener(move |this, _, _, cx| {
                    if this.browser_debug_mode {
                        let hide_key = format!("__hide_{}", toggle_id);
                        if !this.expanded_msg_details.remove(&hide_key) {
                            this.expanded_msg_details.insert(hide_key);
                        }
                    } else if !this.expanded_msg_details.remove(&toggle_id) {
                        this.expanded_msg_details.insert(toggle_id.clone());
                    }
                    cx.notify();
                }));
            body = body.child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1p5()
                    .child(div().flex().child(exec_btn))
                    .when(show_panel, |panel| {
                        let mut grid = div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .p_2p5()
                            .rounded_lg()
                            .bg(rgb(BG_SIDEBAR_LEFT()))
                            .border_1()
                            .border_color(rgb(BORDER_SUBTLE()));
                        if let Some(title) = &msg.card_title {
                            grid = grid.child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(div().w(px(110.0)).text_xs().font_weight(FontWeight::SEMIBOLD).text_color(rgb(INK_MUTED())).child("Session"))
                                    .child(div().flex_1().text_xs().text_color(rgb(INK_BODY())).truncate().child(title.clone())),
                            );
                        }
                        if !msg.role_subtitle.trim().is_empty() {
                            grid = grid.child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(div().w(px(110.0)).text_xs().font_weight(FontWeight::SEMIBOLD).text_color(rgb(INK_MUTED())).child("Provider / Model"))
                                    .child(div().flex_1().text_xs().text_color(rgb(INK_BODY())).truncate().child(msg.role_subtitle.clone())),
                            );
                        }
                        for (idx, (k, v)) in msg.items.iter().enumerate() {
                            grid = grid.child(
                                div()
                                    .id(("diag-kv", m_idx * 50 + idx))
                                    .flex()
                                    .items_start()
                                    .gap_2()
                                    .child(div().w(px(110.0)).flex_shrink_0().text_xs().font_weight(FontWeight::SEMIBOLD).text_color(rgb(INK_MUTED())).child(k.clone()))
                                    .child(div().flex_1().min_w(px(0.0)).text_xs().text_color(rgb(INK_BODY())).child(v.clone())),
                            );
                        }
                        if let Some(fn_note) = &msg.footer_note {
                            grid = grid.child(
                                div()
                                    .flex()
                                    .items_start()
                                    .gap_2()
                                    .child(div().w(px(110.0)).flex_shrink_0().text_xs().font_weight(FontWeight::SEMIBOLD).text_color(rgb(INK_MUTED())).child("Diagnostics"))
                                    .child(div().flex_1().min_w(px(0.0)).text_xs().text_color(rgb(INK_SECONDARY())).child(fn_note.clone())),
                            );
                        }
                        panel.child(grid)
                    }),
            );
        }

        body
    }

    pub fn render_messages_stream(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let active_q = if self.search_active {
            self.search_query.trim().to_lowercase()
        } else {
            String::new()
        };

        let visible_messages: Vec<usize> = self
            .messages
            .iter()
            .enumerate()
            .filter(|(_, m)| message_matches(m, &active_q))
            .map(|(i, _)| i)
            .collect();

        let key = format!("{}:{}", self.active_room, active_q);
        if key != self.feed_list_key {
            self.feed_list_state.reset(visible_messages.len());
            self.feed_list_key = key;
            if active_q.is_empty() && !self.follow_latest {
                if let Some((offset, _, _)) = self.room_scroll_positions.get(&self.active_room) {
                    self.feed_list_state.scroll_to(*offset);
                }
            }

        } else if self.feed_list_count != visible_messages.len() {
            let common = self.feed_list_count.min(visible_messages.len());
            self.feed_list_state.splice(common..self.feed_list_count, visible_messages.len()-common);
        }
        self.feed_list_count = visible_messages.len();
        if self.follow_latest && !self.search_active {
            self.last_read_count = self.messages.len();
            self.feed_list_state.scroll_to(ListOffset { item_ix: visible_messages.len(), offset_in_item: px(0.) });
        }
        if let Some(target) = self.pending_scroll_message.take() {
            if let Some(position) = visible_messages.iter().position(|i| self.messages[*i].id == target) {
                self.feed_list_state.scroll_to_reveal_item(position);
            }
        }

        let indices = visible_messages.clone();
        let row_query = active_q.clone();
        let weak = cx.entity().downgrade();
        let scroll_weak = cx.entity().downgrade();
        self.feed_list_state.set_scroll_handler(move |event, _, cx| {
            let _ = scroll_weak.update(cx, |this, cx| {
                // Bottom-aligned lists report is_scrolled even when the final, very tall
                // message is visible but the reader has moved away from its bottom.
                this.follow_latest = !event.is_scrolled;
                if this.follow_latest && !this.search_active { this.pending_latest = false; this.last_read_count = this.messages.len(); }
                cx.notify();
            });
        });
        let stream_content = div()
            .flex_1().min_h(px(0.0))
            .w_full()
            .max_w(px(CONVERSATION_MAX_WIDTH + 60.0))
            .min_w(px(0.0))
            .flex()
            .flex_col()
            .gap_1p5()
            .when(self.room_ids.get(&self.active_room).is_some_and(|id| self.awaiting_approval.values().any(|tool| &tool.room_id == id)), |feed| feed.child(self.render_approvals(cx)))
            .when(visible_messages.is_empty(), |feed| {
                if !active_q.is_empty() {
                    return feed.child(
                        div()
                            .flex()
                            .flex_col()
                            .items_center()
                            .justify_center()
                            .py_12()
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .items_center()
                                    .gap_2()
                                    .px_5()
                                    .py_4()
                                    .rounded_xl()
                                    .border_1()
                                    .border_color(rgb(BORDER_SUBTLE()))
                                    .bg(rgb(BG_CARD_SUBTLE()))
                                    .child(
                                        div()
                                            .text_sm()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(rgb(INK_PRIMARY()))
                                            .child(format!("No matches for \"{}\"", self.search_query.trim())),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(rgb(INK_MUTED()))
                                            .child("Try a different keyword, person, filename, or date."),
                                    )
                                    .child(
                                        div()
                                            .id("btn-clear-empty-search")
                                            .cursor_pointer()
                                            .mt_1()
                                            .px_3()
                                            .py_1()
                                            .rounded_full()
                                            .bg(rgb(BG_SUBTLE()))
                                            .border_1()
                                            .border_color(rgb(BORDER_DEFAULT()))
                                            .hover(|s| s.bg(rgb(BG_HOVER())))
                                            .text_xs()
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(rgb(INK_PRIMARY()))
                                            .child("Clear search")
                                            .on_click(cx.listener(|this, _, window, cx| {
                                                this.search_active = false;
                                                this.search_query.clear();
                                                this.active_input_field = ActiveInputField::ChatMessage;
                                                let fh = this.composer_editor.read(cx).focus_handle.clone();
                                                window.focus(&fh);
                                                cx.notify();
                                            })),
                                    ),
                            ),
                    );
                }

                let custom_desc = self
                    .room_metadata
                    .get(&self.active_room)
                    .map(|m| m.description.trim().to_string())
                    .filter(|d| !d.is_empty());
                let hero_desc = custom_desc.unwrap_or_else(|| {
                    "Bring multiple AI models together, collaborate, and get better results.".to_string()
                });
                let starters = [
                    ("Summarize", "sparkles_cluster", "Summarize our current context and break it into clear, actionable takeaways."),
                    ("Research", "search", "Research this topic thoroughly, verify assumptions, and list key findings and risks."),
                    ("Code Review", "code", "Review this code for bugs, security risks, edge cases, and cleaner structure."),
                    ("Compare Responses", "compare", "Compare multiple approaches side by side and recommend the strongest path."),
                ];

                feed.child(
                    div()
                        .id("empty-room-hero")
                        .flex_1()
                        .min_h(px(0.0))
                        .w_full()
                        .flex()
                        .flex_col()
                        .items_center()
                        .justify_center()
                        .px_6()
                        .py_6()
                        .child(
                            div()
                                .w_full()
                                .max_w(px(720.0))
                                .flex()
                                .flex_col()
                                .items_center()
                                .gap_6()
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .items_center()
                                        .gap_2()
                                        .child(
                                            div()
                                                .text_size(px(28.0))
                                                .line_height(px(34.0))
                                                .font_weight(FontWeight::BOLD)
                                                .text_color(rgb(INK_PRIMARY()))
                                                .text_center()
                                                .child("Your AI team, working together."),
                                        )
                                        .child(
                                            div()
                                                .max_w(px(580.0))
                                                .text_size(px(13.5))
                                                .line_height(rems(1.45))
                                                .text_color(rgb(INK_MUTED()))
                                                .text_center()
                                                .child(hero_desc),
                                        ),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .flex_wrap()
                                        .justify_center()
                                        .gap_2p5()
                                        .children(starters.into_iter().enumerate().map(|(s_idx, (title, icon, prompt))| {
                                            div()
                                                .id(("empty-starter", s_idx))
                                                .cursor_pointer()
                                                .flex()
                                                .items_center()
                                                .gap_2()
                                                .h(px(36.0))
                                                .px_4()
                                                .rounded_full()
                                                .bg(rgba(SIDEBAR_SURFACE_SOFT()))
                                                .border_1()
                                                .border_color(rgba(SIDEBAR_GLASS_RIM()))
                                                .hover(|s| s.bg(rgba(SIDEBAR_SURFACE_HOVER())).border_color(rgb(BORDER_SUBTLE())))
                                                .child(crate::icons::control_icon(icon).size(px(13.5)).text_color(rgb(INK_SECONDARY())))
                                                .child(
                                                    div()
                                                        .text_size(px(12.5))
                                                        .font_weight(FontWeight::MEDIUM)
                                                        .text_color(rgb(INK_PRIMARY()))
                                                        .child(title),
                                                )
                                                .on_click(cx.listener(move |this, _, window, cx| {
                                                    this.apply_starter_prompt(prompt, cx);
                                                    let fh = this.composer_editor.read(cx).focus_handle.clone();
                                                    window.focus(&fh);
                                                }))
                                        })),
                                ),
                        ),
                )
            })
            .when_some(self.shared_files.iter().find(|f| f.is_pinned).cloned(), |feed, pinned| {
                feed.child(
                    div()
                        .id("banner-pinned-brief")
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .px_3()
                        .py_1p5()
                        .mb_1()
                        .rounded_lg()
                        .bg(rgb(BG_SIDEBAR_RIGHT()))
                        .border_1()
                        .border_color(rgb(BORDER_HAIRLINE()))
                        .hover(|s| s.bg(rgb(BG_SUBTLE())))
                        .cursor_pointer()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .flex_1()
                                .min_w(px(0.0))
                                .overflow_hidden()
                                .child(compact_badge("PINNED", STATUS_WARN_BG(), STATUS_WARN_INK(), Some(STATUS_WARN_BORDER())))
                                .child(
                                    div()
                                        .text_xs()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(rgb(INK_PRIMARY()))
                                        .truncate()
                                        .child(pinned.filename.clone()),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(rgb(INK_MUTED()))
                                        .truncate()
                                        .child(pinned.size_or_info.clone()),
                                ),
                        )
                        .child(div().text_xs().text_color(rgb(INK_SUBTLE())).child("›"))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.open_file_viewer_shared(&pinned, cx);
                        })),
                )
            })
            .when(!visible_messages.is_empty(), |feed| {
                feed.child(gpui::list(self.feed_list_state.clone(), move |position, _window, cx| {
                    weak.update(cx, |this, cx| {
                        let Some(&index) = indices.get(position) else { return div().into_any_element(); };
                        let Some(message) = this.messages.get(index).cloned() else { return div().into_any_element(); };
                        let previous = position.checked_sub(1).and_then(|p| indices.get(p)).and_then(|i| this.messages.get(*i)).cloned();
                        let mut row = div().w_full();
                        if this.pending_latest && index == this.last_read_count && row_query.is_empty() {
                            row = row.child(div().py_2().text_xs().text_center().text_color(rgb(ACCENT_INK())).child("New messages"));
                        }
                        let day = message_day(message.created_at_ms);
                        if day.is_some() && previous.as_ref().and_then(|p| message_day(p.created_at_ms)) != day {
                            row = row.child(div().py_3().text_xs().text_center().text_color(rgb(INK_MUTED())).child(day.unwrap()));
                        }
                        let handoff_banner = extract_handoff_banner(previous.as_ref(), &message);
                        if let Some((ref from_agent, ref to_agent, ref handoff_note)) = handoff_banner {
                            if message.sender_type != "SYSTEM" {
                                row = row.child(render_handoff_divider(
                                    index,
                                    from_agent,
                                    to_agent,
                                    handoff_note.as_deref(),
                                ));
                            }
                        } else if let Some(parent) = message.parent_message_id.clone().filter(|p| !p.trim().is_empty()) {
                            let is_adjacent_turn_reply = previous
                                .as_ref()
                                .map(|p| p.id == parent)
                                .unwrap_or(false)
                                && message.reply_to.is_none();
                            if !is_adjacent_turn_reply {
                                let exists = this.messages.iter().any(|m| m.id == parent);
                                let is_self_human = message.sender_type == "HUMAN" && is_self_chat_sender(&this.participants, &message);
                                let label = message.reply_to.as_ref().map(|(name, text)| format!("↩ {name}: {text}")).unwrap_or_else(|| "↩ Reply".into());
                                row = row.child(
                                    div()
                                        .id(("reply-ref", index))
                                        .when(!is_self_human, |d| d.ml(px(34.)))
                                        .when(is_self_human, |d| d.flex().justify_end().pr_1())
                                        .text_xs()
                                        .text_color(rgb(INK_MUTED()))
                                        .truncate()
                                        .cursor_pointer()
                                        .child(if exists { label } else { "↩ Original message unavailable".into() })
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            if let Some(_i) = this.messages.iter().position(|m| m.id == parent) {
                                                this.search_active = false; this.search_query.clear();
                                                this.pending_scroll_message = Some(parent.clone());
                                                this.highlighted_message_id = Some(parent.clone());
                                                this.follow_latest = false; cx.notify();
                                            }
                                        })),
                                );
                            }
                        }
                        row.child(this.render_timeline_row(index, &message, previous.as_ref(), &row_query, cx)).into_any_element()
                    }).unwrap_or_else(|_| div().into_any_element())
                }).flex_1().min_h(px(0.0)).w_full())
            });

        div()
            .id("tandem-feed")
            .flex_1()
            .min_h(px(0.0))
            .flex()
            .flex_col()
            .items_center()
            .px_5()
            .pt_4()
            .pb_3()
            .overflow_hidden()
            .child(stream_content)
            .when(self.pending_latest, |feed| feed.child(
                div().id("jump-latest").px_3().py_1p5().rounded_full().cursor_pointer()
                    .bg(rgb(BG_ELEVATED())).border_1().border_color(rgb(ACCENT_SOFT_BORDER())).shadow_md()
                    .hover(|s| s.bg(rgb(ACCENT_SOFT_BG())))
                    .text_color(rgb(ACCENT_INK())).text_xs().font_weight(FontWeight::SEMIBOLD)
                    .child(if self.messages.len() > self.last_read_count { format!("↓ {} new · Jump to latest", self.messages.len()-self.last_read_count) } else { "↓ Jump to latest".into() })
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.follow_latest = true; this.pending_latest = false; this.last_read_count = this.messages.len();
                        this.feed_list_state.scroll_to_reveal_item(this.feed_list_count.saturating_sub(1)); cx.notify();
                    }))
            ))
    }

    fn render_timeline_row(&mut self, m_idx: usize, msg: &UiMessage, prev_opt: Option<&UiMessage>, active_q: &str, cx: &mut Context<Self>) -> AnyElement {
                let is_human = msg.sender_type == "HUMAN";
                let is_system = msg.sender_type == "SYSTEM";
                let is_failure_state = |m: &UiMessage| {
                    matches!(
                        m.activity_state.as_deref(),
                        Some("Failed" | "Interrupted" | "Cancelled" | "Unsupported" | "RetryRequired")
                    )
                };
                let is_consecutive = prev_opt
                    .map(|prev| {
                        prev.sender == msg.sender
                            && prev.sender_type == msg.sender_type
                            && prev.reply_to == msg.reply_to
                            && !(self.pending_latest && m_idx == self.last_read_count)
                            && prev.parent_message_id == msg.parent_message_id
                            && !is_system
                            && prev.sender_type != "SYSTEM"
                            && !is_failure_state(prev)
                            && !is_failure_state(msg)
                            && active_q.is_empty()
                            && prev.created_at_ms > 0 && msg.created_at_ms > 0
                            && message_day(prev.created_at_ms) == message_day(msg.created_at_ms)
                            && (0..=300_000).contains(&(msg.created_at_ms - prev.created_at_ms))
                    })
                    .unwrap_or(false);

                let is_highlighted = self.highlighted_message_id.as_deref() == Some(msg.id.as_str())
                    || (!active_q.is_empty() && msg.text.to_lowercase().contains(&active_q));

                let grp: SharedString = format!("msg-grp-{}", m_idx).into();
                let is_self_human = is_self_chat_sender(&self.participants, msg);
                let (extras_elem, has_extras) =
                    self.render_message_extras_and_reactions(m_idx, msg, !is_self_human, cx);

                // Centered handoff bridge OR calm hairline system notice in Normal mode
                if is_system && msg.activity_state.as_deref() != Some("Failed") {
                    if let Some((from_agent, to_agent, handoff_note)) = extract_handoff_banner(prev_opt, msg) {
                        return div()
                            .id(("msg-system", m_idx))
                            .group(grp.clone())
                            .relative()
                            .py_1()
                            .child(render_handoff_divider(
                                m_idx,
                                &from_agent,
                                &to_agent,
                                handoff_note.as_deref(),
                            ))
                            .child(
                                div()
                                    .absolute()
                                    .top(px(2.0))
                                    .right_2()
                                    .child(self.render_hover_action_bar(m_idx, msg, false, grp, cx)),
                            )
                            .into_any_element();
                    }
                    let is_debug = self.browser_debug_mode;
                    let details_open = is_debug || self.expanded_msg_details.contains(&msg.id);
                    let sys_toggle = msg.id.clone();
                    return div()
                        .id(("msg-system", m_idx))
                        .group(grp.clone())
                        .relative()
                        .flex()
                        .flex_col()
                        .items_center()
                        .gap_1()
                        .px_2()
                        .py_1p5()
                        .my(px(self.density as f32 * 2.))
                        .child(
                            div()
                                .w_full()
                                .flex()
                                .items_center()
                                .justify_center()
                                .gap_3()
                                .child(div().flex_1().h(px(1.0)).bg(rgb(BORDER_HAIRLINE())))
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap_1p5()
                                        .max_w(px(540.0))
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(rgb(INK_SUBTLE()))
                                                .truncate()
                                                .child(msg.text.clone()),
                                        )
                                        .when(!msg.items.is_empty(), |r| {
                                            r.child(
                                                div()
                                                    .id(("btn-sys-details", m_idx))
                                                    .flex_shrink_0()
                                                    .cursor_pointer()
                                                    .text_xs()
                                                    .text_color(rgb(INK_MUTED()))
                                                    .hover(|s| s.text_color(rgb(INK_SECONDARY())))
                                                    .child(if details_open { "▾ Details" } else { "▸ Details" })
                                                    .on_click(cx.listener(move |this, _, _, cx| {
                                                        if !this.expanded_msg_details.remove(&sys_toggle) {
                                                            this.expanded_msg_details.insert(sys_toggle.clone());
                                                        }
                                                        cx.notify();
                                                    })),
                                            )
                                        }),
                                )
                                .child(div().flex_1().h(px(1.0)).bg(rgb(BORDER_HAIRLINE()))),
                        )
                        .when(details_open && !msg.items.is_empty(), |row| {
                            row.child(
                                div()
                                    .w_full()
                                    .max_w(px(520.0))
                                    .p_2()
                                    .rounded_lg()
                                    .bg(rgb(BG_SIDEBAR_LEFT()))
                                    .border_1()
                                    .border_color(rgb(BORDER_SUBTLE()))
                                    .flex()
                                    .flex_col()
                                    .gap_0p5()
                                    .children(msg.items.iter().enumerate().map(|(ii, (k, v))| {
                                        div()
                                            .id(("sys-kv", m_idx * 20 + ii))
                                            .text_xs()
                                            .text_color(rgb(INK_SECONDARY()))
                                            .child(format!("{}: {}", k, v))
                                    })),
                            )
                        })
                        .child(
                            div()
                                .absolute()
                                .top(px(0.0))
                                .right_2()
                                .child(self.render_hover_action_bar(m_idx, msg, false, grp, cx)),
                        )
                        .into_any_element();
                }

                if is_human {
                    if is_self_human {
                        let cleaned_body = split_leading_mention_prefix(&msg.text, &msg.recipient_labels);
                        let is_compact_inline = !cleaned_body.contains('\n') && cleaned_body.chars().count() <= 72;

                        let mut bubble = div()
                            .id(("usr-pill-bubble", m_idx))
                            .max_w(px(560.0))
                            .px(px(14.0))
                            .py(px(9.0))
                            .rounded_xl()
                            .bg(rgb(CHAT_USER_BUBBLE_BG()))
                            .border_1()
                            .border_color(rgb(BORDER_HAIRLINE()))
                            .tooltip(simple_tooltip(msg.timestamp.clone()));

                        if !msg.recipient_labels.is_empty() && !cleaned_body.trim().is_empty() && is_compact_inline {
                            let mut inline_row = div().flex().flex_wrap().items_center().gap_2();
                            for (r_idx, label) in msg.recipient_labels.iter().enumerate() {
                                let (p_bg, p_bd, p_fg, _) = agent_identity_palette(label, label);
                                inline_row = inline_row.child(
                                    div()
                                        .id(("usr-rec-pill", m_idx * 32 + r_idx))
                                        .px_2()
                                        .py(px(1.5))
                                        .rounded_full()
                                        .bg(rgb(p_bg))
                                        .border_1()
                                        .border_color(rgb(p_bd))
                                        .text_xs()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(rgb(p_fg))
                                        .whitespace_nowrap()
                                        .child(format_mention_pill(label)),
                                );
                            }
                            inline_row = inline_row.child(
                                div()
                                    .min_w(px(0.0))
                                    .child(render_rich_inline_text(&cleaned_body, INK_PRIMARY(), false)),
                            );
                            bubble = bubble.child(inline_row);
                        } else {
                            let mut col = div().flex().flex_col().gap_1p5();
                            if !msg.recipient_labels.is_empty() {
                                let mut pills_row = div().flex().flex_wrap().items_center().gap_1p5();
                                for (r_idx, label) in msg.recipient_labels.iter().enumerate() {
                                    let (p_bg, p_bd, p_fg, _) = agent_identity_palette(label, label);
                                    pills_row = pills_row.child(
                                        div()
                                            .id(("usr-rec-pill", m_idx * 32 + r_idx))
                                            .px_2()
                                            .py(px(1.5))
                                            .rounded_full()
                                            .bg(rgb(p_bg))
                                            .border_1()
                                            .border_color(rgb(p_bd))
                                            .text_xs()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(rgb(p_fg))
                                            .whitespace_nowrap()
                                            .child(format_mention_pill(label)),
                                    );
                                }
                                col = col.child(pills_row);
                            }
                            if !cleaned_body.trim().is_empty() {
                                col = col.child(render_rich_inline_text(&cleaned_body, INK_PRIMARY(), false));
                            }
                            bubble = bubble.child(col);
                        }

                        return div()
                            .id(("msg-human", m_idx))
                            .group(grp.clone())
                            .relative()
                            .w_full()
                            .flex()
                            .flex_col()
                            .items_end()
                            .px_2()
                            .pt(px(if is_consecutive { 4.0 } else { 8.0 }))
                            .pb(px(4.0))
                            .my(px(if is_consecutive { 1.0 } else { self.density as f32 * 3. }))
                            .rounded_xl()
                            .when(is_highlighted, |d| d.bg(rgb(BG_SEARCH_MATCH())))
                            .when_some(msg.reply_to.clone().filter(|_| msg.parent_message_id.as_deref().map(str::trim).unwrap_or("").is_empty()), |col, (rs, rt)| {
                                col.child(
                                    div()
                                        .mb_1()
                                        .pr_2()
                                        .max_w(px(520.0))
                                        .border_r_2()
                                        .border_color(rgb(BORDER_DEFAULT()))
                                        .text_xs()
                                        .text_color(rgb(INK_MUTED()))
                                        .truncate()
                                        .child(format!("↩ {}: {}", rs, rt)),
                                )
                            })
                            .child(bubble)
                            .when(has_extras, |row| {
                                row.child(
                                    div()
                                        .w_full()
                                        .flex()
                                        .justify_end()
                                        .pt_1p5()
                                        .child(extras_elem),
                                )
                            })
                            .child(
                                div()
                                    .absolute()
                                    .top(px(-4.0))
                                    .right_2()
                                    .child(self.render_hover_action_bar(m_idx, msg, false, grp, cx)),
                            )
                            .into_any_element();
                    }

                    // Non-self remote human collaborator remains clearly attributed left-aligned
                    let is_mira = msg.sender == "Mira Chen";
                    let avatar_bg = if is_mira {
                        rgb(STATUS_WARN_BG())
                    } else {
                        rgb(crate::theme::BG_SUBTLE())
                    };
                    let avatar_fg = if is_mira {
                        rgb(STATUS_WARN_INK())
                    } else {
                        rgb(INK_PRIMARY())
                    };
                    let avatar_border = if is_mira {
                        rgb(STATUS_WARN_BORDER())
                    } else {
                        rgb(crate::theme::BORDER_DEFAULT())
                    };
                    let letter = msg.sender.chars().next().unwrap_or('U').to_uppercase().to_string();

                    let mut row = div()
                        .id(("msg-human", m_idx))
                        .group(grp.clone())
                        .relative()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .px_2()
                        .my(px(self.density as f32 * 3.))
                        .rounded_lg()
                        .when(is_highlighted, |d| d.bg(rgb(BG_SEARCH_MATCH())))
                        .hover(|s| s.bg(rgba(CHAT_ROW_HOVER())));

                    if is_consecutive {
                        row = row.py_0p5().child(
                            div()
                                .relative()
                                .w_full()
                                .child(
                                    div()
                                        .absolute()
                                        .left_0()
                                        .top(px(2.0))
                                        .w(px(32.0))
                                        .overflow_hidden()
                                        .opacity(0.0)
                                        .group_hover(grp.clone(), |s| s.opacity(1.0))
                                        .text_size(px(10.0))
                                        .text_color(rgb(INK_SUBTLE()))
                                        .whitespace_nowrap()
                                        .truncate()
                                        .child(short_time_only(&msg.timestamp)),
                                )
                                .child(
                                    div()
                                        .w_full()
                                        .min_w(px(0.0))
                                        .pl(px(34.0))
                                        .when(!msg.text.is_empty(), |b| {
                                            b.child(render_rich_inline_text(&msg.text, INK_BODY(), false))
                                        }),
                                ),
                        );
                    } else {
                        row = row
                            .pt_2()
                            .pb_0p5()
                            .child(
                                div()
                                    .id(("human-hdr", m_idx))
                                    .flex()
                                    .items_center()
                                    .gap(px(10.0))
                                    .min_w(px(0.0))
                                    .tooltip(simple_tooltip(msg.timestamp.clone()))
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .size(px(24.0))
                                            .flex_shrink_0()
                                            .rounded_full()
                                            .bg(avatar_bg)
                                            .border_1()
                                            .border_color(avatar_border)
                                            .text_xs()
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(avatar_fg)
                                            .child(letter),
                                    )
                                    .child(
                                        div()
                                            .text_sm()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(rgb(INK_PRIMARY()))
                                            .child(msg.sender.clone()),
                                    )
                                    .when(!msg.badge.trim().is_empty() && !matches!(msg.badge.as_str(), "HUMAN" | "YOU"), |h| {
                                        h.child(compact_badge(&msg.badge, ACCENT_SOFT_BG(), ACCENT_INK(), None))
                                    }),
                            )
                            .when(!msg.text.is_empty(), |b| {
                                b.child(
                                    div()
                                        .pl(px(34.0))
                                        .when_some(msg.reply_to.clone().filter(|_| msg.parent_message_id.as_deref().map(str::trim).unwrap_or("").is_empty()), |col, (rs, rt)| {
                                            col.child(
                                                div()
                                                    .mb_1()
                                                    .pl_2()
                                                    .border_l_2()
                                                    .border_color(rgb(BORDER_DEFAULT()))
                                                    .text_xs()
                                                    .text_color(rgb(INK_MUTED()))
                                                    .truncate()
                                                    .child(format!("↩ {}: {}", rs, rt)),
                                            )
                                        })
                                        .child(render_rich_inline_text(&msg.text, INK_BODY(), false)),
                                )
                            });
                    }
                    row.when(has_extras, |r| r.child(div().pl(px(34.0)).child(extras_elem)))
                        .child(
                            div()
                                .absolute()
                                .top(px(-8.0))
                                .right_2()
                                .child(self.render_hover_action_bar(m_idx, msg, false, grp, cx)),
                        )
                        .into_any_element()
                } else {
                    // AI Message (open canvas layout matching Reference 1-3 cleanly)
                    let (avatar_icon, avatar_bg, avatar_fg, avatar_border, accent_color, badge_text, badge_bg, badge_fg, subtle_bg) =
                        resolve_ai_card_theme(&msg.sender, &msg.badge, msg.activity_state.as_deref());
                    let is_failed = is_failure_state(msg);
                    let show_subtitle = should_show_role_subtitle(&msg.sender, &msg.badge, &msg.role_subtitle);

                    let mut row = div()
                        .id(("msg-ai", m_idx))
                        .group(grp.clone())
                        .relative()
                        .flex()
                        .flex_col()
                        .gap_0p5()
                        .px_2()
                        .my(px(self.density as f32 * 3.))
                        .rounded_xl()
                        .when(is_highlighted, |d| d.bg(rgb(BG_SEARCH_MATCH())))
                        .hover(|s| s.bg(rgba(CHAT_ROW_HOVER())));

                    if is_consecutive {
                        row = row.py_0p5().child(
                            div()
                                .relative()
                                .w_full()
                                .child(
                                    div()
                                        .absolute()
                                        .left_0()
                                        .top(px(2.0))
                                        .w(px(32.0))
                                        .overflow_hidden()
                                        .opacity(0.0)
                                        .group_hover(grp.clone(), |s| s.opacity(1.0))
                                        .text_size(px(10.0))
                                        .text_color(rgb(INK_SUBTLE()))
                                        .whitespace_nowrap()
                                        .truncate()
                                        .child(short_time_only(&msg.timestamp)),
                                )
                                .child(self.render_ai_card_body(m_idx, msg, accent_color, subtle_bg, grp.clone(), cx)),
                        );
                    } else {
                        row = row
                            .pt_2()
                            .pb_0p5()
                            .child(
                                div()
                                    .id(("ai-hdr", m_idx))
                                    .flex()
                                    .items_center()
                                    .gap(px(10.0))
                                    .min_w(px(0.0))
                                    .tooltip(simple_tooltip(msg.timestamp.clone()))
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .size(px(24.0))
                                            .flex_shrink_0()
                                            .rounded(px(7.0))
                                            .bg(avatar_bg)
                                            .border_1()
                                            .border_color(avatar_border)
                                            .text_xs()
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(avatar_fg)
                                            .child(avatar_icon),
                                    )
                                    .child(
                                        div()
                                            .text_sm()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(rgb(INK_PRIMARY()))
                                            .flex_shrink_0()
                                            .child(msg.sender.clone()),
                                    )
                                    .when(show_subtitle, |hdr| {
                                        hdr.child(
                                            div()
                                                .text_xs()
                                                .text_color(rgb(INK_MUTED()))
                                                .truncate()
                                                .child(msg.role_subtitle.trim().to_string()),
                                        )
                                    })
                                    .child(
                                        div()
                                            .text_size(px(10.5))
                                            .text_color(rgb(INK_SUBTLE()))
                                            .flex_shrink_0()
                                            .child(short_time_only(&msg.timestamp)),
                                    )
                                    .when(is_failed, |hdr| {
                                        hdr.child(compact_badge(
                                            &badge_text,
                                            u32_from_rgba(badge_bg),
                                            u32_from_rgba(badge_fg),
                                            None,
                                        ))
                                    }),
                            )
                            .child(self.render_ai_card_body(m_idx, msg, accent_color, subtle_bg, grp.clone(), cx));
                    }
                    row.when(has_extras, |r| r.child(div().pl(px(34.0)).pt_0p5().child(extras_elem)))
                        .child(
                            div()
                                .absolute()
                                .top(px(-14.0))
                                .right_2()
                                .child(self.render_hover_action_bar(m_idx, msg, false, grp, cx)),
                        )
                        .into_any_element()
                }
    }

    fn render_message_extras_and_reactions(
        &self,
        m_idx: usize,
        msg: &UiMessage,
        show_recipient_badges: bool,
        cx: &mut Context<Self>,
    ) -> (Div, bool) {
        let msg_id = msg.id.clone();
        let self_id = self
            .participants
            .iter()
            .find(|p| crate::persistence::is_self_participant(p))
            .map(|p| p.id.clone())
            .unwrap_or_else(|| "usr-current-operator".into());

        let mut grouped: Vec<(String, usize, Vec<String>, bool)> = Vec::new();
        for r in &msg.reactions {
            let is_mine = r.participant_id == self_id
                || r.participant_id == "usr-current-operator"
                || r.participant_id == "user-anurag";
            if let Some(entry) = grouped.iter_mut().find(|(em, _, _, _)| em == &r.emoji) {
                entry.1 += 1;
                entry.2.push(r.participant_name.clone());
                if is_mine {
                    entry.3 = true;
                }
            } else {
                grouped.push((r.emoji.clone(), 1, vec![r.participant_name.clone()], is_mine));
            }
        }

        let picker_open = self.reaction_picker_msg_id.as_deref() == Some(msg.id.as_str());
        let mut wrap = div().flex().flex_col().gap_1();
        let mut has_any = false;

        let show_meta_badges = (show_recipient_badges && !msg.recipient_labels.is_empty()) || msg.scheduled_delayed;
        if show_meta_badges {
            has_any = true;
            let mut meta_row = div().flex().flex_wrap().items_center().gap_1p5();
            if show_recipient_badges && !msg.recipient_labels.is_empty() {
                meta_row = meta_row.child(compact_badge(
                    &format!("To: {}", msg.recipient_labels.join(", ")),
                    ACCENT_SOFT_BG(),
                    ACCENT_INK(),
                    Some(ACCENT_SOFT_BORDER()),
                ));
            }
            if msg.scheduled_delayed {
                meta_row = meta_row.child(compact_badge(
                    "Delayed schedule",
                    STATUS_WARN_BG(),
                    STATUS_WARN_INK(),
                    Some(STATUS_WARN_BORDER()),
                ));
            }
            wrap = wrap.child(meta_row);
        }

        if !msg.attachments.is_empty() {
            has_any = true;
            let msg_atts_all = msg.attachments.clone();
            wrap = wrap.child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_2()
                    .pt_0p5()
                    .children(msg.attachments.iter().enumerate().map(|(a_idx, att)| {
                        let size_str = crate::attachments::format_bytes(att.byte_size);
                        let path = crate::attachments::resolve_existing_local_path(&att.local_path);
                        let att_open = att.clone();
                        let sibs = msg_atts_all.clone();
                        let kind_label = crate::attachments::classify_media_kind(&att.ext.to_ascii_lowercase(), att.is_image);
                        div()
                            .id(("msg-att-card", m_idx * 100 + a_idx))
                            .cursor_pointer()
                            .flex()
                            .items_center()
                            .gap_2()
                            .p_1p5()
                            .rounded_lg()
                            .bg(rgb(BG_CARD_SUBTLE()))
                            .border_1()
                            .border_color(rgb(BORDER_SUBTLE()))
                            .hover(|s| s.bg(rgb(ACCENT_SOFT_BG())).border_color(rgb(ACCENT_SOFT_BORDER())))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.open_file_viewer_attachment(&att_open, &sibs, cx);
                            }))
                            .child(if att.is_image && path.exists() {
                                gpui::img(path)
                                    .max_w(px(136.0))
                                    .max_h(px(84.0))
                                    .rounded_md()
                                    .into_any_element()
                            } else {
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .w(px(32.0))
                                    .h(px(28.0))
                                    .rounded_md()
                                    .bg(rgb(BG_SUBTLE()))
                                    .text_xs()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(rgb(INK_SECONDARY()))
                                    .child(kind_label)
                                    .into_any_element()
                            })
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .max_w(px(210.0))
                                    .min_w(px(0.0))
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(rgb(INK_PRIMARY()))
                                            .truncate()
                                            .child(att.filename.clone()),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(rgb(INK_MUTED()))
                                            .child(format!("{} · Preview", size_str)),
                                    ),
                            )
                    })),
            );
        }

        // Delivery diagnostics shown only on failure OR when Debug Mode is on (keeping normal chats calm)
        let show_deliveries = !msg.attachment_deliveries.is_empty()
            && (self.browser_debug_mode
                || msg
                    .attachment_deliveries
                    .iter()
                    .any(|d| d.state == "Failed" || d.state == "Unsupported"));
        if show_deliveries {
            has_any = true;
            wrap = wrap.child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_1p5()
                    .children(msg.attachment_deliveries.iter().enumerate().map(|(d_idx, del)| {
                        let (bg_d, bd_d, fg_d, icon_d) = match del.state.as_str() {
                            "AttachmentAccepted" | "Preprocessed" => (rgb(ACCENT_SOFT_BG()), rgb(ACCENT_SOFT_BORDER()), rgb(ACCENT_INK()), "✓"),
                            "Uploading" | "PreparingAttachment" => (rgb(STATUS_INFO_BG()), rgb(STATUS_INFO_BORDER()), rgb(STATUS_INFO_INK()), "⬆"),
                            _ => (rgb(STATUS_DANGER_BG()), rgb(STATUS_DANGER_BORDER()), rgb(STATUS_DANGER_INK()), "⚠"),
                        };
                        div()
                            .id(("msg-att-deliv", m_idx * 100 + d_idx))
                            .tooltip(simple_tooltip(del.detail.clone()))
                            .px_2()
                            .py_0p5()
                            .rounded_md()
                            .bg(bg_d)
                            .border_1()
                            .border_color(bd_d)
                            .text_xs()
                            .text_color(fg_d)
                            .child(format!("{} {}: {}", icon_d, del.filename, del.state))
                    })),
            );
        }

        if let Some(ref rm) = msg.retry_meta {
            let act_str = msg.activity_state.as_deref().unwrap_or("");
            if matches!(act_str, "Interrupted" | "Cancelled" | "Failed" | "Unsupported" | "RetryRequired") {
                has_any = true;
                let mid_retry = msg.id.clone();
                let mid_cont = msg.id.clone();
                let mid_strip = msg.id.clone();
                let mid_vis = msg.id.clone();
                let is_interrupted = matches!(act_str, "Interrupted" | "Cancelled");
                let is_unsupported = act_str == "Unsupported";
                let is_local = rm.target_kind == "LOCAL";
                let has_images = rm.attachments.iter().any(|a| a.is_image);
                wrap = wrap.child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap_1p5()
                        .pt_0p5()
                        .child(
                            div()
                                .id(("btn-msg-retry", m_idx))
                                .cursor_pointer()
                                .px_2p5()
                                .py_1()
                                .rounded_md()
                                .bg(rgb(STATUS_WARN_BG()))
                                .border_1()
                                .border_color(rgb(STATUS_WARN_BORDER()))
                                .hover(|s| s.bg(rgb(crate::theme::STATUS_WARN_BG())))
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(STATUS_WARN_INK()))
                                .child("↻ Retry")
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.retry_or_continue_ai_message(&mid_retry, false, false, false, false, cx);
                                })),
                        )
                        .when(is_interrupted, |r| {
                            r.child(
                                div()
                                    .id(("btn-msg-continue", m_idx))
                                    .cursor_pointer()
                                    .px_2p5()
                                    .py_1()
                                    .rounded_md()
                                    .bg(rgb(ACCENT_SOFT_BG()))
                                    .border_1()
                                    .border_color(rgb(ACCENT_SOFT_BORDER()))
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(ACCENT_INK()))
                                    .child("→ Continue")
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.retry_or_continue_ai_message(&mid_cont, true, false, false, false, cx);
                                    })),
                            )
                        })
                        .when(is_unsupported && !rm.attachments.is_empty(), |r| {
                            r.child(
                                div()
                                    .id(("btn-msg-strip-att", m_idx))
                                    .cursor_pointer()
                                    .px_2()
                                    .py_1()
                                    .rounded_md()
                                    .bg(rgb(BG_SUBTLE()))
                                    .border_1()
                                    .border_color(rgb(BORDER_DEFAULT()))
                                    .text_xs()
                                    .text_color(rgb(INK_SECONDARY()))
                                    .child("Send Text Only")
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.retry_or_continue_ai_message(&mid_strip, false, true, false, false, cx);
                                    })),
                            )
                        })
                        .when(is_unsupported && is_local && has_images, |r| {
                            r.child(
                                div()
                                    .id(("btn-msg-ov-vis", m_idx))
                                    .cursor_pointer()
                                    .px_2()
                                    .py_1()
                                    .rounded_md()
                                    .bg(rgb(STATUS_INFO_BG()))
                                    .border_1()
                                    .border_color(rgb(STATUS_INFO_BORDER()))
                                    .text_xs()
                                    .text_color(rgb(STATUS_INFO_INK()))
                                    .child("Override Vision & Retry")
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.retry_or_continue_ai_message(&mid_vis, false, false, true, false, cx);
                                    })),
                            )
                        }),
                );
            }
        }

        // Reaction Pills Row ONLY when reactions exist (or picker is open for this message)
        if !grouped.is_empty() || picker_open {
            has_any = true;
            let reactions_row = div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap_1()
                .pt_0p5()
                .children(grouped.into_iter().enumerate().map(|(r_idx, (em, count, names, is_mine))| {
                    let mid = msg_id.clone();
                    let emoji_click = em.clone();
                    let who_str = if names.is_empty() {
                        "Reacted".to_string()
                    } else {
                        names.join(", ")
                    };
                    div()
                        .id(("msg-react-pill", m_idx * 100 + r_idx))
                        .tooltip(simple_tooltip(who_str))
                        .flex()
                        .items_center()
                        .gap_1()
                        .px_1p5()
                        .py_0p5()
                        .rounded_full()
                        .cursor_pointer()
                        .bg(if is_mine { rgb(ACCENT_SOFT_BG()) } else { rgb(BG_SUBTLE()) })
                        .border_1()
                        .border_color(if is_mine { rgb(ACCENT_SOFT_BORDER()) } else { rgb(BORDER_SUBTLE()) })
                        .hover(|s| s.bg(rgb(BG_ACTIVE_ROW())))
                        .child(div().text_xs().child(em))
                        .child(
                            div()
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(if is_mine { rgb(ACCENT_INK()) } else { rgb(INK_SECONDARY()) })
                                .child(format!("{}", count)),
                        )
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.toggle_message_reaction(&mid, &emoji_click, cx);
                        }))
                }))
                .child(
                    div()
                        .id(("btn-open-react", m_idx))
                        .tooltip(simple_tooltip("Add reaction"))
                        .flex()
                        .items_center()
                        .justify_center()
                        .px_1p5()
                        .py_0p5()
                        .rounded_full()
                        .cursor_pointer()
                        .bg(if picker_open { rgb(ACCENT_SOFT_BG()) } else { rgb(BG_CANVAS()) })
                        .border_1()
                        .border_color(rgb(BORDER_SUBTLE()))
                        .hover(|s| s.bg(rgb(BG_SUBTLE())))
                        .text_xs()
                        .text_color(rgb(INK_MUTED()))
                        .child("+")
                        .on_click(cx.listener(move |this, ev: &ClickEvent, _, cx| {
                            let should_open = this.should_reopen_after_click(
                                ev,
                                this.reaction_picker_msg_id.as_deref() == Some(msg_id.as_str()),
                                |s| s.reaction_picker_msg_id.as_deref() == Some(msg_id.as_str()),
                            );
                            this.dismiss_all_floating_overlays();
                            if should_open {
                                this.overlay_anchor = ev.position();
                                this.reaction_picker_msg_id = Some(msg_id.clone());
                            }
                            cx.notify();
                        })),
                );
            wrap = wrap.child(reactions_row);
        }

        let reply_count = if msg.id.is_empty() {
            0
        } else {
            self.messages
                .iter()
                .filter(|other| other.parent_message_id.as_deref() == Some(msg.id.as_str()))
                .count()
        };
        if msg.edited_at_ms.is_some() || reply_count > 0 {
            has_any = true;
            let thread_open_id = msg.id.clone();
            let is_thread_active = self.active_thread_root_id.as_deref() == Some(msg.id.as_str())
                && self.room_panel == RoomPanel::Thread
                && (self.visible_right || self.right_overlay_open);
            let footer_meta = div()
                .flex()
                .items_center()
                .gap_2()
                .pt_0p5()
                .when(msg.edited_at_ms.is_some(), |r| {
                    r.child(
                        div()
                            .text_size(px(11.0))
                            .text_color(rgb(INK_SUBTLE()))
                            .child("(edited)"),
                    )
                })
                .when(reply_count > 0, |r| {
                    r.child(
                        div()
                            .id(("btn-open-thread", m_idx))
                            .cursor_pointer()
                            .flex()
                            .items_center()
                            .gap_1()
                            .px_2()
                            .py_0p5()
                            .rounded_full()
                            .bg(if is_thread_active { rgb(ACCENT_SOFT_BG()) } else { rgb(BG_SUBTLE()) })
                            .border_1()
                            .border_color(if is_thread_active { rgb(ACCENT_SOFT_BORDER()) } else { rgb(BORDER_HAIRLINE()) })
                            .hover(|s| s.bg(rgb(ACCENT_SOFT_BG())).border_color(rgb(ACCENT_SOFT_BORDER())))
                            .child(crate::icons::control_icon("thread").size(px(11.0)).text_color(rgb(ACCENT_INK())))
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(rgb(ACCENT_INK()))
                                    .child(if reply_count == 1 {
                                        "1 reply · Thread".to_string()
                                    } else {
                                        format!("{} replies · Thread", reply_count)
                                    }),
                            )
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.open_thread_for_message(&thread_open_id, cx);
                                let fh = this.thread_editor.read(cx).focus_handle.clone();
                                window.focus(&fh);
                            })),
                    )
                });
            wrap = wrap.child(footer_meta);
        }

        (wrap, has_any)
    }
}

/// Identifies whether a HUMAN timeline message belongs to the current local operator.
pub fn is_self_chat_sender(participants: &[UiParticipant], msg: &UiMessage) -> bool {
    if msg.sender_type != "HUMAN" {
        return false;
    }
    if msg.badge.eq_ignore_ascii_case("YOU") {
        return true;
    }
    if let Some(matched) = participants.iter().find(|p| {
        p.display_name.eq_ignore_ascii_case(&msg.sender)
            || p.handle.trim_start_matches('@').eq_ignore_ascii_case(&msg.sender)
    }) {
        return crate::persistence::is_self_participant(matched);
    }
    matches!(msg.sender.as_str(), "Operator" | "You" | "Anurag")
}

/// Returns true when the subtitle adds non-redundant context next to an AI sender header.
pub fn should_show_role_subtitle(sender: &str, badge: &str, role_subtitle: &str) -> bool {
    let sub = role_subtitle.trim();
    !sub.is_empty()
        && !sub.eq_ignore_ascii_case(sender.trim())
        && !sub.eq_ignore_ascii_case(badge.trim())
        && !sub.eq_ignore_ascii_case("AI")
        && !sub.eq_ignore_ascii_case("HUMAN")
}

fn render_handoff_divider(index: usize, from_agent: &str, to_agent: &str, note: Option<&str>) -> Stateful<Div> {
    let (from_icon, from_bg, from_fg, from_bd, _, _, _, _, _) =
        resolve_ai_card_theme(from_agent, "", None);
    let (to_icon, to_bg, to_fg, to_bd, _, _, _, _, _) =
        resolve_ai_card_theme(to_agent, "", None);
    let mut wrap = div()
        .id(("handoff-divider", index))
        .w_full()
        .flex()
        .flex_col()
        .items_center()
        .gap_1()
        .py_2p5()
        .child(
            div()
                .flex()
                .items_center()
                .justify_center()
                .gap_2p5()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_1p5()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_center()
                                .size(px(20.0))
                                .rounded(px(6.0))
                                .bg(from_bg)
                                .border_1()
                                .border_color(from_bd)
                                .text_size(px(11.0))
                                .font_weight(FontWeight::BOLD)
                                .text_color(from_fg)
                                .child(from_icon),
                        )
                        .child(
                            div()
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(INK_PRIMARY()))
                                .child(from_agent.to_string()),
                        ),
                )
                .child(div().w(px(36.0)).h(px(1.5)).rounded_full().bg(rgb(BORDER_DEFAULT())))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_1p5()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_center()
                                .size(px(20.0))
                                .rounded(px(6.0))
                                .bg(to_bg)
                                .border_1()
                                .border_color(to_bd)
                                .text_size(px(11.0))
                                .font_weight(FontWeight::BOLD)
                                .text_color(to_fg)
                                .child(to_icon),
                        )
                        .child(
                            div()
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(INK_PRIMARY()))
                                .child(to_agent.to_string()),
                        ),
                ),
        );
    if let Some(snippet) = note.filter(|s| !s.trim().is_empty()) {
        wrap = wrap.child(
            div()
                .max_w(px(520.0))
                .text_xs()
                .text_color(rgb(INK_MUTED()))
                .truncate()
                .child(format!("Handed off: {}", snippet.trim())),
        );
    }
    wrap
}

fn parse_hhmm_minutes(ts: &str) -> Option<i32> {
    let trimmed = ts.trim();
    let mut parts = trimmed.split_whitespace();
    let hm = parts.next()?;
    let ampm = parts.next();
    let (h_s, m_s) = hm.split_once(':')?;
    let mut h: i32 = h_s.parse().ok()?;
    let m: i32 = m_s.parse().ok()?;
    if let Some(ap) = ampm {
        let up = ap.to_ascii_uppercase();
        if up == "PM" && h < 12 {
            h += 12;
        } else if up == "AM" && h == 12 {
            h = 0;
        }
    }
    Some(h * 60 + m)
}

fn same_message_burst(prev_ts: &str, cur_ts: &str) -> bool {
    if prev_ts == cur_ts {
        return true;
    }
    match (parse_hhmm_minutes(prev_ts), parse_hhmm_minutes(cur_ts)) {
        (Some(p), Some(c)) => {
            let diff = c - p;
            (0..=5).contains(&diff)
        }
        _ => false,
    }
}

fn short_time_only(ts: &str) -> String {
    ts.split_whitespace().next().unwrap_or(ts).to_string()
}

fn u32_from_rgba(c: Rgba) -> u32 {
    let r = (c.r.clamp(0.0, 1.0) * 255.0).round() as u32;
    let g = (c.g.clamp(0.0, 1.0) * 255.0).round() as u32;
    let b = (c.b.clamp(0.0, 1.0) * 255.0).round() as u32;
    (r << 16) | (g << 8) | b
}

fn message_day(ms: i64) -> Option<String> {
    if ms <= 0 { return None; }
    let date = chrono::DateTime::from_timestamp_millis(ms)?.with_timezone(&chrono::Local).date_naive();
    let today = chrono::Local::now().date_naive();
    Some(if date == today { "Today".into() } else if date == today - chrono::Duration::days(1) { "Yesterday".into() } else { date.format("%B %d, %Y").to_string() })
}

/// Shared search predicate keeps the result count and virtualized list consistent.
pub fn message_matches(m: &UiMessage, query: &str) -> bool {
    let q = query.trim().to_lowercase();
    q.is_empty() || m.text.to_lowercase().contains(&q)
        || m.sender.to_lowercase().contains(&q)
        || m.timestamp.to_lowercase().contains(&q)
        || (m.created_at_ms > 0 && (crate::time::format_local_ms(m.created_at_ms).to_lowercase().contains(&q)
            || chrono::DateTime::from_timestamp_millis(m.created_at_ms).map(|d| d.with_timezone(&chrono::Local).format("%Y-%m-%d").to_string().contains(&q)).unwrap_or(false)))
        || m.attachments.iter().any(|a| a.filename.to_lowercase().contains(&q))
        || m.items.iter().any(|(k,v)| k.to_lowercase().contains(&q) || v.to_lowercase().contains(&q))
}
