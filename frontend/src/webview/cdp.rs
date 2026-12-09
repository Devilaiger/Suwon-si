//! Lightweight loopback Chrome DevTools Protocol (CDP) bridge for Edge/Chromium WebViews.
//! Uses std::net::TcpStream exclusively against 127.0.0.1 with zero extra dependencies.

use std::collections::VecDeque;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::Path;
use std::time::Duration;

use serde::Deserialize;

use crate::types::ProviderAuthState;
use crate::webview::types::ProviderType;
use crate::webview::verifier::SessionVerifier;

#[derive(Debug, Clone, Deserialize)]
pub struct CdpTarget {
    pub id: String,
    #[serde(rename = "type")]
    pub target_type: String,
    pub title: String,
    pub url: String,
    #[serde(rename = "webSocketDebuggerUrl")]
    pub web_socket_debugger_url: Option<String>,
}

/// Reads the dynamically assigned DevTools debugging port from `<profile_dir>/DevToolsActivePort`.
pub fn read_devtools_port(profile_dir: &Path) -> Option<u16> {
    read_devtools_port_and_path(profile_dir).map(|(p, _)| p)
}

/// Reads both the DevTools debugging port and browser WebSocket path from `<profile_dir>/DevToolsActivePort`.
pub fn read_devtools_port_and_path(profile_dir: &Path) -> Option<(u16, String)> {
    let port_file = profile_dir.join("DevToolsActivePort");
    let content = std::fs::read_to_string(port_file).ok()?;
    let mut lines = content.lines();
    let port = lines.next()?.trim().parse::<u16>().ok()?;
    let path = lines
        .next()
        .map(str::trim)
        .filter(|s| s.starts_with('/'))
        .unwrap_or("/devtools/browser")
        .to_string();
    Some((port, path))
}

/// Checks if a live CDP endpoint is accepting connections on the profile's DevTools port.
pub fn is_cdp_alive(profile_dir: &Path) -> Option<u16> {
    let port = read_devtools_port(profile_dir)?;
    let addr: SocketAddr = format!("127.0.0.1:{}", port).parse().ok()?;
    if TcpStream::connect_timeout(&addr, Duration::from_millis(350)).is_ok() {
        Some(port)
    } else {
        None
    }
}

/// Requests graceful browser shutdown over the profile's loopback CDP browser WebSocket (`Browser.close`).
pub fn close_browser_gracefully(profile_dir: &Path) -> Result<(), String> {
    let (port, path) = read_devtools_port_and_path(profile_dir)
        .ok_or_else(|| "DevToolsActivePort missing for graceful close".to_string())?;
    let ws_url = format!("ws://127.0.0.1:{}{}", port, path);
    let mut client = CdpClient::connect(&ws_url)?;
    let _ = client.stream.set_read_timeout(Some(Duration::from_millis(1200)));
    let _ = client.send_command("Browser.close", serde_json::json!({}));
    Ok(())
}

