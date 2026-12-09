use std::collections::VecDeque;
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::Path;
use std::time::Duration;
use serde_json::{json, Value};

use crate::preprocessors::base64_encode;
use crate::webview::cdp::{is_cdp_alive, list_targets, CdpClient, CdpTarget};
use crate::webview::dom_ext::DomExtScripts;
use crate::webview::types::ProviderType;

/// Dedicated CDP page WebSocket connection bound to a single browser tab (`target_id`),
/// reusing `CdpClient`'s full fragmented-frame WebSocket transport so every room/DM owns
/// an isolated conversation tab inside one shared authenticated browser profile.
pub struct TabCdpConn {
    port: u16,
    target_id: String,
    client: CdpClient,
    pending_events: VecDeque<Value>,
    provider: Option<ProviderType>,
}

impl TabCdpConn {
    pub fn port(&self) -> u16 {
        self.port
    }

    pub fn target_id(&self) -> &str {
        &self.target_id
    }

    /// Connects to an explicit `target_id` if open on `port`, claims an unclaimed initial page tab
    /// if `allow_claim_existing`, or creates a brand-new tab via `/json/new` so each room/DM owns its own tab.
    pub fn connect_or_open_tab(
        profile_dir: &Path,
        provider: ProviderType,
        preferred_target_id: Option<&str>,
        target_url: &str,
        claimed_target_ids: &[String],
    ) -> Result<(u16, String, String, Self), String> {
        if !target_url.is_empty() && !provider.is_allowed_url(target_url) { return Err("Untrusted thread URL".into()); }
        let port = is_cdp_alive(profile_dir)
            .ok_or_else(|| format!("Browser DevTools port not active for {}", provider.display_name()))?;
        let targets = list_targets(port)?;

        // 1. Re-attach to preferred target_id if still alive in Edge process
        if let Some(pref_id) = preferred_target_id.filter(|s| !s.trim().is_empty()) {
            if let Some(t) = targets.iter().find(|t| t.target_type == "page" && t.id == pref_id && provider.is_allowed_url(&t.url)) {
                if let Some(ws_url) = t.web_socket_debugger_url.as_deref() {
                    let mut conn = Self::connect_ws(port, &t.id, ws_url)?;
                    conn.provider = Some(provider);
                    return Ok((port, t.id.clone(), t.url.clone(), conn));
                }
            }
        }

        // 2. Claim an unclaimed existing provider tab ONLY if caller doesn't need a specific existing thread URL
        //    and this target isn't already bound to another conversation.
        let unclaimed = targets.iter().find(|t| {
            t.target_type == "page"
                && !claimed_target_ids.iter().any(|c| c == &t.id)
                && provider.is_allowed_url(&t.url)
                && (target_url == provider.default_url() || t.url.starts_with(target_url))
        });
        if let Some(t) = unclaimed {
            if let Some(ws_url) = t.web_socket_debugger_url.as_deref() {
                let mut conn = Self::connect_ws(port, &t.id, ws_url)?;
                conn.provider = Some(provider);
                if !target_url.is_empty() && t.url != target_url && target_url != provider.default_url() {
                    let _ = conn.navigate(target_url);
                } else {
                    conn.wait_for_document_ready();
                }
                return Ok((port, t.id.clone(), target_url.to_string(), conn));
            }
        }

        // 3. Otherwise open a brand-new tab inside the shared authenticated browser profile!
        let open_url = if target_url.trim().is_empty() {
            provider.default_url()
        } else {
            target_url
        };
        let created = open_new_tab_http(port, open_url)?;
        let ws_url = created
            .web_socket_debugger_url
            .clone()
            .unwrap_or_else(|| format!("ws://127.0.0.1:{}/devtools/page/{}", port, created.id));
        let mut conn = Self::connect_ws(port, &created.id, &ws_url)?;
        conn.provider = Some(provider);
        conn.wait_for_document_ready();
        Ok((port, created.id, created.url, conn))
    }

    pub fn connect_ws(port: u16, target_id: &str, ws_url: &str) -> Result<Self, String> {
        let client = CdpClient::connect(ws_url)?;
        Ok(Self {
            port,
            target_id: target_id.to_string(),
            client,
            pending_events: VecDeque::new(),
            provider: None,
        })
    }

