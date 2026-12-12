use std::path::{Path, PathBuf};
use crate::types::ComposerAttachment;

const MAX_ATTACHMENT_BYTES: u64 = 64 * 1024 * 1024; // 64 MiB safety cap

/// Pure-Rust FIPS 180-4 SHA-256 digest (hex lowercase, 64 chars) for content-addressed blob storage.
pub fn sha256_hex(data: &[u8]) -> String {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
        0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
        0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
        0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
        0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
        0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
        0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a,
        0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19,
    ];
    let bit_len = (data.len() as u64).wrapping_mul(8);
    let mut msg = data.to_vec();
    msg.push(0x80);
    while (msg.len() % 64) != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_be_bytes());

    for chunk in msg.chunks_exact(64) {
        let mut w = [0u32; 64];
        for (i, word) in chunk.chunks_exact(4).enumerate() {
            w[i] = u32::from_be_bytes([word[0], word[1], word[2], word[3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16].wrapping_add(s0).wrapping_add(w[i - 7]).wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = hh.wrapping_add(s1).wrapping_add(ch).wrapping_add(K[i]).wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }
    let mut hex = String::with_capacity(64);
    for word in h {
        hex.push_str(&format!("{:08x}", word));
    }
    hex
}

pub const ALLOWED_IMAGE_EXTS: &[&str] = &[
    "png", "jpg", "jpeg", "webp", "gif", "bmp", "tif", "tiff", "svg", "heic", "heif", "avif",
    "ico", "jxl",
];

pub const ALLOWED_DOC_EXTS: &[&str] = &[
    "pdf", "docx", "doc", "odt", "txt", "md", "markdown", "rtf", "xlsx", "xls", "ods", "csv",
    "pptx", "ppt", "odp",
];
pub const BLOCKED_EXECUTABLE_EXTS: &[&str] = &[
    "exe", "dll", "bat", "cmd", "msi", "vbs", "vbe", "com", "scr", "pif", "cpl", "jar",
];

pub fn classify_media_kind(ext_lower: &str, is_image: bool) -> &'static str {
    if is_image {
        return "IMAGE";
    }
    match ext_lower {
        "pdf" => "PDF",
        "docx" | "doc" | "odt" | "rtf" | "txt" | "md" | "markdown" => "DOC",
        "xlsx" | "xls" | "ods" | "csv" => "SHEET",
        "pptx" | "ppt" | "odp" => "SLIDES",
        "mp3" | "wav" | "ogg" | "flac" | "m4a" | "aac" => "AUDIO",
        "mp4" | "webm" | "mov" | "avi" | "mkv" => "VIDEO",
        "zip" => "ARCHIVE",
        "json" | "xml" | "yaml" | "yml" | "html" | "htm"
        | "rs" | "py" | "js" | "ts" | "tsx" | "jsx" | "c" | "cpp" | "cc" | "h" | "hpp"
        | "toml" | "sql" | "css" | "sh" | "ps1" | "log" | "go" | "java" | "kt" | "rb" | "php" => "CODE",
        _ => "FILE",
    }
}

pub fn is_supported_extension(ext_lower: &str) -> Option<(bool, &'static str)> {
    match ext_lower {
        "png" => Some((true, "image/png")),
        "jpg" | "jpeg" => Some((true, "image/jpeg")),
        "webp" => Some((true, "image/webp")),
        "gif" => Some((true, "image/gif")),
        "bmp" => Some((true, "image/bmp")),
        "tif" | "tiff" => Some((true, "image/tiff")),
        "svg" => Some((true, "image/svg+xml")),
        "heic" => Some((true, "image/heic")),
        "heif" => Some((true, "image/heif")),
        "avif" => Some((true, "image/avif")),
        "ico" => Some((true, "image/x-icon")),
        "jxl" => Some((true, "image/jxl")),
        "pdf" => Some((false, "application/pdf")),
        "docx" => Some((false, "application/vnd.openxmlformats-officedocument.wordprocessingml.document")),
        "doc" => Some((false, "application/msword")),
        "odt" => Some((false, "application/vnd.oasis.opendocument.text")),
        "rtf" => Some((false, "application/rtf")),
        "xlsx" => Some((false, "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet")),
        "xls" => Some((false, "application/vnd.ms-excel")),
        "ods" => Some((false, "application/vnd.oasis.opendocument.spreadsheet")),
        "csv" => Some((false, "text/csv")),
        "pptx" => Some((false, "application/vnd.openxmlformats-officedocument.presentationml.presentation")),
        "ppt" => Some((false, "application/vnd.ms-powerpoint")),
        "odp" => Some((false, "application/vnd.oasis.opendocument.presentation")),
        "txt" | "log" => Some((false, "text/plain")),
        "md" | "markdown" => Some((false, "text/markdown")),
        "json" => Some((false, "application/json")),
        "xml" => Some((false, "application/xml")),
        "yaml" | "yml" => Some((false, "application/yaml")),
        "html" | "htm" => Some((false, "text/html")),
        "rs" | "py" | "js" | "ts" | "tsx" | "jsx" | "c" | "cpp" | "cc" | "h" | "hpp"
        | "toml" | "sql" | "css" | "sh" | "ps1" | "go" | "java" | "kt" | "rb" | "php" => {
            Some((false, "text/plain"))
        }
        "mp3" => Some((false, "audio/mpeg")),
        "wav" => Some((false, "audio/wav")),
        "ogg" => Some((false, "audio/ogg")),
        "flac" => Some((false, "audio/flac")),
        "m4a" | "aac" => Some((false, "audio/aac")),
        "mp4" => Some((false, "video/mp4")),
        "webm" => Some((false, "video/webm")),
        "mov" => Some((false, "video/quicktime")),
        "avi" => Some((false, "video/x-msvideo")),
        "mkv" => Some((false, "video/x-matroska")),
        "zip" => Some((false, "application/zip")),
        _ => None,
    }
}

pub fn validate_magic_bytes(ext_lower: &str, head: &[u8]) -> bool {
    if head.is_empty() {
        return false;
    }
    // Never accept PE/ELF native executables masked under another extension
    if head.starts_with(b"MZ") || head.starts_with(b"\x7FELF") {
        return false;
    }
    match ext_lower {
        "png" => head.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]),
        "jpg" | "jpeg" => head.starts_with(&[0xFF, 0xD8, 0xFF]),
        "gif" => head.starts_with(b"GIF87a") || head.starts_with(b"GIF89a"),
        "bmp" => head.starts_with(b"BM"),
        "webp" => head.len() >= 12 && &head[0..4] == b"RIFF" && &head[8..12] == b"WEBP",
        "tif" | "tiff" => head.starts_with(b"II*\0") || head.starts_with(b"MM\0*"),
        "ico" => head.starts_with(&[0, 0, 1, 0]) || head.starts_with(&[0, 0, 2, 0]),
        "jxl" => {
            head.starts_with(&[0xFF, 0x0A])
                || (head.len() >= 12 && &head[0..12] == b"\0\0\0\x0CJXL \x0D\x0A\x87\x0A")
        }
        "heic" | "heif" | "avif" => {
            if head.len() < 12 || &head[4..8] != b"ftyp" {
                return false;
            }
            let brand = &head[8..12];
            matches!(
                brand,
                b"heic" | b"heix" | b"hevc" | b"hevx" | b"heim" | b"heis" | b"mif1" | b"msf1" | b"avif" | b"avis"
            )
        }
        "svg" => {
            let s = String::from_utf8_lossy(&head[..head.len().min(512)]).to_lowercase();
            s.contains("<svg")
        }
        "pdf" => head.starts_with(b"%PDF-"),
        "docx" | "xlsx" | "pptx" | "odt" | "ods" | "odp" | "zip" => {
            head.starts_with(b"PK\x03\x04") || head.starts_with(b"PK\x05\x06") || head.starts_with(b"PK\x07\x08")
        }
        "doc" | "xls" | "ppt" => {
            head.starts_with(&[0xD0, 0xCF, 0x11, 0xE0]) || head.starts_with(b"{\\rtf")
        }
        "rtf" => head.starts_with(b"{\\rtf"),
        "wav" => head.len() >= 12 && &head[0..4] == b"RIFF" && &head[8..12] == b"WAVE",
        "avi" => head.len() >= 12 && &head[0..4] == b"RIFF" && &head[8..12] == b"AVI ",
        "mp3" => head.starts_with(b"ID3") || (head.len() >= 2 && head[0] == 0xFF && (head[1] & 0xE0) == 0xE0),
        "ogg" => head.starts_with(b"OggS"),
        "flac" => head.starts_with(b"fLaC"),
        "m4a" | "aac" | "mp4" | "mov" => {
            (head.len() >= 8 && &head[4..8] == b"ftyp") || (ext_lower == "aac" && head.len() >= 2 && head[0] == 0xFF)
        }
        "webm" | "mkv" => head.starts_with(&[0x1A, 0x45, 0xDF, 0xA3]),
        "txt" | "md" | "markdown" | "json" | "xml" | "yaml" | "yml" | "csv" | "html" | "htm"
        | "rs" | "py" | "js" | "ts" | "tsx" | "jsx" | "c" | "cpp" | "cc" | "h" | "hpp"
        | "toml" | "sql" | "css" | "sh" | "ps1" | "log" | "go" | "java" | "kt" | "rb" | "php" => {
            // Reject null-byte binary payloads for text/code files
            !head[..head.len().min(512)].contains(&0)
        }
        _ => false,
    }
}

