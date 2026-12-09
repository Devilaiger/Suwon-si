use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashSet;
use std::time::Duration;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum LocalProviderPreset {
    Ollama,
    LmStudio,
    LlamaCpp,
    Vllm,
    LocalAi,
    SovereignRtx,
    Custom,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum LocalProtocol {
    OllamaNative,
    OpenAiCompatible,
}

impl LocalProtocol {
    pub fn label(self) -> &'static str {
        match self {
            LocalProtocol::OllamaNative => "Ollama Native (/api/tags, /api/chat)",
            LocalProtocol::OpenAiCompatible => "OpenAI-Compatible (/v1/models, /v1/chat/completions)",
        }
    }

    pub fn short_label(self) -> &'static str {
        match self {
            LocalProtocol::OllamaNative => "Ollama Native",
            LocalProtocol::OpenAiCompatible => "OpenAI-Compatible",
        }
    }
}

pub struct PresetSpec {
    pub preset: LocalProviderPreset,
    pub id: &'static str,
    pub display_name: &'static str,
    pub default_url: &'static str,
    pub default_protocol: LocalProtocol,
    pub badge: &'static str,
    pub default_model: &'static str,
}

pub const ALL_LOCAL_PRESETS: [LocalProviderPreset; 7] = [
    LocalProviderPreset::Ollama,
    LocalProviderPreset::LmStudio,
    LocalProviderPreset::LlamaCpp,
    LocalProviderPreset::Vllm,
    LocalProviderPreset::LocalAi,
    LocalProviderPreset::SovereignRtx,
    LocalProviderPreset::Custom,
];

impl LocalProviderPreset {
    pub fn from_index(idx: usize) -> Self {
        ALL_LOCAL_PRESETS.get(idx).copied().unwrap_or(Self::Ollama)
    }

    pub fn to_index(self) -> usize {
        ALL_LOCAL_PRESETS
            .iter()
            .position(|p| *p == self)
            .unwrap_or(0)
    }

    pub fn spec(self) -> PresetSpec {
        match self {
            Self::Ollama => PresetSpec {
                preset: Self::Ollama,
                id: "ollama",
                display_name: "Ollama",
                default_url: "http://localhost:11434",
                default_protocol: LocalProtocol::OllamaNative,
                badge: "Ollama",
                default_model: "llama3.3:latest",
            },
            Self::LmStudio => PresetSpec {
                preset: Self::LmStudio,
                id: "lmstudio",
                display_name: "LM Studio",
                default_url: "http://localhost:1234",
                default_protocol: LocalProtocol::OpenAiCompatible,
                badge: "LM Studio",
                default_model: "local-model",
            },
            Self::LlamaCpp => PresetSpec {
                preset: Self::LlamaCpp,
                id: "llamacpp",
                display_name: "llama.cpp server",
                default_url: "http://127.0.0.1:8080",
                default_protocol: LocalProtocol::OpenAiCompatible,
                badge: "llama.cpp",
                default_model: "default",
            },
            Self::Vllm => PresetSpec {
                preset: Self::Vllm,
                id: "vllm",
                display_name: "vLLM",
                default_url: "http://127.0.0.1:8000",
                default_protocol: LocalProtocol::OpenAiCompatible,
                badge: "vLLM",
                default_model: "Qwen/Qwen2.5-7B-Instruct",
            },
            Self::LocalAi => PresetSpec {
                preset: Self::LocalAi,
                id: "localai",
                display_name: "LocalAI",
                default_url: "http://127.0.0.1:8080",
                default_protocol: LocalProtocol::OpenAiCompatible,
                badge: "LocalAI",
                default_model: "gpt-4o-mini",
            },
            Self::SovereignRtx => PresetSpec {
                preset: Self::SovereignRtx,
                id: "sovereign",
                display_name: "Sovereign RTX",
                default_url: "http://127.0.0.1:11434",
                default_protocol: LocalProtocol::OllamaNative,
                badge: "Sovereign",
                default_model: "llama3.3:latest",
            },
            Self::Custom => PresetSpec {
                preset: Self::Custom,
                id: "custom",
                display_name: "Custom Local Endpoint",
                default_url: "http://127.0.0.1:8000",
                default_protocol: LocalProtocol::OpenAiCompatible,
                badge: "Custom",
                default_model: "",
            },
        }
    }
}

#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct ModelCapabilities {
    pub streaming: bool,
    pub tools: bool,
    pub vision: bool,
    pub thinking: bool,
    pub context_length: u32,
    #[serde(default)]
    pub audio: bool,
    #[serde(default)]
    pub video: bool,
    #[serde(default = "default_true_cap")]
    pub documents: bool,
    #[serde(default)]
    pub vision_probed: Option<bool>,
    #[serde(default)]
    pub tools_probed: Option<bool>,
    #[serde(default)]
    pub manual_override: bool,
    #[serde(default)]
    pub loaded_instance_id: Option<String>,
    #[serde(default = "default_concurrency_cap")]
    pub max_concurrent_requests: u32,
}

fn default_true_cap() -> bool {
    true
}

fn default_concurrency_cap() -> u32 {
    2
}

impl Default for ModelCapabilities {
    fn default() -> Self {
        Self {
            streaming: true,
            tools: false,
            vision: false,
            thinking: false,
            context_length: 32768,
            audio: false,
            video: false,
            documents: true,
            vision_probed: None,
            tools_probed: None,
            manual_override: false,
            loaded_instance_id: None,
            max_concurrent_requests: 2,
        }
    }
}

#[derive(Clone, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub struct DiscoveredLocalModel {
    pub id: String,
    pub display_name: String,
    pub parameter_size: Option<String>,
    pub context_length: Option<u32>,
    pub capabilities: ModelCapabilities,
    #[serde(default)]
    pub loaded_instances: Vec<String>,
    #[serde(default)]
    pub quantization: Option<String>,
    #[serde(default)]
    pub parallel_slots: Option<u32>,
    #[serde(default)]
    pub probe_source: String,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct LocalCompletionOutcome {
    pub text: String,
    pub thinking_text: String,
    pub generation_status: String,
    pub tool_calls: Vec<crate::types::LocalToolCallRecord>,
    pub tool_results: Vec<crate::types::LocalToolResultRecord>,
    pub provider_metadata: Option<Value>,
    pub interrupted: bool,
    pub interrupt_reason: Option<String>,
    pub used_non_stream_fallback: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum LocalStreamEvent {
    ThinkingStarted,
    ThinkingDelta { delta: String },
    ThinkingCompleted,
    ResponseStarted,
    ResponseDelta { delta: String },
    ResponseCompleted,
    ToolCallStarted { id: String, name: String },
    ToolCallArgumentsDelta { id: String, delta: String },
    ToolCallCompleted { id: String, name: String, arguments: String },
    ToolResult { id: String, name: String, content: String },
    StreamInterrupted { reason: String },
    GenerationFailed { error: String },
    GenerationCancelled,
}

#[derive(Clone, Debug, Default)]
pub struct LocalStreamBuffers {
    pub thinking_buffer: String,
    pub final_response_buffer: String,
    pub tool_call_buffer: Vec<crate::types::LocalToolCallRecord>,
    pub tool_result_buffer: Vec<crate::types::LocalToolResultRecord>,
    pub generation_status: String,
    pub provider_metadata: Option<Value>,
    pub thinking_started: bool,
    pub thinking_completed: bool,
    pub response_started: bool,
    pub response_completed: bool,
}

impl LocalStreamBuffers {
    pub fn apply_event(&mut self, ev: &LocalStreamEvent) {
        match ev {
            LocalStreamEvent::ThinkingStarted => {
                self.thinking_started = true;
                if self.generation_status.is_empty() {
                    self.generation_status = "thinking".into();
                }
            }
            LocalStreamEvent::ThinkingDelta { delta } => {
                self.thinking_started = true;
                if self.generation_status.is_empty() {
                    self.generation_status = "thinking".into();
                }
                self.thinking_buffer.push_str(delta);
            }
            LocalStreamEvent::ThinkingCompleted => {
                if self.thinking_started {
                    self.thinking_completed = true;
                }
            }
            LocalStreamEvent::ResponseStarted => {
                if self.thinking_started && !self.thinking_completed {
                    self.thinking_completed = true;
                }
                self.response_started = true;
                self.generation_status = "streaming".into();
            }
            LocalStreamEvent::ResponseDelta { delta } => {
                if self.thinking_started && !self.thinking_completed {
                    self.thinking_completed = true;
                }
                self.response_started = true;
                self.generation_status = "streaming".into();
                self.final_response_buffer.push_str(delta);
            }
            LocalStreamEvent::ResponseCompleted => {
                if self.response_started {
                    self.response_completed = true;
                }
                if self.generation_status == "streaming" || self.generation_status == "thinking" || self.generation_status.is_empty() {
                    self.generation_status = "completed".into();
                }
            }
            LocalStreamEvent::ToolCallStarted { id, name } => {
                if self.thinking_started && !self.thinking_completed {
                    self.thinking_completed = true;
                }
                if let Some(existing) = self.tool_call_buffer.iter_mut().find(|tc| tc.id == *id) {
                    if existing.name.is_empty() && !name.is_empty() {
                        existing.name = name.clone();
                    }
                } else {
                    self.tool_call_buffer.push(crate::types::LocalToolCallRecord {
                        id: id.clone(),
                        name: name.clone(),
                        arguments: String::new(),
                        status: "started".into(),
                    });
                }
            }
            LocalStreamEvent::ToolCallArgumentsDelta { id, delta } => {
                if let Some(existing) = self.tool_call_buffer.iter_mut().find(|tc| tc.id == *id) {
                    existing.arguments.push_str(delta);
                } else {
                    self.tool_call_buffer.push(crate::types::LocalToolCallRecord {
                        id: id.clone(),
                        name: String::new(),
                        arguments: delta.clone(),
                        status: "streaming".into(),
                    });
                }
            }
            LocalStreamEvent::ToolCallCompleted { id, name, arguments } => {
                if let Some(existing) = self.tool_call_buffer.iter_mut().find(|tc| tc.id == *id) {
                    if !name.is_empty() {
                        existing.name = name.clone();
                    }
                    if !arguments.is_empty() && existing.arguments.is_empty() {
                        existing.arguments = arguments.clone();
                    }
                    existing.status = "completed".into();
                } else {
                    self.tool_call_buffer.push(crate::types::LocalToolCallRecord {
                        id: id.clone(),
                        name: name.clone(),
                        arguments: arguments.clone(),
                        status: "completed".into(),
                    });
                }
            }
            LocalStreamEvent::ToolResult { id, name, content } => {
                self.tool_result_buffer.push(crate::types::LocalToolResultRecord {
                    id: id.clone(),
                    name: name.clone(),
                    content: content.clone(),
                });
            }
            LocalStreamEvent::StreamInterrupted { .. } => {
                self.generation_status = "interrupted".into();
            }
            LocalStreamEvent::GenerationFailed { .. } => {
                self.generation_status = "failed".into();
            }
            LocalStreamEvent::GenerationCancelled => {
                self.generation_status = "cancelled".into();
            }
        }
    }

    pub fn has_any_output(&self) -> bool {
        !self.final_response_buffer.trim().is_empty()
            || !self.thinking_buffer.trim().is_empty()
            || !self.tool_call_buffer.is_empty()
            || !self.tool_result_buffer.is_empty()
    }
}

#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct LocalAttachmentImage {
    pub mime_type: String,
    pub base64_data: String,
}