    pub fn send_command(&mut self, method: &str, params: Value) -> Result<Value, String> {
        self.client
            .send_command_with_events(method, params, Some(&mut self.pending_events))
    }

    fn wait_for_document_ready(&mut self) {
        for _ in 0..16 {
            if let Ok(v) = self.eval_json(
                "(() => JSON.stringify({ ready: document.readyState, hasComposer: !!document.querySelector('textarea, div[contenteditable=\"true\"]') }))()",
            ) {
                let ready = v.get("ready").and_then(|s| s.as_str()).unwrap_or("");
                let has_composer = v.get("hasComposer").and_then(|b| b.as_bool()).unwrap_or(false);
                if ready == "complete" && has_composer {
                    break;
                }
            }
            std::thread::sleep(Duration::from_millis(250));
        }
    }

    pub fn navigate(&mut self, url: &str) -> Result<(), String> {
        if !self.provider.is_some_and(|p| p.is_allowed_url(url)) { return Err("Untrusted navigation".into()); }
        let _ = self.send_command("Page.enable", json!({}));
        let _ = self.send_command("Page.navigate", json!({ "url": url }))?;
        std::thread::sleep(Duration::from_millis(450));
        self.wait_for_document_ready();
        Ok(())
    }

    pub fn eval_json(&mut self, expression: &str) -> Result<Value, String> {
        if let Some(provider) = self.provider {
            let location = self.client.eval_json("JSON.stringify({url: window.location.href})")?;
            if !location.get("url").and_then(|v| v.as_str()).is_some_and(|url| provider.is_allowed_url(url)) {
                return Err("Browser left the trusted provider; action blocked".into());
            }
        }
        self.client
            .eval_json_with_events(expression, Some(&mut self.pending_events))
    }

    pub fn check_auth_cookies(
        &mut self,
        provider: ProviderType,
    ) -> Result<crate::types::ProviderAuthState, String> {
        self.client.check_auth_cookies(provider)
    }