pub fn icon_for_media_kind(kind: &str) -> &'static str {
    match kind {
        "IMAGE" => "🖼️",
        "PDF" => "📄",
        "DOC" => "📝",
        "SHEET" => "📊",
        "SLIDES" => "📽️",
        "AUDIO" => "🎵",
        "VIDEO" => "🎬",
        "ARCHIVE" => "🗜️",
        "CODE" => "💻",
        _ => "📎",
    }
}

pub fn sanitize_and_stage_room_avatar(path: &Path) -> Result<String, String> {
    let dir = PathBuf::from(".app_data/room_avatars");
    let att = validate_and_stage_file(path, &dir)?;
    if !att.is_image {
        let _ = std::fs::remove_file(&att.local_path);
        return Err("Room picture must be an image file (PNG, JPG, WEBP, GIF, BMP).".into());
    }
    Ok(att.local_path)
}

pub fn attachments_storage_dir() -> PathBuf {
    let dir = PathBuf::from(".app_data/attachments");
    let _ = std::fs::create_dir_all(&dir);
    dir
}

pub fn resolve_existing_local_path(raw: &str) -> PathBuf {
    let direct = PathBuf::from(raw);
    if direct.exists() || direct.is_absolute() {
        return direct;
    }
    let clean_rel = raw.trim_start_matches(['.', '/', '\\']);
    for prefix in [
        "../",
        "../../",
        "Global chat/",
        "Global chat/frontend/",
        r"c:\Users\Anurag\Desktop\ai\",
        r"c:\Users\Anurag\Desktop\ai\Global chat\",
        r"c:\Users\Anurag\Desktop\ai\Global chat\frontend\",
    ] {
        let cand = PathBuf::from(prefix).join(raw);
        if cand.exists() {
            return cand;
        }
        let cand_clean = PathBuf::from(prefix).join(clean_rel);
        if cand_clean.exists() {
            return cand_clean;
        }
    }
    direct
}

