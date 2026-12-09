use std::path::Path;

use crate::attachments::resolve_existing_local_path;
use crate::capabilities::ModalityKind;
use crate::file_preview::{
    extract_pdf_page_texts, load_text_code_preview, parse_office_document, parse_presentation,
    parse_spreadsheet, render_pdf_page_to_png, sanitize_svg_text, DecodedPreview,
};
use crate::types::ComposerAttachment;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PreparedPayload {
    TextExtract {
        filename: String,
        label: String,
        text: String,
        truncated: bool,
        original_chars: usize,
    },
    ImageBase64 {
        filename: String,
        mime_type: String,
        base64_data: String,
        width: Option<u32>,
        height: Option<u32>,
    },
    Unsupported {
        filename: String,
        reason: String,
    },
}

/// Pure-Rust RFC 4648 base64 encoder (avoids extra Cargo dependency).
pub fn base64_encode(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(((input.len() + 2) / 3) * 4);
    let mut chunks = input.chunks_exact(3);
    for c in &mut chunks {
        let n = ((c[0] as u32) << 16) | ((c[1] as u32) << 8) | (c[2] as u32);
        out.push(TABLE[((n >> 18) & 63) as usize] as char);
        out.push(TABLE[((n >> 12) & 63) as usize] as char);
        out.push(TABLE[((n >> 6) & 63) as usize] as char);
        out.push(TABLE[(n & 63) as usize] as char);
    }
    let rem = chunks.remainder();
    match rem.len() {
        1 => {
            let n = (rem[0] as u32) << 16;
            out.push(TABLE[((n >> 18) & 63) as usize] as char);
            out.push(TABLE[((n >> 12) & 63) as usize] as char);
            out.push('=');
            out.push('=');
        }
        2 => {
            let n = ((rem[0] as u32) << 16) | ((rem[1] as u32) << 8);
            out.push(TABLE[((n >> 18) & 63) as usize] as char);
            out.push(TABLE[((n >> 12) & 63) as usize] as char);
            out.push(TABLE[((n >> 6) & 63) as usize] as char);
            out.push('=');
        }
        _ => {}
    }
    out
}

/// Strips RTF control words cleanly to readable plain text without external dependencies.
pub fn extract_rtf_plain_text(raw: &str) -> String {
    let mut out = String::new();
    let bytes = raw.as_bytes();
    let mut i = 0usize;
    let mut depth = 0i32;
    let mut skip_group_depth: Option<i32> = None;

    while i < bytes.len() {
        let b = bytes[i];
        match b {
            b'{' => {
                depth += 1;
                i += 1;
                // Check for ignorable destinations like \*\fonttbl, \fonttbl, \colortbl, \stylesheet
                let rest = &raw[i..];
                if rest.starts_with("\\*")
                    || rest.starts_with("\\fonttbl")
                    || rest.starts_with("\\colortbl")
                    || rest.starts_with("\\stylesheet")
                    || rest.starts_with("\\info")
                    || rest.starts_with("\\pict")
                    || rest.starts_with("\\object")
                {
                    if skip_group_depth.is_none() {
                        skip_group_depth = Some(depth);
                    }
                }
            }
            b'}' => {
                if skip_group_depth == Some(depth) {
                    skip_group_depth = None;
                }
                depth = (depth - 1).max(0);
                i += 1;
            }
            b'\\' => {
                i += 1;
                if i >= bytes.len() {
                    break;
                }
                let next = bytes[i];
                if next == b'\\' || next == b'{' || next == b'}' {
                    if skip_group_depth.is_none() {
                        out.push(next as char);
                    }
                    i += 1;
                } else if next == b'\'' && i + 2 < bytes.len() {
                    if let Ok(code) = u8::from_str_radix(&raw[i + 1..i + 3], 16) {
                        if skip_group_depth.is_none() && (code >= 0x20 || code == b'\t') {
                            out.push(code as char);
                        }
                    }
                    i += 3;
                } else if next == b'~' {
                    if skip_group_depth.is_none() {
                        out.push(' ');
                    }
                    i += 1;
                } else {
                    let start = i;
                    while i < bytes.len() && bytes[i].is_ascii_alphabetic() {
                        i += 1;
                    }
                    let word = &raw[start..i];
                    if i < bytes.len() && (bytes[i] == b'-' || bytes[i].is_ascii_digit()) {
                        if bytes[i] == b'-' {
                            i += 1;
                        }
                        while i < bytes.len() && bytes[i].is_ascii_digit() {
                            i += 1;
                        }
                    }
                    if i < bytes.len() && bytes[i] == b' ' {
                        i += 1;
                    }
                    if skip_group_depth.is_none() && (word == "par" || word == "line") {
                        out.push('\n');
                    } else if skip_group_depth.is_none() && word == "tab" {
                        out.push('\t');
                    }
                }
            }
            b'\r' | b'\n' => {
                i += 1;
            }
            _ => {
                if skip_group_depth.is_none() {
                    // Advance by valid UTF-8 char
                    if let Some(ch) = raw[i..].chars().next() {
                        out.push(ch);
                        i += ch.len_utf8();
                    } else {
                        i += 1;
                    }
                } else {
                    i += 1;
                }
            }
        }
    }
    out.lines()
        .map(str::trim_end)
        .collect::<Vec<_>>()
        .join("\n")
        .trim()
        .to_string()
}