    /// Uploads local files natively into a web AI provider via Chromium CDP `DOM.setFileInputFiles`
    /// while intercepting native OS file dialogs so no Windows modal ever pops up, followed by
    /// DataTransfer paste fallback (for images) and DOM verification. Calling with an empty `files` slice
    /// cleanly sweeps any stale or stuck attachment chips from prior turns.
    pub fn upload_files_real(
        &mut self,
        provider: ProviderType,
        files: &[(String, String)], // (sanitized_path, original_filename)
    ) -> Result<Value, String> {
        // Always remove leftover/stuck chips from prior aborted turns before touching the composer
        if let Ok(cleared) = self.eval_json(&DomExtScripts::clear_composer_attachments(false)) {
            if cleared.get("cleared").and_then(|v| v.as_u64()).unwrap_or(0) > 0 {
                std::thread::sleep(Duration::from_millis(200));
            }
        }
        if files.is_empty() {
            return Ok(json!({ "success": true, "verified": true, "matched_filenames": [], "target_id": self.target_id }));
        }
        let paths: Vec<String> = files.iter().map(|(p, _)| p.clone()).collect();
        let names: Vec<String> = files.iter().map(|(_, n)| n.clone()).collect();

        // Capture baseline count of preview chips/images before attaching
        let base_state = self
            .eval_json(&DomExtScripts::verify_uploaded_attachments(&[], 0))
            .unwrap_or_else(|_| json!({}));
        let base_count = base_state
            .get("preview_img_count")
            .and_then(|v| v.as_u64())
            .unwrap_or(0)
            + base_state
                .get("chip_count")
                .and_then(|v| v.as_u64())
                .unwrap_or(0);

        let _ = self.send_command("DOM.enable", json!({}));
        let _ = self.send_command("Page.enable", json!({}));
        self.pending_events.clear();
        let _ = self.send_command("Page.setInterceptFileChooserDialog", json!({ "enabled": true }));

        let op_res = (|| -> Result<(&'static str, Value), String> {
            // 1. Mark best composer `<input type="file">` in DOM if present
            let mut mark = self
                .eval_json(DomExtScripts::mark_best_file_input())
                .unwrap_or_else(|_| json!({ "found": false }));
            if mark.get("found").and_then(|v| v.as_bool()) != Some(true) {
                // Trigger lazy mount of file input via provider attach button while file dialog is intercepted!
                let _ = self.eval_json(&DomExtScripts::click_attach_trigger(provider));
                std::thread::sleep(Duration::from_millis(350));
                mark = self
                    .eval_json(DomExtScripts::mark_best_file_input())
                    .unwrap_or_else(|_| json!({ "found": false }));
            }

            let mut used_method = "DOM.setFileInputFiles";
            let mut cdp_set_ok = false;

            // Check if a fileChooserOpened event delivered a backendNodeId directly
            let chooser_backend_id = self
                .pending_events
                .iter()
                .rev()
                .find(|ev| ev.get("method").and_then(|m| m.as_str()) == Some("Page.fileChooserOpened"))
                .and_then(|ev| ev.get("params"))
                .and_then(|p| p.get("backendNodeId"))
                .and_then(|v| v.as_i64());

            if let Some(backend_id) = chooser_backend_id {
                if self
                    .send_command(
                        "DOM.setFileInputFiles",
                        json!({ "backendNodeId": backend_id, "files": paths }),
                    )
                    .is_ok()
                {
                    cdp_set_ok = true;
                }
            }

            if !cdp_set_ok && mark.get("found").and_then(|v| v.as_bool()) == Some(true) {
                let doc = self.send_command("DOM.getDocument", json!({ "depth": 2, "pierce": true }))?;
                let root_id = doc
                    .get("root")
                    .and_then(|r| r.get("nodeId"))
                    .and_then(|v| v.as_i64())
                    .ok_or_else(|| "Missing DOM root nodeId".to_string())?;

                let target_node = self
                    .send_command(
                        "DOM.querySelector",
                        json!({ "nodeId": root_id, "selector": "input[type=\"file\"][data-gc-upload-target=\"1\"]" }),
                    )
                    .ok()
                    .and_then(|v| v.get("nodeId").and_then(|n| n.as_i64()))
                    .filter(|&id| id > 0)
                    .or_else(|| {
                        self.send_command(
                            "DOM.querySelector",
                            json!({ "nodeId": root_id, "selector": "input[type=\"file\"]" }),
                        )
                        .ok()
                        .and_then(|v| v.get("nodeId").and_then(|n| n.as_i64()))
                        .filter(|&id| id > 0)
                    });

                if let Some(nid) = target_node {
                    // DOM.setFileInputFiles automatically fires Chromium's native input/change events;
                    // do not fire duplicate JS events right away or React uploaders double-upload.
                    self.send_command("DOM.setFileInputFiles", json!({ "nodeId": nid, "files": paths }))?;
                    cdp_set_ok = true;
                }
            }

            // Fallback: DataTransfer clipboard paste for images/files up to 8 MiB if no `<input type="file">` accepted it
            if !cdp_set_ok {
                used_method = "DataTransfer.paste";
                for (path_s, orig_name) in files {
                    let meta = std::fs::metadata(path_s).map_err(|e| format!("Upload read metadata err: {}", e))?;
                    if meta.len() > 8 * 1024 * 1024 {
                        return Err(format!(
                            "Provider '{}' has no accessible file input element and '{}' exceeds paste fallback limit.",
                            provider.display_name(),
                            orig_name
                        ));
                    }
                    let raw = std::fs::read(path_s).map_err(|e| format!("Upload read err: {}", e))?;
                    let ext = Path::new(orig_name)
                        .extension()
                        .and_then(|e| e.to_str())
                        .unwrap_or("bin")
                        .to_ascii_lowercase();
                    let mime = crate::attachments::is_supported_extension(&ext)
                        .map(|(_, m)| m)
                        .unwrap_or("application/octet-stream");
                    let b64 = base64_encode(&raw);
                    let _ = self.eval_json(&DomExtScripts::paste_file_via_datatransfer(orig_name, mime, &b64))?;
                }
            }

            // Poll up to 30 seconds for real DOM upload acceptance & S3/CDN readiness
            let mut last_verify = json!({ "verified": false });
            let mut did_dispatch_fallback = false;
            for iter in 0..75 {
                std::thread::sleep(Duration::from_millis(400));
                if let Ok(v) = self.eval_json(&DomExtScripts::verify_uploaded_attachments(
                    &names,
                    base_count as usize,
                )) {
                    if let Some(err) = v.get("error").and_then(|e| e.as_str()).filter(|s| !s.is_empty()) {
                        return Err(format!("Provider rejected attachment: {}", err));
                    }
                    last_verify = v.clone();
                    if v.get("verified").and_then(|b| b.as_bool()) == Some(true) {
                        return Ok((used_method, last_verify));
                    }
                    let imgs = v.get("preview_img_count").and_then(|n| n.as_u64()).unwrap_or(0);
                    let chips = v.get("chip_count").and_then(|n| n.as_u64()).unwrap_or(0);
                    let pending = v.get("pending").and_then(|b| b.as_bool()).unwrap_or(false);
                    if iter == 2 && cdp_set_ok && !did_dispatch_fallback && imgs == 0 && chips == 0 && !pending {
                        did_dispatch_fallback = true;
                        let _ = self.eval_json(DomExtScripts::dispatch_file_input_events());
                    }
                }
            }
            Ok((used_method, last_verify))
        })();

        let _ = self.send_command("Page.setInterceptFileChooserDialog", json!({ "enabled": false }));

        match op_res {
            Ok((method, verify_data)) => {
                let verified = verify_data
                    .get("verified")
                    .and_then(|b| b.as_bool())
                    .unwrap_or(false);
                if !verified {
                    return Err(format!(
                        "Attachment upload to {} was not confirmed by page UI (no preview/chip detected within timeout).",
                        provider.display_name()
                    ));
                }
                Ok(json!({
                    "success": true,
                    "verified": true,
                    "method": method,
                    "matched_filenames": verify_data.get("matched_filenames").cloned().unwrap_or(json!(names)),
                    "target_id": self.target_id,
                }))
            }
            Err(e) => Err(e),
        }
    }
}