pub fn format_bytes(bytes: u64) -> String {
    if bytes < 1024 {
        format!("{} B", bytes)
    } else if bytes < 1024 * 1024 {
        format!("{:.1} KB", bytes as f64 / 1024.0)
    } else {
        format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
    }
}

pub fn validate_and_stage_file(path: &Path, storage_dir: &Path) -> Result<ComposerAttachment, String> {
    if !path.is_file() {
        return Err(format!("'{}' is not a regular file", path.display()));
    }
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .ok_or_else(|| format!("File '{}' has no extension", path.display()))?;

    let (is_image, mime) = is_supported_extension(&ext).ok_or_else(|| {
        if BLOCKED_EXECUTABLE_EXTS.contains(&ext.as_str()) {
            format!(
                "Security restriction: executable or script file '.{}' cannot be attached.",
                ext
            )
        } else {
            format!(
                "Unsupported file type '.{}'. Allowed: Images, PDF, Office docs, Text/Code, Audio/Video, ZIP.",
                ext
            )
        }
    })?;

    let meta = std::fs::metadata(path).map_err(|e| format!("Failed to read metadata: {}", e))?;
    let byte_size = meta.len();
    if byte_size == 0 {
        return Err(format!("File '{}' is empty", path.display()));
    }
    if byte_size > MAX_ATTACHMENT_BYTES {
        return Err(format!(
            "File '{}' exceeds {} limit",
            path.display(),
            format_bytes(MAX_ATTACHMENT_BYTES)
        ));
    }

    let bytes = std::fs::read(path).map_err(|e| format!("Failed to read file: {}", e))?;
    if bytes.len() as u64 > MAX_ATTACHMENT_BYTES { return Err("Attachment exceeds size limit".into()); }
    if is_image && ext != "svg" { crate::file_preview::validate_image_bytes(&bytes)?; }
    let head = &bytes[..bytes.len().min(1024)];
    if !validate_magic_bytes(&ext, head) {
        return Err(format!(
            "File '{}' failed {} content signature validation",
            path.display(),
            ext.to_uppercase()
        ));
    }

    let filename = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("attachment")
        .to_string();

    let sha256_hash = sha256_hex(&bytes);
    let prefix = &sha256_hash[0..2];
    let category = classify_media_kind(&ext, is_image).to_string();

    // Immutable content-addressed storage per database.md & security.md
    let blob_dir = storage_dir.join("blobs").join(prefix);
    std::fs::create_dir_all(&blob_dir).map_err(|e| format!("Storage dir error: {}", e))?;
    let blob_name = format!("att-{}.{}", sha256_hash, ext);
    let dest = blob_dir.join(&blob_name);
    if !dest.exists() {
        let tmp = blob_dir.join(format!("att-{}.{}.tmp", sha256_hash, crate::time::uuid_simple()));
        std::fs::write(&tmp, &bytes).map_err(|e| format!("Failed staging attachment: {}", e))?;
        std::fs::rename(&tmp, &dest).map_err(|e| format!("Failed finalizing attachment: {}", e))?;
    }
    let abs_path = std::fs::canonicalize(&dest).unwrap_or_else(|_| dest.clone());
    // Strip Windows UNC prefix `\\?\` if present so Chromium DOM.setFileInputFiles accepts path cleanly
    let clean_path = strip_win32_extended_prefix(&abs_path);

    let att_id = format!("att-{}", crate::time::uuid_simple());
    Ok(ComposerAttachment {
        id: att_id,
        filename,
        mime_type: mime.to_string(),
        ext,
        is_image,
        byte_size,
        local_path: clean_path,
        sha256_hash: sha256_hash.clone(),
        category,
        storage_ref: format!("blobs/{}/{}", prefix, blob_name),
    })
}