pub fn encode_image_for_vision_api(path: &Path, ext_lower: &str) -> Result<(String, String, Option<u32>, Option<u32>), String> {
    let raw_bytes = std::fs::read(path).map_err(|e| format!("Failed reading image file: {}", e))?;
    if raw_bytes.is_empty() {
        return Err("Image file is empty".into());
    }

    if ext_lower == "svg" {
        let txt = sanitize_svg_text(&String::from_utf8_lossy(&raw_bytes));
        return Ok(("image/svg+xml".into(), base64_encode(txt.as_bytes()), None, None));
    }

    if let Ok(dyn_img) = image::load_from_memory(&raw_bytes) {
        let orig_w = dyn_img.width();
        let orig_h = dyn_img.height();
        let max_dim = 1920u32;
        let needs_resize = orig_w > max_dim || orig_h > max_dim;
        let standard_web = matches!(ext_lower, "png" | "jpg" | "jpeg" | "webp" | "gif")
            && raw_bytes.len() <= 8 * 1024 * 1024
            && !needs_resize;

        if standard_web {
            let mime = match ext_lower {
                "png" => "image/png",
                "webp" => "image/webp",
                "gif" => "image/gif",
                _ => "image/jpeg",
            };
            return Ok((mime.into(), base64_encode(&raw_bytes), Some(orig_w), Some(orig_h)));
        }

        // Downscale or convert BMP/TIFF/oversized image to clean PNG/JPEG for universal local VLM compatibility
        let processed = if needs_resize {
            dyn_img.resize(max_dim, max_dim, image::imageops::FilterType::Triangle)
        } else {
            dyn_img
        };
        let (pw, ph) = (processed.width(), processed.height());
        let mut cursor = std::io::Cursor::new(Vec::new());
        processed
            .write_to(&mut cursor, image::ImageFormat::Png)
            .map_err(|e| format!("Failed re-encoding image as PNG: {}", e))?;
        return Ok(("image/png".into(), base64_encode(&cursor.into_inner()), Some(pw), Some(ph)));
    }

    // Fallback for formats not decoded by `image` crate (e.g. HEIC/AVIF)
    let mime = match ext_lower {
        "heic" => "image/heic",
        "heif" => "image/heif",
        "avif" => "image/avif",
        "webp" => "image/webp",
        "png" => "image/png",
        _ => "image/jpeg",
    };
    Ok((mime.into(), base64_encode(&raw_bytes), None, None))
}

pub fn truncate_utf8_chars(text: &str, max_chars: usize) -> (String, bool, usize) {
    let total = text.chars().count();
    if total <= max_chars || max_chars == 0 {
        return (text.to_string(), false, total);
    }
    let slice: String = text.chars().take(max_chars).collect();
    (
        format!(
            "{}\n\n[... truncated to fit model context budget: {} of {} chars shown ...]",
            slice, max_chars, total
        ),
        true,
        total,
    )
}

