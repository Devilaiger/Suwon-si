use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ProviderType {
    ChatGPT,
    Claude,
    Gemini,
    DeepSeek,
    Kimi,
    ZaiGlm,
    Grok,
    Mistral,
    Qwen,
    Perplexity,
    Genspark,
    MetaAi,
}

impl ProviderType {
    pub const ALL: &'static [ProviderType] = &[
        ProviderType::ChatGPT,
        ProviderType::Claude,
        ProviderType::Gemini,
        ProviderType::DeepSeek,
        ProviderType::Kimi,
        ProviderType::ZaiGlm,
        ProviderType::Grok,
        ProviderType::Mistral,
        ProviderType::Qwen,
        ProviderType::Perplexity,
        ProviderType::Genspark,
        ProviderType::MetaAi,
    ];

    pub fn as_str(&self) -> &'static str {
        match self {
            ProviderType::ChatGPT => "chatgpt",
            ProviderType::Claude => "claude",
            ProviderType::Gemini => "gemini",
            ProviderType::DeepSeek => "deepseek",
            ProviderType::Kimi => "kimi",
            ProviderType::ZaiGlm => "zai",
            ProviderType::Grok => "grok",
            ProviderType::Mistral => "mistral",
            ProviderType::Qwen => "qwen",
            ProviderType::Perplexity => "perplexity",
            ProviderType::Genspark => "genspark",
            ProviderType::MetaAi => "meta",
        }
    }

    pub fn display_name(&self) -> &'static str {
        match self {
            ProviderType::ChatGPT => "ChatGPT (Web)",
            ProviderType::Claude => "Claude (Web)",
            ProviderType::Gemini => "Gemini (Web)",
            ProviderType::DeepSeek => "DeepSeek (Web)",
            ProviderType::Kimi => "Kimi (Web)",
            ProviderType::ZaiGlm => "Zai GLM (Web)",
            ProviderType::Grok => "Grok (Web)",
            ProviderType::Mistral => "Mistral (Web)",
            ProviderType::Qwen => "Qwen AI (Web)",
            ProviderType::Perplexity => "Perplexity (Web)",
            ProviderType::Genspark => "Genspark (Web)",
            ProviderType::MetaAi => "Meta AI (Web)",
        }
    }

    pub fn default_url(&self) -> &'static str {
        match self {
            ProviderType::ChatGPT => "https://chatgpt.com",
            ProviderType::Claude => "https://claude.ai",
            ProviderType::Gemini => "https://gemini.google.com",
            ProviderType::DeepSeek => "https://chat.deepseek.com/",
            ProviderType::Kimi => "https://www.kimi.com/",
            ProviderType::ZaiGlm => "https://chat.z.ai/",
            ProviderType::Grok => "https://grok.com/",
            ProviderType::Mistral => "https://chat.mistral.ai/work",
            ProviderType::Qwen => "https://chat.qwen.ai/",
            ProviderType::Perplexity => "https://www.perplexity.ai/",
            ProviderType::Genspark => "https://www.genspark.ai/",
            ProviderType::MetaAi => "https://www.meta.ai/",
        }
    }

    pub fn is_allowed_url(&self, url: &str) -> bool {
        let Ok(parsed) = reqwest::Url::parse(url) else { return false; };
        if parsed.scheme() != "https" || !parsed.username().is_empty() || parsed.password().is_some()
            || parsed.port_or_known_default() != Some(443) { return false; }
        let Some(host) = parsed.host_str() else { return false; };
        if ["accounts.google.com", "appleid.apple.com", "login.live.com"].contains(&host) {
            return true;
        }
        if host == "github.com" && parsed.path() == "/login" { return true; }
        let allowed: &[&str] = match self {
            ProviderType::ChatGPT => &["chatgpt.com", "chat.openai.com", "auth0.openai.com", "auth.openai.com"],
            ProviderType::Claude => &["claude.ai"],
            ProviderType::Gemini => &["gemini.google.com", "myaccount.google.com"],
            ProviderType::DeepSeek => &["chat.deepseek.com", "auth.deepseek.com"],
            ProviderType::Kimi => &["www.kimi.com", "kimi.com", "kimi.moonshot.cn"],
            ProviderType::ZaiGlm => &["chat.z.ai", "z.ai"],
            ProviderType::Grok => &["grok.com", "x.com", "twitter.com"],
            ProviderType::Mistral => &["chat.mistral.ai", "auth.mistral.ai"],
            ProviderType::Qwen => &["chat.qwen.ai", "account.aliyun.com"],
            ProviderType::Perplexity => &["www.perplexity.ai", "perplexity.ai"],
            ProviderType::Genspark => &["www.genspark.ai", "genspark.ai"],
            ProviderType::MetaAi => &["www.meta.ai", "meta.ai", "auth.meta.com", "facebook.com"],
        };
        allowed.contains(&host)
    }

    pub fn from_str_loose(s: &str) -> Option<Self> {
        let l = s.trim().to_lowercase();
        if l.contains("chatgpt") || l.contains("openai") {
            Some(ProviderType::ChatGPT)
        } else if l.contains("claude") || l.contains("anthropic") {
            Some(ProviderType::Claude)
        } else if l.contains("gemini") || l.contains("google") {
            Some(ProviderType::Gemini)
        } else if l.contains("deepseek") {
            Some(ProviderType::DeepSeek)
        } else if l.contains("kimi") || l.contains("moonshot") {
            Some(ProviderType::Kimi)
        } else if l.contains("zai") || l.contains("glm") {
            Some(ProviderType::ZaiGlm)
        } else if l.contains("grok") || l.contains("xai") {
            Some(ProviderType::Grok)
        } else if l.contains("mistral") || l.contains("lechat") {
            Some(ProviderType::Mistral)
        } else if l.contains("qwen") || l.contains("tongyi") {
            Some(ProviderType::Qwen)
        } else if l.contains("perplexity") {
            Some(ProviderType::Perplexity)
        } else if l.contains("genspark") {
            Some(ProviderType::Genspark)
        } else if l.contains("meta") || l.contains("llama") {
            Some(ProviderType::MetaAi)
        } else {
            None
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BrowserSessionState {
    Disconnected,
    Connecting,
    LoginRequired,
    Connected,
    Working,
    Error(String),
}

impl BrowserSessionState {
    pub fn as_str(&self) -> &'static str {
        match self {
            BrowserSessionState::Disconnected => "Disconnected",
            BrowserSessionState::Connecting => "Connecting",
            BrowserSessionState::LoginRequired => "Login required",
            BrowserSessionState::Connected => "Connected",
            BrowserSessionState::Working => "Working",
            BrowserSessionState::Error(_) => "Error",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BrowserSession {
    pub id: String,
    pub provider: ProviderType,
    pub state: BrowserSessionState,
    pub current_url: String,
    pub title: String,
    pub created_at: String,
    pub last_active: String,
}

/// Authoritative per-provider session mapping across auth, browser, JS bridge, and operating mode.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProviderSessionRecord {
    pub provider: ProviderType,
    pub participant_id: Option<String>,
    pub profile_id: String,
    pub session_id: String,
    pub webview_instance_id: String,
    pub auth_state: crate::types::ProviderAuthState,
    pub browser_state: crate::types::BrowserLifecycleState,
    pub bridge_state: crate::types::JsBridgeState,
    pub availability: crate::types::ExecutionAvailability,
    pub visibility: crate::types::WindowVisibility,
    #[serde(default)]
    pub operating_mode: crate::types::BrowserOperatingMode,
    #[serde(default)]
    pub browser_pid: Option<u32>,
    #[serde(default)]
    pub browser_executable: Option<String>,
    #[serde(default)]
    pub window_count: usize,
    #[serde(default)]
    pub taskbar_entry: bool,
    pub cdp_port: Option<u16>,
    pub current_url: String,
    pub last_error: Option<String>,
    #[serde(default)]
    pub verified_at_ms: Option<i64>,
}

impl ProviderSessionRecord {
    pub fn to_session_info(&self) -> crate::types::BrowserSessionInfo {
        let compat_state = match self.browser_state {
            crate::types::BrowserLifecycleState::Running => {
                if self.availability == crate::types::ExecutionAvailability::Busy {
                    "Working"
                } else {
                    "Connected"
                }
            }
            crate::types::BrowserLifecycleState::Initializing => "Connecting",
            crate::types::BrowserLifecycleState::Stopped | crate::types::BrowserLifecycleState::NotInitialized => "Disconnected",
            crate::types::BrowserLifecycleState::Failed => "Error",
        };
        crate::types::BrowserSessionInfo {
            id: self.session_id.clone(),
            provider: self.provider.as_str().to_string(),
            state: compat_state.to_string(),
            current_url: self.current_url.clone(),
            title: self.provider.display_name().to_string(),
            participant_id: self.participant_id.clone(),
            profile_id: self.profile_id.clone(),
            cdp_port: self.cdp_port,
            cdp_endpoint: self.cdp_port.map(|p| format!("127.0.0.1:{}", p)),
            auth_state: Some(self.auth_state),
            browser_state: self.browser_state,
            bridge_state: self.bridge_state,
            availability: self.availability,
            visibility: self.visibility,
            operating_mode: self.operating_mode,
            headless: self.operating_mode.is_headless(),
            browser_pid: self.browser_pid,
            browser_executable: self.browser_executable.clone(),
            window_count: self.window_count,
            taskbar_entry: self.taskbar_entry,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "action", content = "params")]
pub enum BrowserAction {
    #[serde(rename = "navigate")]
    Navigate { url: String },
    #[serde(rename = "inspect_content")]
    InspectContent,
    #[serde(rename = "locate_interactive")]
    LocateInteractive,
    #[serde(rename = "click")]
    Click { selector: String },
    #[serde(rename = "type_text")]
    TypeText { selector: String, text: String },
    #[serde(rename = "submit")]
    Submit { selector: String },
    #[serde(rename = "scroll")]
    Scroll { direction: String, amount: i32 },
    #[serde(rename = "detect_loading")]
    DetectLoading,
    #[serde(rename = "read_response")]
    ReadResponse,
    #[serde(rename = "check_login_state")]
    CheckLoginState,
    #[serde(rename = "upload_files")]
    UploadFiles {
        /// Tuples of (canonical_sanitized_path, original_filename)
        files: Vec<(String, String)>,
    },
    #[serde(rename = "verify_uploaded_attachments")]
    VerifyUploadedAttachments { filenames: Vec<String> },
    #[serde(rename = "inspect_upload_capabilities")]
    InspectUploadCapabilities,
    #[serde(rename = "start_new_conversation")]
    StartNewConversation,
    #[serde(rename = "get_current_thread_url")]
    GetCurrentThreadUrl,
    #[serde(rename = "check_context_limit_warning")]
    CheckContextLimitWarning,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BrowserActionResult {
    pub success: bool,
    pub action_type: String,
    pub data: Option<serde_json::Value>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", content = "payload")]
pub enum BrowserEvent {
    StateChanged {
        session_id: String,
        state: BrowserSessionState,
    },
    PageLoaded {
        session_id: String,
        url: String,
        title: String,
    },
    ResponseDelta {
        session_id: String,
        text: String,
        is_final: bool,
    },
    ActionCompleted {
        session_id: String,
        result: BrowserActionResult,
    },
    Error {
        session_id: String,
        message: String,
    },
    AuthVerified {
        session_id: String,
        provider: String,
        attempt_id: String,
    },
    AuthCancelled {
        session_id: String,
        provider: String,
        attempt_id: String,
    },
    SessionSynced(crate::types::BrowserSessionInfo),
    AuthStateSynced {
        provider: String,
        auth_state: crate::types::ProviderAuthState,
        reason: Option<String>,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateSessionRequest {
    pub provider: String,
    pub initial_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NavigateRequest {
    pub url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ActionRequest {
    #[serde(flatten)]
    pub action: BrowserAction,
}