pub fn strip_win32_extended_prefix(p: &Path) -> String {
    let s = p.to_string_lossy().to_string();
    #[cfg(target_os = "windows")]
    if let Some(rest) = s.strip_prefix(r"\\?\") {
        return rest.to_string();
    }
    s
}

/// Creates a clean temporary hardlink/copy preserving a sanitized human filename so browser
/// upload widgets (`<input type="file">`) show & match the real original filename while source bytes
/// remain safely in content-addressed blob storage.
pub fn prepare_sanitized_upload_path(att: &ComposerAttachment) -> Result<String, String> {
    let src = resolve_existing_local_path(&att.local_path);
    if !src.is_file() {
        return Err(format!("Managed attachment missing on disk: '{}'", src.display()));
    }
    let stage_dir = attachments_storage_dir()
        .join("upload_stage")
        .join(&att.id.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_').take(32).collect::<String>());
    std::fs::create_dir_all(&stage_dir).map_err(|e| format!("Upload staging dir error: {}", e))?;

    let safe_name: String = att
        .filename
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | ' ') {
                c
            } else {
                '_'
            }
        })
        .collect();
    let trimmed_name = safe_name.trim_matches(|c: char| c == '.' || c == ' ');
    let final_name = if trimmed_name.is_empty() {
        format!("attachment.{}", att.ext)
    } else if Path::new(trimmed_name).extension().is_none() && !att.ext.is_empty() {
        format!("{}.{}", trimmed_name, att.ext)
    } else {
        trimmed_name.chars().take(120).collect()
    };

    let dest = stage_dir.join(final_name);
    if !dest.exists() {
        if std::fs::hard_link(&src, &dest).is_err() {
            std::fs::copy(&src, &dest)
                .map_err(|e| format!("Failed preparing browser upload file: {}", e))?;
        }
    }
    let canon = std::fs::canonicalize(&dest).unwrap_or(dest);
    Ok(strip_win32_extended_prefix(&canon))
}