#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct LocalModelProfile {
    pub id: String,
    pub preset: LocalProviderPreset,
    pub protocol: LocalProtocol,
    pub endpoint_url: String,
    pub model_id: String,
    pub display_name: String,
    pub handle: String,
    pub description: String,
    pub avatar: String,
    pub capabilities: ModelCapabilities,
    pub has_api_key: bool,
    pub status: String,
    pub last_error: Option<String>,
    pub updated_at_ms: i64,
}

impl LocalModelProfile {
    /// Deterministic identifier for the shared provider connection (protocol + host + port + path),
    /// allowing multiple distinct AI model profiles/instances to share one server cleanly.
    pub fn provider_connection_id(&self) -> String {
        let base = self.endpoint_url.trim().trim_end_matches('/').to_ascii_lowercase();
        let slug: String = base
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
            .collect();
        let compact: String = slug
            .split('-')
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join("-");
        let p = match self.protocol {
            LocalProtocol::OllamaNative => "ollama",
            LocalProtocol::OpenAiCompatible => "openai",
        };
        format!("prov-{}-{}", p, compact)
    }

    pub fn effective_concurrency_limit(&self) -> u32 {
        self.capabilities.max_concurrent_requests.max(1).min(16)
    }

    pub fn runtime_model_identifier(&self) -> &str {
        self.capabilities
            .loaded_instance_id
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or(&self.model_id)
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct NormalizedEndpoint {
    pub base_url: String,
    pub scheme: String,
    pub host: String,
    pub port: Option<u16>,
    pub path_prefix: String,
    pub is_loopback: bool,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum LocalEndpointError {
    InvalidUrl(String),
    Unreachable(String),
    Timeout(String),
    Unauthorized(String),
    ProtocolMismatch(String),
    InvalidResponse(String),
    HttpStatus(u16, String),
}

impl LocalEndpointError {
    pub fn user_message(&self) -> String {
        match self {
            Self::InvalidUrl(m)
            | Self::Unreachable(m)
            | Self::Timeout(m)
            | Self::Unauthorized(m)
            | Self::ProtocolMismatch(m)
            | Self::InvalidResponse(m) => m.clone(),
            Self::HttpStatus(code, m) => format!("HTTP {}: {}", code, m),
        }
    }
}

pub fn is_loopback_host(host: &str) -> bool {
    let clean = host.trim().trim_start_matches('[').trim_end_matches(']').to_ascii_lowercase();
    clean == "localhost"
        || clean == "127.0.0.1"
        || clean == "::1"
        || clean == "0.0.0.0"
        || clean.ends_with(".localhost")
}

/// Validates and normalizes any user-supplied local/custom HTTP(S) inference endpoint URL.
/// Supports `localhost`, `127.0.0.1`, `[::1]`, custom ports, and optional base paths.
pub fn validate_and_normalize_endpoint_url(
    raw: &str,
    allow_non_loopback: bool,
) -> Result<NormalizedEndpoint, LocalEndpointError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(LocalEndpointError::InvalidUrl(
            "Enter an inference endpoint URL (e.g. http://localhost:11434 or http://127.0.0.1:8080).".into(),
        ));
    }

    let with_scheme = if trimmed.contains("://") {
        trimmed.to_string()
    } else {
        format!("http://{}", trimmed)
    };

    let parsed = reqwest::Url::parse(&with_scheme).map_err(|e| {
        LocalEndpointError::InvalidUrl(format!("Invalid endpoint URL: {}", e))
    })?;

    let scheme = parsed.scheme().to_ascii_lowercase();
    if scheme != "http" && scheme != "https" {
        return Err(LocalEndpointError::InvalidUrl(format!(
            "Unsupported URL scheme '{}': only http:// and https:// are permitted.",
            scheme
        )));
    }
    if !parsed.username().is_empty() || parsed.password().is_some() {
        return Err(LocalEndpointError::InvalidUrl(
            "Do not embed credentials inside the URL. Use the API Key field instead.".into(),
        ));
    }

    let host_str = parsed.host_str().ok_or_else(|| {
        LocalEndpointError::InvalidUrl("Endpoint URL is missing a hostname or IP.".into())
    })?;
    let host_formatted = if host_str.contains(':') && !host_str.starts_with('[') {
        format!("[{}]", host_str)
    } else {
        host_str.to_string()
    };

    let loopback = is_loopback_host(host_str);
    if !loopback && !allow_non_loopback {
        return Err(LocalEndpointError::InvalidUrl(format!(
            "Host '{}' is non-local. Enable 'Allow LAN / non-loopback host' to connect remote endpoints.",
            host_str
        )));
    }

    let port = parsed.port();
    let path_trimmed = parsed.path().trim_end_matches('/');
    let path_prefix = if path_trimmed == "/" {
        String::new()
    } else {
        path_trimmed.to_string()
    };

    let port_part = port.map(|p| format!(":{}", p)).unwrap_or_default();
    let base_url = format!("{}://{}{}{}", scheme, host_formatted, port_part, path_prefix);

    Ok(NormalizedEndpoint {
        base_url,
        scheme,
        host: host_formatted,
        port,
        path_prefix,
        is_loopback: loopback,
    })
}

pub fn compose_url_from_parts(
    scheme: &str,
    host: &str,
    port: &str,
    path: &str,
) -> Result<String, LocalEndpointError> {
    let sc = if scheme.trim().eq_ignore_ascii_case("https") {
        "https"
    } else {
        "http"
    };
    let h = host.trim();
    if h.is_empty() {
        return Err(LocalEndpointError::InvalidUrl("Hostname cannot be empty.".into()));
    }
    let formatted_host = if h.contains(':') && !h.starts_with('[') {
        format!("[{}]", h)
    } else {
        h.to_string()
    };
    let port_str = port.trim();
    let port_part = if port_str.is_empty() {
        String::new()
    } else {
        let p: u16 = port_str.parse().map_err(|_| {
            LocalEndpointError::InvalidUrl(format!("Invalid port '{}': must be 1–65535.", port_str))
        })?;
        if p == 0 {
            return Err(LocalEndpointError::InvalidUrl("Port cannot be 0.".into()));
        }
        format!(":{}", p)
    };
    let clean_path = path.trim();
    let path_part = if clean_path.is_empty() || clean_path == "/" {
        String::new()
    } else if clean_path.starts_with('/') {
        clean_path.trim_end_matches('/').to_string()
    } else {
        format!("/{}", clean_path.trim_end_matches('/'))
    };
    Ok(format!("{}://{}{}{}", sc, formatted_host, port_part, path_part))
}

fn build_protocol_url(base_url: &str, protocol: LocalProtocol, suffix: &str) -> String {
    let base = base_url.trim_end_matches('/');
    match protocol {
        LocalProtocol::OllamaNative => {
            let root = base.strip_suffix("/v1").unwrap_or(base);
            format!("{}{}", root, suffix)
        }
        LocalProtocol::OpenAiCompatible => {
            if base.ends_with("/v1") {
                format!("{}{}", base, suffix.strip_prefix("/v1").unwrap_or(suffix))
            } else {
                format!("{}{}", base, suffix)
            }
        }
    }
}

fn build_root_url(base_url: &str, suffix: &str) -> String {
    let base = base_url.trim_end_matches('/');
    let root = base.strip_suffix("/v1").unwrap_or(base);
    format!("{}{}", root, suffix)
}

pub fn redact_secret(input: &str, secret: Option<&str>) -> String {
    let mut out = input.to_string();
    if let Some(sec) = secret {
        let trimmed = sec.trim();
        if trimmed.len() >= 4 {
            out = out.replace(trimmed, "[REDACTED]");
        }
    }
    out
}

pub fn infer_capabilities_from_model_id(model_id: &str) -> ModelCapabilities {
    let lower = model_id.to_ascii_lowercase();
    // Conservative vision inference: only unambiguous vision model identifiers
    let vision = lower.contains("-vl")
        || lower.contains("vl-")
        || lower.contains("vision")
        || lower.contains("llava")
        || lower.contains("pixtral")
        || lower.contains("gemma-3")
        || lower.contains("gemma3")
        || lower.contains("minicpm-v")
        || lower.contains("internvl")
        || lower.contains("molmo");
    let thinking = lower.contains("r1")
        || lower.contains("qwen3")
        || lower.contains("thinking")
        || lower.contains("reason")
        || lower.contains("o1")
        || lower.contains("o3");
    let tools = lower.contains("llama3")
        || lower.contains("qwen2.5")
        || lower.contains("qwen3")
        || lower.contains("mistral")
        || lower.contains("deepseek")
        || lower.contains("gpt")
        || lower.contains("tool");
    ModelCapabilities {
        streaming: true,
        tools,
        vision,
        thinking,
        context_length: if lower.contains("128k") {
            131072
        } else if lower.contains("32k") {
            32768
        } else {
            32768
        },
        ..Default::default()
    }
}

pub fn make_local_handle(name: &str, model_id: &str) -> String {
    let source = if !name.trim().is_empty() { name } else { model_id };
    let slug: String = source
        .to_ascii_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    let compact = slug
        .split('-')
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("-");
    if compact.is_empty() {
        "@local-model".into()
    } else {
        format!("@{}", compact.chars().take(28).collect::<String>())
    }
}

pub fn make_unique_local_handle(desired: &str, existing_handles: &[String]) -> String {
    let base = if desired.trim().is_empty() {
        "@local-model".to_string()
    } else if desired.starts_with('@') {
        desired.trim().to_string()
    } else {
        format!("@{}", desired.trim())
    };
    if !existing_handles.iter().any(|h| h.eq_ignore_ascii_case(&base)) {
        return base;
    }
    for idx in 2..=99 {
        let candidate = format!("{}-{}", base, idx);
        if !existing_handles.iter().any(|h| h.eq_ignore_ascii_case(&candidate)) {
            return candidate;
        }
    }
    format!("{}-{}", base, crate::time::uuid_simple())
}

pub fn build_local_http_client() -> Result<reqwest::Client, LocalEndpointError> {
    reqwest::Client::builder()
        .http1_only()
        .pool_max_idle_per_host(0)
        .connect_timeout(Duration::from_secs(10))
        .read_timeout(Duration::from_secs(120))
        .build()
        .map_err(|e| LocalEndpointError::Unreachable(format!("Failed to initialize HTTP client: {}", e)))
}

fn attach_optional_auth(
    req: reqwest::RequestBuilder,
    api_key: Option<&str>,
) -> reqwest::RequestBuilder {
    if let Some(key) = api_key {
        let trimmed = key.trim();
        if !trimmed.is_empty() {
            return req.bearer_auth(trimmed);
        }
    }
    req
}

fn classify_reqwest_error(err: &reqwest::Error, url: &str, secret: Option<&str>) -> LocalEndpointError {
    let raw_msg = redact_secret(&err.to_string(), secret);
    if err.is_timeout() {
        LocalEndpointError::Timeout(format!("Connection to {} timed out: {}", url, raw_msg))
    } else if err.is_connect() {
        LocalEndpointError::Unreachable(format!(
            "Could not reach {}. Confirm the local model server is running and listening on that port.",
            url
        ))
    } else {
        LocalEndpointError::Unreachable(format!("Request error calling {}: {}", url, raw_msg))
    }
}

pub fn parse_ollama_tags_json(body: &Value) -> Result<Vec<DiscoveredLocalModel>, LocalEndpointError> {
    let arr = body
        .get("models")
        .and_then(|v| v.as_array())
        .ok_or_else(|| LocalEndpointError::ProtocolMismatch("Response is missing Ollama 'models' array.".into()))?;

    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for item in arr {
        let id = item
            .get("name")
            .or_else(|| item.get("model"))
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .trim()
            .to_string();
        if id.is_empty() || !seen.insert(id.clone()) {
            continue;
        }
        let param_size = item
            .get("details")
            .and_then(|d| d.get("parameter_size"))
            .and_then(|v| v.as_str())
            .map(|s| s.to_string());
        let ctx_len = item
            .get("details")
            .and_then(|d| d.get("context_length"))
            .and_then(|v| v.as_u64())
            .and_then(|v| u32::try_from(v).ok());
        let mut caps = infer_capabilities_from_model_id(&id);
        if let Some(cl) = ctx_len {
            caps.context_length = cl;
        }
        out.push(DiscoveredLocalModel {
            display_name: id.clone(),
            id,
            parameter_size: param_size,
            context_length: ctx_len,
            capabilities: caps,
            loaded_instances: Vec::new(),
            quantization: item
                .get("details")
                .and_then(|d| d.get("quantization_level"))
                .and_then(|v| v.as_str())
                .map(|s| s.to_string()),
            parallel_slots: None,
            probe_source: "Ollama /api/tags".into(),
        });
    }
    Ok(out)
}

pub fn apply_ollama_show_metadata(model: &mut DiscoveredLocalModel, show_json: &Value) {
    let caps_arr: Vec<String> = show_json
        .get("capabilities")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|x| x.as_str().map(|s| s.to_ascii_lowercase()))
                .collect()
        })
        .unwrap_or_default();

    if !caps_arr.is_empty() {
        let has_vision = caps_arr.iter().any(|c| c == "vision");
        let has_tools = caps_arr.iter().any(|c| c == "tools");
        let has_thinking = caps_arr.iter().any(|c| c == "thinking" || c == "reasoning");
        model.capabilities.vision = has_vision;
        model.capabilities.vision_probed = Some(has_vision);
        model.capabilities.tools = has_tools;
        model.capabilities.tools_probed = Some(has_tools);
        model.capabilities.thinking = has_thinking;
        model.probe_source = "Ollama /api/show (Verified)".into();
    }

    if let Some(ps) = show_json
        .get("details")
        .and_then(|d| d.get("parameter_size"))
        .and_then(|v| v.as_str())
    {
        model.parameter_size = Some(ps.to_string());
    }
    if let Some(q) = show_json
        .get("details")
        .and_then(|d| d.get("quantization_level"))
        .and_then(|v| v.as_str())
    {
        model.quantization = Some(q.to_string());
    }

    if let Some(mi) = show_json.get("model_info").and_then(|v| v.as_object()) {
        for (k, v) in mi {
            if k.ends_with(".context_length") || k == "context_length" {
                if let Some(cl) = v.as_u64().and_then(|n| u32::try_from(n).ok()) {
                    model.context_length = Some(cl);
                    model.capabilities.context_length = cl;
                    break;
                }
            }
        }
        // Also inspect projector info for Ollama vision models
        if mi.keys().any(|k| k.contains(".vision.") || k.contains("clip")) && !caps_arr.is_empty() {
            model.capabilities.vision = true;
            model.capabilities.vision_probed = Some(true);
        }
    }
}

