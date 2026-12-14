use std::collections::HashMap;
use gpui::*;
use serde::{Deserialize, Serialize};
use crate::global_chat::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ActiveModal {
    None,
    Invite,
    Settings,
    DirectMessagePicker,
    ScheduleMessage,
    CreateRoom,
    EditRoomName,
    EditRoomDescription,
    ManageRoomMembers,
    ManageAiTeammates,
    ConfirmDisbandRoom,
    Inbox,
    FileViewer,
    ContextInspector,
    PromptLibrary,
    Documents,
    History,
    AgentConfig,
    RoomPermissions,
    RenameSharedFile,
    ConfirmAction,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum RecipientMode {
    None,
    Selected,
    AllRoomAi,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum InviteStep {
    ChooseType,
    AiTeammate,
    HumanTeammate,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum AiSubTab {
    ProviderAccount,
    ApiKey,
    LocalEndpoint,
    GodMode,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum HumanSubTab {
    Email,
    InviteLink,
    Workspace,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ActiveInputField {
    ChatMessage,
    ModalTeammateName,
    ModalApiKey,
    ModalHumanEmail,
    SearchWorkspace,
    ModalLocalEndpointUrl,
    ModalLocalHost,
    ModalLocalPort,
    ModalLocalPath,
    ModalLocalModelId,
    ModalLocalModelFilter,
    ModalLocalTeammateName,
    ModalLocalDescription,
    ModalLocalContextLength,
    ModalLocalApiKey,
    ModalScheduleDate,
    ModalScheduleTime,
    ModalRoomName,
    ModalRoomDescription,
    SharedContextSearch,
    FileViewerSearch,
    PromptLibrarySearch,
    PromptTitleInput,
    PromptBodyInput,
    DocumentsModalSearch,
    HistoryModalSearch,
    NewChatListName,
    AgentConfigInstructions,
    AgentConfigTask,
    AgentConfigModel,
    RenameSharedFileInput,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize, Default)]
pub enum ProviderAuthState {
    #[default]
    Disconnected,
    LoginRequired,
    Authenticating,
    VerificationPending,
    VerifyingSession,
    Authenticated,
    AuthenticationFailed,
    LoginCancelled,
    SessionExpired,
    Invalid,
}

impl ProviderAuthState {
    pub fn as_str(&self) -> &'static str {
        match self {
            ProviderAuthState::Disconnected => "Disconnected",
            ProviderAuthState::LoginRequired => "Login Required",
            ProviderAuthState::Authenticating => "Authenticating",
            ProviderAuthState::VerificationPending => "Verification Pending",
            ProviderAuthState::VerifyingSession => "Verifying Session",
            ProviderAuthState::Authenticated => "Authenticated",
            ProviderAuthState::AuthenticationFailed => "Authentication Failed",
            ProviderAuthState::LoginCancelled => "Login Cancelled",
            ProviderAuthState::SessionExpired => "Session Expired",
            ProviderAuthState::Invalid => "Invalid",
        }
    }

    pub fn from_persisted_str(s: &str) -> Self {
        match s.trim() {
            "LoginRequired" | "Login Required" => Self::LoginRequired,
            "Authenticating" => Self::Authenticating,
            "VerificationPending" | "Verification Pending" => Self::VerificationPending,
            "VerifyingSession" | "Verifying Session" => Self::VerifyingSession,
            "Authenticated" => Self::Authenticated,
            "AuthenticationFailed" | "Authentication Failed" => Self::AuthenticationFailed,
            "LoginCancelled" | "Login Cancelled" => Self::LoginCancelled,
            "SessionExpired" | "Session Expired" => Self::SessionExpired,
            "Invalid" => Self::Invalid,
            _ => Self::Disconnected,
        }
    }

    pub fn is_authenticated(&self) -> bool {
        matches!(self, ProviderAuthState::Authenticated)
    }

    pub fn is_locked(&self) -> bool {
        !self.is_authenticated()
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PersistedProviderAuthRecord {
    pub provider_id: String,
    pub browser_profile_id: String,
    pub auth_status: ProviderAuthState,
    pub last_verified_at_ms: Option<i64>,
    pub verification_method: String,
    pub verification_attempt_id: Option<String>,
    pub session_validity_info: String,
    pub last_verification_result: String,
    pub updated_at_ms: i64,
}

/// Emits structured non-secret lifecycle telemetry for authentication state transitions.
pub fn log_auth_lifecycle(
    stage: &str,
    provider_id: &str,
    profile_id: &str,
    attempt_id: Option<&str>,
    prev_state: ProviderAuthState,
    next_state: ProviderAuthState,
    outcome: &str,
    reason: &str,
) {
    let ts_ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0);
    eprintln!(
        "[AuthLifecycle ts_ms={} stage=\"{}\" provider=\"{}\" profile=\"{}\" attempt=\"{}\" prev=\"{}\" next=\"{}\" outcome=\"{}\" reason=\"{}\"]",
        ts_ms,
        stage,
        provider_id,
        profile_id,
        attempt_id.unwrap_or("-"),
        prev_state.as_str(),
        next_state.as_str(),
        outcome,
        reason.replace('"', "'"),
    );
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize, Default)]
pub enum BrowserLifecycleState {
    #[default]
    NotInitialized,
    Initializing,
    Running,
    Stopped,
    Failed,
}

impl BrowserLifecycleState {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::NotInitialized => "Not initialized",
            Self::Initializing => "Initializing",
            Self::Running => "Running",
            Self::Stopped => "Stopped",
            Self::Failed => "Failed",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize, Default)]
pub enum JsBridgeState {
    #[default]
    NotInitialized,
    Initializing,
    Ready,
    Disconnected,
    Failed,
}

impl JsBridgeState {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::NotInitialized => "Not initialized",
            Self::Initializing => "Initializing",
            Self::Ready => "Ready",
            Self::Disconnected => "Disconnected",
            Self::Failed => "Failed",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize, Default)]
pub enum ExecutionAvailability {
    Ready,
    Busy,
    Reconnecting,
    #[default]
    Unavailable,
}

impl ExecutionAvailability {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Ready => "Ready",
            Self::Busy => "Busy",
            Self::Reconnecting => "Reconnecting",
            Self::Unavailable => "Unavailable",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize, Default)]