pub fn stage_clipboard_image(
    format: gpui::ImageFormat,
    bytes: &[u8],
    storage_dir: &Path,
) -> Result<ComposerAttachment, String> {
    if bytes.is_empty() {
        return Err("Clipboard image is empty".into());
    }
    if bytes.len() as u64 > MAX_ATTACHMENT_BYTES {
        return Err("Clipboard image exceeds maximum attachment size".into());
    }
    let ext = match format {
        gpui::ImageFormat::Png => "png",
        gpui::ImageFormat::Jpeg => "jpg",
        gpui::ImageFormat::Webp => "webp",
        gpui::ImageFormat::Gif => "gif",
        gpui::ImageFormat::Bmp => "bmp",
        gpui::ImageFormat::Tiff => "tiff",
        gpui::ImageFormat::Svg => "svg",
    };
    let mime = format.mime_type().to_string();
    let sha256_hash = sha256_hex(bytes);
    let prefix = &sha256_hash[0..2];
    let blob_dir = storage_dir.join("blobs").join(prefix);
    std::fs::create_dir_all(&blob_dir).map_err(|e| format!("Storage dir error: {}", e))?;
    let dest = blob_dir.join(format!("{}.{}", sha256_hash, ext));
    if !dest.exists() {
        std::fs::write(&dest, bytes).map_err(|e| format!("Failed to stage clipboard image: {}", e))?;
    }
    let canon = std::fs::canonicalize(&dest).unwrap_or(dest);
    let clean_path = strip_win32_extended_prefix(&canon);
    let att_id = format!("clip-{}", crate::time::uuid_simple());

    Ok(ComposerAttachment {
        id: att_id,
        filename: format!("pasted_image.{}", ext),
        mime_type: mime,
        ext: ext.to_string(),
        is_image: true,
        byte_size: bytes.len() as u64,
        local_path: clean_path,
        sha256_hash: sha256_hash.clone(),
        category: "IMAGE".into(),
        storage_ref: format!("blobs/{}/{}.{}", prefix, sha256_hash, ext),
    })
}