pub fn parse_lmstudio_v1_models_json(body: &Value) -> Result<Vec<DiscoveredLocalModel>, LocalEndpointError> {
    let arr = body
        .get("models")
        .or_else(|| body.get("data"))
        .and_then(|v| v.as_array())
        .ok_or_else(|| LocalEndpointError::ProtocolMismatch("Response is missing LM Studio 'models' array.".into()))?;

    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for item in arr {
        let model_type = item.get("type").and_then(|v| v.as_str()).unwrap_or("llm").to_ascii_lowercase();
        if model_type == "embedding" {
            continue;
        }
        let id = item
            .get("key")
            .or_else(|| item.get("id"))
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .trim()
            .to_string();
        if id.is_empty() || !seen.insert(id.clone()) {
            continue;
        }
        let display = item
            .get("display_name")
            .and_then(|v| v.as_str())
            .filter(|s| !s.trim().is_empty())
            .unwrap_or(&id)
            .to_string();

        let caps_obj = item.get("capabilities");
        let vision_probed = caps_obj.and_then(|c| c.get("vision")).and_then(|v| v.as_bool());
        let tools_probed = caps_obj
            .and_then(|c| c.get("trained_for_tool_use").or_else(|| c.get("tools")))
            .and_then(|v| v.as_bool());
        let reasoning_probed = caps_obj
            .and_then(|c| c.get("reasoning").or_else(|| c.get("thinking")))
            .and_then(|v| v.as_bool());

        let loaded_arr = item.get("loaded_instances").and_then(|v| v.as_array());
        let mut loaded_ids = Vec::new();
        let mut loaded_ctx: Option<u32> = None;
        let mut parallel_slots: Option<u32> = None;
        if let Some(larr) = loaded_arr {
            for li in larr {
                if let Some(lid) = li.get("id").and_then(|v| v.as_str()) {
                    loaded_ids.push(lid.to_string());
                }
                if let Some(cfg) = li.get("config") {
                    if loaded_ctx.is_none() {
                        loaded_ctx = cfg
                            .get("context_length")
                            .and_then(|v| v.as_u64())
                            .and_then(|n| u32::try_from(n).ok());
                    }
                    if parallel_slots.is_none() {
                        parallel_slots = cfg
                            .get("parallel")
                            .or_else(|| cfg.get("max_concurrent_predictions"))
                            .and_then(|v| v.as_u64())
                            .and_then(|n| u32::try_from(n).ok());
                    }
                }
            }
        }

        let max_ctx = loaded_ctx.or_else(|| {
            item.get("max_context_length")
                .or_else(|| item.get("loaded_context_length"))
                .or_else(|| item.get("context_length"))
                .and_then(|v| v.as_u64())
                .and_then(|v| u32::try_from(v).ok())
        });

        let mut caps = infer_capabilities_from_model_id(&id);
        caps.vision = vision_probed.unwrap_or(model_type == "vlm" || caps.vision);
        caps.vision_probed = vision_probed.or(if model_type == "vlm" { Some(true) } else { None });
        if let Some(t) = tools_probed {
            caps.tools = t;
            caps.tools_probed = Some(t);
        }
        if let Some(r) = reasoning_probed {
            caps.thinking = r;
        }
        if let Some(cl) = max_ctx {
            caps.context_length = cl;
        }
        if let Some(ps) = parallel_slots {
            caps.max_concurrent_requests = ps.max(1);
        }
        caps.loaded_instance_id = loaded_ids.first().cloned();

        let param_size = item
            .get("params_string")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string());
        let quantization = item
            .get("quantization")
            .and_then(|q| q.get("name").and_then(|n| n.as_str()).or_else(|| q.as_str()))
            .map(|s| s.to_string());

        out.push(DiscoveredLocalModel {
            id,
            display_name: display,
            parameter_size: param_size,
            context_length: max_ctx,
            capabilities: caps,
            loaded_instances: loaded_ids,
            quantization,
            parallel_slots,
            probe_source: "LM Studio /api/v1/models (Probed)".into(),
        });
    }
    Ok(out)
}