fn open_new_tab_http(port: u16, url: &str) -> Result<CdpTarget, String> {
    let encoded: String = url
        .chars()
        .map(|c| match c {
            ' ' => "%20".to_string(),
            '?' => "%3F".to_string(),
            '&' => "%26".to_string(),
            '#' => "%23".to_string(),
            _ => c.to_string(),
        })
        .collect();
    let path = format!("/json/new?{}", encoded);
    for method in ["PUT", "GET"] {
        let addr: SocketAddr = format!("127.0.0.1:{}", port)
            .parse()
            .map_err(|e| format!("Invalid CDP port addr: {}", e))?;
        let mut s = TcpStream::connect_timeout(&addr, Duration::from_secs(2))
            .map_err(|e| format!("CDP /json/new connect failed: {}", e))?;
        let _ = s.set_read_timeout(Some(Duration::from_secs(4)));
        let req = format!(
            "{} {} HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nConnection: close\r\n\r\n",
            method, path, port
        );
        if s.write_all(req.as_bytes()).is_err() {
            continue;
        }
        let mut raw = Vec::new();
        let _ = s.read_to_end(&mut raw);
        let text = String::from_utf8_lossy(&raw);
        if let Some((_, body)) = text.split_once("\r\n\r\n") {
            let trimmed = body.trim();
            // Handle chunked HTTP response body if DevTools returned Transfer-Encoding: chunked
            let json_candidate = if trimmed.starts_with('{') {
                trimmed.to_string()
            } else if let Some(first_brace) = trimmed.find('{') {
                if let Some(last_brace) = trimmed.rfind('}') {
                    trimmed[first_brace..=last_brace].to_string()
                } else {
                    trimmed.to_string()
                }
            } else {
                trimmed.to_string()
            };
            if let Ok(target) = serde_json::from_str::<CdpTarget>(&json_candidate) {
                return Ok(target);
            }
        }
    }
    Err(format!("Failed creating dedicated browser tab for '{}' on port {}", url, port))
}