pub fn prepare_attachment_for_model(
    att: &ComposerAttachment,
    vision_supported: bool,
    audio_supported: bool,
    video_supported: bool,
    max_text_chars: usize,
) -> Vec<PreparedPayload> {
    let path = resolve_existing_local_path(&att.local_path);
    if !path.is_file() {
        return vec![PreparedPayload::Unsupported {
            filename: att.filename.clone(),
            reason: format!("Managed attachment file is missing at '{}'", path.display()),
        }];
    }

    let ext = att.ext.trim().to_ascii_lowercase();
    let modality = ModalityKind::from_attachment(att);

    match modality {
        ModalityKind::Image => {
            if !vision_supported {
                return vec![PreparedPayload::Unsupported {
                    filename: att.filename.clone(),
                    reason: "Target model does not support vision/image inputs.".into(),
                }];
            }
            match encode_image_for_vision_api(&path, &ext) {
                Ok((mime_type, b64, w, h)) => vec![PreparedPayload::ImageBase64 {
                    filename: att.filename.clone(),
                    mime_type,
                    base64_data: b64,
                    width: w,
                    height: h,
                }],
                Err(e) => vec![PreparedPayload::Unsupported {
                    filename: att.filename.clone(),
                    reason: e,
                }],
            }
        }
        ModalityKind::Pdf => {
            let pages = extract_pdf_page_texts(&path);
            let combined: String = pages
                .iter()
                .enumerate()
                .filter(|(_, t)| !t.trim().is_empty())
                .map(|(i, t)| format!("--- Page {} ---\n{}", i + 1, t.trim()))
                .collect::<Vec<_>>()
                .join("\n\n");
            if !combined.trim().is_empty() {
                let (txt, trunc, total) = truncate_utf8_chars(&combined, max_text_chars);
                return vec![PreparedPayload::TextExtract {
                    filename: att.filename.clone(),
                    label: format!("PDF Extracted Text ({} page(s))", pages.len()),
                    text: txt,
                    truncated: trunc,
                    original_chars: total,
                }];
            }
            // Scanned/image-only PDF: render page 1..=2 if model supports vision!
            if vision_supported {
                let mut imgs = Vec::new();
                for page_idx in 0..3 {
                    if let Ok((png_bytes, w, h)) = render_pdf_page_to_png(&path, page_idx, 1.5) {
                        imgs.push(PreparedPayload::ImageBase64 {
                            filename: format!("{} (page {})", att.filename, page_idx + 1),
                            mime_type: "image/png".into(),
                            base64_data: base64_encode(&png_bytes),
                            width: Some(w),
                            height: Some(h),
                        });
                    } else {
                        break;
                    }
                }
                if !imgs.is_empty() {
                    return imgs;
                }
            }
            vec![PreparedPayload::Unsupported {
                filename: att.filename.clone(),
                reason: "PDF has no extractable embedded text (likely scanned image) and model lacks vision capability.".into(),
            }]
        }
        ModalityKind::Document => {
            if ext == "rtf" {
                match std::fs::read(&path) {
                    Ok(bytes) => {
                        let plain = extract_rtf_plain_text(&String::from_utf8_lossy(&bytes));
                        let (txt, trunc, total) = truncate_utf8_chars(&plain, max_text_chars);
                        return vec![PreparedPayload::TextExtract {
                            filename: att.filename.clone(),
                            label: "RTF Document".into(),
                            text: txt,
                            truncated: trunc,
                            original_chars: total,
                        }];
                    }
                    Err(e) => {
                        return vec![PreparedPayload::Unsupported {
                            filename: att.filename.clone(),
                            reason: format!("Failed reading RTF file: {}", e),
                        }];
                    }
                }
            }
            if matches!(ext.as_str(), "txt" | "md" | "markdown") {
                match load_text_code_preview(&path, &ext) {
                    Ok(DecodedPreview::TextCode { raw_text, .. }) => {
                        let (txt, trunc, total) = truncate_utf8_chars(&raw_text, max_text_chars);
                        return vec![PreparedPayload::TextExtract {
                            filename: att.filename.clone(),
                            label: format!("{} Document", ext.to_uppercase()),
                            text: txt,
                            truncated: trunc,
                            original_chars: total,
                        }];
                    }
                    _ => {}
                }
            }
            match parse_office_document(&path, &ext) {
                Ok(blocks) => {
                    let mut rendered = String::new();
                    for b in blocks {
                        match b.kind {
                            "heading" => {
                                rendered.push_str(&format!("\n## {}\n", b.text));
                            }
                            "table" => {
                                for row in b.rows {
                                    rendered.push_str(&format!("| {} |\n", row.join(" | ")));
                                }
                            }
                            _ => {
                                rendered.push_str(&b.text);
                                rendered.push('\n');
                            }
                        }
                    }
                    let (txt, trunc, total) = truncate_utf8_chars(rendered.trim(), max_text_chars);
                    vec![PreparedPayload::TextExtract {
                        filename: att.filename.clone(),
                        label: format!("{} Document", ext.to_uppercase()),
                        text: txt,
                        truncated: trunc,
                        original_chars: total,
                    }]
                }
                Err(e) => vec![PreparedPayload::Unsupported {
                    filename: att.filename.clone(),
                    reason: e,
                }],
            }
        }
        ModalityKind::Spreadsheet => match parse_spreadsheet(&path, &ext) {
            Ok(sheets) => {
                let mut rendered = String::new();
                for s in sheets {
                    rendered.push_str(&format!("### Sheet: {}\n", s.name));
                    for row in s.rows.iter().take(250) {
                        rendered.push_str(&row.join(" | "));
                        rendered.push('\n');
                    }
                    if s.rows.len() > 250 {
                        rendered.push_str(&format!("... ({} total rows)\n", s.rows.len()));
                    }
                }
                let (txt, trunc, total) = truncate_utf8_chars(rendered.trim(), max_text_chars);
                vec![PreparedPayload::TextExtract {
                    filename: att.filename.clone(),
                    label: format!("{} Spreadsheet", ext.to_uppercase()),
                    text: txt,
                    truncated: trunc,
                    original_chars: total,
                }]
            }
            Err(e) => vec![PreparedPayload::Unsupported {
                filename: att.filename.clone(),
                reason: e,
            }],
        },
        ModalityKind::Presentation => match parse_presentation(&path, &ext) {
            Ok(slides) => {
                let mut rendered = String::new();
                for s in slides {
                    rendered.push_str(&format!("### Slide {}: {}\n", s.number, s.title));
                    for b in s.bullets {
                        rendered.push_str(&format!("- {}\n", b));
                    }
                    if !s.notes.trim().is_empty() {
                        rendered.push_str(&format!("Notes: {}\n", s.notes.trim()));
                    }
                }
                let (txt, trunc, total) = truncate_utf8_chars(rendered.trim(), max_text_chars);
                vec![PreparedPayload::TextExtract {
                    filename: att.filename.clone(),
                    label: format!("{} Presentation", ext.to_uppercase()),
                    text: txt,
                    truncated: trunc,
                    original_chars: total,
                }]
            }
            Err(e) => vec![PreparedPayload::Unsupported {
                filename: att.filename.clone(),
                reason: e,
            }],
        },
        ModalityKind::Code | ModalityKind::Text => match load_text_code_preview(&path, &ext) {
            Ok(DecodedPreview::TextCode { language, raw_text, .. }) => {
                let (txt, trunc, total) = truncate_utf8_chars(&raw_text, max_text_chars);
                vec![PreparedPayload::TextExtract {
                    filename: att.filename.clone(),
                    label: format!("{} Source/Text", language),
                    text: txt,
                    truncated: trunc,
                    original_chars: total,
                }]
            }
            _ => match std::fs::read(&path) {
                Ok(bytes) => {
                    let s = String::from_utf8_lossy(&bytes).into_owned();
                    let (txt, trunc, total) = truncate_utf8_chars(&s, max_text_chars);
                    vec![PreparedPayload::TextExtract {
                        filename: att.filename.clone(),
                        label: ext.to_uppercase(),
                        text: txt,
                        truncated: trunc,
                        original_chars: total,
                    }]
                }
                Err(e) => vec![PreparedPayload::Unsupported {
                    filename: att.filename.clone(),
                    reason: format!("Failed reading text file: {}", e),
                }],
            },
        },
        ModalityKind::Archive => match crate::file_preview::list_zip_entries(&path) {
            Ok(entries) => {
                let summary = entries
                    .iter()
                    .take(150)
                    .map(|e| format!("{} ({} bytes)", e.name, e.uncompressed_size))
                    .collect::<Vec<_>>()
                    .join("\n");
                let (txt, trunc, total) = truncate_utf8_chars(&summary, max_text_chars);
                vec![PreparedPayload::TextExtract {
                    filename: att.filename.clone(),
                    label: "ZIP Archive Manifest".into(),
                    text: txt,
                    truncated: trunc,
                    original_chars: total,
                }]
            }
            Err(e) => vec![PreparedPayload::Unsupported {
                filename: att.filename.clone(),
                reason: e,
            }],
        },
        ModalityKind::Audio => {
            if audio_supported {
                vec![PreparedPayload::Unsupported {
                    filename: att.filename.clone(),
                    reason: "Audio model endpoint binary streaming is not yet enabled; upload via Gemini Web or attach a transcript.".into(),
                }]
            } else {
                vec![PreparedPayload::Unsupported {
                    filename: att.filename.clone(),
                    reason: "Model lacks native audio understanding and no local transcription engine is enabled.".into(),
                }]
            }
        }
        ModalityKind::Video => {
            if video_supported {
                vec![PreparedPayload::Unsupported {
                    filename: att.filename.clone(),
                    reason: "Local video frame binary streaming is not yet enabled; use Gemini Web upload for video understanding.".into(),
                }]
            } else {
                vec![PreparedPayload::Unsupported {
                    filename: att.filename.clone(),
                    reason: "Model does not support video inputs.".into(),
                }]
            }
        }
        ModalityKind::Other => vec![PreparedPayload::Unsupported {
            filename: att.filename.clone(),
            reason: format!("Unsupported attachment category for '.{}'.", ext),
        }],
    }
}