pub fn parse_openai_models_json(body: &Value) -> Result<Vec<DiscoveredLocalModel>, LocalEndpointError> {
    let arr = body
        .get("data")
        .and_then(|v| v.as_array())
        .or_else(|| body.as_array())
        .ok_or_else(|| {
            LocalEndpointError::ProtocolMismatch("Response is missing OpenAI-compatible 'data' models array.".into())
        })?;

    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for item in arr {
        let id = item
            .get("id")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .trim()
            .to_string();
        if id.is_empty() || !seen.insert(id.clone()) {
            continue;
        }
        let ctx_len = item
            .get("context_length")
            .or_else(|| item.get("max_model_len"))
            .and_then(|v| v.as_u64())
            .and_then(|v| u32::try_from(v).ok());
        let mut caps = infer_capabilities_from_model_id(&id);
        if let Some(cl) = ctx_len {
            caps.context_length = cl;
        }
        out.push(DiscoveredLocalModel {
            display_name: id.clone(),
            id,
            parameter_size: None,
            context_length: ctx_len,
            capabilities: caps,
            loaded_instances: Vec::new(),
            quantization: None,
            parallel_slots: None,
            probe_source: "OpenAI /v1/models".into(),
        });
    }
    Ok(out)
}

pub async fn test_and_discover_models(
    endpoint_url: &str,
    protocol: LocalProtocol,
    api_key: Option<&str>,
    allow_non_loopback: bool,
) -> Result<(NormalizedEndpoint, Vec<DiscoveredLocalModel>), LocalEndpointError> {
    let norm = validate_and_normalize_endpoint_url(endpoint_url, allow_non_loopback)?;
    let client = reqwest::Client::builder()
        .http1_only()
        .pool_max_idle_per_host(0)
        .connect_timeout(Duration::from_secs(5))
        .timeout(Duration::from_secs(12))
        .build()
        .map_err(|e| LocalEndpointError::Unreachable(format!("Failed to initialize HTTP client: {}", e)))?;

    let probe_url = match protocol {
        LocalProtocol::OllamaNative => build_protocol_url(&norm.base_url, protocol, "/api/tags"),
        LocalProtocol::OpenAiCompatible => build_protocol_url(&norm.base_url, protocol, "/v1/models"),
    };

    let req = attach_optional_auth(
        client
            .get(&probe_url)
            .header(reqwest::header::ACCEPT_ENCODING, "identity"),
        api_key,
    );
    let resp = req
        .send()
        .await
        .map_err(|e| classify_reqwest_error(&e, &probe_url, api_key))?;

    let status = resp.status();
    if status.as_u16() == 401 || status.as_u16() == 403 {
        return Err(LocalEndpointError::Unauthorized(format!(
            "Endpoint {} rejected credentials (HTTP {}). Check or provide an API key.",
            probe_url,
            status.as_u16()
        )));
    }
    if !status.is_success() {
        let body_text = redact_secret(&resp.text().await.unwrap_or_default(), api_key);
        let snippet: String = body_text.chars().take(180).collect();
        return Err(LocalEndpointError::HttpStatus(
            status.as_u16(),
            if snippet.is_empty() {
                format!("Server returned HTTP {} at {}", status.as_u16(), probe_url)
            } else {
                snippet
            },
        ));
    }

    let raw_body = resp.text().await.map_err(|e| {
        LocalEndpointError::InvalidResponse(format!(
            "Failed reading response body: {}",
            redact_secret(&e.to_string(), api_key)
        ))
    })?;

    let val: Value = serde_json::from_str(&raw_body).map_err(|e| {
        LocalEndpointError::InvalidResponse(format!(
            "Endpoint did not return valid JSON ({}).",
            e
        ))
    })?;

    let mut models = match protocol {
        LocalProtocol::OllamaNative => match parse_ollama_tags_json(&val) {
            Ok(list) => list,
            Err(_) if val.get("data").is_some() => parse_openai_models_json(&val)?,
            Err(e) => return Err(e),
        },
        LocalProtocol::OpenAiCompatible => match parse_openai_models_json(&val) {
            Ok(list) => list,
            Err(_) if val.get("models").is_some() => parse_ollama_tags_json(&val)?,
            Err(e) => return Err(e),
        },
    };

    // Enrich with LM Studio native /api/v1/models or Ollama /api/show + /api/ps metadata cleanly
    if protocol == LocalProtocol::OpenAiCompatible {
        for suffix in ["/api/v1/models", "/api/v0/models"] {
            let rich_url = build_root_url(&norm.base_url, suffix);
            if let Ok(r) = attach_optional_auth(
                client
                    .get(&rich_url)
                    .header(reqwest::header::ACCEPT_ENCODING, "identity"),
                api_key,
            )
            .send()
            .await
            {
                if r.status().is_success() {
                    if let Ok(txt) = r.text().await {
                        if let Ok(rv) = serde_json::from_str::<Value>(&txt) {
                            if let Ok(rich_models) = parse_lmstudio_v1_models_json(&rv) {
                                if !rich_models.is_empty() {
                                    // Merge rich metadata into /v1/models list + keep rich models
                                    for rm in rich_models {
                                        if let Some(ex) = models.iter_mut().find(|m| m.id == rm.id) {
                                            *ex = rm;
                                        } else {
                                            models.push(rm);
                                        }
                                    }
                                    break;
                                }
                            }
                        }
                    }
                }
            }
        }
    } else {
        // Ollama: enrich up to first 12 models via POST /api/show + running instances via GET /api/ps
        let show_url = build_protocol_url(&norm.base_url, protocol, "/api/show");
        let show_futs = models.iter().take(12).map(|m| {
            let c = client.clone();
            let u = show_url.clone();
            let name = m.id.clone();
            let k = api_key.map(|s| s.to_string());
            async move {
                let req = attach_optional_auth(
                    c.post(&u)
                        .header(reqwest::header::ACCEPT_ENCODING, "identity")
                        .json(&json!({ "name": name })),
                    k.as_deref(),
                );
                match tokio::time::timeout(Duration::from_secs(3), req.send()).await {
                    Ok(Ok(r)) if r.status().is_success() => r.json::<Value>().await.ok().map(|v| (name, v)),
                    _ => None,
                }
            }
        });
        let show_results = futures::future::join_all(show_futs).await;
        for res in show_results.into_iter().flatten() {
            if let Some(target) = models.iter_mut().find(|m| m.id == res.0) {
                apply_ollama_show_metadata(target, &res.1);
            }
        }

        let ps_url = build_protocol_url(&norm.base_url, protocol, "/api/ps");
        if let Ok(Ok(ps_resp)) = tokio::time::timeout(
            Duration::from_secs(2),
            attach_optional_auth(client.get(&ps_url), api_key).send(),
        )
        .await
        {
            if ps_resp.status().is_success() {
                if let Ok(ps_val) = ps_resp.json::<Value>().await {
                    if let Some(running) = ps_val.get("models").and_then(|v| v.as_array()) {
                        for r in running {
                            if let Some(name) = r.get("name").or_else(|| r.get("model")).and_then(|v| v.as_str()) {
                                if let Some(target) = models.iter_mut().find(|m| m.id == name) {
                                    target.loaded_instances.push(name.to_string());
                                    if let Some(cl) = r.get("context_length").and_then(|v| v.as_u64()).and_then(|n| u32::try_from(n).ok()) {
                                        target.context_length = Some(cl);
                                        target.capabilities.context_length = cl;
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    Ok((norm, models))
}

pub async fn execute_local_chat_completion<F>(
    client: &reqwest::Client,
    profile: &LocalModelProfile,
    api_key: Option<&str>,
    system_prompt: Option<&str>,
    user_prompt: &str,
    on_delta: F,
) -> Result<String, LocalEndpointError>
where
    F: FnMut(&str) + Send,
{
    let outcome = execute_local_chat_completion_rich(
        client,
        profile,
        api_key,
        system_prompt,
        &[],
        user_prompt,
        &[],
        on_delta,
    )
    .await?;
    if outcome.interrupted {
        return Err(LocalEndpointError::InvalidResponse(
            outcome
                .interrupt_reason
                .unwrap_or_else(|| "Stream interrupted".into()),
        ));
    }
    Ok(outcome.text)
}

pub async fn execute_local_chat_completion_rich<F>(
    client: &reqwest::Client,
    profile: &LocalModelProfile,
    api_key: Option<&str>,
    system_prompt: Option<&str>,
    history: &[(String, String)],
    user_prompt: &str,
    images: &[LocalAttachmentImage],
    mut on_delta: F,
) -> Result<LocalCompletionOutcome, LocalEndpointError>
where
    F: FnMut(&str) + Send,
{
    execute_local_chat_completion_events(
        client,
        profile,
        api_key,
        system_prompt,
        history,
        user_prompt,
        images,
        None,
        |ev, bufs| {
            if matches!(ev, LocalStreamEvent::ResponseDelta { .. }) {
                on_delta(&bufs.final_response_buffer);
            }
        },
    )
    .await
}

pub async fn execute_local_chat_completion_events<F>(
    client: &reqwest::Client,
    profile: &LocalModelProfile,
    api_key: Option<&str>,
    system_prompt: Option<&str>,
    history: &[(String, String)],
    user_prompt: &str,
    images: &[LocalAttachmentImage],
    cancel_flag: Option<std::sync::Arc<std::sync::atomic::AtomicBool>>,
    mut on_event: F,
) -> Result<LocalCompletionOutcome, LocalEndpointError>
where
    F: FnMut(&LocalStreamEvent, &LocalStreamBuffers) + Send,
{
    let norm = validate_and_normalize_endpoint_url(&profile.endpoint_url, true)?;
    let endpoint = match profile.protocol {
        LocalProtocol::OllamaNative => build_protocol_url(&norm.base_url, profile.protocol, "/api/chat"),
        LocalProtocol::OpenAiCompatible => {
            build_protocol_url(&norm.base_url, profile.protocol, "/v1/chat/completions")
        }
    };

    let build_messages = |use_vision_images: bool| -> Vec<Value> {
        let mut msgs = Vec::new();
        if let Some(sys) = system_prompt {
            if !sys.trim().is_empty() {
                msgs.push(json!({ "role": "system", "content": sys.trim() }));
            }
        }
        for (role, text) in history {
            if !text.trim().is_empty() {
                let norm_role = match role.as_str() {
                    "assistant" => "assistant",
                    "system" => "system",
                    _ => "user",
                };
                msgs.push(json!({ "role": norm_role, "content": text }));
            }
        }
        if use_vision_images && !images.is_empty() {
            match profile.protocol {
                LocalProtocol::OllamaNative => {
                    let raw_b64s: Vec<&str> = images.iter().map(|img| img.base64_data.as_str()).collect();
                    msgs.push(json!({
                        "role": "user",
                        "content": user_prompt,
                        "images": raw_b64s,
                    }));
                }
                LocalProtocol::OpenAiCompatible => {
                    let mut parts = vec![json!({ "type": "text", "text": user_prompt })];
                    for img in images {
                        parts.push(json!({
                            "type": "image_url",
                            "image_url": {
                                "url": format!("data:{};base64,{}", img.mime_type, img.base64_data)
                            }
                        }));
                    }
                    msgs.push(json!({
                        "role": "user",
                        "content": parts,
                    }));
                }
            }
        } else {
            msgs.push(json!({ "role": "user", "content": user_prompt }));
        }
        msgs
    };

    let model_name = profile.runtime_model_identifier().to_string();
    let msgs_val = build_messages(!images.is_empty());

    let try_once = |stream_mode: bool| -> Value {
        json!({
            "model": model_name,
            "messages": msgs_val,
            "stream": stream_mode,
        })
    };

    if !profile.capabilities.streaming {
        return execute_single_request(
            client,
            &endpoint,
            profile.protocol,
            api_key,
            try_once(false),
            cancel_flag.as_ref(),
            &mut on_event,
            false,
        )
        .await;
    }

    match execute_single_request(
        client,
        &endpoint,
        profile.protocol,
        api_key,
        try_once(true),
        cancel_flag.as_ref(),
        &mut on_event,
        false,
    )
    .await
    {
        Ok(outcome) => Ok(outcome),
        Err(LocalEndpointError::InvalidResponse(ref msg)) if msg.contains("decoding response body") || msg.contains("Stream interrupted") => {
            if cancel_flag.as_ref().map(|c| c.load(std::sync::atomic::Ordering::Relaxed)).unwrap_or(false) {
                return Err(LocalEndpointError::InvalidResponse("Generation cancelled".into()));
            }
            // Safe automatic non-streaming fallback when no partial tokens arrived yet!
            execute_single_request(
                client,
                &endpoint,
                profile.protocol,
                api_key,
                try_once(false),
                cancel_flag.as_ref(),
                &mut on_event,
                true,
            )
            .await
        }
        Err(e) => Err(e),
    }
}

async fn execute_single_request<F>(
    client: &reqwest::Client,
    endpoint: &str,
    protocol: LocalProtocol,
    api_key: Option<&str>,
    payload: Value,
    cancel_flag: Option<&std::sync::Arc<std::sync::atomic::AtomicBool>>,
    on_event: &mut F,
    is_fallback_non_stream: bool,
) -> Result<LocalCompletionOutcome, LocalEndpointError>
where
    F: FnMut(&LocalStreamEvent, &LocalStreamBuffers) + Send,
{
    use std::sync::atomic::Ordering;

    if cancel_flag.map(|c| c.load(Ordering::Relaxed)).unwrap_or(false) {
        let mut bufs = LocalStreamBuffers::default();
        let ev = LocalStreamEvent::GenerationCancelled;
        bufs.apply_event(&ev);
        on_event(&ev, &bufs);
        return Ok(LocalCompletionOutcome {
            text: String::new(),
            thinking_text: String::new(),
            generation_status: "cancelled".into(),
            tool_calls: Vec::new(),
            tool_results: Vec::new(),
            provider_metadata: None,
            interrupted: false,
            interrupt_reason: None,
            used_non_stream_fallback: is_fallback_non_stream,
        });
    }

    let req = attach_optional_auth(
        client
            .post(endpoint)
            .header(reqwest::header::ACCEPT_ENCODING, "identity")
            .header(reqwest::header::ACCEPT, "text/event-stream, application/json")
            .json(&payload),
        api_key,
    );
    let mut resp = req
        .send()
        .await
        .map_err(|e| classify_reqwest_error(&e, endpoint, api_key))?;

    let status = resp.status();
    if status.as_u16() == 401 || status.as_u16() == 403 {
        return Err(LocalEndpointError::Unauthorized(format!(
            "Authentication failed (HTTP {}) at {}. Verify the stored API key.",
            status.as_u16(),
            endpoint
        )));
    }
    if !status.is_success() {
        let err_txt = redact_secret(&resp.text().await.unwrap_or_default(), api_key);
        let snippet: String = err_txt.chars().take(280).collect();
        return Err(LocalEndpointError::HttpStatus(status.as_u16(), snippet));
    }

    let content_type = resp
        .headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_ascii_lowercase();

    let stream_flag = payload.get("stream").and_then(|v| v.as_bool()).unwrap_or(false);
    let mut parser = SseStreamParser::new(protocol);
    let mut pending_bytes: Vec<u8> = Vec::new();
    let mut saw_stream_error: Option<String> = None;

    let emit_parsed = |events: Vec<LocalStreamEvent>, parser_ref: &SseStreamParser, cb: &mut F, err_slot: &mut Option<String>| {
        for ev in events {
            if let LocalStreamEvent::GenerationFailed { error } = &ev {
                *err_slot = Some(error.clone());
            }
            cb(&ev, &parser_ref.buffers);
        }
    };

    if !stream_flag || content_type.contains("application/json") {
        let raw_bytes = resp.bytes().await.map_err(|e| {
            LocalEndpointError::InvalidResponse(format!(
                "Failed reading model response: {}",
                redact_secret(&e.to_string(), api_key)
            ))
        })?;
        let raw = String::from_utf8_lossy(&raw_bytes).into_owned();
        if raw.lines().filter(|l| !l.trim().is_empty()).count() > 1 {
            for line in raw.lines() {
                let evs = parser.feed_line(line);
                emit_parsed(evs, &parser, on_event, &mut saw_stream_error);
            }
            let fin_evs = parser.finish();
            emit_parsed(fin_evs, &parser, on_event, &mut saw_stream_error);
            if parser.buffers.has_any_output() {
                let status_str = if parser.buffers.generation_status.is_empty() {
                    "completed".into()
                } else {
                    parser.buffers.generation_status.clone()
                };
                return Ok(LocalCompletionOutcome {
                    text: parser.buffers.final_response_buffer,
                    thinking_text: parser.buffers.thinking_buffer,
                    generation_status: status_str,
                    tool_calls: parser.buffers.tool_call_buffer,
                    tool_results: parser.buffers.tool_result_buffer,
                    provider_metadata: parser.buffers.provider_metadata,
                    interrupted: false,
                    interrupt_reason: None,
                    used_non_stream_fallback: is_fallback_non_stream,
                });
            }
        }
        let v: Value = serde_json::from_str(&raw).map_err(|e| {
            LocalEndpointError::InvalidResponse(format!("Malformed JSON completion: {}", e))
        })?;
        if let Some(err_msg) = extract_json_error(&v) {
            return Err(LocalEndpointError::InvalidResponse(err_msg));
        }
        let evs = parser.feed_non_streaming_json(&v);
        emit_parsed(evs, &parser, on_event, &mut saw_stream_error);
        let fin_evs = parser.finish();
        emit_parsed(fin_evs, &parser, on_event, &mut saw_stream_error);
        if !parser.buffers.has_any_output() {
            return Err(LocalEndpointError::InvalidResponse(
                saw_stream_error.unwrap_or_else(|| "Model returned an empty or unrecognized response payload.".into()),
            ));
        }
        return Ok(LocalCompletionOutcome {
            text: parser.buffers.final_response_buffer,
            thinking_text: parser.buffers.thinking_buffer,
            generation_status: "completed".into(),
            tool_calls: parser.buffers.tool_call_buffer,
            tool_results: parser.buffers.tool_result_buffer,
            provider_metadata: parser.buffers.provider_metadata,
            interrupted: false,
            interrupt_reason: None,
            used_non_stream_fallback: is_fallback_non_stream,
        });
    }

    loop {
        if cancel_flag.map(|c| c.load(Ordering::Relaxed)).unwrap_or(false) {
            let fin_evs = parser.cancel();
            emit_parsed(fin_evs, &parser, on_event, &mut saw_stream_error);
            return Ok(LocalCompletionOutcome {
                text: parser.buffers.final_response_buffer,
                thinking_text: parser.buffers.thinking_buffer,
                generation_status: "cancelled".into(),
                tool_calls: parser.buffers.tool_call_buffer,
                tool_results: parser.buffers.tool_result_buffer,
                provider_metadata: parser.buffers.provider_metadata,
                interrupted: false,
                interrupt_reason: None,
                used_non_stream_fallback: is_fallback_non_stream,
            });
        }

        let chunk_res = {
            let mut chunk_fut = std::pin::pin!(resp.chunk());
            loop {
                if cancel_flag.map(|c| c.load(Ordering::Relaxed)).unwrap_or(false) {
                    let fin_evs = parser.cancel();
                    emit_parsed(fin_evs, &parser, on_event, &mut saw_stream_error);
                    return Ok(LocalCompletionOutcome {
                        text: parser.buffers.final_response_buffer,
                        thinking_text: parser.buffers.thinking_buffer,
                        generation_status: "cancelled".into(),
                        tool_calls: parser.buffers.tool_call_buffer,
                        tool_results: parser.buffers.tool_result_buffer,
                        provider_metadata: parser.buffers.provider_metadata,
                        interrupted: false,
                        interrupt_reason: None,
                        used_non_stream_fallback: is_fallback_non_stream,
                    });
                }
                tokio::select! {
                    biased;
                    res = &mut chunk_fut => break res,
                    _ = tokio::time::sleep(Duration::from_millis(25)) => {}
                }
            }
        };

        if cancel_flag.map(|c| c.load(Ordering::Relaxed)).unwrap_or(false) {
            let fin_evs = parser.cancel();
            emit_parsed(fin_evs, &parser, on_event, &mut saw_stream_error);
            return Ok(LocalCompletionOutcome {
                text: parser.buffers.final_response_buffer,
                thinking_text: parser.buffers.thinking_buffer,
                generation_status: "cancelled".into(),
                tool_calls: parser.buffers.tool_call_buffer,
                tool_results: parser.buffers.tool_result_buffer,
                provider_metadata: parser.buffers.provider_metadata,
                interrupted: false,
                interrupt_reason: None,
                used_non_stream_fallback: is_fallback_non_stream,
            });
        }

        match chunk_res {
            Ok(Some(chunk)) => {
                pending_bytes.extend_from_slice(&chunk);
                while let Some(pos) = pending_bytes.iter().position(|&b| b == b'\n' || b == b'\r') {
                    let is_cr = pending_bytes[pos] == b'\r';
                    let line_bytes: Vec<u8> = pending_bytes.drain(..pos).collect();
                    if !pending_bytes.is_empty() {
                        pending_bytes.remove(0);
                    }
                    if is_cr && pending_bytes.first() == Some(&b'\n') {
                        pending_bytes.remove(0);
                    }
                    let line = String::from_utf8_lossy(&line_bytes);
                    let evs = parser.feed_line(&line);
                    emit_parsed(evs, &parser, on_event, &mut saw_stream_error);
                }
            }
            Ok(None) => break,
            Err(e) => {
                if !pending_bytes.is_empty() {
                    let rem = String::from_utf8_lossy(&pending_bytes);
                    for subline in rem.lines() {
                        let evs = parser.feed_line(subline);
                        emit_parsed(evs, &parser, on_event, &mut saw_stream_error);
                    }
                }
                let reason = format!(
                    "Stream interrupted: {}",
                    redact_secret(&e.to_string(), api_key)
                );
                let int_ev = LocalStreamEvent::StreamInterrupted { reason: reason.clone() };
                parser.buffers.apply_event(&int_ev);
                on_event(&int_ev, &parser.buffers);
                if parser.buffers.has_any_output() {
                    return Ok(LocalCompletionOutcome {
                        text: parser.buffers.final_response_buffer,
                        thinking_text: parser.buffers.thinking_buffer,
                        generation_status: "interrupted".into(),
                        tool_calls: parser.buffers.tool_call_buffer,
                        tool_results: parser.buffers.tool_result_buffer,
                        provider_metadata: parser.buffers.provider_metadata,
                        interrupted: true,
                        interrupt_reason: Some(reason),
                        used_non_stream_fallback: false,
                    });
                }
                return Err(LocalEndpointError::InvalidResponse(reason));
            }
        }
    }

    if !pending_bytes.is_empty() {
        let line = String::from_utf8_lossy(&pending_bytes);
        let evs = parser.feed_line(&line);
        emit_parsed(evs, &parser, on_event, &mut saw_stream_error);
        if !parser.buffers.has_any_output() {
            if let Ok(v) = serde_json::from_str::<Value>(line.trim()) {
                if let Some(err_msg) = extract_json_error(&v) {
                    return Err(LocalEndpointError::InvalidResponse(err_msg));
                }
                let evs2 = parser.feed_non_streaming_json(&v);
                emit_parsed(evs2, &parser, on_event, &mut saw_stream_error);
            }
        }
    }

    let fin_evs = parser.finish();
    emit_parsed(fin_evs, &parser, on_event, &mut saw_stream_error);

    if let Some(err_msg) = saw_stream_error {
        if !parser.buffers.has_any_output() {
            return Err(LocalEndpointError::InvalidResponse(err_msg));
        }
        return Ok(LocalCompletionOutcome {
            text: parser.buffers.final_response_buffer,
            thinking_text: parser.buffers.thinking_buffer,
            generation_status: "interrupted".into(),
            tool_calls: parser.buffers.tool_call_buffer,
            tool_results: parser.buffers.tool_result_buffer,
            provider_metadata: parser.buffers.provider_metadata,
            interrupted: true,
            interrupt_reason: Some(err_msg),
            used_non_stream_fallback: is_fallback_non_stream,
        });
    }

    if !parser.buffers.has_any_output() {
        return Err(LocalEndpointError::InvalidResponse(
            "Model completed without emitting any text tokens.".into(),
        ));
    }

    Ok(LocalCompletionOutcome {
        text: parser.buffers.final_response_buffer,
        thinking_text: parser.buffers.thinking_buffer,
        generation_status: if parser.buffers.generation_status.is_empty() {
            "completed".into()
        } else {
            parser.buffers.generation_status
        },
        tool_calls: parser.buffers.tool_call_buffer,
        tool_results: parser.buffers.tool_result_buffer,
        provider_metadata: parser.buffers.provider_metadata,
        interrupted: false,
        interrupt_reason: None,
        used_non_stream_fallback: is_fallback_non_stream,
    })
}

/// Stateful protocol-level SSE / NDJSON parser producing normalized `LocalStreamEvent`s
/// strictly from provider-specific structured channels (zero plain-text regex heuristics).
pub struct SseStreamParser {
    protocol: LocalProtocol,
    current_sse_event: Option<String>,
    open_tool_indices: std::collections::HashMap<u64, crate::types::LocalToolCallRecord>,
    pub buffers: LocalStreamBuffers,
}

impl SseStreamParser {
    pub fn new(protocol: LocalProtocol) -> Self {
        Self {
            protocol,
            current_sse_event: None,
            open_tool_indices: std::collections::HashMap::new(),
            buffers: LocalStreamBuffers::default(),
        }
    }

    fn push_and_apply(&mut self, ev: LocalStreamEvent, out: &mut Vec<LocalStreamEvent>) {
        self.buffers.apply_event(&ev);
        out.push(ev);
    }

    fn flush_open_tools(&mut self, out: &mut Vec<LocalStreamEvent>) {
        let mut keys: Vec<u64> = self.open_tool_indices.keys().copied().collect();
        keys.sort_unstable();
        for k in keys {
            if let Some(tc) = self.open_tool_indices.remove(&k) {
                self.push_and_apply(
                    LocalStreamEvent::ToolCallCompleted {
                        id: tc.id,
                        name: tc.name,
                        arguments: tc.arguments,
                    },
                    out,
                );
            }
        }
    }

    pub fn cancel(&mut self) -> Vec<LocalStreamEvent> {
        let mut out = Vec::new();
        self.flush_open_tools(&mut out);
        if self.buffers.thinking_started && !self.buffers.thinking_completed {
            self.push_and_apply(LocalStreamEvent::ThinkingCompleted, &mut out);
        }
        if self.buffers.response_started && !self.buffers.response_completed {
            self.push_and_apply(LocalStreamEvent::ResponseCompleted, &mut out);
        }
        self.push_and_apply(LocalStreamEvent::GenerationCancelled, &mut out);
        out
    }

    pub fn finish(&mut self) -> Vec<LocalStreamEvent> {
        let mut out = Vec::new();
        self.flush_open_tools(&mut out);
        if self.buffers.thinking_started && !self.buffers.thinking_completed {
            self.push_and_apply(LocalStreamEvent::ThinkingCompleted, &mut out);
        }
        if self.buffers.response_started && !self.buffers.response_completed {
            self.push_and_apply(LocalStreamEvent::ResponseCompleted, &mut out);
        }
        out
    }

    pub fn feed_non_streaming_json(&mut self, v: &Value) -> Vec<LocalStreamEvent> {
        let mut out = Vec::new();
        match self.protocol {
            LocalProtocol::OllamaNative => {
                if let Some(m) = v.get("message") {
                    if let Some(th) = m.get("thinking").and_then(|c| c.as_str()).filter(|s| !s.is_empty()) {
                        self.push_and_apply(LocalStreamEvent::ThinkingStarted, &mut out);
                        self.push_and_apply(LocalStreamEvent::ThinkingDelta { delta: th.to_string() }, &mut out);
                        self.push_and_apply(LocalStreamEvent::ThinkingCompleted, &mut out);
                    }
                    if let Some(tcs) = m.get("tool_calls").and_then(|t| t.as_array()) {
                        for (idx, tc) in tcs.iter().enumerate() {
                            let id = tc.get("id").and_then(|x| x.as_str()).map(|s| s.to_string()).unwrap_or_else(|| format!("call-{}", idx));
                            let fn_obj = tc.get("function").unwrap_or(tc);
                            let name = fn_obj.get("name").and_then(|x| x.as_str()).unwrap_or("").to_string();
                            let args = match fn_obj.get("arguments") {
                                Some(Value::String(s)) => s.clone(),
                                Some(other) => other.to_string(),
                                None => String::new(),
                            };
                            self.push_and_apply(LocalStreamEvent::ToolCallStarted { id: id.clone(), name: name.clone() }, &mut out);
                            self.push_and_apply(LocalStreamEvent::ToolCallCompleted { id, name, arguments: args }, &mut out);
                        }
                    }
                    if let Some(c) = m.get("content").and_then(|x| x.as_str()).filter(|s| !s.is_empty()) {
                        self.push_and_apply(LocalStreamEvent::ResponseStarted, &mut out);
                        self.push_and_apply(LocalStreamEvent::ResponseDelta { delta: c.to_string() }, &mut out);
                        self.push_and_apply(LocalStreamEvent::ResponseCompleted, &mut out);
                    }
                } else if let Some(c) = v.get("response").and_then(|x| x.as_str()).filter(|s| !s.is_empty()) {
                    self.push_and_apply(LocalStreamEvent::ResponseStarted, &mut out);
                    self.push_and_apply(LocalStreamEvent::ResponseDelta { delta: c.to_string() }, &mut out);
                    self.push_and_apply(LocalStreamEvent::ResponseCompleted, &mut out);
                }
            }
            LocalProtocol::OpenAiCompatible => {
                if let Some(msg) = v
                    .get("choices")
                    .and_then(|c| c.as_array())
                    .and_then(|a| a.first())
                    .and_then(|f| f.get("message"))
                {
                    if let Some(th) = msg
                        .get("reasoning_content")
                        .or_else(|| msg.get("reasoning"))
                        .and_then(|c| c.as_str())
                        .filter(|s| !s.is_empty())
                    {
                        self.push_and_apply(LocalStreamEvent::ThinkingStarted, &mut out);
                        self.push_and_apply(LocalStreamEvent::ThinkingDelta { delta: th.to_string() }, &mut out);
                        self.push_and_apply(LocalStreamEvent::ThinkingCompleted, &mut out);
                    }
                    if let Some(tcs) = msg.get("tool_calls").and_then(|t| t.as_array()) {
                        for (idx, tc) in tcs.iter().enumerate() {
                            let id = tc.get("id").and_then(|x| x.as_str()).map(|s| s.to_string()).unwrap_or_else(|| format!("call-{}", idx));
                            let fn_obj = tc.get("function").unwrap_or(tc);
                            let name = fn_obj.get("name").and_then(|x| x.as_str()).unwrap_or("").to_string();
                            let args = match fn_obj.get("arguments") {
                                Some(Value::String(s)) => s.clone(),
                                Some(other) => other.to_string(),
                                None => String::new(),
                            };
                            self.push_and_apply(LocalStreamEvent::ToolCallStarted { id: id.clone(), name: name.clone() }, &mut out);
                            self.push_and_apply(LocalStreamEvent::ToolCallCompleted { id, name, arguments: args }, &mut out);
                        }
                    }
                    if let Some(c) = msg.get("content").and_then(|x| x.as_str()).filter(|s| !s.is_empty()) {
                        self.push_and_apply(LocalStreamEvent::ResponseStarted, &mut out);
                        self.push_and_apply(LocalStreamEvent::ResponseDelta { delta: c.to_string() }, &mut out);
                        self.push_and_apply(LocalStreamEvent::ResponseCompleted, &mut out);
                    }
                }
            }
        }
        out
    }

    pub fn feed_line(&mut self, raw_line: &str) -> Vec<LocalStreamEvent> {
        let mut out = Vec::new();
        let trimmed = raw_line.trim();
        if trimmed.is_empty() {
            self.current_sse_event = None;
            return out;
        }
        if trimmed.starts_with(':') || trimmed.starts_with("id:") {
            return out;
        }
        if let Some(ev_name) = trimmed.strip_prefix("event:") {
            let name = ev_name.trim().to_string();
            match name.as_str() {
                "reasoning.start" => {
                    if !self.buffers.thinking_started {
                        self.push_and_apply(LocalStreamEvent::ThinkingStarted, &mut out);
                    }
                }
                "reasoning.end" => {
                    if self.buffers.thinking_started && !self.buffers.thinking_completed {
                        self.push_and_apply(LocalStreamEvent::ThinkingCompleted, &mut out);
                    }
                }
                "message.start" => {
                    if !self.buffers.response_started {
                        self.push_and_apply(LocalStreamEvent::ResponseStarted, &mut out);
                    }
                }
                "message.end" => {
                    if self.buffers.response_started && !self.buffers.response_completed {
                        self.push_and_apply(LocalStreamEvent::ResponseCompleted, &mut out);
                    }
                }
                _ => {}
            }
            self.current_sse_event = Some(name);
            return out;
        }

        let json_str = if let Some(rest) = trimmed.strip_prefix("data:") {
            let s = rest.trim();
            if s == "[DONE]" {
                let fin = self.finish();
                out.extend(fin);
                return out;
            }
            s
        } else {
            trimmed
        };

        let Ok(v) = serde_json::from_str::<Value>(json_str) else {
            return out;
        };
        if let Some(err_msg) = extract_json_error(&v) {
            self.push_and_apply(LocalStreamEvent::GenerationFailed { error: err_msg }, &mut out);
            return out;
        }

        // LM Studio native `/api/v1/chat` typed SSE events
        if let Some(ev_kind) = self.current_sse_event.clone() {
            match ev_kind.as_str() {
                "reasoning.start" => {
                    if !self.buffers.thinking_started {
                        self.push_and_apply(LocalStreamEvent::ThinkingStarted, &mut out);
                    }
                    return out;
                }
                "reasoning.delta" => {
                    if !self.buffers.thinking_started {
                        self.push_and_apply(LocalStreamEvent::ThinkingStarted, &mut out);
                    }
                    if let Some(d) = v.get("content").and_then(|x| x.as_str()).filter(|s| !s.is_empty()) {
                        self.push_and_apply(LocalStreamEvent::ThinkingDelta { delta: d.to_string() }, &mut out);
                    }
                    return out;
                }
                "reasoning.end" => {
                    if self.buffers.thinking_started && !self.buffers.thinking_completed {
                        self.push_and_apply(LocalStreamEvent::ThinkingCompleted, &mut out);
                    }
                    return out;
                }
                "message.start" => {
                    if !self.buffers.response_started {
                        self.push_and_apply(LocalStreamEvent::ResponseStarted, &mut out);
                    }
                    return out;
                }
                "message.delta" => {
                    if !self.buffers.response_started {
                        self.push_and_apply(LocalStreamEvent::ResponseStarted, &mut out);
                    }
                    if let Some(d) = v.get("content").and_then(|x| x.as_str()).filter(|s| !s.is_empty()) {
                        self.push_and_apply(LocalStreamEvent::ResponseDelta { delta: d.to_string() }, &mut out);
                    }
                    return out;
                }
                "message.end" => {
                    if self.buffers.response_started && !self.buffers.response_completed {
                        self.push_and_apply(LocalStreamEvent::ResponseCompleted, &mut out);
                    }
                    return out;
                }
                "tool_call.start" | "tool_call.arguments" | "tool_call.success" | "tool_call.failure" => {
                    let id = v.get("id").or_else(|| v.get("tool_call_id")).and_then(|x| x.as_str()).unwrap_or("call-0").to_string();
                    let name = v.get("tool").or_else(|| v.get("name")).and_then(|x| x.as_str()).unwrap_or("").to_string();
                    if ev_kind == "tool_call.start" {
                        self.push_and_apply(LocalStreamEvent::ToolCallStarted { id, name }, &mut out);
                    } else if ev_kind == "tool_call.arguments" {
                        let args = v.get("arguments").or_else(|| v.get("delta")).and_then(|x| x.as_str()).unwrap_or("").to_string();
                        self.push_and_apply(LocalStreamEvent::ToolCallArgumentsDelta { id, delta: args }, &mut out);
                    } else {
                        let content = v.get("output").or_else(|| v.get("result")).or_else(|| v.get("error")).map(|x| x.to_string()).unwrap_or_default();
                        self.push_and_apply(LocalStreamEvent::ToolCallCompleted { id: id.clone(), name: name.clone(), arguments: String::new() }, &mut out);
                        if !content.is_empty() {
                            self.push_and_apply(LocalStreamEvent::ToolResult { id, name, content }, &mut out);
                        }
                    }
                    return out;
                }
                "chat.end" => {
                    if let Some(res) = v.get("result") {
                        if let Some(stats) = res.get("stats") {
                            self.buffers.provider_metadata = Some(stats.clone());
                        }
                        if self.buffers.thinking_buffer.is_empty() && self.buffers.final_response_buffer.is_empty() {
                            if let Some(outputs) = res.get("output").and_then(|o| o.as_array()) {
                                for item in outputs {
                                    let kind = item.get("type").and_then(|k| k.as_str()).unwrap_or("");
                                    let txt = item.get("content").and_then(|c| c.as_str()).unwrap_or("");
                                    if kind == "reasoning" && !txt.is_empty() {
                                        self.push_and_apply(LocalStreamEvent::ThinkingStarted, &mut out);
                                        self.push_and_apply(LocalStreamEvent::ThinkingDelta { delta: txt.to_string() }, &mut out);
                                        self.push_and_apply(LocalStreamEvent::ThinkingCompleted, &mut out);
                                    } else if kind == "message" && !txt.is_empty() {
                                        self.push_and_apply(LocalStreamEvent::ResponseStarted, &mut out);
                                        self.push_and_apply(LocalStreamEvent::ResponseDelta { delta: txt.to_string() }, &mut out);
                                        self.push_and_apply(LocalStreamEvent::ResponseCompleted, &mut out);
                                    }
                                }
                            }
                        }
                    }
                    let fin = self.finish();
                    out.extend(fin);
                    return out;
                }
                _ => {}
            }
        }

        match self.protocol {
            LocalProtocol::OllamaNative => {
                if let Some(m) = v.get("message") {
                    if let Some(th) = m.get("thinking").and_then(|c| c.as_str()).filter(|s| !s.is_empty()) {
                        if !self.buffers.thinking_started {
                            self.push_and_apply(LocalStreamEvent::ThinkingStarted, &mut out);
                        }
                        self.push_and_apply(LocalStreamEvent::ThinkingDelta { delta: th.to_string() }, &mut out);
                    }
                    if let Some(tcs) = m.get("tool_calls").and_then(|t| t.as_array()) {
                        for (idx, tc) in tcs.iter().enumerate() {
                            let id = tc.get("id").and_then(|x| x.as_str()).map(|s| s.to_string()).unwrap_or_else(|| format!("ollama-call-{}", idx));
                            let fn_obj = tc.get("function").unwrap_or(tc);
                            let name = fn_obj.get("name").and_then(|x| x.as_str()).unwrap_or("").to_string();
                            let args = match fn_obj.get("arguments") {
                                Some(Value::String(s)) => s.clone(),
                                Some(other) => other.to_string(),
                                None => String::new(),
                            };
                            self.push_and_apply(LocalStreamEvent::ToolCallStarted { id: id.clone(), name: name.clone() }, &mut out);
                            self.push_and_apply(LocalStreamEvent::ToolCallCompleted { id, name, arguments: args }, &mut out);
                        }
                    }
                    if m.get("role").and_then(|r| r.as_str()) == Some("tool") {
                        let name = m.get("tool_name").and_then(|n| n.as_str()).unwrap_or("tool").to_string();
                        let content = m.get("content").and_then(|c| c.as_str()).unwrap_or("").to_string();
                        let id = m.get("tool_call_id").and_then(|i| i.as_str()).unwrap_or("tool-res").to_string();
                        self.push_and_apply(LocalStreamEvent::ToolResult { id, name, content }, &mut out);
                    } else if let Some(c) = m.get("content").and_then(|x| x.as_str()).filter(|s| !s.is_empty()) {
                        if !self.buffers.response_started {
                            self.push_and_apply(LocalStreamEvent::ResponseStarted, &mut out);
                        }
                        self.push_and_apply(LocalStreamEvent::ResponseDelta { delta: c.to_string() }, &mut out);
                    }
                } else if let Some(c) = v.get("response").and_then(|x| x.as_str()).filter(|s| !s.is_empty()) {
                    if !self.buffers.response_started {
                        self.push_and_apply(LocalStreamEvent::ResponseStarted, &mut out);
                    }
                    self.push_and_apply(LocalStreamEvent::ResponseDelta { delta: c.to_string() }, &mut out);
                }

                if v.get("done").and_then(|d| d.as_bool()) == Some(true) {
                    if v.get("eval_count").is_some() || v.get("total_duration").is_some() {
                        self.buffers.provider_metadata = Some(json!({
                            "done_reason": v.get("done_reason"),
                            "eval_count": v.get("eval_count"),
                            "total_duration": v.get("total_duration"),
                        }));
                    }
                    let fin = self.finish();
                    out.extend(fin);
                }
            }
            LocalProtocol::OpenAiCompatible => {
                if v.get("usage").is_some() {
                    self.buffers.provider_metadata = Some(v.get("usage").cloned().unwrap_or(Value::Null));
                }
                if let Some(first) = v.get("choices").and_then(|c| c.as_array()).and_then(|a| a.first()) {
                    if let Some(d) = first.get("delta") {
                        if let Some(th) = d
                            .get("reasoning_content")
                            .or_else(|| d.get("reasoning"))
                            .and_then(|c| c.as_str())
                            .filter(|s| !s.is_empty())
                        {
                            if !self.buffers.thinking_started {
                                self.push_and_apply(LocalStreamEvent::ThinkingStarted, &mut out);
                            }
                            self.push_and_apply(LocalStreamEvent::ThinkingDelta { delta: th.to_string() }, &mut out);
                        }
                        if let Some(tcs) = d.get("tool_calls").and_then(|t| t.as_array()) {
                            for tc in tcs {
                                let idx = tc.get("index").and_then(|x| x.as_u64()).unwrap_or(0);
                                let opt_id = tc.get("id").and_then(|x| x.as_str()).map(|s| s.to_string());
                                let fn_obj = tc.get("function");
                                let opt_name = fn_obj.and_then(|f| f.get("name")).and_then(|x| x.as_str()).map(|s| s.to_string());
                                let opt_args = fn_obj.and_then(|f| f.get("arguments")).and_then(|x| x.as_str()).map(|s| s.to_string());
                                let entry = self.open_tool_indices.entry(idx).or_insert_with(|| {
                                    crate::types::LocalToolCallRecord {
                                        id: opt_id.clone().unwrap_or_else(|| format!("call-{}", idx)),
                                        name: opt_name.clone().unwrap_or_default(),
                                        arguments: String::new(),
                                        status: "started".into(),
                                    }
                                });
                                if let Some(ref new_id) = opt_id {
                                    if !new_id.is_empty() {
                                        entry.id = new_id.clone();
                                    }
                                }
                                if let Some(ref new_name) = opt_name {
                                    if !new_name.is_empty() {
                                        entry.name = new_name.clone();
                                    }
                                }
                                let call_id = entry.id.clone();
                                let call_name = entry.name.clone();
                                if opt_id.is_some() || opt_name.is_some() {
                                    self.push_and_apply(
                                        LocalStreamEvent::ToolCallStarted {
                                            id: call_id.clone(),
                                            name: call_name,
                                        },
                                        &mut out,
                                    );
                                }
                                if let Some(arg_delta) = opt_args {
                                    if !arg_delta.is_empty() {
                                        if let Some(ent) = self.open_tool_indices.get_mut(&idx) {
                                            ent.arguments.push_str(&arg_delta);
                                        }
                                        self.push_and_apply(
                                            LocalStreamEvent::ToolCallArgumentsDelta {
                                                id: call_id,
                                                delta: arg_delta,
                                            },
                                            &mut out,
                                        );
                                    }
                                }
                            }
                        }
                        if let Some(c) = d.get("content").and_then(|c| c.as_str()).filter(|s| !s.is_empty()) {
                            if !self.buffers.response_started {
                                self.push_and_apply(LocalStreamEvent::ResponseStarted, &mut out);
                            }
                            self.push_and_apply(LocalStreamEvent::ResponseDelta { delta: c.to_string() }, &mut out);
                        }
                    } else if let Some(msg) = first.get("message") {
                        let evs = self.feed_non_streaming_json(&json!({ "choices": [{ "message": msg }] }));
                        out.extend(evs);
                    }

                    if let Some(fin_reason) = first.get("finish_reason").and_then(|r| r.as_str()) {
                        if !fin_reason.is_empty() {
                            let fin = self.finish();
                            out.extend(fin);
                        }
                    }
                }
            }
        }
        out
    }
}

fn extract_json_error(v: &Value) -> Option<String> {
    if let Some(err) = v.get("error") {
        if let Some(msg) = err.get("message").and_then(|m| m.as_str()) {
            return Some(msg.to_string());
        }
        if let Some(s) = err.as_str() {
            return Some(s.to_string());
        }
        if !err.is_null() {
            return Some(err.to_string());
        }
    }
    None
}

fn credential_target_name(endpoint_id: &str) -> String {
    format!("GlobalChat/LocalEndpoint/{}", endpoint_id)
}

#[cfg(target_os = "windows")]
pub fn store_endpoint_api_key(endpoint_id: &str, api_key: &str) -> Result<(), String> {
    use windows::core::PWSTR;
    use windows::Win32::Security::Credentials::{
        CredWriteW, CREDENTIALW, CRED_PERSIST_LOCAL_MACHINE, CRED_TYPE_GENERIC,
    };

    let clean = api_key.trim();
    if clean.is_empty() {
        return delete_endpoint_api_key(endpoint_id);
    }
    let target = credential_target_name(endpoint_id);
    let mut target_w: Vec<u16> = target.encode_utf16().chain(Some(0)).collect();
    let mut user_w: Vec<u16> = "local_endpoint".encode_utf16().chain(Some(0)).collect();
    let mut blob = clean.as_bytes().to_vec();

    let mut cred = CREDENTIALW::default();
    cred.Type = CRED_TYPE_GENERIC;
    cred.TargetName = PWSTR(target_w.as_mut_ptr());
    cred.UserName = PWSTR(user_w.as_mut_ptr());
    cred.Persist = CRED_PERSIST_LOCAL_MACHINE;
    cred.CredentialBlobSize = u32::try_from(blob.len()).map_err(|_| "API key is too large".to_string())?;
    cred.CredentialBlob = blob.as_mut_ptr();

    unsafe { CredWriteW(&cred, 0) }
        .map_err(|e| format!("Failed saving credential in Windows Credential Manager: {}", e))
}

#[cfg(target_os = "windows")]
pub fn load_endpoint_api_key(endpoint_id: &str) -> Result<Option<String>, String> {
    use windows::core::PCWSTR;
    use windows::Win32::Security::Credentials::{CredFree, CredReadW, CREDENTIALW, CRED_TYPE_GENERIC};

    let target = credential_target_name(endpoint_id);
    let target_w: Vec<u16> = target.encode_utf16().chain(Some(0)).collect();
    let mut pcred: *mut CREDENTIALW = std::ptr::null_mut();

    let res = unsafe { CredReadW(PCWSTR(target_w.as_ptr()), CRED_TYPE_GENERIC, 0, &mut pcred) };
    if let Err(err) = res {
        // ERROR_NOT_FOUND = 1168 (HRESULT 0x80070490)
        if err.code().0 as u32 == 0x80070490 || err.code().0 == 1168 {
            return Ok(None);
        }
        return Err(format!("Failed reading credential: {}", err));
    }
    if pcred.is_null() {
        return Ok(None);
    }

    let secret = unsafe {
        let len = (*pcred).CredentialBlobSize as usize;
        let slice = if len > 0 && !(*pcred).CredentialBlob.is_null() {
            std::slice::from_raw_parts((*pcred).CredentialBlob, len)
        } else {
            &[]
        };
        let s = String::from_utf8_lossy(slice).to_string();
        CredFree(pcred as *const _);
        s
    };

    if secret.trim().is_empty() {
        Ok(None)
    } else {
        Ok(Some(secret))
    }
}

#[cfg(target_os = "windows")]
pub fn delete_endpoint_api_key(endpoint_id: &str) -> Result<(), String> {
    use windows::core::PCWSTR;
    use windows::Win32::Security::Credentials::{CredDeleteW, CRED_TYPE_GENERIC};

    let target = credential_target_name(endpoint_id);
    let target_w: Vec<u16> = target.encode_utf16().chain(Some(0)).collect();
    match unsafe { CredDeleteW(PCWSTR(target_w.as_ptr()), CRED_TYPE_GENERIC, 0) } {
        Ok(()) => Ok(()),
        Err(err) if err.code().0 as u32 == 0x80070490 || err.code().0 == 1168 => Ok(()),
        Err(err) => Err(format!("Failed deleting credential: {}", err)),
    }
}

#[cfg(not(target_os = "windows"))]
pub fn store_endpoint_api_key(_endpoint_id: &str, _api_key: &str) -> Result<(), String> {
    Ok(())
}

#[cfg(not(target_os = "windows"))]
pub fn load_endpoint_api_key(_endpoint_id: &str) -> Result<Option<String>, String> {
    Ok(None)
}

#[cfg(not(target_os = "windows"))]
pub fn delete_endpoint_api_key(_endpoint_id: &str) -> Result<(), String> {
    Ok(())
}