pub enum WindowVisibility {
    Visible,
    #[default]
    Hidden,
}

impl WindowVisibility {
    pub fn is_visible(&self) -> bool {
        matches!(self, Self::Visible)
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Visible => "Visible",
            Self::Hidden => "Hidden",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize, Default)]
pub enum BrowserOperatingMode {
    #[default]
    Headless,
    Inspect,
    Auth,
}

impl BrowserOperatingMode {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Headless => "headless",
            Self::Inspect => "inspect",
            Self::Auth => "auth",
        }
    }

    pub fn is_headless(&self) -> bool {
        matches!(self, Self::Headless)
    }

    pub fn is_visible(&self) -> bool {
        !self.is_headless()
    }
}

/// Derives the human-facing teammate card label strictly from separated state dimensions.
pub fn derive_teammate_display_status(
    auth: ProviderAuthState,
    browser: BrowserLifecycleState,
    bridge: JsBridgeState,
    availability: ExecutionAvailability,
) -> (&'static str, bool) {
    // Returns (display_label, needs_user_reauth)
    match auth {
        ProviderAuthState::Authenticated => {
            if availability == ExecutionAvailability::Busy {
                ("Connected · Working", false)
            } else if bridge == JsBridgeState::Ready && browser == BrowserLifecycleState::Running {
                ("Connected", false)
            } else if browser == BrowserLifecycleState::Stopped
                || browser == BrowserLifecycleState::NotInitialized
                || browser == BrowserLifecycleState::Initializing
            {
                ("Restoring browser", false)
            } else if bridge == JsBridgeState::Disconnected || bridge == JsBridgeState::Failed {
                ("Recovering bridge", false)
            } else if bridge == JsBridgeState::Initializing
                || availability == ExecutionAvailability::Reconnecting
            {
                ("Restoring connection", false)
            } else {
                ("Connected", false)
            }
        }
        ProviderAuthState::Authenticating
        | ProviderAuthState::VerificationPending
        | ProviderAuthState::VerifyingSession => ("Verifying", false),
        ProviderAuthState::SessionExpired => ("Authentication required", true),
        ProviderAuthState::AuthenticationFailed
        | ProviderAuthState::LoginRequired
        | ProviderAuthState::Invalid
        | ProviderAuthState::Disconnected
        | ProviderAuthState::LoginCancelled => ("Login required", true),
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct UiParticipant {
    pub id: String,
    pub display_name: String,
    pub handle: String,
    pub principal_type: String, // "HUMAN", "PRIMARY_AI", "EXTERNAL_AGENT", "SYSTEM"
    pub role_title: String,
    pub provider_model: String,
    pub is_online: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct UiToolCall {
    pub id: String,
    pub name: String,
    pub risk_tier: String,
    pub state: String,
    pub args: String,
    pub output: Option<String>,
}

impl From<&ToolCallRecord> for UiToolCall {
    fn from(tool: &ToolCallRecord) -> Self {
        Self {
            id: tool.id.clone(), name: tool.tool_name.clone(), args: tool.args_json.clone(),
            risk_tier: match tool.risk_tier { 1 => "Read only", 2 => "Mutating", 3 => "Privileged", _ => "Unknown risk" }.into(),
            state: match tool.state {
                1 => "Requested", 2 => "Validated", 3 => "Awaiting approval", 4 => "Running",
                5 => "Completed", 6 => "Failed", 7 => "Denied", 8 => "Timed out", 9 => "Cancelled", _ => "Unknown",
            }.into(),
            output: (!tool.output_json.is_empty()).then(|| tool.output_json.clone()),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct LocalToolCallRecord {
    pub id: String,
    pub name: String,
    pub arguments: String,
    #[serde(default)]
    pub status: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct LocalToolResultRecord {
    pub id: String,
    pub name: String,
    pub content: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ResponseBlock {
    Heading {
        level: u8,
        text: String,
    },
    Paragraph {
        text: String,
    },
    List {
        ordered: bool,
        items: Vec<String>,
    },
    Table {
        headers: Vec<String>,
        rows: Vec<Vec<String>>,
    },
    CodeBlock {
        language: Option<String>,
        code: String,
    },
    Math {
        latex: String,
        display: bool,
    },
    Quote {
        text: String,
    },
    Link {
        label: String,
        url: String,
    },
    Image {
        src: String,
        alt: Option<String>,
        caption: Option<String>,
        width: Option<u32>,
        height: Option<u32>,
    },
    ChartOrVisual {
        kind: String,
        title: Option<String>,
        summary: String,
        data_url: Option<String>,
        raw_svg_text: Option<String>,
    },
    Attachment {
        name: String,
        url: Option<String>,
        mime: Option<String>,
    },
    Unsupported {
        fallback_text: String,
        tag: String,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct ComposerAttachment {
    pub id: String,
    pub filename: String,
    pub mime_type: String,
    pub ext: String,
    pub is_image: bool,
    pub byte_size: u64,
    pub local_path: String,
    #[serde(default)]
    pub sha256_hash: String,
    #[serde(default)]
    pub category: String,
    #[serde(default)]
    pub storage_ref: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct AttachmentDeliveryRecord {
    pub attachment_id: String,
    pub filename: String,
    pub recipient_id: String,
    pub recipient_name: String,
    pub mode: String,  // "NativeUpload" | "VisionBase64" | "ExtractedText" | "Blocked"
    pub state: String, // "Queued" | "CheckingCapabilities" | "PreparingAttachment" | "Uploading" | "AttachmentAccepted" | "Preprocessed" | "Unsupported" | "Failed"
    pub detail: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct RetryableDispatchMeta {
    pub room_id: String,
    pub room_title: String,
    pub target_participant_id: String,
    pub target_kind: String, // "LOCAL" | "WEB"
    pub original_prompt: String,
    #[serde(default)]
    pub attachments: Vec<ComposerAttachment>,
    #[serde(default)]
    pub continuation_prefix: Option<String>,
    #[serde(default)]
    pub allow_vision_override: bool,
    #[serde(default)]
    pub strip_unsupported_attachments: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct MessageReaction {
    pub emoji: String,
    pub participant_id: String,
    pub participant_name: String,
    pub created_at_ms: i64,
}

#[derive(Clone, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct ScheduledMessageRecord {
    pub id: String,
    pub room_id: String,
    pub room_title: String,
    pub sender_id: String,
    pub content_text: String,
    pub everyone_selected: bool,
    pub recipient_ids: Vec<String>,
    pub attachments: Vec<ComposerAttachment>,
    pub scheduled_at_ms: i64,
    pub timezone_label: String,
    pub status: String, // "PENDING", "SENDING", "SENT", "FAILED", "CANCELLED"
    pub delivered_delayed: bool,
    pub error_message: Option<String>,
    pub created_at_ms: i64,
    pub sent_at_ms: Option<i64>,
}

#[derive(Clone, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct UiMessage {
    #[serde(default)]
    pub created_at_ms: i64,
    #[serde(default)]
    pub parent_message_id: Option<String>,
    pub id: String,
    pub sender: String,
    pub sender_type: String, // "HUMAN", "PRIMARY_AI", "EXTERNAL_AGENT", "SYSTEM"
    pub badge: String,       // "HUMAN", "YOU", "AI", etc.
    pub role_subtitle: String,
    pub text: String,
    pub timestamp: String,
    pub items: Vec<(String, String)>,
    pub tools: Vec<UiToolCall>,
    pub reply_to: Option<(String, String)>,
    pub card_title: Option<String>,
    pub footer_note: Option<String>,
    #[serde(default)]
    pub blocks: Vec<ResponseBlock>,
    #[serde(default)]
    pub activity_state: Option<String>,
    #[serde(default)]
    pub attachments: Vec<ComposerAttachment>,
    #[serde(default)]
    pub reactions: Vec<MessageReaction>,
    #[serde(default)]
    pub recipient_labels: Vec<String>,
    #[serde(default)]
    pub recipient_ids: Vec<String>,
    #[serde(default)]
    pub scheduled_delayed: bool,
    #[serde(default)]
    pub generation_id: Option<String>,
    #[serde(default)]
    pub attachment_deliveries: Vec<AttachmentDeliveryRecord>,
    #[serde(default)]
    pub context_refreshed: bool,
    #[serde(default)]
    pub retry_meta: Option<RetryableDispatchMeta>,
    #[serde(default)]
    pub thinking_content: Option<String>,
    #[serde(default)]
    pub generation_status: Option<String>,
    #[serde(default)]
    pub tool_calls_info: Vec<LocalToolCallRecord>,
    #[serde(default)]
    pub tool_results_info: Vec<LocalToolResultRecord>,
    #[serde(default)]
    pub provider_metadata: Option<serde_json::Value>,
    #[serde(default)]
    pub edited_at_ms: Option<i64>,
}

fn default_true() -> bool {
    true
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize, Default)]
pub enum MemberRole {
    Owner,
    Admin,
    #[default]
    Member,
    Viewer,
}

impl MemberRole {
    pub const ALL: [Self; 4] = [Self::Owner, Self::Admin, Self::Member, Self::Viewer];

    pub fn label(self) -> &'static str {
        match self {
            Self::Owner => "Owner",
            Self::Admin => "Admin",
            Self::Member => "Member",
            Self::Viewer => "Viewer",
        }
    }

    pub fn default_permissions(self) -> MemberPermissions {
        match self {
            Self::Owner | Self::Admin => MemberPermissions {
                can_invite: true,
                can_upload_context: true,
                can_configure_agents: true,
            },
            Self::Member => MemberPermissions {
                can_invite: false,
                can_upload_context: true,
                can_configure_agents: true,
            },
            Self::Viewer => MemberPermissions {
                can_invite: false,
                can_upload_context: false,
                can_configure_agents: false,
            },
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct MemberPermissions {
    #[serde(default = "default_true")]
    pub can_invite: bool,
    #[serde(default = "default_true")]
    pub can_upload_context: bool,
    #[serde(default = "default_true")]
    pub can_configure_agents: bool,
}

impl Default for MemberPermissions {
    fn default() -> Self {
        MemberRole::Member.default_permissions()
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgentRoomConfig {
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default)]
    pub is_default: bool,
    #[serde(default = "default_priority")]
    pub priority: u32,
    #[serde(default)]
    pub custom_instructions: String,
    #[serde(default)]
    pub assigned_task: String,
    #[serde(default = "default_true")]
    pub memory_enabled: bool,
    #[serde(default = "default_true")]
    pub shared_context_access: bool,
}

fn default_priority() -> u32 {
    100
}

impl Default for AgentRoomConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            is_default: false,
            priority: 100,
            custom_instructions: String::new(),
            assigned_task: String::new(),
            memory_enabled: true,
            shared_context_access: true,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize, Default)]
pub enum SharedContextSort {
    #[default]
    Newest,
    Oldest,
    Name,
    FileType,
}

impl SharedContextSort {
    pub const ALL: [Self; 4] = [Self::Newest, Self::Oldest, Self::Name, Self::FileType];

    pub fn label(self) -> &'static str {
        match self {
            Self::Newest => "Newest",
            Self::Oldest => "Oldest",
            Self::Name => "Name",
            Self::FileType => "Type",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PendingDestructiveAction {
    RemoveMember { participant: UiParticipant },
    RemoveAgent { participant: UiParticipant },
    RemoveSharedFiles { file_ids: Vec<String>, summary: String },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoomMetadata {
    #[serde(default)]
    pub avatar_path: Option<String>,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub owner_id: String,
    #[serde(default)]
    pub is_muted: bool,
    #[serde(default)]
    pub is_pinned: bool,
    #[serde(default)]
    pub created_at_ms: i64,
    #[serde(default = "default_true")]
    pub collaborative_mode: bool,
    #[serde(default = "default_true")]
    pub shared_memory_enabled: bool,
    #[serde(default)]
    pub member_roles: HashMap<String, MemberRole>,
    #[serde(default)]
    pub member_permissions: HashMap<String, MemberPermissions>,
    #[serde(default)]
    pub agent_configs: HashMap<String, AgentRoomConfig>,
    #[serde(default)]
    pub excluded_context_file_ids: Vec<String>,
    #[serde(default)]
    pub file_allowed_agents: HashMap<String, Vec<String>>,
}

impl RoomMetadata {
    pub fn allows_context_file_for_agent(&self, file_id: &str, agent_id: &str) -> bool {
        self.file_allowed_agents
            .get(file_id)
            .is_none_or(|allowed| allowed.iter().any(|id| id == agent_id))
    }
}

impl Default for RoomMetadata {
    fn default() -> Self {
        Self {
            avatar_path: None,
            description: String::new(),
            owner_id: String::new(),
            is_muted: false,
            is_pinned: false,
            created_at_ms: 0,
            collaborative_mode: true,
            shared_memory_enabled: true,
            member_roles: HashMap::new(),
            member_permissions: HashMap::new(),
            agent_configs: HashMap::new(),
            excluded_context_file_ids: Vec::new(),
            file_allowed_agents: HashMap::new(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Default, Deserialize, Serialize)]
pub struct UiSharedFile {
    pub id: String,
    #[serde(default)]
    pub room_id: String,
    #[serde(default)]
    pub message_id: String,
    pub filename: String,
    pub file_type: String,
    #[serde(default)]
    pub mime_type: String,
    #[serde(default)]
    pub local_path: String,
    #[serde(default)]
    pub sender_name: String,
    #[serde(default)]
    pub byte_size: u64,
    #[serde(default)]
    pub created_at_ms: i64,
    pub size_or_info: String,
    pub is_pinned: bool,
    pub icon: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct InboxItem {
    pub id: String,
    pub category: String, // "DM", "MENTION", "AI_RESPONSE", "ROOM_MESSAGE", "INVITE"
    pub room_id: String,
    pub room_title: String,
    pub message_id: String,
    pub sender_id: String,
    pub sender_name: String,
    pub title: String,
    pub preview: String,
    pub is_read: bool,
    pub is_dismissed: bool,
    pub created_at_ms: i64,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct BrowserSessionInfo {
    pub id: String,
    pub provider: String,
    pub state: String,
    pub current_url: String,
    pub title: String,
    #[serde(default)]
    pub participant_id: Option<String>,
    #[serde(default)]
    pub profile_id: String,
    #[serde(default)]
    pub cdp_port: Option<u16>,
    #[serde(default)]
    pub cdp_endpoint: Option<String>,
    #[serde(default)]
    pub auth_state: Option<ProviderAuthState>,
    #[serde(default)]
    pub browser_state: BrowserLifecycleState,
    #[serde(default)]
    pub bridge_state: JsBridgeState,
    #[serde(default)]
    pub availability: ExecutionAvailability,
    #[serde(default)]
    pub visibility: WindowVisibility,
    #[serde(default)]
    pub operating_mode: BrowserOperatingMode,
    #[serde(default)]
    pub headless: bool,
    #[serde(default)]
    pub browser_pid: Option<u32>,
    #[serde(default)]
    pub browser_executable: Option<String>,
    #[serde(default)]
    pub window_count: usize,
    #[serde(default)]
    pub taskbar_entry: bool,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct StructuredDiagnostics {
    pub correlation_id: String,
    pub provider_id: String,
    pub participant_id: Option<String>,
    pub conversation_id: Option<String>,
    pub last_op: Option<String>,
    pub session_id: Option<String>,
    pub webview_instance_id: Option<String>,
    pub auth_result: ProviderAuthState,
    pub browser_state: BrowserLifecycleState,
    pub bridge_state: JsBridgeState,
    pub visibility: WindowVisibility,
    pub mode: BrowserOperatingMode,
    pub headless: bool,
    pub browser_pid: Option<u32>,
    pub browser_executable: Option<String>,
    pub window_count: usize,
    pub taskbar_entry: bool,
    pub cdp_endpoint: Option<String>,
    pub session_lookup: String,
    pub submission_result: String,
    pub provider_ack: String,
    pub response_detected: bool,
    pub streaming_completed: bool,
}

impl StructuredDiagnostics {
    pub fn log_stage(&self, stage: &str) {
        let exe = self.browser_executable.as_deref().unwrap_or("msedge.exe");
        let pid = self.browser_pid.map(|p| p.to_string()).unwrap_or_else(|| "none".into());
        let cdp_ep = self.cdp_endpoint.as_deref().unwrap_or("none");
        let part = self.participant_id.as_deref().unwrap_or("none");
        let conv = self.conversation_id.as_deref().unwrap_or("none");
        let op = self.last_op.as_deref().unwrap_or(stage);
        eprintln!(
            "[Diag corr={} stage={}] provider={} participant={} user_data_dir_id={} conversation_id={} browser_pid={} browser_executable={} mode={} headless={} window_count={} taskbar_entry={} cdp_endpoint={} auth={} browser={} cdp={} execution=\"{}\" last_op=\"{}\" lookup=\"{}\" submit=\"{}\" ack=\"{}\" resp_detected={} done={}",
            self.correlation_id,
            stage,
            self.provider_id,
            part,
            self.provider_id,
            conv,
            pid,
            exe,
            self.mode.as_str(),
            self.headless,
            self.window_count,
            self.taskbar_entry,
            cdp_ep,
            self.auth_result.as_str(),
            self.browser_state.as_str(),
            self.bridge_state.as_str(),
            self.session_id.as_deref().unwrap_or("none"),
            op,
            self.session_lookup,
            self.submission_result,
            self.provider_ack,
            self.response_detected,
            self.streaming_completed,
        );
    }
}

pub enum BackendEvent {
    SharedContextLoaded { room_id: String, files: Vec<UiSharedFile> },
    Connected(String),
    ConnectionFailed(String),
    ParticipantsLoaded { room_id: String, participants: Vec<UiParticipant> },
    RoomsLoaded {
        spaces: Vec<(String, Option<usize>)>,
        dms: Vec<(String, bool)>,
        room_map: HashMap<String, String>,
        default_active_room: Option<String>,
    },
    ParticipantAdded(UiParticipant),
    MessageReceived { room_id: String, message: UiMessage },
    MessagesLoaded {
        room_title: String,
        messages: Vec<UiMessage>,
    },
    TextDelta { message_id: String, text: String },
    ToolUpdated(ToolCallRecord),
    ApprovalFinished { id: String, accepted: bool },
    /// The Harness workspace records, reloaded from the backend.
    HarnessLoaded { agents: Vec<HarnessAgent>, providers: Vec<HarnessProvider>, runs: Vec<HarnessRun>, default_workspace: String },
    HarnessLoadFailed(String),
    HarnessActionFailed(String),
    HarnessProviderSaved(HarnessProvider),
    HarnessAgentSaved(HarnessAgent),
    HarnessRunAccepted { run: HarnessRun, agent: Option<HarnessAgent> },
    /// One Harness run changed state.
    HarnessRunUpdated(HarnessRun),
    BrowserServerStarted { port: u16, token: String },
    BrowserSessionUpdated(BrowserSessionInfo),
    BrowserSessionClosed(String),
    ProviderAuthStateUpdated {
        provider: String,
        auth_state: ProviderAuthState,
        reason: Option<String>,
    },
    VisibilityPrefsLoaded(HashMap<String, bool>),
    BrowserAgentStatus {
        message_id: String,
        provider: String,
        status: String,
        footer: String,
        attachment_deliveries: Option<Vec<AttachmentDeliveryRecord>>,
        context_refreshed: bool,
        thread_url: Option<String>,
        epoch: Option<u32>,
    },
    BrowserAgentResponse {
        message_id: String,
        session_id: String,
        provider: String,
        text: String,
        status_step: Option<String>,
        is_final: bool,
        blocks: Vec<ResponseBlock>,
        thread_url: Option<String>,
        epoch: Option<u32>,
        context_refreshed: bool,
    },
    BrowserAgentDeliveryFailed {
        message_id: String,
        provider: String,
        error: String,
        is_auth_error: bool,
        attachment_deliveries: Option<Vec<AttachmentDeliveryRecord>>,
    },
    BrowserAuthVerified { provider: String, attempt_id: String },
    BrowserAuthCancelled { provider: String, attempt_id: String },
    BrowserAuthFailed {
        provider: String,
        attempt_id: String,
        auth_state: ProviderAuthState,
        reason: String,
    },
    LocalEndpointProbeResult {
        request_id: u64,
        normalized_url: String,
        models: Vec<crate::local_models::DiscoveredLocalModel>,
        error: Option<String>,
    },
    LocalModelResponse {
        message_id: String,
        generation_id: String,
        room_id: String,
        participant_id: String,
        profile_id: String,
        text: String,
        thinking_text: String,
        status_stage: String,
        generation_status: String,
        interrupted_partial: bool,
        is_final: bool,
        error: Option<String>,
        attachment_deliveries: Option<Vec<AttachmentDeliveryRecord>>,
        memory_snapshot: Option<crate::conversation_memory::LocalSummarySnapshot>,
        tool_calls: Vec<LocalToolCallRecord>,
        tool_results: Vec<LocalToolResultRecord>,
        provider_metadata: Option<serde_json::Value>,
    },
}

pub enum BackendCommand {
    DecideTool(SubmitToolApprovalRequest),
    /// Reload the Harness workspace records: agents, providers and runs.
    RefreshHarness,
    SaveHarnessProvider(UpsertHarnessProviderRequest),
    SaveHarnessAgent(UpsertHarnessAgentRequest),
    /// Start a Harness run. `resume` continues the agent's saved session.
    StartHarnessRun(crate::global_chat::StartHarnessRunRequest),
    /// Follow one run until it settles.
    WatchHarnessRun { run_id: String },
    /// Stop one run.
    StopHarnessRun { run_id: String },
    EmergencyStop,
    StreamEvent(ClientStreamEvent),
    RegisterParticipant(RegisterParticipantRequest),
    FetchRoomMessages(String),
    FetchRoomParticipants(String),
    CreateBrowserSession { provider: String, initial_url: Option<String>, attempt_id: String },
    VerifyBrowserSession { provider: String, attempt_id: String },
    CloseBrowserSession { session_id: String },
    SetBrowserWindowVisibility { provider: String, visible: bool },
    SyncDebugBrowserVisibility { debug_mode: bool },
    InspectBrowserSession { provider: String, participant_id: Option<String> },
    DisconnectProviderSession { provider: String },
    TerminateProviderRuntime { provider: String },
    ShutdownAllRuntimes(tokio::sync::oneshot::Sender<()>),
    RestoreProviderSession { provider: String, participant_id: Option<String>, visible: Option<bool> },
    BindParticipantProvider { provider: String, participant_id: String },
    CancelLocalGeneration { message_id: String, generation_id: String },
    BrowserAgentPrompt {
        correlation_id: String,
        message_id: String,
        room_id: String,
        room_title: String,
        provider: String,
        participant_id: String,
        prompt: String,
        attachments: Vec<ComposerAttachment>,
        history_context: Vec<(String, String)>,
        force_new_thread: bool,
        preferred_visible: Option<bool>,
    },
    TestLocalEndpoint {
        request_id: u64,
        endpoint_url: String,
        protocol: crate::local_models::LocalProtocol,
        api_key: Option<String>,
        allow_non_loopback: bool,
    },
    SendLocalModelPrompt {
        message_id: String,
        generation_id: String,
        room_id: String,
        room_title: String,
        participant_id: String,
        profile: crate::local_models::LocalModelProfile,
        api_key: Option<String>,
        system_prompt: Option<String>,
        prompt: String,
        attachments: Vec<ComposerAttachment>,
        allow_vision_override: bool,
        strip_unsupported: bool,
        continuation_prefix: Option<String>,
    },
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum RoomPanel { Roster, Thread, Runs, Routes, Models }

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum WorkspaceMode {
    Harness,
    #[default]
    ChatRoom,
}

impl WorkspaceMode {
    pub fn label(self) -> &'static str {
        match self {
            Self::Harness => "Harness",
            Self::ChatRoom => "Chat room",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SpaceFilter {
    #[default]
    All,
    Pinned,
    Unread,
}

impl SpaceFilter {
    pub fn next(self) -> Self {
        match self {
            Self::All => Self::Pinned,
            Self::Pinned => Self::Unread,
            Self::Unread => Self::All,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::All => "All",
            Self::Pinned => "Pinned",
            Self::Unread => "Unread",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChatListDef {
    pub id: String,
    pub name: String,
    pub color_hex: u32,
    #[serde(default)]
    pub is_builtin: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SidebarSlideState {
    pub value: f32,
    pub from: f32,
    pub target: f32,
    pub start: Option<std::time::Instant>,
}

impl SidebarSlideState {
    pub fn settled(initial: f32) -> Self {
        Self {
            value: initial,
            from: initial,
            target: initial,
            start: None,
        }
    }

    pub fn set_target(&mut self, next: f32, reduced_motion: bool) {
        if (self.target - next).abs() < 0.01 {
            return;
        }
        self.from = self.value;
        self.target = next;
        if reduced_motion || (self.from - next).abs() < 0.01 {
            self.value = next;
            self.start = None;
        } else {
            self.start = Some(std::time::Instant::now());
        }
    }

    pub fn snap(&mut self, val: f32) {
        self.value = val;
        self.from = val;
        self.target = val;
        self.start = None;
    }

    pub fn step(&mut self, duration_ms: u64, reduced_motion: bool) -> bool {
        self.step_at(std::time::Instant::now(), duration_ms, reduced_motion)
    }

    pub fn step_at(
        &mut self,
        now: std::time::Instant,
        duration_ms: u64,
        reduced_motion: bool,
    ) -> bool {
        if reduced_motion || duration_ms == 0 {
            self.value = self.target;
            self.start = None;
            return false;
        }
        let Some(t0) = self.start else {
            self.value = self.target;
            return false;
        };
        let dur_s = (duration_ms as f32) / 1000.0;
        let elapsed = now.saturating_duration_since(t0).as_secs_f32();
        let raw = (elapsed / dur_s).clamp(0.0, 1.0);
        let eased = crate::theme::sidebar_smooth_ease(raw);
        self.value = self.from + (self.target - self.from) * eased;
        if raw >= 1.0 {
            self.value = self.target;
            self.start = None;
            false
        } else {
            true
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedPromptTemplate {
    pub id: String,
    pub title: String,
    pub category: String,
    pub prompt: String,
    #[serde(default)]
    pub is_builtin: bool,
    #[serde(default)]
    pub created_at_ms: i64,
}