/// Opens the native Windows File Explorer modal filtered strictly to Images and PDFs (multi-select).
/// Blocking COM dialog call: always execute on a background thread (`cx.background_spawn`).
#[cfg(target_os = "windows")]
pub fn pick_images_or_pdfs_native() -> Result<Option<Vec<PathBuf>>, String> {
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_ALL,
        COINIT_APARTMENTTHREADED,
    };
    use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
    use windows::Win32::UI::Shell::{
        FileOpenDialog, IFileOpenDialog, FOS_ALLOWMULTISELECT, FOS_FILEMUSTEXIST, SIGDN_FILESYSPATH,
    };

    unsafe {
        let init_hr = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let should_uninit = init_hr.is_ok();

        let result = (|| -> Result<Option<Vec<PathBuf>>, String> {
            let dialog: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_ALL)
                .map_err(|e| format!("Failed to create native file dialog: {}", e))?;

            dialog
                .SetOptions(FOS_FILEMUSTEXIST | FOS_ALLOWMULTISELECT)
                .map_err(|e| format!("SetOptions failed: {}", e))?;

            let filters = [
                COMDLG_FILTERSPEC {
                    pszName: windows::core::w!("All Supported Files (Images, PDF, Office, Text, Code, Media, ZIP)"),
                    pszSpec: windows::core::w!("*.png;*.jpg;*.jpeg;*.webp;*.gif;*.bmp;*.tif;*.tiff;*.svg;*.heic;*.heif;*.avif;*.ico;*.jxl;*.pdf;*.docx;*.doc;*.odt;*.rtf;*.xlsx;*.xls;*.ods;*.csv;*.pptx;*.ppt;*.odp;*.txt;*.md;*.markdown;*.json;*.xml;*.yaml;*.yml;*.html;*.htm;*.rs;*.py;*.js;*.ts;*.tsx;*.jsx;*.c;*.cpp;*.cc;*.h;*.hpp;*.go;*.java;*.kt;*.rb;*.php;*.toml;*.sql;*.css;*.log;*.mp3;*.wav;*.ogg;*.flac;*.m4a;*.aac;*.mp4;*.webm;*.mov;*.avi;*.mkv;*.zip"),
                },
                COMDLG_FILTERSPEC {
                    pszName: windows::core::w!("Images (*.png, *.jpg, *.webp, *.gif, *.bmp, *.tiff, *.svg, *.heic, *.avif)"),
                    pszSpec: windows::core::w!("*.png;*.jpg;*.jpeg;*.webp;*.gif;*.bmp;*.tif;*.tiff;*.svg;*.heic;*.heif;*.avif;*.ico;*.jxl"),
                },
                COMDLG_FILTERSPEC {
                    pszName: windows::core::w!("PDF & Office Docs (*.pdf, *.docx, *.xlsx, *.pptx, *.csv, *.odt)"),
                    pszSpec: windows::core::w!("*.pdf;*.docx;*.doc;*.odt;*.xlsx;*.xls;*.ods;*.csv;*.pptx;*.ppt;*.odp"),
                },
                COMDLG_FILTERSPEC {
                    pszName: windows::core::w!("Text, Code & Archives (*.txt, *.md, *.json, *.zip, *.mp3, *.mp4)"),
                    pszSpec: windows::core::w!("*.txt;*.md;*.markdown;*.json;*.xml;*.yaml;*.yml;*.html;*.rs;*.py;*.js;*.ts;*.c;*.cpp;*.toml;*.sql;*.mp3;*.wav;*.mp4;*.webm;*.mov;*.zip"),
                },
            ];
            dialog
                .SetFileTypes(&filters)
                .map_err(|e| format!("SetFileTypes failed: {}", e))?;
            let _ = dialog.SetFileTypeIndex(1);
            let _ = dialog.SetTitle(windows::core::w!("Attach Files to Room"));

            if dialog.Show(None).is_err() {
                return Ok(None); // Cancelled by user
            }

            let results = dialog
                .GetResults()
                .map_err(|e| format!("GetResults failed: {}", e))?;
            let count = results
                .GetCount()
                .map_err(|e| format!("GetCount failed: {}", e))?;

            let mut paths = Vec::with_capacity(count as usize);
            for i in 0..count {
                if let Ok(item) = results.GetItemAt(i) {
                    if let Ok(pwstr) = item.GetDisplayName(SIGDN_FILESYSPATH) {
                        if let Ok(s) = pwstr.to_string() {
                            paths.push(PathBuf::from(s));
                        }
                        CoTaskMemFree(Some(pwstr.0 as _));
                    }
                }
            }
            Ok(Some(paths))
        })();

        if should_uninit {
            CoUninitialize();
        }
        result
    }
}

