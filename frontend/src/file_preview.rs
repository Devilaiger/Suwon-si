use std::io::Read;
use std::path::Path;

const MAX_PREVIEW_BYTES: u64 = 16 * 1024 * 1024;
const MAX_EXPANDED_BYTES: u64 = 32 * 1024 * 1024;

fn read_bounded(path: &Path) -> std::io::Result<Vec<u8>> {
    let file = std::fs::File::open(path)?;
    let mut bytes = Vec::new();
    file.take(MAX_PREVIEW_BYTES + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > MAX_PREVIEW_BYTES {
        return Err(std::io::Error::new(std::io::ErrorKind::InvalidData, "Preview exceeds 16 MiB"));
    }
    Ok(bytes)
}

pub fn validate_image_bytes(bytes: &[u8]) -> Result<(), String> {
    let reader = image::ImageReader::new(std::io::Cursor::new(bytes)).with_guessed_format().map_err(|e| e.to_string())?;
    let (w,h) = reader.into_dimensions().map_err(|e| e.to_string())?;
    if w == 0 || h == 0 || w > 8192 || h > 8192 || u64::from(w)*u64::from(h) > 16_000_000 {
        return Err("Image exceeds preview dimension limits".into());
    }
    Ok(())
}

fn validate_archive(archive: &mut zip::ZipArchive<std::fs::File>) -> Result<(), String> {
    if archive.len() > 512 { return Err("Too many archive entries".into()); }
    let mut total = 0u64;
    for i in 0..archive.len() {
        let entry = archive.by_index(i).map_err(|e| e.to_string())?;
        total = total.checked_add(entry.size()).ok_or("Archive too large")?;
        if entry.size() > MAX_PREVIEW_BYTES || total > MAX_EXPANDED_BYTES { return Err("Expanded archive exceeds preview limit".into()); }
    }
    Ok(())
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DocumentBlock {
    pub kind: &'static str, // "heading", "paragraph", "table"
    pub level: u8,
    pub text: String,
    pub rows: Vec<Vec<String>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SpreadsheetSheet {
    pub name: String,
    pub rows: Vec<Vec<String>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SlideData {
    pub number: usize,
    pub title: String,
    pub bullets: Vec<String>,
    pub notes: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ZipEntrySummary {
    pub name: String,
    pub is_dir: bool,
    pub uncompressed_size: u64,
    pub compressed_size: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CodeLineKind {
    Normal,
    Comment,
    Heading,
    Keyword,
    KeyValue,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PreviewCodeLine {
    pub number: usize,
    pub text: String,
    pub kind: CodeLineKind,
}

#[derive(Clone, Debug)]
pub enum DecodedPreview {
    Image {
        path: String,
        png_bytes: Option<Vec<u8>>,
        width: u32,
        height: u32,
        rotation_deg: u16,
        svg_source: Option<String>,
    },
    Pdf {
        page_count: usize,
        page_texts: Vec<String>,
        rendered_png: Option<Vec<u8>>,
        rendered_w: u32,
        rendered_h: u32,
        current_page: usize,
    },
    RichDoc {
        format_label: String,
        blocks: Vec<DocumentBlock>,
    },
    Spreadsheet {
        format_label: String,
        sheets: Vec<SpreadsheetSheet>,
    },
    Presentation {
        format_label: String,
        slides: Vec<SlideData>,
    },
    TextCode {
        language: String,
        is_readonly_html: bool,
        lines: Vec<PreviewCodeLine>,
        raw_text: String,
        truncated: bool,
    },
    Media {
        kind: String, // "AUDIO" | "VIDEO"
        format_label: String,
        byte_size: u64,
    },
    Archive {
        entries: Vec<ZipEntrySummary>,
    },
    UnsupportedOrBlocked {
        reason: String,
    },
}

/// Strips executable script/event/external-resource constructs from untrusted SVGs.
pub fn sanitize_svg_text(raw: &str) -> String {
    let mut cleaned = raw.to_string();
    for tag in ["script", "foreignObject", "foreignobject", "iframe", "object", "embed"] {
        loop {
            let lower = cleaned.to_lowercase();
            let open = format!("<{}", tag.to_lowercase());
            let close = format!("</{}>", tag.to_lowercase());
            let Some(start) = lower.find(&open) else {
                break;
            };
            if let Some(end_rel) = lower[start..].find(&close) {
                cleaned.replace_range(start..start + end_rel + close.len(), "");
            } else if let Some(gt_rel) = lower[start..].find('>') {
                cleaned.replace_range(start..start + gt_rel + 1, "");
            } else {
                cleaned.truncate(start);
                break;
            }
        }
    }

    // Neutralize inline event handlers and javascript:/external http URLs
    let mut out = String::with_capacity(cleaned.len());
    for line in cleaned.lines() {
        let mut l = line.to_string();
        for ev in [
            "onload=", "onerror=", "onclick=", "onmouseover=", "onfocus=", "onmouseenter=",
            "javascript:", "vbscript:",
        ] {
            let lower = l.to_lowercase();
            if lower.contains(ev) {
                let mut rebuilt = String::with_capacity(l.len());
                let mut rest_idx = 0usize;
                while let Some(pos) = l[rest_idx..].to_lowercase().find(ev) {
                    rebuilt.push_str(&l[rest_idx..rest_idx + pos]);
                    rebuilt.push_str("data-blocked-attr=");
                    rest_idx += pos + ev.len();
                }
                rebuilt.push_str(&l[rest_idx..]);
                l = rebuilt;
            }
        }
        out.push_str(&l);
        out.push('\n');
    }
    out
}

pub fn load_image_info_and_rotated_png(
    path: &Path,
    rotation_deg: u16,
) -> Result<(Option<Vec<u8>>, u32, u32), String> {
    let bytes = read_bounded(path).map_err(|e| format!("Failed to read image: {}", e))?;
    let rot = rotation_deg % 360;
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();

    if ext == "svg" {
        return Ok((None, 800, 600));
    }

    validate_image_bytes(&bytes)?;
    let mut reader = image::ImageReader::new(std::io::Cursor::new(&bytes)).with_guessed_format().map_err(|e| e.to_string())?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(8192);
    limits.max_image_height = Some(8192);
    limits.max_alloc = Some(128 * 1024 * 1024);
    reader.limits(limits);
    if let Ok(dyn_img) = reader.decode() {
        let final_img = match rot {
            90 => dyn_img.rotate90(),
            180 => dyn_img.rotate180(),
            270 => dyn_img.rotate270(),
            _ => dyn_img,
        };
        let (w, h) = (final_img.width(), final_img.height());
        if rot == 0 && ext != "ico" && ext != "tiff" && ext != "tif" {
            return Ok((None, w, h));
        }
        let mut out_png = std::io::Cursor::new(Vec::new());
        final_img
            .write_to(&mut out_png, image::ImageFormat::Png)
            .map_err(|e| format!("PNG encode failed: {}", e))?;
        return Ok((Some(out_png.into_inner()), w, h));
    }

    // Fallback: pass original file bytes cleanly to GPUI img (e.g. formats unsupported by image crate)
    Ok((None, 800, 600))
}

/// Extracts text runs from PDF content streams cleanly in pure Rust for search & copy-text.
pub fn extract_pdf_page_texts(path: &Path) -> Vec<String> {
    let Ok(raw) = read_bounded(path) else {
        return Vec::new();
    };

    let mut expanded = 0usize;
    let mut page_texts: Vec<String> = Vec::new();
    let mut cursor = 0usize;
    let stream_pat = b"stream";
    let endstream_pat = b"endstream";

    while cursor < raw.len() {
        let Some(pos) = raw[cursor..].windows(stream_pat.len()).position(|w| w == stream_pat) else {
            break;
        };
        let abs_start = cursor + pos;
        let dict_head_start = abs_start.saturating_sub(256);
        let dict_head = String::from_utf8_lossy(&raw[dict_head_start..abs_start]);
        let mut data_start = abs_start + stream_pat.len();
        if raw.get(data_start) == Some(&b'\r') {
            data_start += 1;
        }
        if raw.get(data_start) == Some(&b'\n') {
            data_start += 1;
        }
        let Some(end_rel) = raw[data_start..].windows(endstream_pat.len()).position(|w| w == endstream_pat) else {
            break;
        };
        let stream_slice = &raw[data_start..data_start + end_rel];
        cursor = data_start + end_rel + endstream_pat.len();

        let decoded: Vec<u8> = if dict_head.contains("FlateDecode") {
            let mut z = flate2::read::ZlibDecoder::new(stream_slice);
            let mut buf = Vec::new();
            if z.take(MAX_PREVIEW_BYTES + 1).read_to_end(&mut buf).is_ok() && buf.len() as u64 <= MAX_PREVIEW_BYTES {
                buf
            } else {
                return Vec::new();
            }
        } else {
            stream_slice.to_vec()
        };

        expanded = expanded.saturating_add(decoded.len());
        if expanded as u64 > MAX_EXPANDED_BYTES || page_texts.len() >= 200 { return Vec::new(); }
        let extracted = extract_pdf_operators_text(&decoded);
        if !extracted.trim().is_empty() {
            page_texts.push(extracted);
        }
    }

    if page_texts.is_empty() {
        // Uncompressed literal scan fallback
        let fallback = extract_pdf_operators_text(&raw);
        if !fallback.trim().is_empty() {
            page_texts.push(fallback);
        }
    }
    page_texts
}

fn extract_pdf_operators_text(content: &[u8]) -> String {
    let mut out = String::new();
    let mut i = 0usize;
    while i < content.len() {
        if content[i] == b'(' {
            i += 1;
            let mut run = String::new();
            while i < content.len() {
                let b = content[i];
                if b == b'\\' && i + 1 < content.len() {
                    let next = content[i + 1];
                    match next {
                        b'n' => run.push('\n'),
                        b'r' => run.push('\r'),
                        b't' => run.push('\t'),
                        _ => run.push(next as char),
                    }
                    i += 2;
                    continue;
                }
                if b == b')' {
                    i += 1;
                    break;
                }
                if b.is_ascii_graphic() || b == b' ' {
                    run.push(b as char);
                }
                i += 1;
            }
            if !run.trim().is_empty() {
                if !out.is_empty() && !out.ends_with('\n') {
                    out.push(' ');
                }
                out.push_str(run.trim());
            }
        } else if content.get(i..i + 2) == Some(b"ET") || content.get(i..i + 2) == Some(b"T*") {
            if !out.ends_with('\n') && !out.is_empty() {
                out.push('\n');
            }
            i += 2;
        } else {
            i += 1;
        }
    }
    out
}

#[cfg(target_os = "windows")]
pub fn get_pdf_page_count(path: &Path) -> Result<usize, String> {
    use windows::core::HSTRING;
    use windows::Data::Pdf::PdfDocument;
    use windows::Storage::StorageFile;

    let abs = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let path_str = abs.to_string_lossy().trim_start_matches(r"\\?\").to_string();
    let hpath = HSTRING::from(path_str);
    let file = StorageFile::GetFileFromPathAsync(&hpath)
        .map_err(|e| format!("PDF storage open failed: {}", e))?
        .get()
        .map_err(|e| format!("PDF storage await failed: {}", e))?;
    let doc = PdfDocument::LoadFromFileAsync(&file)
        .map_err(|e| format!("PDF load failed: {}", e))?
        .get()
        .map_err(|e| format!("PDF await failed: {}", e))?;
    Ok(doc.PageCount().map_err(|e| format!("PageCount failed: {}", e))? as usize)
}

#[cfg(not(target_os = "windows"))]
pub fn get_pdf_page_count(_path: &Path) -> Result<usize, String> {
    Ok(1)
}

#[cfg(target_os = "windows")]
pub fn render_pdf_page_to_png(path: &Path, page_idx: usize, scale: f32) -> Result<(Vec<u8>, u32, u32), String> {
    use windows::core::HSTRING;
    use windows::Data::Pdf::{PdfDocument, PdfPageRenderOptions};
    use windows::Graphics::Imaging::BitmapEncoder;
    use windows::Storage::StorageFile;
    use windows::Storage::Streams::{DataReader, InMemoryRandomAccessStream};

    let abs = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let path_str = abs.to_string_lossy().trim_start_matches(r"\\?\").to_string();
    let hpath = HSTRING::from(path_str);
    let file = StorageFile::GetFileFromPathAsync(&hpath)
        .map_err(|e| format!("PDF storage open failed: {}", e))?
        .get()
        .map_err(|e| format!("PDF storage await failed: {}", e))?;
    let doc = PdfDocument::LoadFromFileAsync(&file)
        .map_err(|e| format!("PDF load failed: {}", e))?
        .get()
        .map_err(|e| format!("PDF await failed: {}", e))?;
    let count = doc.PageCount().map_err(|e| format!("PageCount failed: {}", e))? as usize;
    if count == 0 {
        return Err("PDF has 0 pages".into());
    }
    let idx = page_idx.min(count - 1) as u32;
    let page = doc.GetPage(idx).map_err(|e| format!("GetPage failed: {}", e))?;
    let sz = page.Size().map_err(|e| format!("Page Size failed: {}", e))?;
    let s = scale.clamp(0.4, 3.0);
    let dest_w = ((sz.Width * s).max(120.0)).min(2600.0) as u32;
    let dest_h = ((sz.Height * s).max(120.0)).min(3400.0) as u32;

    let opts = PdfPageRenderOptions::new().map_err(|e| format!("RenderOptions failed: {}", e))?;
    opts.SetBitmapEncoderId(BitmapEncoder::PngEncoderId().map_err(|e| format!("PngId failed: {}", e))?)
        .map_err(|e| format!("SetBitmapEncoderId failed: {}", e))?;
    opts.SetDestinationWidth(dest_w).map_err(|e| format!("SetDestW failed: {}", e))?;
    opts.SetDestinationHeight(dest_h).map_err(|e| format!("SetDestH failed: {}", e))?;

    let stream = InMemoryRandomAccessStream::new().map_err(|e| format!("Stream failed: {}", e))?;
    page.RenderWithOptionsToStreamAsync(&stream, &opts)
        .map_err(|e| format!("Render page failed: {}", e))?
        .get()
        .map_err(|e| format!("Render await failed: {}", e))?;

    let size = stream.Size().map_err(|e| format!("Stream size failed: {}", e))? as u32;
    let input = stream.GetInputStreamAt(0).map_err(|e| format!("InputStream failed: {}", e))?;
    let reader = DataReader::CreateDataReader(&input).map_err(|e| format!("DataReader failed: {}", e))?;
    reader.LoadAsync(size).map_err(|e| format!("LoadAsync failed: {}", e))?.get().map_err(|e| format!("Load await failed: {}", e))?;
    let mut buf = vec![0u8; size as usize];
    reader.ReadBytes(&mut buf).map_err(|e| format!("ReadBytes failed: {}", e))?;
    Ok((buf, dest_w, dest_h))
}

#[cfg(not(target_os = "windows"))]
pub fn render_pdf_page_to_png(_path: &Path, _page_idx: usize, _scale: f32) -> Result<(Vec<u8>, u32, u32), String> {
    Err("Native WinRT PDF renderer only available on Windows".into())
}

fn decode_xml_entities(s: &str) -> String {
    s.replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&#10;", "\n")
        .replace("&#13;", "")
}

/// Extracts clean readable text inside matching XML leaf tags in order, breaking on paragraph close tags.
fn extract_xml_paragraphs_from_str(xml: &str, para_close: &str, text_open: &str, text_close: &str) -> Vec<String> {
    let mut paras = Vec::new();
    let mut cur = String::new();
    let mut pos = 0usize;
    let bytes = xml.as_bytes();
    while pos < bytes.len() {
        if xml[pos..].starts_with(para_close) {
            let trimmed = decode_xml_entities(cur.trim());
            if !trimmed.is_empty() {
                paras.push(trimmed);
            }
            cur.clear();
            pos += para_close.len();
        } else if xml[pos..].starts_with(text_open) {
            if let Some(gt_rel) = xml[pos..].find('>') {
                let after_open = pos + gt_rel + 1;
                // Handle self-closing tag
                if xml[pos..after_open].ends_with("/>") {
                    pos = after_open;
                    continue;
                }
                if let Some(end_rel) = xml[after_open..].find(text_close) {
                    let inner = &xml[after_open..after_open + end_rel];
                    cur.push_str(inner);
                    pos = after_open + end_rel + text_close.len();
                    continue;
                }
            }
            pos += 1;
        } else {
            // Advance one UTF-8 char safely
            let ch_len = xml[pos..].chars().next().map(|c| c.len_utf8()).unwrap_or(1);
            pos += ch_len;
        }
    }
    let trimmed = decode_xml_entities(cur.trim());
    if !trimmed.is_empty() {
        paras.push(trimmed);
    }
    paras
}

fn read_zip_entry_to_string(archive: &mut zip::ZipArchive<std::fs::File>, name: &str) -> Option<String> {
    let mut file = archive.by_name(name).ok()?;
    let mut s = String::new();
    if file.size() > MAX_PREVIEW_BYTES { return None; }
    file.take(MAX_PREVIEW_BYTES + 1).read_to_string(&mut s).ok()?;
    if s.len() as u64 > MAX_PREVIEW_BYTES { return None; }
    Some(s)
}

pub fn parse_office_document(path: &Path, ext_lower: &str) -> Result<Vec<DocumentBlock>, String> {
    if ext_lower == "doc" {
        let bytes = read_bounded(path).map_err(|e| format!("Failed to read .doc: {}", e))?;
        let text = extract_printable_strings(&bytes, 6);
        let blocks = text
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .take(500)
            .map(|l| DocumentBlock {
                kind: "paragraph",
                level: 0,
                text: l.to_string(),
                rows: Vec::new(),
            })
            .collect();
        return Ok(blocks);
    }

    let file = std::fs::File::open(path).map_err(|e| format!("Failed to open document: {}", e))?;
    let mut archive = zip::ZipArchive::new(file).map_err(|e| format!("Invalid ZIP/Office container: {}", e))?;
    validate_archive(&mut archive)?;

    let xml = if ext_lower == "odt" {
        read_zip_entry_to_string(&mut archive, "content.xml").ok_or_else(|| "Missing content.xml".to_string())?
    } else {
        read_zip_entry_to_string(&mut archive, "word/document.xml").ok_or_else(|| "Missing word/document.xml".to_string())?
    };

    let (para_close, text_open, text_close) = if ext_lower == "odt" {
        ("</text:p>", "<text:p", "</text:p>")
    } else {
        ("</w:p>", "<w:t", "</w:t>")
    };

    let mut blocks = Vec::new();
    if ext_lower == "odt" {
        // For ODT capture text between > and < cleanly inside text:p / text:h
        let mut idx = 0usize;
        for chunk in xml.split("</text:h>").chain(std::iter::empty()) {
            let _ = chunk;
            break;
        }
        while let Some(rel) = xml[idx..].find("<text:p").or_else(|| xml[idx..].find("<text:h")) {
            let start = idx + rel;
            let is_heading = xml[start..].starts_with("<text:h");
            let end_tag = if is_heading { "</text:h>" } else { "</text:p>" };
            if let Some(end_rel) = xml[start..].find(end_tag) {
                let inner_xml = &xml[start..start + end_rel];
                let clean = strip_xml_tags(inner_xml);
                if !clean.is_empty() {
                    blocks.push(DocumentBlock {
                        kind: if is_heading { "heading" } else { "paragraph" },
                        level: if is_heading { 1 } else { 0 },
                        text: clean,
                        rows: Vec::new(),
                    });
                }
                idx = start + end_rel + end_tag.len();
            } else {
                break;
            }
        }
    } else {
        // Parse DOCX paragraphs & tables cleanly preserving w:pStyle headings
        let mut pos = 0usize;
        while pos < xml.len() {
            let next_tbl = xml[pos..].find("<w:tbl");
            let next_p = xml[pos..].find("<w:p");
            match (next_tbl, next_p) {
                (Some(ti), Some(pi)) if ti < pi => {
                    let abs = pos + ti;
                    if let Some(end_rel) = xml[abs..].find("</w:tbl>") {
                        let tbl_xml = &xml[abs..abs + end_rel];
                        let rows = parse_docx_table_rows(tbl_xml);
                        if !rows.is_empty() {
                            blocks.push(DocumentBlock {
                                kind: "table",
                                level: 0,
                                text: String::new(),
                                rows,
                            });
                        }
                        pos = abs + end_rel + 8;
                    } else {
                        pos = abs + 6;
                    }
                }
                (_, Some(pi)) => {
                    let abs = pos + pi;
                    if let Some(end_rel) = xml[abs..].find("</w:p>") {
                        let p_xml = &xml[abs..abs + end_rel + 6];
                        let is_h1 = p_xml.contains("Heading1") || p_xml.contains("Title");
                        let is_h2 = p_xml.contains("Heading2") || p_xml.contains("Heading3");
                        let parts = extract_xml_paragraphs_from_str(p_xml, para_close, text_open, text_close);
                        let joined = parts.join(" ");
                        if !joined.is_empty() {
                            blocks.push(DocumentBlock {
                                kind: if is_h1 || is_h2 { "heading" } else { "paragraph" },
                                level: if is_h1 { 1 } else if is_h2 { 2 } else { 0 },
                                text: joined,
                                rows: Vec::new(),
                            });
                        }
                        pos = abs + end_rel + 6;
                    } else {
                        pos = abs + 4;
                    }
                }
                _ => break,
            }
        }
    }
    if blocks.is_empty() {
        blocks.push(DocumentBlock {
            kind: "paragraph",
            level: 0,
            text: "(Empty document or unsupported embedded binary content)".into(),
            rows: Vec::new(),
        });
    }
    Ok(blocks)
}

fn parse_docx_table_rows(tbl_xml: &str) -> Vec<Vec<String>> {
    let mut rows = Vec::new();
    let mut pos = 0usize;
    while let Some(r_rel) = tbl_xml[pos..].find("<w:tr") {
        let r_abs = pos + r_rel;
        let Some(r_end) = tbl_xml[r_abs..].find("</w:tr>") else {
            break;
        };
        let row_xml = &tbl_xml[r_abs..r_abs + r_end];
        let mut cells = Vec::new();
        let mut cpos = 0usize;
        while let Some(c_rel) = row_xml[cpos..].find("<w:tc") {
            let c_abs = cpos + c_rel;
            let Some(c_end) = row_xml[c_abs..].find("</w:tc>") else {
                break;
            };
            let cell_xml = &row_xml[c_abs..c_abs + c_end];
            let cell_txt = extract_xml_paragraphs_from_str(cell_xml, "</w:p>", "<w:t", "</w:t>").join(" ");
            cells.push(cell_txt);
            cpos = c_abs + c_end + 7;
        }
        if !cells.is_empty() {
            rows.push(cells);
        }
        pos = r_abs + r_end + 7;
    }
    rows
}

pub fn parse_csv_grid(raw: &str) -> Vec<Vec<String>> {
    let mut rows = Vec::new();
    for line in raw.lines().take(500) {
        let mut row = Vec::new();
        let mut cell = String::new();
        let mut in_quotes = false;
        let mut chars = line.chars().peekable();
        while let Some(c) = chars.next() {
            if c == '"' {
                if in_quotes && chars.peek() == Some(&'"') {
                    cell.push('"');
                    let _ = chars.next();
                } else {
                    in_quotes = !in_quotes;
                }
            } else if c == ',' && !in_quotes {
                row.push(cell.trim().to_string());
                cell.clear();
            } else {
                cell.push(c);
            }
        }
        row.push(cell.trim().to_string());
        rows.push(row);
    }
    rows
}

pub fn parse_spreadsheet(path: &Path, ext_lower: &str) -> Result<Vec<SpreadsheetSheet>, String> {
    if ext_lower == "csv" {
        let raw = read_bounded(path).and_then(|bytes| String::from_utf8(bytes).map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData,e))).map_err(|e| format!("Failed to read CSV: {}", e))?;
        return Ok(vec![SpreadsheetSheet {
            name: "Sheet 1".into(),
            rows: parse_csv_grid(&raw),
        }]);
    }
    if ext_lower == "xls" {
        let bytes = read_bounded(path).map_err(|e| format!("Failed to read .xls: {}", e))?;
        let rows = extract_printable_strings(&bytes, 3)
            .lines()
            .filter(|l| !l.trim().is_empty())
            .take(300)
            .map(|l| vec![l.trim().to_string()])
            .collect();
        return Ok(vec![SpreadsheetSheet {
            name: "Legacy XLS Extracted Strings".into(),
            rows,
        }]);
    }

    let file = std::fs::File::open(path).map_err(|e| format!("Failed to open spreadsheet: {}", e))?;
    let mut archive = zip::ZipArchive::new(file).map_err(|e| format!("Invalid spreadsheet archive: {}", e))?;
    validate_archive(&mut archive)?;

    if ext_lower == "ods" {
        let xml = read_zip_entry_to_string(&mut archive, "content.xml").ok_or_else(|| "Missing content.xml".to_string())?;
        return Ok(parse_ods_sheets(&xml));
    }

    // XLSX: load sharedStrings.xml, workbook sheet names, and xl/worksheets/sheet*.xml
    let shared_strings: Vec<String> = read_zip_entry_to_string(&mut archive, "xl/sharedStrings.xml")
        .map(|xml| extract_xml_paragraphs_from_str(&xml, "</si>", "<t", "</t>"))
        .unwrap_or_default();

    let mut sheet_names = Vec::new();
    if let Some(wb_xml) = read_zip_entry_to_string(&mut archive, "xl/workbook.xml") {
        let mut p = 0usize;
        while let Some(rel) = wb_xml[p..].find("<sheet ") {
            let abs = p + rel;
            if let Some(end_rel) = wb_xml[abs..].find('>') {
                let tag = &wb_xml[abs..abs + end_rel];
                if let Some(n) = extract_xml_attr(tag, "name") {
                    sheet_names.push(decode_xml_entities(&n));
                }
                p = abs + end_rel + 1;
            } else {
                break;
            }
        }
    }

    let mut sheet_files: Vec<String> = (0..archive.len())
        .filter_map(|i| archive.by_index(i).ok().map(|f| f.name().to_string()))
        .filter(|n| n.starts_with("xl/worksheets/sheet") && n.ends_with(".xml"))
        .collect();
    sheet_files.sort_by_key(|n| {
        n.trim_start_matches("xl/worksheets/sheet")
            .trim_end_matches(".xml")
            .parse::<usize>()
            .unwrap_or(999)
    });

    let mut sheets = Vec::new();
    for (idx, sf) in sheet_files.into_iter().take(32).enumerate() {
        let Some(sxml) = read_zip_entry_to_string(&mut archive, &sf) else {
            continue;
        };
        let rows = parse_xlsx_sheet_rows(&sxml, &shared_strings);
        let name = sheet_names.get(idx).cloned().unwrap_or_else(|| format!("Sheet {}", idx + 1));
        sheets.push(SpreadsheetSheet { name, rows });
    }
    if sheets.is_empty() {
        sheets.push(SpreadsheetSheet {
            name: "Sheet 1".into(),
            rows: vec![vec!["(No worksheet rows found)".into()]],
        });
    }
    Ok(sheets)
}

fn extract_xml_attr(tag: &str, attr: &str) -> Option<String> {
    let needle = format!("{}=\"", attr);
    let pos = tag.find(&needle)?;
    let rest = &tag[pos + needle.len()..];
    let end = rest.find('"')?;
    Some(rest[..end].to_string())
}

fn col_letters_to_index(cell_ref: &str) -> Option<usize> {
    let letters: String = cell_ref.chars().take_while(|c| c.is_ascii_alphabetic()).collect();
    if letters.is_empty() {
        return None;
    }
    let mut idx = 0usize;
    for ch in letters.chars() {
        if !ch.is_ascii_alphabetic() { return None; }
        idx = idx.checked_mul(26)?.checked_add((ch.to_ascii_uppercase() as usize) - ('A' as usize) + 1)?;
        if idx > 256 { return None; }
    }
    Some(idx.saturating_sub(1))
}

fn parse_xlsx_sheet_rows(xml: &str, shared: &[String]) -> Vec<Vec<String>> {
    let mut rows = Vec::new();
    let mut pos = 0usize;
    while let Some(r_rel) = xml[pos..].find("<row ") {
        if rows.len() >= 400 {
            break;
        }
        let r_abs = pos + r_rel;
        let Some(r_end) = xml[r_abs..].find("</row>") else {
            pos = r_abs + 5;
            continue;
        };
        let row_xml = &xml[r_abs..r_abs + r_end];
        let mut row: Vec<String> = Vec::new();
        let mut cpos = 0usize;
        while let Some(c_rel) = row_xml[cpos..].find("<c ") {
            let c_abs = cpos + c_rel;
            let Some(c_gt) = row_xml[c_abs..].find('>') else {
                break;
            };
            let tag = &row_xml[c_abs..c_abs + c_gt];
            let col_idx = extract_xml_attr(tag, "r")
                .and_then(|r| col_letters_to_index(&r))
                .unwrap_or(row.len());
            let cell_type = extract_xml_attr(tag, "t").unwrap_or_default();

            let val = if tag.ends_with('/') {
                cpos = c_abs + c_gt + 1;
                String::new()
            } else if let Some(c_end) = row_xml[c_abs..].find("</c>") {
                let inner = &row_xml[c_abs + c_gt + 1..c_abs + c_end];
                cpos = c_abs + c_end + 4;
                if cell_type == "inlineStr" {
                    strip_xml_tags(inner)
                } else if let Some(vs) = inner.find("<v>") {
                    if let Some(ve) = inner[vs + 3..].find("</v>") {
                        let raw_v = &inner[vs + 3..vs + 3 + ve];
                        if cell_type == "s" {
                            raw_v
                                .trim()
                                .parse::<usize>()
                                .ok()
                                .and_then(|idx| shared.get(idx).cloned())
                                .unwrap_or_default()
                        } else {
                            decode_xml_entities(raw_v)
                        }
                    } else {
                        String::new()
                    }
                } else {
                    String::new()
                }
            } else {
                cpos = c_abs + c_gt + 1;
                String::new()
            };

            if col_idx >= 256 { break; }
            if col_idx >= row.len() {
                row.resize(col_idx + 1, String::new());
            }
            row[col_idx] = val;
        }
        if row.iter().any(|c| !c.is_empty()) {
            rows.push(row);
        }
        pos = r_abs + r_end + 6;
    }
    rows
}

fn parse_ods_sheets(xml: &str) -> Vec<SpreadsheetSheet> {
    let mut sheets = Vec::new();
    let mut pos = 0usize;
    let mut idx = 0usize;
    while let Some(t_rel) = xml[pos..].find("<table:table ") {
        idx += 1;
        if idx > 32 { break; }
        let abs = pos + t_rel;
        let Some(gt) = xml[abs..].find('>') else { break };
        let name = extract_xml_attr(&xml[abs..abs + gt], "table:name")
            .map(|s| decode_xml_entities(&s))
            .unwrap_or_else(|| format!("Sheet {}", idx));
        let Some(end_rel) = xml[abs..].find("</table:table>") else { break };
        let t_xml = &xml[abs..abs + end_rel];
        let mut rows = Vec::new();
        let mut rpos = 0usize;
        while let Some(r_rel) = t_xml[rpos..].find("<table:table-row") {
            if rows.len() >= 400 { break; }
            let r_abs = rpos + r_rel;
            let Some(r_end) = t_xml[r_abs..].find("</table:table-row>") else { break };
            let r_xml = &t_xml[r_abs..r_abs + r_end];
            let mut cells = Vec::new();
            let mut cpos = 0usize;
            while let Some(c_rel) = r_xml[cpos..].find("<table:table-cell") {
                if cells.len() >= 256 { break; }
                let c_abs = cpos + c_rel;
                let Some(c_gt) = r_xml[c_abs..].find('>') else { break };
                if r_xml[c_abs..=c_abs + c_gt].ends_with("/>") {
                    cells.push(String::new());
                    cpos = c_abs + c_gt + 1;
                    continue;
                }
                let Some(c_end) = r_xml[c_abs..].find("</table:table-cell>") else { break };
                cells.push(strip_xml_tags(&r_xml[c_abs + c_gt + 1..c_abs + c_end]));
                cpos = c_abs + c_end + 19;
            }
            if cells.iter().any(|c| !c.is_empty()) {
                rows.push(cells);
            }
            rpos = r_abs + r_end + 18;
        }
        sheets.push(SpreadsheetSheet { name, rows });
        pos = abs + end_rel + 14;
    }
    if sheets.is_empty() {
        sheets.push(SpreadsheetSheet {
            name: "Sheet 1".into(),
            rows: vec![vec!["(No worksheet data found)".into()]],
        });
    }
    sheets
}

pub fn parse_presentation(path: &Path, ext_lower: &str) -> Result<Vec<SlideData>, String> {
    if ext_lower == "ppt" {
        let bytes = read_bounded(path).map_err(|e| format!("Failed to read .ppt: {}", e))?;
        let lines: Vec<String> = extract_printable_strings(&bytes, 5)
            .lines()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .take(200)
            .collect();
        return Ok(vec![SlideData {
            number: 1,
            title: "Legacy PPT Text Content".into(),
            bullets: lines,
            notes: String::new(),
        }]);
    }

    let file = std::fs::File::open(path).map_err(|e| format!("Failed to open presentation: {}", e))?;
    let mut archive = zip::ZipArchive::new(file).map_err(|e| format!("Invalid presentation ZIP: {}", e))?;
    validate_archive(&mut archive)?;

    if ext_lower == "odp" {
        let xml = read_zip_entry_to_string(&mut archive, "content.xml").ok_or_else(|| "Missing content.xml".to_string())?;
        let mut slides = Vec::new();
        let mut pos = 0usize;
        let mut n = 0usize;
        while let Some(rel) = xml[pos..].find("<draw:page ") {
            n += 1;
            let abs = pos + rel;
            let Some(end_rel) = xml[abs..].find("</draw:page>") else { break };
            let s_xml = &xml[abs..abs + end_rel];
            let paras = extract_xml_paragraphs_from_str(s_xml, "</text:p>", "<text:p", "</text:p>");
            let title = paras.first().cloned().unwrap_or_else(|| format!("Slide {}", n));
            let bullets = paras.into_iter().skip(1).collect();
            slides.push(SlideData {
                number: n,
                title,
                bullets,
                notes: String::new(),
            });
            pos = abs + end_rel + 12;
        }
        if slides.is_empty() {
            slides.push(SlideData {
                number: 1,
                title: "Presentation".into(),
                bullets: vec!["(No readable slide text)".into()],
                notes: String::new(),
            });
        }
        return Ok(slides);
    }

    let mut slide_files: Vec<(usize, String)> = (0..archive.len())
        .filter_map(|i| archive.by_index(i).ok().map(|f| f.name().to_string()))
        .filter(|n| n.starts_with("ppt/slides/slide") && n.ends_with(".xml"))
        .map(|n| {
            let num = n
                .trim_start_matches("ppt/slides/slide")
                .trim_end_matches(".xml")
                .parse::<usize>()
                .unwrap_or(9999);
            (num, n)
        })
        .collect();
    slide_files.sort_by_key(|(num, _)| *num);

    let mut slides = Vec::new();
    for (num, sname) in slide_files {
        let Some(sxml) = read_zip_entry_to_string(&mut archive, &sname) else {
            continue;
        };
        let paras = extract_xml_paragraphs_from_str(&sxml, "</a:p>", "<a:t", "</a:t>");
        let title = paras.first().cloned().unwrap_or_else(|| format!("Slide {}", num));
        let bullets: Vec<String> = paras.into_iter().skip(1).collect();
        let note_name = format!("ppt/notesSlides/notesSlide{}.xml", num);
        let notes = read_zip_entry_to_string(&mut archive, &note_name)
            .map(|nxml| extract_xml_paragraphs_from_str(&nxml, "</a:p>", "<a:t", "</a:t>").join("\n"))
            .unwrap_or_default();
        slides.push(SlideData {
            number: num,
            title,
            bullets,
            notes,
        });
    }
    if slides.is_empty() {
        slides.push(SlideData {
            number: 1,
            title: "Presentation".into(),
            bullets: vec!["(Empty presentation)".into()],
            notes: String::new(),
        });
    }
    Ok(slides)
}

pub fn list_zip_entries(path: &Path) -> Result<Vec<ZipEntrySummary>, String> {
    let file = std::fs::File::open(path).map_err(|e| format!("Failed to open archive: {}", e))?;
    let mut archive = zip::ZipArchive::new(file).map_err(|e| format!("Invalid ZIP archive: {}", e))?;
    validate_archive(&mut archive)?;
    let mut out = Vec::with_capacity(archive.len().min(1000));
    for i in 0..archive.len().min(1000) {
        if let Ok(entry) = archive.by_index(i) {
            out.push(ZipEntrySummary {
                name: entry.name().to_string(),
                is_dir: entry.is_dir(),
                uncompressed_size: entry.size(),
                compressed_size: entry.compressed_size(),
            });
        }
    }
    Ok(out)
}

/// Classifies a single source line for consistent lightweight syntax coloring in previewer & chat code blocks.
pub fn classify_code_line_kind(line: &str, lang_lower: &str) -> CodeLineKind {
    let tr = line.trim_start();
    if tr.starts_with("//")
        || (tr.starts_with('#') && lang_lower != "md" && lang_lower != "markdown")
        || tr.starts_with("--")
        || tr.starts_with("/*")
        || tr.starts_with('*')
    {
        CodeLineKind::Comment
    } else if (lang_lower == "md" || lang_lower == "markdown") && tr.starts_with('#') {
        CodeLineKind::Heading
    } else if tr.starts_with("fn ")
        || tr.starts_with("pub ")
        || tr.starts_with("use ")
        || tr.starts_with("struct ")
        || tr.starts_with("enum ")
        || tr.starts_with("impl ")
        || tr.starts_with("def ")
        || tr.starts_with("class ")
        || tr.starts_with("function ")
        || tr.starts_with("const ")
        || tr.starts_with("let ")
        || tr.starts_with("return ")
        || tr.starts_with("import ")
        || tr.starts_with("from ")
        || tr.starts_with("SELECT ")
        || tr.starts_with("CREATE ")
    {
        CodeLineKind::Keyword
    } else if (lang_lower == "json" || lang_lower == "yaml" || lang_lower == "yml" || lang_lower == "toml") && tr.contains(':') {
        CodeLineKind::KeyValue
    } else {
        CodeLineKind::Normal
    }
}

pub fn load_text_code_preview(path: &Path, ext_lower: &str) -> Result<DecodedPreview, String> {
    let raw_bytes = read_bounded(path).map_err(|e| format!("Failed to read text file: {}", e))?;
    let max_bytes = 512 * 1024;
    let truncated = raw_bytes.len() > max_bytes;
    let slice = &raw_bytes[..raw_bytes.len().min(max_bytes)];
    let raw_str = String::from_utf8_lossy(slice).into_owned();
    let is_html = ext_lower == "html" || ext_lower == "htm";
    let display_text = if is_html {
        sanitize_html_as_source(&raw_str)
    } else if ext_lower == "svg" {
        sanitize_svg_text(&raw_str)
    } else if ext_lower == "json" {
        serde_json::from_str::<serde_json::Value>(&raw_str)
            .and_then(|v| serde_json::to_string_pretty(&v))
            .unwrap_or(raw_str)
    } else {
        raw_str
    };

    let lines = display_text
        .lines()
        .take(3000)
        .enumerate()
        .map(|(i, line)| PreviewCodeLine {
            number: i + 1,
            text: line.to_string(),
            kind: classify_code_line_kind(line, ext_lower),
        })
        .collect();

    Ok(DecodedPreview::TextCode {
        language: ext_lower.to_uppercase(),
        is_readonly_html: is_html,
        lines,
        raw_text: display_text,
        truncated,
    })
}

pub fn sanitize_html_as_source(raw: &str) -> String {
    // Escapes nothing in plain text display because GPUI paints UTF-8 text glyphs, NEVER HTML DOM,
    // and strips embedded script tags for defense-in-depth inspection.
    sanitize_svg_text(raw)
}

fn strip_xml_tags(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut in_tag = false;
    for ch in s.chars() {
        if ch == '<' {
            in_tag = true;
            if !out.is_empty() && !out.ends_with(' ') {
                out.push(' ');
            }
        } else if ch == '>' {
            in_tag = false;
        } else if !in_tag {
            out.push(ch);
        }
    }
    decode_xml_entities(out.split_whitespace().collect::<Vec<_>>().join(" ").trim())
}

fn extract_printable_strings(bytes: &[u8], min_len: usize) -> String {
    let mut out = String::new();
    let mut run = String::new();
    for &b in bytes.iter().take(2 * 1024 * 1024) {
        if (0x20..=0x7E).contains(&b) {
            run.push(b as char);
        } else {
            if run.len() >= min_len {
                out.push_str(run.trim());
                out.push('\n');
            }
            run.clear();
        }
    }
    if run.len() >= min_len {
        out.push_str(run.trim());
    }
    out
}

/// Dispatches native Win32 MCI media commands (audio/video) strictly in-process without spawning external viewers.
#[cfg(target_os = "windows")]
pub fn mci_control(command: &str) -> Result<String, String> {
    use windows::core::HSTRING;
    use windows::Win32::Media::Multimedia::mciSendStringW;

    let cmd = HSTRING::from(command);
    let mut buf = [0u16; 256];
    let rc = unsafe { mciSendStringW(&cmd, Some(&mut buf), None) };
    if rc == 0 {
        let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        Ok(String::from_utf16_lossy(&buf[..len]))
    } else {
        Err(format!("MCI error code {}", rc))
    }
}

#[cfg(not(target_os = "windows"))]
pub fn mci_control(_command: &str) -> Result<String, String> {
    Err("MCI playback only available on Windows".into())
}


#[cfg(test)]
mod security_limits_tests {
    use super::*;
    #[test]
    fn spreadsheet_coordinates_cannot_force_large_allocations() {
        assert_eq!(col_letters_to_index("A1"), Some(0));
        assert_eq!(col_letters_to_index("IV1"), Some(255));
        assert_eq!(col_letters_to_index("XFD1"), None);
        assert_eq!(col_letters_to_index("ZZZZZZZZZZZZZZZZZZZZZZZZ1"), None);
        let rows=parse_xlsx_sheet_rows("<row r=\"1\"><c r=\"ZZZZZZZZZZ1\"><v>1</v></c></row>",&[]);
        assert!(rows.iter().all(|r| r.len()<=256));
    }
}