/// Waits until no live CDP socket responds AND `<profile_dir>/lockfile` is released (or cleanly removable).
pub fn wait_for_profile_lock_release(profile_dir: &Path, timeout_ms: u64) -> bool {
    let deadline = std::time::Instant::now() + Duration::from_millis(timeout_ms);
    let lockfile = profile_dir.join("lockfile");
    let devtools_port = profile_dir.join("DevToolsActivePort");

    loop {
        let cdp_up = is_cdp_alive(profile_dir).is_some();
        let lock_held = if lockfile.exists() {
            // On Windows, an active Edge instance holds `lockfile` with an exclusive sharing lock.
            // Try opening with write access; if it succeeds, no live browser holds it and it is stale.
            match std::fs::OpenOptions::new().write(true).open(&lockfile) {
                Ok(_) => {
                    let _ = std::fs::remove_file(&lockfile);
                    false
                }
                Err(_) => true,
            }
        } else {
            false
        };

        if !cdp_up && !lock_held {
            if devtools_port.exists() {
                let _ = std::fs::remove_file(&devtools_port);
            }
            return true;
        }
        if std::time::Instant::now() >= deadline {
            return false;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// Lists open CDP page targets from `http://127.0.0.1:<port>/json/list`.
pub fn list_targets(port: u16) -> Result<Vec<CdpTarget>, String> {
    let addr: SocketAddr = format!("127.0.0.1:{}", port)
        .parse()
        .map_err(|e| format!("Invalid CDP address: {}", e))?;
    let mut stream = TcpStream::connect_timeout(&addr, Duration::from_secs(2))
        .map_err(|e| format!("CDP port {} unreachable: {}", port, e))?;
    let _ = stream.set_read_timeout(Some(Duration::from_secs(3)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(2)));

    let req = format!(
        "GET /json/list HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nConnection: close\r\n\r\n",
        port
    );
    stream
        .write_all(req.as_bytes())
        .map_err(|e| format!("Failed writing CDP /json/list: {}", e))?;

    let mut raw = Vec::new();
    let _ = stream.read_to_end(&mut raw);
    let text = String::from_utf8_lossy(&raw);
    let body = text
        .split_once("\r\n\r\n")
        .map(|(_, b)| b.trim())
        .unwrap_or(text.trim());

    serde_json::from_str::<Vec<CdpTarget>>(body)
        .map_err(|e| format!("Failed parsing CDP target list: {}", e))
}

/// Selects the best matching page target for a given provider.
pub fn pick_provider_target<'a>(
    targets: &'a [CdpTarget],
    provider: ProviderType,
) -> Option<&'a CdpTarget> {
    let domains = SessionVerifier::allowed_cookie_domains(provider);
    targets
        .iter()
        .find(|t| {
            t.target_type == "page"
                && t.web_socket_debugger_url.is_some()
                && domains.iter().any(|d| t.url.to_lowercase().contains(d))
        })
        .or_else(|| {
            targets
                .iter()
                .find(|t| t.target_type == "page" && t.web_socket_debugger_url.is_some())
        })
}

pub struct CdpClient {
    stream: TcpStream,
    next_id: u64,
}

impl CdpClient {
    /// Connects to a loopback `ws://127.0.0.1:<port>/devtools/...` WebSocket debugger URL.
    pub fn connect(ws_url: &str) -> Result<Self, String> {
        let stripped = ws_url
            .strip_prefix("ws://")
            .ok_or_else(|| format!("Unsupported CDP WebSocket scheme: {}", ws_url))?;
        let (host_port, path) = match stripped.find('/') {
            Some(idx) => (&stripped[..idx], &stripped[idx..]),
            None => (stripped, "/"),
        };
        if !host_port.starts_with("127.0.0.1:") && !host_port.starts_with("localhost:") {
            return Err("Refusing non-loopback CDP connection".into());
        }

        let addr: SocketAddr = host_port
            .parse()
            .map_err(|e| format!("Invalid CDP socket '{}': {}", host_port, e))?;
        let mut stream = TcpStream::connect_timeout(&addr, Duration::from_secs(2))
            .map_err(|e| format!("CDP WebSocket connect error: {}", e))?;
        let _ = stream.set_read_timeout(Some(Duration::from_secs(12)));
        let _ = stream.set_write_timeout(Some(Duration::from_secs(4)));

        let handshake = format!(
            "GET {} HTTP/1.1\r\nHost: {}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Key: ZGV2aWxjb2Fpb3NjaGF0MQ==\r\nSec-WebSocket-Version: 13\r\n\r\n",
            path, host_port
        );
        stream
            .write_all(handshake.as_bytes())
            .map_err(|e| format!("CDP handshake write error: {}", e))?;

        let mut reader = BufReader::new(&mut stream);
        let mut status_line = String::new();
        reader
            .read_line(&mut status_line)
            .map_err(|e| format!("CDP handshake read error: {}", e))?;
        if !status_line.contains("101") {
            return Err(format!("CDP upgrade rejected: {}", status_line.trim()));
        }

        loop {
            let mut line = String::new();
            reader
                .read_line(&mut line)
                .map_err(|e| format!("CDP header read error: {}", e))?;
            if line == "\r\n" || line.is_empty() {
                break;
            }
        }
        drop(reader);

        Ok(Self { stream, next_id: 1 })
    }

    /// Discovers and connects to the active CDP page for a provider profile.
    pub fn connect_for_profile(
        profile_dir: &Path,
        provider: ProviderType,
    ) -> Result<(u16, String, Self), String> {
        let port = is_cdp_alive(profile_dir)
            .ok_or_else(|| "No active DevToolsActivePort found for profile".to_string())?;
        let targets = list_targets(port)?;
        let target = pick_provider_target(&targets, provider)
            .ok_or_else(|| format!("No active page target for {}", provider.as_str()))?;
        let ws_url = target
            .web_socket_debugger_url
            .as_deref()
            .ok_or_else(|| "Target missing webSocketDebuggerUrl".to_string())?;
        let client = Self::connect(ws_url)?;
        Ok((port, target.url.clone(), client))
    }

    /// Evaluates a JavaScript expression in the page and returns its JSON-decoded value.
    pub fn eval_json(&mut self, expression: &str) -> Result<serde_json::Value, String> {
        self.eval_json_with_events(expression, None)
    }

    /// Evaluates a JavaScript expression while optionally capturing async CDP events (e.g. `Page.fileChooserOpened`).
    pub fn eval_json_with_events(
        &mut self,
        expression: &str,
        events: Option<&mut VecDeque<serde_json::Value>>,
    ) -> Result<serde_json::Value, String> {
        let resp = self.send_command_with_events(
            "Runtime.evaluate",
            serde_json::json!({
                "expression": expression,
                "returnByValue": true,
                "awaitPromise": true
            }),
            events,
        )?;

        if let Some(exc) = resp.pointer("/exceptionDetails/text") {
            return Err(format!("JS evaluation exception: {}", exc));
        }

        let val = resp
            .pointer("/result/value")
            .cloned()
            .unwrap_or(serde_json::Value::Null);

        if let Some(s) = val.as_str() {
            if let Ok(parsed) = serde_json::from_str::<serde_json::Value>(s) {
                return Ok(parsed);
            }
        }
        Ok(val)
    }

    /// Navigates the live target page via `Page.navigate`.
    pub fn navigate(&mut self, url: &str) -> Result<(), String> {
        let _ = self.send_command("Page.enable", serde_json::json!({}));
        self.send_command("Page.navigate", serde_json::json!({ "url": url }))?;
        Ok(())
    }

    /// Validates provider authentication cookies in-memory via CDP without storing or exposing values.
    pub fn check_auth_cookies(&mut self, provider: ProviderType) -> Result<ProviderAuthState, String> {
        let resp = self.send_command("Network.getAllCookies", serde_json::json!({}))
            .or_else(|_| self.send_command("Network.getCookies", serde_json::json!({})))?;

        let cookies = resp
            .get("cookies")
            .and_then(|v| v.as_array())
            .ok_or_else(|| "CDP cookie list missing".to_string())?;

        let now_unix = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs_f64();

        let meta_iter = cookies.iter().filter_map(|c| {
            let domain = c.get("domain")?.as_str()?;
            let name = c.get("name")?.as_str()?;
            let expires = c.get("expires").and_then(|e| e.as_f64());
            let is_session = c.get("session").and_then(|s| s.as_bool()).unwrap_or(false);
            let unexpired = is_session || match expires {
                None => true,
                Some(exp) if exp <= 0.0 => true,
                Some(exp) => exp > now_unix,
            };
            Some((domain, name, unexpired))
        });

        Ok(SessionVerifier::evaluate_cookie_tuples(meta_iter, provider))
    }

    pub fn send_command(
        &mut self,
        method: &str,
        params: serde_json::Value,
    ) -> Result<serde_json::Value, String> {
        self.send_command_with_events(method, params, None)
    }

    /// Sends a CDP JSON-RPC command and waits up to 12 seconds for its matching reply,
    /// optionally buffering interleaved async CDP events into `events`.
    pub fn send_command_with_events(
        &mut self,
        method: &str,
        params: serde_json::Value,
        mut events: Option<&mut VecDeque<serde_json::Value>>,
    ) -> Result<serde_json::Value, String> {
        let id = self.next_id;
        self.next_id += 1;

        let payload = serde_json::json!({
            "id": id,
            "method": method,
            "params": params
        })
        .to_string();

        self.write_frame(0x1, payload.as_bytes())?;

        let deadline = std::time::Instant::now() + Duration::from_secs(12);
        while std::time::Instant::now() < deadline {
            let msg = self.read_text_message()?;
            if msg.is_empty() {
                continue;
            }
            let val: serde_json::Value = serde_json::from_str(&msg)
                .map_err(|e| format!("Invalid CDP JSON: {}", e))?;
            if val.get("id").and_then(|v| v.as_u64()) == Some(id) {
                if let Some(err) = val.get("error") {
                    return Err(format!("CDP error on {}: {}", method, err));
                }
                return Ok(val.get("result").cloned().unwrap_or(serde_json::Value::Null));
            }
            if val.get("method").is_some() {
                if let Some(buf) = events.as_deref_mut() {
                    if buf.len() > 64 {
                        buf.pop_front();
                    }
                    buf.push_back(val);
                }
            }
        }
        Err(format!("Timed out waiting for CDP response to {}", method))
    }

    fn write_frame(&mut self, opcode: u8, data: &[u8]) -> Result<(), String> {
        let mut frame = Vec::with_capacity(14 + data.len());
        frame.push(0x80 | (opcode & 0x0f));

        let len = data.len();
        if len < 126 {
            frame.push(0x80 | (len as u8));
        } else if len <= u16::MAX as usize {
            frame.push(0x80 | 126);
            frame.extend_from_slice(&(len as u16).to_be_bytes());
        } else {
            frame.push(0x80 | 127);
            frame.extend_from_slice(&(len as u64).to_be_bytes());
        }

        let mask = [0x37u8, 0xfa, 0x21, 0x3d];
        frame.extend_from_slice(&mask);
        for (i, &b) in data.iter().enumerate() {
            frame.push(b ^ mask[i % 4]);
        }

        self.stream
            .write_all(&frame)
            .map_err(|e| format!("CDP write error: {}", e))
    }

    fn read_text_message(&mut self) -> Result<String, String> {
        let mut buf = Vec::new();
        loop {
            let mut hdr = [0u8; 2];
            self.stream
                .read_exact(&mut hdr)
                .map_err(|e| format!("CDP read error: {}", e))?;
            let fin = (hdr[0] & 0x80) != 0;
            let opcode = hdr[0] & 0x0f;
            let masked = (hdr[1] & 0x80) != 0;
            let len_code = hdr[1] & 0x7f;

            let payload_len: usize = match len_code {
                126 => {
                    let mut ext = [0u8; 2];
                    self.stream
                        .read_exact(&mut ext)
                        .map_err(|e| format!("CDP length read error: {}", e))?;
                    u16::from_be_bytes(ext) as usize
                }
                127 => {
                    let mut ext = [0u8; 8];
                    self.stream
                        .read_exact(&mut ext)
                        .map_err(|e| format!("CDP length64 read error: {}", e))?;
                    u64::from_be_bytes(ext) as usize
                }
                n => n as usize,
            };

            let mut mask_key = [0u8; 4];
            if masked {
                self.stream
                    .read_exact(&mut mask_key)
                    .map_err(|e| format!("CDP mask read error: {}", e))?;
            }

            let mut payload = vec![0u8; payload_len];
            if payload_len > 0 {
                self.stream
                    .read_exact(&mut payload)
                    .map_err(|e| format!("CDP payload read error: {}", e))?;
                if masked {
                    for (i, b) in payload.iter_mut().enumerate() {
                        *b ^= mask_key[i % 4];
                    }
                }
            }

            match opcode {
                0x8 => return Err("CDP WebSocket closed by browser".into()),
                0x9 => {
                    let _ = self.write_frame(0xA, &payload);
                    continue;
                }
                0xA => continue,
                0x1 | 0x0 => {
                    buf.extend_from_slice(&payload);
                    if fin {
                        return String::from_utf8(buf)
                            .map_err(|e| format!("Invalid UTF-8 from CDP: {}", e));
                    }
                }
                _ => continue,
            }
        }
    }
}