#[cfg(not(target_os = "windows"))]
pub fn pick_images_or_pdfs_native() -> Result<Option<Vec<PathBuf>>, String> {
    Ok(None)
}

#[cfg(target_os = "windows")]
pub fn pick_single_image_native() -> Result<Option<PathBuf>, String> {
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_ALL,
        COINIT_APARTMENTTHREADED,
    };
    use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
    use windows::Win32::UI::Shell::{FileOpenDialog, IFileOpenDialog, FOS_FILEMUSTEXIST, SIGDN_FILESYSPATH};

    unsafe {
        let should_uninit = CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok();
        let res = (|| -> Result<Option<PathBuf>, String> {
            let dialog: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_ALL)
                .map_err(|e| format!("Failed to create image dialog: {}", e))?;
            dialog
                .SetOptions(FOS_FILEMUSTEXIST)
                .map_err(|e| format!("SetOptions failed: {}", e))?;
            let filters = [COMDLG_FILTERSPEC {
                pszName: windows::core::w!("Images (*.png, *.jpg, *.webp, *.gif, *.bmp)"),
                pszSpec: windows::core::w!("*.png;*.jpg;*.jpeg;*.webp;*.gif;*.bmp"),
            }];
            dialog.SetFileTypes(&filters).map_err(|e| format!("SetFileTypes: {}", e))?;
            let _ = dialog.SetTitle(windows::core::w!("Choose Room Picture"));
            if dialog.Show(None).is_err() {
                return Ok(None);
            }
            let item = dialog.GetResult().map_err(|e| format!("GetResult: {}", e))?;
            let pwstr = item.GetDisplayName(SIGDN_FILESYSPATH).map_err(|e| format!("GetDisplayName: {}", e))?;
            let s = pwstr.to_string().ok();
            CoTaskMemFree(Some(pwstr.0 as _));
            Ok(s.map(PathBuf::from))
        })();
        if should_uninit {
            CoUninitialize();
        }
        res
    }
}

#[cfg(not(target_os = "windows"))]
pub fn pick_single_image_native() -> Result<Option<PathBuf>, String> {
    Ok(None)
}

#[cfg(target_os = "windows")]
pub fn save_file_copy_native(default_name: &str, src_path: &Path) -> Result<Option<PathBuf>, String> {
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_ALL,
        COINIT_APARTMENTTHREADED,
    };
    use windows::Win32::UI::Shell::{FileSaveDialog, IFileSaveDialog, FOS_OVERWRITEPROMPT, SIGDN_FILESYSPATH};

    if !src_path.exists() {
        return Err("Source file missing on disk".into());
    }

    unsafe {
        let should_uninit = CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok();
        let res = (|| -> Result<Option<PathBuf>, String> {
            let dialog: IFileSaveDialog = CoCreateInstance(&FileSaveDialog, None, CLSCTX_ALL)
                .map_err(|e| format!("Failed to create Save dialog: {}", e))?;
            let _ = dialog.SetOptions(FOS_OVERWRITEPROMPT);
            let hname = windows::core::HSTRING::from(default_name);
            let _ = dialog.SetFileName(&hname);
            let _ = dialog.SetTitle(windows::core::w!("Save Copy of File"));
            if dialog.Show(None).is_err() {
                return Ok(None);
            }
            let item = dialog.GetResult().map_err(|e| format!("GetResult: {}", e))?;
            let pwstr = item.GetDisplayName(SIGDN_FILESYSPATH).map_err(|e| format!("GetDisplayName: {}", e))?;
            let s = pwstr.to_string().map_err(|e| format!("Path decode: {}", e))?;
            CoTaskMemFree(Some(pwstr.0 as _));
            let dest = PathBuf::from(s);
            std::fs::copy(src_path, &dest).map_err(|e| format!("Failed to copy file: {}", e))?;
            Ok(Some(dest))
        })();
        if should_uninit {
            CoUninitialize();
        }
        res
    }
}

#[cfg(not(target_os = "windows"))]
pub fn save_file_copy_native(_default_name: &str, _src_path: &Path) -> Result<Option<PathBuf>, String> {
    Ok(None)
}

#[cfg(target_os = "windows")]
pub fn pick_folder_native() -> Result<Option<PathBuf>, String> {
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_ALL,
        COINIT_APARTMENTTHREADED,
    };
    use windows::Win32::UI::Shell::{FileOpenDialog, IFileOpenDialog, FOS_PICKFOLDERS, SIGDN_FILESYSPATH};

    unsafe {
        let should_uninit = CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok();
        let res = (|| -> Result<Option<PathBuf>, String> {
            let dialog: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_ALL)
                .map_err(|e| format!("Failed to create folder dialog: {}", e))?;
            dialog
                .SetOptions(FOS_PICKFOLDERS)
                .map_err(|e| format!("SetOptions failed: {}", e))?;
            let _ = dialog.SetTitle(windows::core::w!("Upload Folder to Shared Context"));
            if dialog.Show(None).is_err() {
                return Ok(None);
            }
            let item = dialog.GetResult().map_err(|e| format!("GetResult: {}", e))?;
            let pwstr = item.GetDisplayName(SIGDN_FILESYSPATH).map_err(|e| format!("GetDisplayName: {}", e))?;
            let s = pwstr.to_string().ok();
            CoTaskMemFree(Some(pwstr.0 as _));
            Ok(s.map(PathBuf::from))
        })();
        if should_uninit {
            CoUninitialize();
        }
        res
    }
}

#[cfg(not(target_os = "windows"))]
pub fn pick_folder_native() -> Result<Option<PathBuf>, String> {
    Ok(None)
}

/// Recursively collects up to `max_files` regular files from dropped/picked file and folder paths.
pub fn collect_supported_files_from_paths(paths: &[PathBuf], max_files: usize) -> Vec<PathBuf> {
    fn import_metadata(path: &Path) -> Option<std::fs::Metadata> {
        let metadata = std::fs::symlink_metadata(path).ok()?;
        if metadata.is_symlink() {
            return None;
        }
        #[cfg(windows)]
        {
            use std::os::windows::fs::MetadataExt;
            const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
            if metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
                return None;
            }
        }
        Some(metadata)
    }

    fn walk_dir(dir: &Path, depth: usize, max_files: usize, out: &mut Vec<PathBuf>) {
        if out.len() >= max_files || depth > 5 {
            return;
        }
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            if out.len() >= max_files {
                break;
            }
            let p = entry.path();
            let name = entry.file_name();
            let name = name.to_string_lossy();
            if name.starts_with('.') || matches!(name.as_ref(), "node_modules" | "target") {
                continue;
            }
            let Some(metadata) = import_metadata(&p) else {
                continue;
            };
            if metadata.is_dir() {
                walk_dir(&p, depth + 1, max_files, out);
            } else if metadata.is_file() {
                let ext = p
                    .extension()
                    .and_then(|e| e.to_str())
                    .map(|e| e.to_ascii_lowercase())
                    .unwrap_or_default();
                if is_supported_extension(&ext).is_some() {
                    out.push(p);
                }
            }
        }
    }

    let mut collected = Vec::new();
    for p in paths {
        if collected.len() >= max_files {
            break;
        }
        let Some(metadata) = import_metadata(p) else {
            continue;
        };
        if metadata.is_dir() {
            walk_dir(p, 0, max_files, &mut collected);
        } else if metadata.is_file() {
            collected.push(p.clone());
        }
    }
    collected
}

