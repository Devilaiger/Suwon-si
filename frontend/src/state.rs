use std::collections::{HashMap, HashSet};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::Duration;
use gpui::{prelude::*, *};
use crate::global_chat::*;
use crate::global_chat::chat_orchestrator_client::ChatOrchestratorClient;
use crate::types::*;
use crate::time::*;

/// Captures which floating overlays were active right before `floating-overlay-dismiss-backdrop`
/// closed them on mouse-down, so clicking the same trigger button closes rather than re-opening.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DismissedOverlaySnapshot {
    pub down_pos: Point<Pixels>,
    pub composer_add_menu_open: bool,
    pub audience_menu_open: bool,
    pub tag_menu_open: bool,
    pub emoji_picker_open: bool,
    pub workspace_menu_open: bool,
    pub header_participants_open: bool,
    pub palette_menu_open: bool,
    pub room_context_menu: Option<String>,
    pub active_msg_menu: Option<usize>,
    pub reaction_picker_msg_id: Option<String>,
    pub ai_card_menu_participant_id: Option<String>,
    pub room_quick_menu_open: bool,
    pub person_menu_participant_id: Option<String>,
    pub sc_sort_menu_open: bool,
    pub sc_upload_menu_open: bool,
    pub shared_file_menu_id: Option<String>,
}

pub struct GlobalChatApp {
    pub focus_handle: FocusHandle,
    pub messages: Vec<UiMessage>,
    pub participants: Vec<UiParticipant>,
    pub status_text: String,
    pub awaiting_approval: std::collections::BTreeMap<String, ToolCallRecord>,
    pub submitting_approval: std::collections::HashSet<String>,
    pub is_connected: bool,
    pub relay_next_poll: std::time::Instant,
    pub relay_next_roster_refresh: std::time::Instant,
    pub relay_backoff_until: Option<std::time::Instant>,
    pub relay_in_flight: bool,
    pub relay_epoch: u64,
    pub relay_leases: HashMap<String, serde_json::Value>,
    pub participant_provider_kinds: HashMap<String, String>,
    pub input_text: String,
    pub active_room: String,
    pub active_modal: ActiveModal,

    // Interactive UI State
    pub current_workspace: String,
    pub workspace_mode: WorkspaceMode,
    // Built-in DeepSeek Harness engine
    pub harness_agents: Vec<HarnessAgent>,
    pub harness_providers: Vec<HarnessProvider>,
    pub harness_runs: Vec<HarnessRun>,
    pub harness_selected_agent: Option<String>,
    pub harness_default_workspace: String,
    pub harness_workspaces: Vec<String>,
    pub harness_workspace: Option<String>,
    pub harness_model: Option<(String, String)>,
    pub harness_tools_open: bool,
    pub harness_more_tools: bool,
    pub harness_browser_editor: Option<Entity<crate::components::composer_editor::ComposerEditor>>,
    pub harness_menu_bounds: [Bounds<Pixels>; 7],
    pub harness_selected_session: Option<String>,
    pub harness_page: crate::components::harness::HarnessPage,
    pub harness_activity: bool,
    pub harness_selected_run: Option<String>,
    pub harness_details: bool,
    pub harness_history_open: bool,
    pub harness_menu: Option<crate::components::harness::HarnessMenu>,
    pub harness_rail_collapsed: bool,
    pub harness_search_open: bool,
    pub harness_search: Entity<crate::components::composer_editor::ComposerEditor>,
    pub harness_activity_search: Entity<crate::components::composer_editor::ComposerEditor>,
    pub harness_picker_search: Entity<crate::components::composer_editor::ComposerEditor>,
    pub _harness_search_subscriptions: [Subscription; 3],
    pub harness_activity_by_turn: bool,
    pub harness_transcript_scroll: ScrollHandle,
    pub harness_prompt: String,
    pub harness_notice: String,
    pub harness_editor: Entity<crate::components::composer_editor::ComposerEditor>,
    pub _harness_sub: Subscription,
    pub harness_setup: Option<crate::components::harness::HarnessSetup>,
    pub harness_loading: bool,
    pub harness_loaded: bool,
    pub harness_busy: bool,
    pub search_query: String,
    pub search_active: bool,
    pub audience_mode: String,
    pub response_mode: String,
    pub room_context_expanded: bool,
    pub command_editor: Entity<crate::components::composer_editor::ComposerEditor>,
    pub _command_sub: Subscription,
    pub search_editor: Entity<crate::components::composer_editor::ComposerEditor>,
    pub _search_sub: Subscription,
    pub search_index: usize,
    pub room_scroll_positions: HashMap<String, (ListOffset, bool, usize)>,
    pub last_read_count: usize,
    pub pending_scroll_message: Option<String>,
    pub command_open: bool,
    pub navigation_editors_bound: bool,
    pub command_query: String,
    pub command_index: usize,
    pub room_drafts: HashMap<String, String>,
    pub room_attachment_drafts: HashMap<String, Vec<ComposerAttachment>>,
    pub spaces_collapsed: bool,
    pub dms_collapsed: bool,
    pub personal_collapsed: bool,
    pub people_collapsed: bool,
    pub roster_collapsed: bool,
    pub shared_context_collapsed: bool,
    pub space_filter: SpaceFilter,
    pub density: u32,
    pub appearance: crate::theme::Appearance,
    pub theme_palette: crate::theme::ThemePalette,
    pub accent: crate::theme::AccentColor,
    pub left_width: f32,
    pub right_width: f32,
    pub visible_left: bool,
    pub visible_right: bool,
    pub left_dockable: bool,
    pub right_dockable: bool,
    pub left_overlay_open: bool,
    pub right_overlay_open: bool,
    pub left_width_anim: SidebarSlideState,
    pub right_width_anim: SidebarSlideState,
    pub left_overlay_anim: SidebarSlideState,
    pub right_overlay_anim: SidebarSlideState,
    pub section_anim_gens: [u64; 7],
    pub room_panel: RoomPanel,
    pub resizing_panel: Option<(bool, f32, f32)>,
    pub left_sidebar_open: bool,
    pub left_sidebar_rail: bool,
    pub right_sidebar_open: bool,
    pub active_input_field: ActiveInputField,
    pub toast_message: Option<String>,
    pub replying_to: Option<(String, String)>,
    pub replying_to_id: Option<String>,
    pub editing_message_id: Option<String>,
    pub active_thread_root_id: Option<String>,
    pub thread_editor: Entity<crate::components::composer_editor::ComposerEditor>,
    pub _thread_sub: Subscription,
    pub active_msg_menu: Option<usize>,
    pub audience_menu_open: bool,
    pub tag_menu_open: bool,
    pub emoji_picker_open: bool,
    pub composer_add_menu_open: bool,
    pub is_text_selected: bool,
    pub channel_history: HashMap<String, Vec<UiMessage>>,
    pub room_participants: HashMap<String, Vec<UiParticipant>>,
    pub follow_latest: bool,
    pub pending_latest: bool,
    pub feed_scroll_handle: ScrollHandle,
    pub feed_list_state: ListState,
    pub feed_list_count: usize,
    pub feed_list_key: String,
    pub sidebar_scroll_handle: ScrollHandle,
    pub right_sidebar_scroll_handle: ScrollHandle,
    pub rooms: Vec<(String, Option<usize>)>,
    pub direct_messages: Vec<(String, bool)>,
    pub room_ids: HashMap<String, String>,
    pub typing_user: Option<String>,

    // GodMode (smol-ai/godmode) State
    pub godmode_rooms: HashSet<String>,
    pub godmode_models: [bool; 4], // [Claude 3.7, ChatGPT (GPT-4.1), Gemini 2.5, Sovereign RTX 5070 Ti]
    pub godmode_grid_view: bool,
    pub prompt_critic_open: bool,
    pub prompt_critic_text: String,
    pub godmode_gemini_verified: bool,
    pub godmode_gpt_verified: bool,
    pub godmode_claude_verified: bool,
    pub godmode_sovereign_verified: bool,
    pub godmode_perplexity_verified: bool,

    // Figma Modal States
    pub invite_step: InviteStep,
    pub ai_subtab: AiSubTab,
    pub human_subtab: HumanSubTab,

    // AI Provider selection
    pub ai_provider_index: usize, // 0: Claude, 1: GPT-4.1, 2: Gemini
    pub ai_tool_exec: bool,
    pub ai_web_search: bool,

    // AI API Key form
    pub ai_apikey_provider: usize,
    pub ai_provider_menu_open: bool,
    pub mcp_client_index: usize,
    pub mcp_client_menu_open: bool,
    pub mcp_skills_open: bool,
    pub mcp_skill_flags: [bool; 4],
    pub mcp_setup_busy: bool,
    pub mcp_connections: std::collections::HashMap<String, serde_json::Value>,
    pub(crate) external_execution: crate::components::external_execution::ExecutionPanel,
    pub ai_apikey_name: String,
    pub ai_apikey_key: String,
    pub ai_apikey_model: String,
    pub ai_apikey_handle: String,
    pub ai_key_revealed: bool,

    // AI Local Endpoint form
    pub ai_local_preset: usize,
    pub ai_local_protocol: crate::local_models::LocalProtocol,
    pub ai_local_endpoint: String,
    pub ai_local_host: String,
    pub ai_local_port: String,
    pub ai_local_path: String,
    pub ai_local_scheme: String,
    pub ai_local_url_split_mode: bool,
    pub ai_local_allow_remote: bool,
    pub ai_local_model: String,
    pub ai_local_handle: String,
    pub ai_local_name: String,
    pub ai_local_desc: String,
    pub ai_local_avatar: String,
    pub ai_local_api_key: String,
    pub ai_local_api_key_visible: bool,
    pub ai_local_caps: crate::local_models::ModelCapabilities,
    pub ai_local_ctx_input: String,
    pub ai_local_discovered_models: Vec<crate::local_models::DiscoveredLocalModel>,
    pub ai_local_model_filter: String,
    pub ai_local_probe_seq: u64,
    pub ai_local_probe_in_flight: bool,
    pub ai_local_probe_status: Option<String>,
    pub ai_local_probe_error: Option<String>,
    pub ai_local_connect_error: Option<String>,
    pub ai_local_tested_model_id: Option<String>,
    pub ai_local_add_to_room_on_connect: bool,
    pub connected_local_models: Vec<crate::local_models::LocalModelProfile>,
    pub local_model_list_scroll: ScrollHandle,

    // Human Email form
    pub human_email: String,
    pub human_role: String,

    // Human Invite Link
    pub invite_link_copied: bool,

    // Human Workspace Directory
    pub workspace_directory: Vec<(String, String, String, bool)>,
    pub shared_files: Vec<UiSharedFile>,

    // Settings
    pub ollama_enabled: bool,
    pub ollama_model: String,
    pub lmstudio_enabled: bool,
    pub lmstudio_model: String,
    pub openai_enabled: bool,
    pub openai_model: String,
    pub anthropic_enabled: bool,
    pub anthropic_model: String,
    pub local_gpu_active: bool,

    // IPC
    pub cmd_tx: Option<tokio::sync::mpsc::Sender<BackendCommand>>,
    pub event_rx: Receiver<BackendEvent>,

    // Local WebView Server & AI Web Agents
    pub local_server_port: Option<u16>,
    pub local_server_token: Option<String>,
    pub browser_sessions: HashMap<String, BrowserSessionInfo>,
    pub post_login_choice_provider: Option<(String, String)>,
    pub provider_auth_states: HashMap<String, ProviderAuthState>,
    pub active_auth_attempts: HashMap<String, String>,
    pub provider_visibility_prefs: HashMap<String, bool>,
    pub browser_debug_mode: bool,
    pub local_db: Option<crate::persistence::LocalDb>,

    // Native Composer, Recipients, Attachments, Reactions & Scheduling
    pub composer_editor: Entity<crate::components::composer_editor::ComposerEditor>,
    pub _composer_sub: Option<Subscription>,
    pub recipient_mode: RecipientMode,
    pub selected_recipient_ids: Vec<String>,
    pub everyone_selected: bool,
    pub tag_menu_selected_idx: usize,
    pub tag_menu_opened_from_button: bool,
    pub tag_menu_scroll_handle: ScrollHandle,
    pub composer_box_bounds: Bounds<Pixels>,
    pub add_btn_bounds: Bounds<Pixels>,
    pub audience_btn_bounds: Bounds<Pixels>,
    pub room_row_bounds: HashMap<String, Bounds<Pixels>>,
    pub pending_attachments: Vec<ComposerAttachment>,
    pub attachment_picker_in_flight: bool,
    pub scheduled_messages: Vec<ScheduledMessageRecord>,
    pub reaction_picker_msg_id: Option<String>,
    pub sched_date: String,
    pub sched_time: String,
    pub sched_tab_queue: bool,
    pub editing_schedule_id: Option<String>,
    pub last_schedule_tick: Option<std::time::Instant>,

    // Room Management (Priority 2)
    pub room_metadata: HashMap<String, RoomMetadata>,
    pub room_shared_context: HashMap<String, Vec<UiSharedFile>>,
    pub room_context_menu: Option<String>,
    pub room_modal_target: Option<String>,
    pub room_form_name: String,
    pub room_form_desc: String,
    pub room_form_avatar: Option<String>,
    pub room_create_in_flight: bool,
    pub room_create_error: Option<String>,
    pub room_created_banner: Option<(String, std::time::Instant)>,
    pub toast_set_at: Option<std::time::Instant>,
    pub room_manage_tab_ais: bool,

    // Shared Context & File Viewer (Priority 3)
    pub shared_context_search: String,
    pub shared_context_filter: String,
    pub shared_context_sort_desc: bool,
    pub shared_context_sort_mode: SharedContextSort,
    pub context_manager_open: bool,
    pub context_upload_in_flight: bool,
    pub selected_shared_file_ids: HashSet<String>,
    pub room_quick_menu_open: bool,
    pub person_menu_participant_id: Option<String>,
    pub sc_sort_menu_open: bool,
    pub sc_upload_menu_open: bool,
    pub shared_file_menu_id: Option<String>,
    pub agent_config_target_id: Option<String>,
    pub agent_config_instructions: String,
    pub agent_config_task: String,
    pub agent_config_model_draft: String,
    pub rename_file_target_id: Option<String>,
    pub rename_file_draft: String,
    pub pending_destructive_action: Option<PendingDestructiveAction>,
    pub viewer_file: Option<UiSharedFile>,
    pub viewer_siblings: Vec<UiSharedFile>,
    pub viewer_preview: Option<crate::file_preview::DecodedPreview>,
    pub viewer_zoom: f32,
    pub viewer_fit_mode: bool,
    pub viewer_pan: (f32, f32),
    pub viewer_rotation: u16,
    pub viewer_pdf_page: usize,
    pub viewer_pdf_thumbs: Vec<Option<std::sync::Arc<gpui::Image>>>,
    pub viewer_cached_image: Option<std::sync::Arc<gpui::Image>>,
    pub viewer_sheet_idx: usize,
    pub viewer_slide_idx: usize,
    pub viewer_search_query: String,
    pub viewer_fullscreen: bool,
    pub viewer_loading: bool,
    pub viewer_error: Option<String>,
    pub viewer_media_playing: bool,

    // Inbox & Floating Anchored Overlays (Priority 4 & 5)
    pub inbox_items: Vec<InboxItem>,
    pub inbox_filter_unread: bool,
    pub highlighted_message_id: Option<String>,
    pub overlay_anchor: Point<Pixels>,

    // Attachment Capabilities, Independent Session Routing & Rolling Memory
    pub vision_override_participants: HashSet<String>,
    pub web_conversation_sessions: HashMap<String, crate::conversation_memory::WebConversationRecord>,
    pub local_memory_snapshots: HashMap<String, crate::conversation_memory::LocalSummarySnapshot>,
    pub local_active_slots: HashMap<String, usize>,
    pub local_queued_slots: HashMap<String, usize>,
    pub context_inspector_target: Option<(String, String, String)>, // (room_id, participant_id, display_name)
    pub active_generation_ids: HashMap<String, String>,              // message_id -> generation_id

    // Refined Workspace UI Expansion & Anchored Popover State
    pub expanded_msg_details: HashSet<String>,
    pub expanded_ai_details: HashSet<String>,
    pub expanded_thinking_messages: HashSet<String>,
    pub expanded_tool_messages: HashSet<String>,
    pub workspace_menu_open: bool,
    pub header_participants_open: bool,
    pub palette_menu_open: bool,
    pub ai_card_menu_participant_id: Option<String>,
    pub dismissed_overlays_on_down: Option<DismissedOverlaySnapshot>,
    pub workspace_btn_bounds: Bounds<Pixels>,
    pub header_participants_bounds: Bounds<Pixels>,
    pub palette_btn_bounds: Bounds<Pixels>,
    pub saved_prompts: Vec<SavedPromptTemplate>,
    pub prompt_lib_category: String,
    pub prompt_lib_search: String,
    pub prompt_lib_new_open: bool,
    pub prompt_lib_new_title: String,
    pub prompt_lib_new_category: String,
    pub prompt_lib_new_body: String,
    pub selected_chat_list: Option<String>,
    pub custom_chat_lists: Vec<ChatListDef>,
    pub room_list_tags: HashMap<String, Vec<String>>,
    pub archived_rooms: HashSet<String>,
    pub new_chat_list_open: bool,
    pub new_chat_list_name: String,
    pub new_chat_list_color: u32,
    pub docs_modal_search: String,
    pub docs_modal_filter: String,
    pub history_modal_search: String,
    pub reduced_motion: bool,
}

const GROK_USAGE_LIMIT_WITHOUT_REPLY: &str =
    "Grok showed a usage-limit notice. Common did not receive a finished reply for this message.";

#[derive(Default)]
struct GrokUsageLimit {
    baseline: Vec<serde_json::Value>,
    quiet_polls: u8,
    visible: bool,
}

impl GrokUsageLimit {
    const CONFIRM_POLLS: u8 = 10;

    fn notices(snapshot: &serde_json::Value) -> &[serde_json::Value] {
        snapshot["usage_limit_notices"]
            .as_array()
            .map_or(&[], Vec::as_slice)
    }

    fn observe(&mut self, snapshot: &serde_json::Value, turn_has_activity: bool) -> bool {
        let notices = Self::notices(snapshot);
        self.visible = !notices.is_empty();
        let fresh = notices.len() > self.baseline.len()
            || notices.iter().any(|notice| !self.baseline.contains(notice));
        self.quiet_polls = if fresh && !turn_has_activity {
            self.quiet_polls.saturating_add(1)
        } else {
            0
        };
        // Leave time for a response to appear alongside a newly rendered notice.
        self.quiet_polls >= Self::CONFIRM_POLLS
    }
}

#[cfg(test)]
mod grok_usage_limit_tests {
    use super::GrokUsageLimit;
    use serde_json::json;

    #[test]
    fn only_a_fresh_quiet_notice_can_end_a_turn_early() {
        let old_notice = json!({"usage_limit_notices": ["Previous limit notice"]});
        let new_notice = json!({"usage_limit_notices": ["Free tier limit reached"]});
        let mut usage_limit = GrokUsageLimit {
            baseline: GrokUsageLimit::notices(&old_notice).to_vec(),
            ..GrokUsageLimit::default()
        };

        for _ in 0..GrokUsageLimit::CONFIRM_POLLS {
            assert!(!usage_limit.observe(&old_notice, false));
            assert!(!usage_limit.observe(&new_notice, false));
            assert!(!usage_limit.observe(&new_notice, true));
        }

        for _ in 1..GrokUsageLimit::CONFIRM_POLLS {
            assert!(!usage_limit.observe(&new_notice, false));
        }
        assert!(usage_limit.observe(&new_notice, false));
        assert!(!usage_limit.observe(&json!({"usage_limit_notices": []}), false));
        assert!(!usage_limit.visible);
    }
}

pub fn parse_response_blocks(data: &serde_json::Value) -> Vec<ResponseBlock> {
    let Some(arr) = data.get("blocks").and_then(|v| v.as_array()) else {
        return Vec::new();
    };
    let mut out = Vec::with_capacity(arr.len());
    for item in arr {
        let kind = item.get("type").and_then(|v| v.as_str()).unwrap_or("");
        match kind {
            "heading" => {
                let level = item.get("level").and_then(|v| v.as_u64()).unwrap_or(2) as u8;
                let text = item.get("text").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
                if !text.is_empty() {
                    out.push(ResponseBlock::Heading { level, text });
                }
            }
            "paragraph" => {
                let text = item.get("text").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
                if !text.is_empty() {
                    out.push(ResponseBlock::Paragraph { text });
                }
            }
            "list" => {
                let ordered = item.get("ordered").and_then(|v| v.as_bool()).unwrap_or(false);
                let items: Vec<String> = item
                    .get("items")
                    .and_then(|v| v.as_array())
                    .map(|xs| xs.iter().filter_map(|x| x.as_str()).map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect())
                    .unwrap_or_default();
                if !items.is_empty() {
                    out.push(ResponseBlock::List { ordered, items });
                }
            }
            "table" => {
                let headers: Vec<String> = item
                    .get("headers")
                    .and_then(|v| v.as_array())
                    .map(|xs| xs.iter().filter_map(|x| x.as_str()).map(|s| s.trim().to_string()).collect())
                    .unwrap_or_default();
                let rows: Vec<Vec<String>> = item
                    .get("rows")
                    .and_then(|v| v.as_array())
                    .map(|rs| {
                        rs.iter()
                            .filter_map(|r| r.as_array())
                            .map(|cells| cells.iter().filter_map(|c| c.as_str()).map(|s| s.trim().to_string()).collect())
                            .collect()
                    })
                    .unwrap_or_default();
                if !headers.is_empty() || !rows.is_empty() {
                    out.push(ResponseBlock::Table { headers, rows });
                }
            }
            "code" => {
                let language = item.get("language").and_then(|v| v.as_str()).map(ToString::to_string);
                let code = item.get("code").and_then(|v| v.as_str()).unwrap_or("").trim_end().to_string();
                if !code.trim().is_empty() {
                    out.push(ResponseBlock::CodeBlock { language, code });
                }
            }
            "math" => {
                let latex = item.get("latex").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
                let display = item.get("display").and_then(|v| v.as_bool()).unwrap_or(true);
                if !latex.is_empty() {
                    out.push(ResponseBlock::Math { latex, display });
                }
            }
            "quote" => {
                let text = item.get("text").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
                if !text.is_empty() {
                    out.push(ResponseBlock::Quote { text });
                }
            }
            "link" => {
                let label = item.get("label").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
                let url = item.get("url").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
                if !url.is_empty() {
                    out.push(ResponseBlock::Link {
                        label: if label.is_empty() { url.clone() } else { label },
                        url,
                    });
                }
            }
            "image" => {
                let src = item.get("src").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
                if !src.is_empty() {
                    out.push(ResponseBlock::Image {
                        src,
                        alt: item.get("alt").and_then(|v| v.as_str()).map(ToString::to_string),
                        caption: item.get("caption").and_then(|v| v.as_str()).map(ToString::to_string),
                        width: item.get("width").and_then(|v| v.as_u64()).map(|n| n as u32),
                        height: item.get("height").and_then(|v| v.as_u64()).map(|n| n as u32),
                    });
                }
            }
            "chart" => {
                let kind = item.get("kind").and_then(|v| v.as_str()).unwrap_or("svg").to_string();
                let title = item.get("title").and_then(|v| v.as_str()).map(ToString::to_string);
                let summary = item.get("summary").and_then(|v| v.as_str()).unwrap_or("Rendered chart/visual").to_string();
                let data_url = item.get("data_url").and_then(|v| v.as_str()).map(ToString::to_string);
                let raw_svg_text = item.get("raw_svg_text").and_then(|v| v.as_str()).map(ToString::to_string);
                out.push(ResponseBlock::ChartOrVisual {
                    kind,
                    title,
                    summary,
                    data_url,
                    raw_svg_text,
                });
            }
            other => {
                let fallback_text = item
                    .get("fallback_text")
                    .or_else(|| item.get("text"))
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .trim()
                    .to_string();
                if !fallback_text.is_empty() {
                    out.push(ResponseBlock::Unsupported {
                        fallback_text,
                        tag: other.to_string(),
                    });
                }
            }
        }
    }
    out
}

impl Focusable for GlobalChatApp {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl GlobalChatApp {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let (ui_tx, ui_rx) = channel::<BackendEvent>();
        let (cmd_tx, mut cmd_rx) = tokio::sync::mpsc::channel::<BackendCommand>(128);

        // Background Tokio thread with persistent auto-reconnecting loop
        std::thread::spawn(move || {
            let rt = tokio::runtime::Builder::new_multi_thread()
                .enable_all()
                .build()
                .unwrap();

            rt.block_on(async move {
                let webview_manager = crate::webview::WebViewManager::new();
                let mut random = [0u8; 32];
                getrandom::getrandom(&mut random).expect("OS randomness unavailable");
                let token: String = random.iter().map(|b| format!("{b:02x}")).collect();

                // Start local Axum server on 127.0.0.1:0 (loopback only)
                let _server_handle = match crate::webview::start_local_server(webview_manager.clone(), token.clone()).await {
                    Ok(handle) => {
                        let _ = ui_tx.send(BackendEvent::BrowserServerStarted {
                            port: handle.port,
                            token: token.clone(),
                        });
                        Some(handle)
                    }
                    Err(e) => {
                        eprintln!("[LocalServer] Failed to bind: {}", e);
                        None
                    }
                };

                // Forward browser events to GPUI
                let ui_tx_events = ui_tx.clone();
                let wm_events = webview_manager.clone();
                let mut browser_events = webview_manager.subscribe_events();
                tokio::spawn(async move {
                    while let Ok(ev) = browser_events.recv().await {
                        match ev {
                            crate::webview::BrowserEvent::StateChanged { session_id, state } => {
                                let prov = session_id.split('-').nth(1).unwrap_or("web").to_string();
                                let prov_type_opt = crate::webview::ProviderType::from_str_loose(&prov);
                                if let Some(pt) = prov_type_opt {
                                    if let Some(rec) = wm_events.get_provider_record(pt).await {
                                        let mut info = rec.to_session_info();
                                        info.state = state.as_str().to_string();
                                        if state == crate::webview::BrowserSessionState::Working {
                                            info.availability = ExecutionAvailability::Busy;
                                        }
                                        let _ = ui_tx_events.send(BackendEvent::BrowserSessionUpdated(info));
                                        continue;
                                    }
                                }
                                let saved_vis = wm_events
                                    .get_visibility_prefs()
                                    .await
                                    .get(&prov)
                                    .copied()
                                    .unwrap_or(false);
                                let _ = ui_tx_events.send(BackendEvent::BrowserSessionUpdated(BrowserSessionInfo {
                                    id: session_id.clone(),
                                    provider: prov.clone(),
                                    state: state.as_str().to_string(),
                                    current_url: "".into(),
                                    title: "".into(),
                                    participant_id: None,
                                    profile_id: prov,
                                    cdp_port: None,
                                    cdp_endpoint: None,
                                    auth_state: None,
                                    browser_state: if state == crate::webview::BrowserSessionState::Disconnected {
                                        BrowserLifecycleState::Stopped
                                    } else if state == crate::webview::BrowserSessionState::Connecting {
                                        BrowserLifecycleState::Initializing
                                    } else {
                                        BrowserLifecycleState::Running
                                    },
                                    bridge_state: JsBridgeState::NotInitialized,
                                    availability: if state == crate::webview::BrowserSessionState::Connected {
                                        ExecutionAvailability::Ready
                                    } else if state == crate::webview::BrowserSessionState::Working {
                                        ExecutionAvailability::Busy
                                    } else {
                                        ExecutionAvailability::Unavailable
                                    },
                                    visibility: if saved_vis { WindowVisibility::Visible } else { WindowVisibility::Hidden },
                                    operating_mode: if saved_vis { BrowserOperatingMode::Inspect } else { BrowserOperatingMode::Headless },
                                    headless: !saved_vis,
                                    browser_pid: None,
                                    browser_executable: Some("msedge.exe".into()),
                                    window_count: if saved_vis { 1 } else { 0 },
                                    taskbar_entry: saved_vis,
                                }));
                            }
                            crate::webview::BrowserEvent::SessionSynced(info) => {
                                let _ = ui_tx_events.send(BackendEvent::BrowserSessionUpdated(info));
                            }
                            crate::webview::BrowserEvent::AuthStateSynced { provider, auth_state, reason } => {
                                let _ = ui_tx_events.send(BackendEvent::ProviderAuthStateUpdated {
                                    provider,
                                    auth_state,
                                    reason,
                                });
                            }
                            crate::webview::BrowserEvent::ResponseDelta { .. } => {
                                // Handled with exact message_id & structured ResponseBlocks by BrowserAgentPrompt
                            }
                            crate::webview::BrowserEvent::AuthVerified { session_id: _, provider, attempt_id } => {
                                if let Some(prov_type) = crate::webview::ProviderType::from_str_loose(&provider) {
                                    if let Ok(db) = crate::persistence::LocalDb::open(&crate::persistence::LocalDb::resolve_db_path()) {
                                        let _ = db.upsert_provider_auth_record(&PersistedProviderAuthRecord {
                                            provider_id: prov_type.as_str().to_string(),
                                            browser_profile_id: prov_type.as_str().to_string(),
                                            auth_status: ProviderAuthState::Authenticated,
                                            last_verified_at_ms: Some(crate::persistence::now_ms()),
                                            verification_method: "live_cdp_cookies_and_dom".into(),
                                            verification_attempt_id: Some(attempt_id.clone()),
                                            session_validity_info: "verified_and_usable".into(),
                                            last_verification_result: "Authenticated via live browser session".into(),
                                            updated_at_ms: crate::persistence::now_ms(),
                                        });
                                    }
                                }
                                let _ = ui_tx_events.send(BackendEvent::BrowserAuthVerified { provider, attempt_id });
                            }
                            crate::webview::BrowserEvent::AuthCancelled { session_id: _, provider, attempt_id } => {
                                if let Some(prov_type) = crate::webview::ProviderType::from_str_loose(&provider) {
                                    if let Ok(db) = crate::persistence::LocalDb::open(&crate::persistence::LocalDb::resolve_db_path()) {
                                        let _ = db.upsert_provider_auth_record(&PersistedProviderAuthRecord {
                                            provider_id: prov_type.as_str().to_string(),
                                            browser_profile_id: prov_type.as_str().to_string(),
                                            auth_status: ProviderAuthState::LoginCancelled,
                                            last_verified_at_ms: None,
                                            verification_method: "webview_closed_unauthenticated".into(),
                                            verification_attempt_id: Some(attempt_id.clone()),
                                            session_validity_info: "login_cancelled".into(),
                                            last_verification_result: "WebView closed before verified login".into(),
                                            updated_at_ms: crate::persistence::now_ms(),
                                        });
                                    }
                                }
                                let _ = ui_tx_events.send(BackendEvent::BrowserAuthCancelled { provider, attempt_id });
                            }
                            _ => {}
                        }
                    }
                });

                // Restore persisted profiles, visibility prefs (always normalized to Headless on startup),
                // and any live CDP sessions on startup
                {
                    let _ = webview_manager.restore_persisted_sessions().await;
                    let prefs = webview_manager.get_visibility_prefs().await;
                    let _ = ui_tx.send(BackendEvent::VisibilityPrefsLoaded(prefs));
                    if let Ok(db) = crate::persistence::LocalDb::open(&crate::persistence::LocalDb::resolve_db_path()) {
                        if let Ok(persisted_recs) = db.load_provider_auth_records() {
                            webview_manager.reconcile_persisted_records(&persisted_recs).await;
                        }
                    }
                    let restored = webview_manager.list_provider_records().await;
                    for rec in restored {
                        let _ = ui_tx.send(BackendEvent::ProviderAuthStateUpdated {
                            provider: rec.provider.as_str().to_string(),
                            auth_state: rec.auth_state,
                            reason: None,
                        });
                        let _ = ui_tx.send(BackendEvent::BrowserSessionUpdated(rec.to_session_info()));
                        // Browser hosts start on demand when a prompt or explicit browser action needs one.
                    }
                }

                // Separate independent command processor for Browser Sessions & Local WebServer
                let (grpc_cmd_tx, mut grpc_cmd_rx) = tokio::sync::mpsc::channel::<BackendCommand>(128);
                let wm_cmd = webview_manager.clone();
                let ui_tx_cmd = ui_tx.clone();
                let worker_db = crate::persistence::LocalDb::open(&crate::persistence::LocalDb::resolve_db_path()).ok();
                let local_provider_sems: std::sync::Arc<tokio::sync::Mutex<HashMap<String, std::sync::Arc<tokio::sync::Semaphore>>>> =
                    std::sync::Arc::new(tokio::sync::Mutex::new(HashMap::new()));
                let local_profile_sems: std::sync::Arc<tokio::sync::Mutex<HashMap<String, std::sync::Arc<tokio::sync::Semaphore>>>> =
                    std::sync::Arc::new(tokio::sync::Mutex::new(HashMap::new()));
                let local_cancel_flags: std::sync::Arc<tokio::sync::Mutex<HashMap<String, std::sync::Arc<std::sync::atomic::AtomicBool>>>> =
                    std::sync::Arc::new(tokio::sync::Mutex::new(HashMap::new()));

                tokio::spawn(async move {
                    let mut active_work: Vec<tokio::task::JoinHandle<()>> = Vec::new();
                    while let Some(cmd) = cmd_rx.recv().await {
                        active_work.retain(|task| !task.is_finished());
                        match cmd {
                            BackendCommand::EmergencyStop => {
                                for task in active_work.drain(..) { task.abort(); }
                                for flag in local_cancel_flags.lock().await.values() { flag.store(true, std::sync::atomic::Ordering::SeqCst); }
                                let event = ClientStreamEvent { trace_id: "ui-stop-all".into(), event: Some(client_stream_event::Event::EmergencyStop(EmergencyStopAllRequest { room_id: None, reason: "Stopped by operator".into() })) };
                                let _ = grpc_cmd_tx.send(BackendCommand::StreamEvent(event)).await;
                                wm_cmd.shutdown_all_runtimes().await;
                            }
                            BackendCommand::CreateBrowserSession { provider, initial_url, attempt_id } => {
                                let wm = wm_cmd.clone();
                                let ui_tx = ui_tx_cmd.clone();
                                tokio::spawn(async move {
                                    if let Some(prov_type) = crate::webview::ProviderType::from_str_loose(&provider) {
                                        if let Ok(ses) = wm.create_session(prov_type, initial_url, Some(attempt_id)).await {
                                            if let Some(rec) = wm.get_provider_record(prov_type).await {
                                                let _ = ui_tx.send(BackendEvent::BrowserSessionUpdated(rec.to_session_info()));
                                            } else {
                                                let _ = ui_tx.send(BackendEvent::BrowserSessionUpdated(BrowserSessionInfo {
                                                    id: ses.id,
                                                    provider: ses.provider.as_str().to_string(),
                                                    state: ses.state.as_str().to_string(),
                                                    current_url: ses.current_url,
                                                    title: ses.title,
                                                    participant_id: None,
                                                    profile_id: provider.clone(),
                                                    cdp_port: None,
                                                    cdp_endpoint: None,
                                                    auth_state: None,
                                                    browser_state: BrowserLifecycleState::Initializing,
                                                    bridge_state: JsBridgeState::Initializing,
                                                    availability: ExecutionAvailability::Reconnecting,
                                                    visibility: WindowVisibility::Visible,
                                                    operating_mode: BrowserOperatingMode::Auth,
                                                    headless: false,
                                                    browser_pid: None,
                                                    browser_executable: Some("msedge.exe".into()),
                                                    window_count: 1,
                                                    taskbar_entry: true,
                                                }));
                                            }
                                        }
                                    }
                                });
                            }
                            BackendCommand::VerifyBrowserSession { provider, attempt_id } => {
                                let wm = wm_cmd.clone();
                                let ui_tx = ui_tx_cmd.clone();
                                let db_clone = worker_db.clone();
                                tokio::spawn(async move {
                                    if let Some(prov_type) = crate::webview::ProviderType::from_str_loose(&provider) {
                                        wm.set_active_attempt(prov_type, attempt_id.clone()).await;
                                        let _ = ui_tx.send(BackendEvent::ProviderAuthStateUpdated {
                                            provider: provider.clone(),
                                            auth_state: ProviderAuthState::VerifyingSession,
                                            reason: None,
                                        });
                                        let report = wm.verify_provider_auth_report(prov_type).await;
                                        if !wm.is_active_attempt(prov_type, &attempt_id).await {
                                            crate::types::log_auth_lifecycle(
                                                "verify_stale_attempt_suppressed",
                                                prov_type.as_str(),
                                                prov_type.as_str(),
                                                Some(&attempt_id),
                                                ProviderAuthState::VerifyingSession,
                                                report.auth_state,
                                                "superseded_attempt_ignored",
                                                "Newer auth attempt replaced this verification task",
                                            );
                                            return;
                                        }
                                        wm.clear_active_attempt(prov_type, &attempt_id).await;
                                        if let Some(ref db) = db_clone {
                                            let _ = db.upsert_provider_auth_record(&PersistedProviderAuthRecord {
                                                provider_id: prov_type.as_str().to_string(),
                                                browser_profile_id: prov_type.as_str().to_string(),
                                                auth_status: report.auth_state,
                                                last_verified_at_ms: if report.outcome == crate::webview::VerificationOutcome::VerifiedUsable {
                                                    Some(crate::persistence::now_ms())
                                                } else {
                                                    None
                                                },
                                                verification_method: report.method.to_string(),
                                                verification_attempt_id: Some(attempt_id.clone()),
                                                session_validity_info: report.session_validity_info.clone(),
                                                last_verification_result: report.reason.clone(),
                                                updated_at_ms: crate::persistence::now_ms(),
                                            });
                                        }
                                        if report.outcome == crate::webview::VerificationOutcome::VerifiedUsable {
                                            let _ = ui_tx.send(BackendEvent::BrowserAuthVerified { provider, attempt_id });
                                        } else {
                                            let _ = ui_tx.send(BackendEvent::BrowserAuthFailed {
                                                provider,
                                                attempt_id,
                                                auth_state: report.auth_state,
                                                reason: report.reason,
                                            });
                                        }
                                    }
                                });
                            }
                            BackendCommand::CloseBrowserSession { session_id } => {
                                let wm = wm_cmd.clone();
                                let ui_tx = ui_tx_cmd.clone();
                                tokio::spawn(async move {
                                    let _ = wm.close_session(&session_id).await;
                                    let _ = ui_tx.send(BackendEvent::BrowserSessionClosed(session_id));
                                });
                            }
                            BackendCommand::SetBrowserWindowVisibility { provider, visible } => {
                                let wm = wm_cmd.clone();
                                tokio::spawn(async move {
                                    let _ = wm.set_provider_visibility(&provider, visible).await;
                                });
                            }
                            BackendCommand::SyncDebugBrowserVisibility { debug_mode } => {
                                let wm = wm_cmd.clone();
                                tokio::spawn(async move {
                                    wm.sync_debug_mode_visibility(debug_mode).await;
                                });
                            }
                            BackendCommand::InspectBrowserSession { provider, participant_id } => {
                                let wm = wm_cmd.clone();
                                let ui_tx = ui_tx_cmd.clone();
                                tokio::spawn(async move {
                                    if let Some(prov_type) = crate::webview::ProviderType::from_str_loose(&provider) {
                                        let mut diag = StructuredDiagnostics {
                                            correlation_id: format!("inspect-{}", provider),
                                            provider_id: provider.clone(),
                                            participant_id: participant_id.clone(),
                                            last_op: Some("inspect_browser".into()),
                                            visibility: WindowVisibility::Visible,
                                            mode: BrowserOperatingMode::Inspect,
                                            headless: false,
                                            browser_executable: Some("msedge.exe".into()),
                                            session_lookup: "inspect".into(),
                                            submission_result: "n/a".into(),
                                            provider_ack: "n/a".into(),
                                            ..Default::default()
                                        };
                                        match wm.inspect_provider_browser(prov_type, participant_id, &mut diag).await {
                                            Ok(rec) => {
                                                let _ = ui_tx.send(BackendEvent::ProviderAuthStateUpdated {
                                                    provider: provider.clone(),
                                                    auth_state: rec.auth_state,
                                                    reason: None,
                                                });
                                                let _ = ui_tx.send(BackendEvent::BrowserSessionUpdated(rec.to_session_info()));
                                            }
                                            Err(crate::webview::manager::PromptDispatchError::AuthRequired { auth_state, message }) => {
                                                let _ = ui_tx.send(BackendEvent::ProviderAuthStateUpdated {
                                                    provider,
                                                    auth_state,
                                                    reason: Some(message),
                                                });
                                            }
                                            Err(_) => {}
                                        }
                                    }
                                });
                            }
                            BackendCommand::TerminateProviderRuntime { provider } => {
                                let wm = wm_cmd.clone();
                                let ui_tx = ui_tx_cmd.clone();
                                tokio::spawn(async move {
                                    if let Some(prov_type) = crate::webview::ProviderType::from_str_loose(&provider) {
                                        if let Some(rec) = wm.terminate_provider_runtime(prov_type).await {
                                            let _ = ui_tx.send(BackendEvent::BrowserSessionUpdated(rec.to_session_info()));
                                        }
                                    }
                                });
                            }
                            BackendCommand::ShutdownAllRuntimes(done_tx) => {
                                let wm = wm_cmd.clone();
                                tokio::spawn(async move {
                                    wm.shutdown_all_runtimes().await;
                                    let _ = done_tx.send(());
                                });
                            }
                            BackendCommand::DisconnectProviderSession { provider } => {
                                let wm = wm_cmd.clone();
                                let ui_tx = ui_tx_cmd.clone();
                                let db_opt = worker_db.clone();
                                tokio::spawn(async move {
                                    if let Some(prov_type) = crate::webview::ProviderType::from_str_loose(&provider) {
                                        wm.disconnect_provider_session(prov_type).await;
                                        if let Some(db) = &db_opt {
                                            let _ = db.upsert_provider_auth_record(&PersistedProviderAuthRecord {
                                                provider_id: prov_type.as_str().to_string(),
                                                browser_profile_id: prov_type.as_str().to_string(),
                                                auth_status: ProviderAuthState::Disconnected,
                                                last_verified_at_ms: None,
                                                verification_method: "user_disconnect".into(),
                                                verification_attempt_id: None,
                                                session_validity_info: "explicit_disconnect".into(),
                                                last_verification_result: "User disconnected provider session".into(),
                                                updated_at_ms: crate::persistence::now_ms(),
                                            });
                                        }
                                        let _ = ui_tx.send(BackendEvent::ProviderAuthStateUpdated {
                                            provider,
                                            auth_state: ProviderAuthState::Disconnected,
                                            reason: None,
                                        });
                                    }
                                });
                            }
                            BackendCommand::RestoreProviderSession { provider, participant_id, visible } => {
                                let wm = wm_cmd.clone();
                                let ui_tx = ui_tx_cmd.clone();
                                tokio::spawn(async move {
                                    if let Some(prov_type) = crate::webview::ProviderType::from_str_loose(&provider) {
                                        let mut diag = StructuredDiagnostics {
                                            correlation_id: format!("restore-{}", provider),
                                            provider_id: provider.clone(),
                                            participant_id: participant_id.clone(),
                                            last_op: Some("manual_restore".into()),
                                            visibility: if visible == Some(true) { WindowVisibility::Visible } else { WindowVisibility::Hidden },
                                            mode: if visible == Some(true) { BrowserOperatingMode::Inspect } else { BrowserOperatingMode::Headless },
                                            headless: visible != Some(true),
                                            browser_executable: Some("msedge.exe".into()),
                                            session_lookup: "manual_restore".into(),
                                            submission_result: "n/a".into(),
                                            provider_ack: "n/a".into(),
                                            ..Default::default()
                                        };
                                        match wm.ensure_session_ready_for_prompt(prov_type, participant_id, visible, &mut diag).await {
                                            Ok(rec) => {
                                                let _ = ui_tx.send(BackendEvent::ProviderAuthStateUpdated {
                                                    provider: provider.clone(),
                                                    auth_state: rec.auth_state,
                                                    reason: None,
                                                });
                                                let _ = ui_tx.send(BackendEvent::BrowserSessionUpdated(rec.to_session_info()));
                                            }
                                            Err(crate::webview::manager::PromptDispatchError::AuthRequired { auth_state, message }) => {
                                                let _ = ui_tx.send(BackendEvent::ProviderAuthStateUpdated {
                                                    provider,
                                                    auth_state,
                                                    reason: Some(message),
                                                });
                                            }
                                            Err(_) => {}
                                        }
                                    }
                                });
                            }
                            BackendCommand::BindParticipantProvider { provider, participant_id } => {
                                let wm = wm_cmd.clone();
                                tokio::spawn(async move {
                                    if let Some(prov_type) = crate::webview::ProviderType::from_str_loose(&provider) {
                                        wm.bind_participant(prov_type, participant_id).await;
                                    }
                                });
                            }
                            BackendCommand::BrowserAgentPrompt {
                                correlation_id,
                                message_id,
                                room_id,
                                room_title,
                                provider,
                                participant_id,
                                prompt,
                                attachments,
                                history_context,
                                force_new_thread,
                                preferred_visible,
                            } => {
                                let wm = wm_cmd.clone();
                                let ui_tx = ui_tx_cmd.clone();
                                let db_opt = worker_db.clone();
                                active_work.push(tokio::spawn(async move {
                                    let conv_key = crate::conversation_memory::WebConversationRecord::make_key(&room_id, &participant_id);
                                    let turn = wm.conversation_turn(&conv_key).await;
                                    let _turn = match turn.clone().try_lock_owned() {
                                        Ok(guard) => guard,
                                        Err(_) => {
                                            let _ = ui_tx.send(BackendEvent::BrowserAgentStatus {
                                                message_id: message_id.clone(),
                                                provider: provider.clone(),
                                                status: "Queued".into(),
                                                footer: "Waiting for the current reply in this browser chat".into(),
                                                attachment_deliveries: None,
                                                context_refreshed: false,
                                                thread_url: None,
                                                epoch: None,
                                            });
                                            turn.lock_owned().await
                                        }
                                    };
                                    let mut diag = StructuredDiagnostics {
                                        correlation_id: correlation_id.clone(),
                                        provider_id: provider.clone(),
                                        participant_id: Some(participant_id.clone()),
                                        conversation_id: Some(conv_key.clone()),
                                        last_op: Some("browser_prompt_dispatch".into()),
                                        visibility: WindowVisibility::Hidden,
                                        mode: BrowserOperatingMode::Headless,
                                        headless: true,
                                        browser_executable: Some("msedge.exe".into()),
                                        session_lookup: "starting".into(),
                                        submission_result: "pending".into(),
                                        provider_ack: "pending".into(),
                                        ..Default::default()
                                    };

                                    let Some(prov_type) = crate::webview::ProviderType::from_str_loose(&provider) else {
                                        let _ = ui_tx.send(BackendEvent::BrowserAgentDeliveryFailed {
                                            message_id,
                                            provider: provider.clone(),
                                            error: format!("Unknown provider '{}'", provider),
                                            is_auth_error: false,
                                            attachment_deliveries: None,
                                        });
                                        return;
                                    };

                                    let mut web_rec = db_opt
                                        .as_ref()
                                        .and_then(|db| db.get_web_conversation_session(&room_id, &participant_id).ok().flatten())
                                        .unwrap_or_else(|| crate::conversation_memory::WebConversationRecord::new(&room_id, &participant_id, &provider, 28_000));

                                    // 1. Ensure provider browser process & authenticated profile is ready
                                    let ses_rec = match wm
                                        .ensure_session_ready_for_prompt(prov_type, Some(participant_id.clone()), preferred_visible, &mut diag)
                                        .await
                                    {
                                        Ok(rec) => rec,
                                        Err(crate::webview::manager::PromptDispatchError::AuthRequired { auth_state: _, message }) => {
                                            let _ = ui_tx.send(BackendEvent::BrowserAgentDeliveryFailed {
                                                message_id,
                                                provider: provider.clone(),
                                                error: message,
                                                is_auth_error: true,
                                                attachment_deliveries: None,
                                            });
                                            return;
                                        }
                                        Err(crate::webview::manager::PromptDispatchError::BridgeUnavailable { message, .. })
                                        | Err(crate::webview::manager::PromptDispatchError::SubmissionFailed { message }) => {
                                            let _ = ui_tx.send(BackendEvent::BrowserAgentDeliveryFailed {
                                                message_id,
                                                provider: provider.clone(),
                                                error: message,
                                                is_auth_error: false,
                                                attachment_deliveries: None,
                                            });
                                            return;
                                        }
                                    };

                                    let active_session_id = ses_rec.session_id.clone();
                                    let pref_tid = if web_rec.cdp_target_id.trim().is_empty() {
                                        None
                                    } else {
                                        Some(web_rec.cdp_target_id.clone())
                                    };
                                    let url_hint = if web_rec.provider_thread_url.trim().is_empty() {
                                        None
                                    } else {
                                        Some(web_rec.provider_thread_url.clone())
                                    };

                                    // 2. Evaluate & prepare attachments against web provider capabilities
                                    let cap_profile = crate::capabilities::AgentCapabilityProfile::for_web_provider(prov_type, None);
                                    let mut native_upload_files: Vec<(String, String)> = Vec::new();
                                    let mut native_att_indices: Vec<usize> = Vec::new();
                                    let mut extracted_blocks: Vec<String> = Vec::new();
                                    let mut deliveries: Vec<AttachmentDeliveryRecord> = Vec::new();

                                    if !attachments.is_empty() {
                                        let _ = ui_tx.send(BackendEvent::BrowserAgentStatus {
                                            message_id: message_id.clone(),
                                            provider: provider.clone(),
                                            status: "PreparingAttachment".into(),
                                            footer: format!("● Checking {} attachment(s) for {}...", attachments.len(), prov_type.display_name()),
                                            attachment_deliveries: None,
                                            context_refreshed: false,
                                            thread_url: None,
                                            epoch: Some(web_rec.active_epoch),
                                        });
                                    }

                                    for att in &attachments {
                                        let modality = crate::capabilities::ModalityKind::from_attachment(att);
                                        let ext_l = att.ext.trim().to_ascii_lowercase();
                                        let state = cap_profile.state_for_modality(modality);
                                        let accept_native = state == crate::capabilities::CapabilityState::Supported
                                            && (cap_profile.accepted_web_extensions.is_empty()
                                                || cap_profile.accepted_web_extensions.iter().any(|e| e == &ext_l));
                                        if accept_native {
                                            match crate::attachments::prepare_sanitized_upload_path(att) {
                                                Ok(clean_path) => {
                                                    native_att_indices.push(deliveries.len());
                                                    native_upload_files.push((clean_path, att.filename.clone()));
                                                    deliveries.push(AttachmentDeliveryRecord {
                                                        attachment_id: att.id.clone(),
                                                        filename: att.filename.clone(),
                                                        recipient_id: participant_id.clone(),
                                                        recipient_name: prov_type.display_name().to_string(),
                                                        mode: "NativeUpload".into(),
                                                        state: "PreparingAttachment".into(),
                                                        detail: "Staged for direct browser file upload".into(),
                                                    });
                                                }
                                                Err(e) => {
                                                    deliveries.push(AttachmentDeliveryRecord {
                                                        attachment_id: att.id.clone(),
                                                        filename: att.filename.clone(),
                                                        recipient_id: participant_id.clone(),
                                                        recipient_name: prov_type.display_name().to_string(),
                                                        mode: "NativeUpload".into(),
                                                        state: "Failed".into(),
                                                        detail: e.clone(),
                                                    });
                                                    let _ = ui_tx.send(BackendEvent::BrowserAgentDeliveryFailed {
                                                        message_id,
                                                        provider: provider.clone(),
                                                        error: format!("Cannot stage '{}' for upload: {}", att.filename, e),
                                                        is_auth_error: false,
                                                        attachment_deliveries: Some(deliveries),
                                                    });
                                                    return;
                                                }
                                            }
                                        } else {
                                            let preps = crate::preprocessors::prepare_attachment_for_model(att, false, false, false, 18_000);
                                            let mut any_text = false;
                                            for p in preps {
                                                match p {
                                                    crate::preprocessors::PreparedPayload::TextExtract { filename, label, text, .. } => {
                                                        any_text = true;
                                                        extracted_blocks.push(format!("### Attachment: {} ({})\n{}", filename, label, text));
                                                    }
                                                    crate::preprocessors::PreparedPayload::Unsupported { filename, reason } => {
                                                        deliveries.push(AttachmentDeliveryRecord {
                                                            attachment_id: att.id.clone(),
                                                            filename,
                                                            recipient_id: participant_id.clone(),
                                                            recipient_name: prov_type.display_name().to_string(),
                                                            mode: "Blocked".into(),
                                                            state: "Unsupported".into(),
                                                            detail: reason.clone(),
                                                        });
                                                        let _ = ui_tx.send(BackendEvent::BrowserAgentDeliveryFailed {
                                                            message_id,
                                                            provider: provider.clone(),
                                                            error: reason,
                                                            is_auth_error: false,
                                                            attachment_deliveries: Some(deliveries),
                                                        });
                                                        return;
                                                    }
                                                    _ => {}
                                                }
                                            }
                                            if any_text {
                                                deliveries.push(AttachmentDeliveryRecord {
                                                    attachment_id: att.id.clone(),
                                                    filename: att.filename.clone(),
                                                    recipient_id: participant_id.clone(),
                                                    recipient_name: prov_type.display_name().to_string(),
                                                    mode: "ExtractedText".into(),
                                                    state: "Preprocessed".into(),
                                                    detail: "Extracted structured content for prompt delivery".into(),
                                                });
                                            }
                                        }
                                    }

                                    // 3. Check context budget / DOM context limit warning BEFORE submitting (Phase 6 rollover)
                                    let mut context_refreshed = false;
                                    let dom_limit_hit = wm
                                        .execute_conversation_action(
                                            &active_session_id,
                                            &conv_key,
                                            pref_tid.clone(),
                                            url_hint.clone(),
                                            crate::webview::BrowserAction::CheckContextLimitWarning,
                                        )
                                        .await
                                        .ok()
                                        .and_then(|r| r.data)
                                        .and_then(|d| d.get("limit_hit").and_then(|b| b.as_bool()))
                                        .unwrap_or(false);

                                    let needs_rollover = force_new_thread
                                        || dom_limit_hit
                                        || (web_rec.turn_count > 0
                                            && web_rec.estimated_tokens
                                                + crate::conversation_memory::estimate_tokens(&prompt) as u32
                                                >= web_rec.rollover_threshold_tokens);

                                    if needs_rollover {
                                        let next_epoch = web_rec.active_epoch.saturating_add(1);
                                        let _ = ui_tx.send(BackendEvent::BrowserAgentStatus {
                                            message_id: message_id.clone(),
                                            provider: provider.clone(),
                                            status: "Processing".into(),
                                            footer: format!("⟳ Refreshing {} conversation thread (epoch #{})...", prov_type.display_name(), next_epoch),
                                            attachment_deliveries: if deliveries.is_empty() { None } else { Some(deliveries.clone()) },
                                            context_refreshed: false,
                                            thread_url: None,
                                            epoch: Some(next_epoch),
                                        });
                                        let summary = crate::conversation_memory::build_web_rollover_summary(
                                            &room_title,
                                            prov_type.display_name(),
                                            &history_context,
                                            next_epoch,
                                        );
                                        web_rec.rolled_over_from_url = web_rec.provider_thread_url.clone();
                                        let new_chat_res = wm
                                            .execute_conversation_action(
                                                &active_session_id,
                                                &conv_key,
                                                pref_tid.clone(),
                                                url_hint.clone(),
                                                crate::webview::BrowserAction::StartNewConversation,
                                            )
                                            .await;
                                        if let Ok(nr) = new_chat_res {
                                            if let Some(d) = nr.data {
                                                if let Some(u) = d.get("url").and_then(|v| v.as_str()) {
                                                    web_rec.provider_thread_url = u.to_string();
                                                }
                                                if let Some(tid) = d.get("cdp_target_id").and_then(|v| v.as_str()) {
                                                    web_rec.cdp_target_id = tid.to_string();
                                                }
                                            }
                                            // Inject internal continuity handoff silently in the fresh provider thread
                                            let handoff_type = wm
                                                .execute_conversation_action(
                                                    &active_session_id,
                                                    &conv_key,
                                                    if web_rec.cdp_target_id.is_empty() { None } else { Some(web_rec.cdp_target_id.clone()) },
                                                    if web_rec.provider_thread_url.is_empty() { None } else { Some(web_rec.provider_thread_url.clone()) },
                                                    crate::webview::BrowserAction::TypeText {
                                                        selector: "prompt".into(),
                                                        text: summary.clone(),
                                                    },
                                                )
                                                .await;
                                            if matches!(handoff_type, Ok(ref r) if r.success) {
                                                let _ = wm
                                                    .execute_conversation_action(
                                                        &active_session_id,
                                                        &conv_key,
                                                        None,
                                                        None,
                                                        crate::webview::BrowserAction::Submit { selector: "send".into() },
                                                    )
                                                    .await;
                                                tokio::time::sleep(tokio::time::Duration::from_millis(1200)).await;
                                            }
                                            web_rec.active_epoch = next_epoch;
                                            web_rec.turn_count = 0;
                                            web_rec.estimated_tokens = crate::conversation_memory::estimate_tokens(&summary) as u32;
                                            web_rec.last_summary_text = summary;
                                            context_refreshed = true;
                                            if let Some(db) = &db_opt {
                                                let _ = db.upsert_web_conversation_session(&web_rec);
                                            }
                                        }
                                    }

                                    // 4. Perform real browser file upload & DOM verification BEFORE prompt submit
                                    if !native_upload_files.is_empty() {
                                        for &idx in &native_att_indices {
                                            deliveries[idx].state = "Uploading".into();
                                            deliveries[idx].detail = format!("Uploading into {} DOM", prov_type.display_name());
                                        }
                                        let _ = ui_tx.send(BackendEvent::BrowserAgentStatus {
                                            message_id: message_id.clone(),
                                            provider: provider.clone(),
                                            status: "Uploading".into(),
                                            footer: format!("⬆ Uploading {} attachment(s) to {}...", native_upload_files.len(), prov_type.display_name()),
                                            attachment_deliveries: Some(deliveries.clone()),
                                            context_refreshed,
                                            thread_url: None,
                                            epoch: Some(web_rec.active_epoch),
                                        });

                                        let up_res = wm
                                            .execute_conversation_action(
                                                &active_session_id,
                                                &conv_key,
                                                if web_rec.cdp_target_id.is_empty() { pref_tid.clone() } else { Some(web_rec.cdp_target_id.clone()) },
                                                if web_rec.provider_thread_url.is_empty() { url_hint.clone() } else { Some(web_rec.provider_thread_url.clone()) },
                                                crate::webview::BrowserAction::UploadFiles {
                                                    files: native_upload_files.clone(),
                                                },
                                            )
                                            .await;

                                        let up_ok = matches!(&up_res, Ok(r) if r.success && r.data.as_ref().and_then(|d| d.get("verified").and_then(|b| b.as_bool())).unwrap_or(false));
                                        if !up_ok {
                                            let err_detail = match &up_res {
                                                Ok(r) => r.error.clone().unwrap_or_else(|| "Provider did not confirm attachment preview".into()),
                                                Err(e) => e.clone(),
                                            };
                                            for &idx in &native_att_indices {
                                                deliveries[idx].state = "Failed".into();
                                                deliveries[idx].detail = err_detail.clone();
                                            }
                                            if let Some(db) = &db_opt {
                                                let _ = db.upsert_attachment_deliveries(&message_id, &deliveries);
                                            }
                                            let _ = ui_tx.send(BackendEvent::BrowserAgentDeliveryFailed {
                                                message_id,
                                                provider: provider.clone(),
                                                error: format!("Attachment upload failed (message aborted cleanly so AI never hallucinates without file): {}", err_detail),
                                                is_auth_error: false,
                                                attachment_deliveries: Some(deliveries),
                                            });
                                            return;
                                        }

                                        for &idx in &native_att_indices {
                                            deliveries[idx].state = "AttachmentAccepted".into();
                                            deliveries[idx].detail = format!("Verified in {} composer DOM", prov_type.display_name());
                                        }
                                        if let Some(db) = &db_opt {
                                            let _ = db.upsert_attachment_deliveries(&message_id, &deliveries);
                                        }
                                        let _ = ui_tx.send(BackendEvent::BrowserAgentStatus {
                                            message_id: message_id.clone(),
                                            provider: provider.clone(),
                                            status: "AttachmentAccepted".into(),
                                            footer: format!("✓ Attachments accepted by {} — sending prompt...", prov_type.display_name()),
                                            attachment_deliveries: Some(deliveries.clone()),
                                            context_refreshed,
                                            thread_url: None,
                                            epoch: Some(web_rec.active_epoch),
                                        });
                                    } else {
                                        // Sweep any stale/stuck attachment chips from prior aborted turns on this tab
                                        let _ = wm
                                            .execute_conversation_action(
                                                &active_session_id,
                                                &conv_key,
                                                if web_rec.cdp_target_id.is_empty() { pref_tid.clone() } else { Some(web_rec.cdp_target_id.clone()) },
                                                if web_rec.provider_thread_url.is_empty() { url_hint.clone() } else { Some(web_rec.provider_thread_url.clone()) },
                                                crate::webview::BrowserAction::UploadFiles { files: Vec::new() },
                                            )
                                            .await;
                                    }

                                    // 5. Capture DOM baseline inside this conversation's dedicated tab
                                    let tid_for_conv = if web_rec.cdp_target_id.is_empty() { pref_tid.clone() } else { Some(web_rec.cdp_target_id.clone()) };
                                    let url_for_conv = if web_rec.provider_thread_url.is_empty() { url_hint.clone() } else { Some(web_rec.provider_thread_url.clone()) };

                                    let mut grok_usage_limit = GrokUsageLimit::default();
                                    let (baseline_count, baseline_text) = match wm
                                        .execute_conversation_action(
                                            &active_session_id,
                                            &conv_key,
                                            tid_for_conv.clone(),
                                            url_for_conv.clone(),
                                            crate::webview::BrowserAction::ReadResponse,
                                        )
                                        .await
                                    {
                                        Ok(res) if res.success => {
                                            if let Some(data) = &res.data {
                                                grok_usage_limit.baseline = GrokUsageLimit::notices(data).to_vec();
                                            }
                                            let cnt = res.data.as_ref().and_then(|d| d.get("count")).and_then(|v| v.as_u64()).unwrap_or(0);
                                            let txt = res.data.as_ref().and_then(|d| d.get("text")).and_then(|v| v.as_str()).unwrap_or("").to_string();
                                            (cnt, txt)
                                        }
                                        error => {
                                            let reason = match error {
                                                Ok(result) => result.error.unwrap_or_else(|| "Provider conversation could not be read".into()),
                                                Err(error) => error,
                                            };
                                            let _ = ui_tx.send(BackendEvent::BrowserAgentDeliveryFailed {
                                                message_id,
                                                provider: provider.clone(),
                                                error: format!("Could not check existing replies before sending: {reason}"),
                                                is_auth_error: false,
                                                attachment_deliveries: if deliveries.is_empty() { None } else { Some(deliveries) },
                                            });
                                            return;
                                        }
                                    };

                                    // 6. Compose final prompt (append ONLY extracted fallback docs, never fake file placeholders!)
                                    let final_prompt = if extracted_blocks.is_empty() {
                                        prompt.clone()
                                    } else {
                                        format!("{}\n\n{}", prompt, extracted_blocks.join("\n\n"))
                                    };

                                    // 7. Type prompt & submit in THIS conversation's dedicated tab
                                    let type_res = wm
                                        .execute_conversation_action(
                                            &active_session_id,
                                            &conv_key,
                                            tid_for_conv.clone(),
                                            url_for_conv.clone(),
                                            crate::webview::BrowserAction::TypeText {
                                                selector: "prompt".into(),
                                                text: final_prompt.clone(),
                                            },
                                        )
                                        .await;

                                    match type_res {
                                        Ok(r) if r.success => {
                                            if let Some(tid) = r.data.as_ref().and_then(|d| d.get("cdp_target_id").and_then(|v| v.as_str())) {
                                                if !tid.trim().is_empty() {
                                                    web_rec.cdp_target_id = tid.to_string();
                                                    web_rec.updated_at_ms = crate::persistence::now_ms();
                                                    if let Some(db) = &db_opt {
                                                        let _ = db.upsert_web_conversation_session(&web_rec);
                                                    }
                                                }
                                            }
                                        }
                                        Ok(r) => {
                                            diag.submission_result = format!("type_failed: {:?}", r.error);
                                            let is_auth_wall = matches!(
                                                wm.execute_conversation_action(&active_session_id, &conv_key, None, None, crate::webview::BrowserAction::CheckLoginState).await,
                                                Ok(ref c) if c.data.as_ref().and_then(|d| d.get("is_login_required")).and_then(|v| v.as_bool()) == Some(true)
                                            );
                                            let _ = ui_tx.send(BackendEvent::BrowserAgentDeliveryFailed {
                                                message_id,
                                                provider: provider.clone(),
                                                error: r.error.unwrap_or_else(|| "Composer input element unavailable on provider page".into()),
                                                is_auth_error: is_auth_wall,
                                                attachment_deliveries: if deliveries.is_empty() { None } else { Some(deliveries) },
                                            });
                                            return;
                                        }
                                        Err(e) => {
                                            let _ = ui_tx.send(BackendEvent::BrowserAgentDeliveryFailed {
                                                message_id,
                                                provider: provider.clone(),
                                                error: format!("Browser bridge failed to enter prompt: {}", e),
                                                is_auth_error: false,
                                                attachment_deliveries: if deliveries.is_empty() { None } else { Some(deliveries) },
                                            });
                                            return;
                                        }
                                    }

                                    let submit_res = wm
                                        .execute_conversation_action(
                                            &active_session_id,
                                            &conv_key,
                                            None,
                                            None,
                                            crate::webview::BrowserAction::Submit { selector: "send".into() },
                                        )
                                        .await;

                                    match submit_res {
                                        Ok(r) if r.success => {
                                            diag.submission_result = "submitted_ok".into();
                                            diag.log_stage("submitted");
                                        }
                                        Ok(r) => {
                                            let _ = ui_tx.send(BackendEvent::BrowserAgentDeliveryFailed {
                                                message_id,
                                                provider: provider.clone(),
                                                error: r.error.unwrap_or_else(|| "Submit button failed to trigger".into()),
                                                is_auth_error: false,
                                                attachment_deliveries: if deliveries.is_empty() { None } else { Some(deliveries) },
                                            });
                                            return;
                                        }
                                        Err(e) => {
                                            let _ = ui_tx.send(BackendEvent::BrowserAgentDeliveryFailed {
                                                message_id,
                                                provider: provider.clone(),
                                                error: format!("Browser bridge failed to submit prompt: {}", e),
                                                is_auth_error: false,
                                                attachment_deliveries: if deliveries.is_empty() { None } else { Some(deliveries) },
                                            });
                                            return;
                                        }
                                    }

                                    let prov_display = prov_type.display_name();
                                    let _ = ui_tx.send(BackendEvent::BrowserAgentStatus {
                                        message_id: message_id.clone(),
                                        provider: provider.clone(),
                                        status: "Thinking".into(),
                                        footer: format!(
                                            "{}Thinking... {} (Thread Epoch #{})",
                                            if context_refreshed { "Context refreshed • " } else { "" },
                                            prov_display,
                                            web_rec.active_epoch
                                        ),
                                        attachment_deliveries: if deliveries.is_empty() { None } else { Some(deliveries.clone()) },
                                        context_refreshed,
                                        thread_url: None,
                                        epoch: Some(web_rec.active_epoch),
                                    });

                                    // 8. Stream real structured DOM response from THIS conversation's dedicated tab
                                    let mut last_streamed = String::new();
                                    let mut last_blocks: Vec<ResponseBlock> = Vec::new();
                                    let mut last_activity = String::from("Thinking");
                                    let mut idle_done_polls = 0u8;
                                    let mut consecutive_read_errs = 0u8;
                                    let mut last_read_err: Option<String> = None;
                                    let deadline = tokio::time::Instant::now() + tokio::time::Duration::from_secs(180);
                                    while tokio::time::Instant::now() < deadline {
                                        tokio::time::sleep(tokio::time::Duration::from_millis(400)).await;
                                        let read = tokio::time::timeout_at(deadline, wm.execute_conversation_action(
                                                &active_session_id,
                                                &conv_key,
                                                None,
                                                None,
                                                crate::webview::BrowserAction::ReadResponse,
                                            )).await;
                                        let res = match read {
                                            Ok(Ok(r)) if r.success => {
                                                consecutive_read_errs = 0;
                                                last_read_err = None;
                                                r
                                            }
                                            Ok(Ok(r)) => {
                                                grok_usage_limit.quiet_polls = 0;
                                                consecutive_read_errs = consecutive_read_errs.saturating_add(1);
                                                idle_done_polls = 0;
                                                last_read_err = r.error.or_else(|| Some("Provider DOM read failed".into()));
                                                if consecutive_read_errs >= 15 {
                                                    break;
                                                }
                                                continue;
                                            }
                                            Ok(Err(e)) => {
                                                grok_usage_limit.quiet_polls = 0;
                                                consecutive_read_errs = consecutive_read_errs.saturating_add(1);
                                                idle_done_polls = 0;
                                                last_read_err = Some(e);
                                                if consecutive_read_errs >= 15 {
                                                    break;
                                                }
                                                continue;
                                            }
                                            Err(_) => break,
                                        };
                                        let Some(data) = res.data else {
                                            grok_usage_limit.quiet_polls = 0;
                                            idle_done_polls = 0;
                                            continue;
                                        };
                                        let found = data.get("found").and_then(|v| v.as_bool()).unwrap_or(false);
                                        let count = data.get("count").and_then(|v| v.as_u64()).unwrap_or(0);
                                        let is_gen = data.get("is_generating").and_then(|v| v.as_bool()).unwrap_or(false);
                                        let text = data.get("text").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
                                        let blocks = parse_response_blocks(&data);
                                        let activity = data
                                            .get("activity_state")
                                            .and_then(|v| v.as_str())
                                            .unwrap_or(if is_gen { "Generating" } else { "Completed" })
                                            .to_string();

                                        if !found && is_gen && activity != last_activity {
                                            last_activity = activity.clone();
                                            let _ = ui_tx.send(BackendEvent::BrowserAgentStatus {
                                                message_id: message_id.clone(),
                                                provider: provider.clone(),
                                                status: activity.clone(),
                                                footer: format!("● {}... {} is working", activity, prov_display),
                                                attachment_deliveries: None,
                                                context_refreshed,
                                                thread_url: None,
                                                epoch: Some(web_rec.active_epoch),
                                            });
                                        }

                                        let is_new_output = found
                                            && (!text.is_empty() || !blocks.is_empty())
                                            && text != final_prompt.trim()
                                            && (count > baseline_count || text != baseline_text || baseline_count == 0);

                                        if grok_usage_limit.observe(&data, is_gen || is_new_output || diag.response_detected) {
                                            diag.provider_ack = "usage_limit_notice".into();
                                            last_read_err = Some(GROK_USAGE_LIMIT_WITHOUT_REPLY.into());
                                            break;
                                        }

                                        if is_new_output {
                                            diag.response_detected = true;
                                            diag.provider_ack = "streaming".into();
                                            let is_growth = text != last_streamed || blocks != last_blocks;
                                            if is_growth {
                                                last_streamed = text;
                                                last_blocks = blocks;
                                                last_activity = activity.clone();
                                                idle_done_polls = 0;
                                                let _ = ui_tx.send(BackendEvent::BrowserAgentResponse {
                                                    message_id: message_id.clone(),
                                                    session_id: active_session_id.clone(),
                                                    provider: provider.clone(),
                                                    text: last_streamed.clone(),
                                                    status_step: Some(activity.clone()),
                                                    is_final: false,
                                                    blocks: last_blocks.clone(),
                                                    thread_url: None,
                                                    epoch: Some(web_rec.active_epoch),
                                                    context_refreshed,
                                                });
                                            } else if !is_gen {
                                                idle_done_polls += 1;
                                                if idle_done_polls >= 4 {
                                                    if let Ok(url_res) = wm
                                                        .execute_conversation_action(&active_session_id, &conv_key, None, None, crate::webview::BrowserAction::GetCurrentThreadUrl)
                                                        .await
                                                    {
                                                        if let Some(d) = url_res.data {
                                                            if let Some(u) = d.get("url").and_then(|v| v.as_str()) {
                                                                if prov_type.is_allowed_url(u) {
                                                                    web_rec.provider_thread_url = u.to_string();
                                                                }
                                                            }
                                                            if let Some(tid) = d.get("cdp_target_id").and_then(|v| v.as_str()) {
                                                                web_rec.cdp_target_id = tid.to_string();
                                                            }
                                                        }
                                                    }
                                                    web_rec.turn_count += 1;
                                                    web_rec.estimated_tokens = web_rec.estimated_tokens.saturating_add(
                                                        (crate::conversation_memory::estimate_tokens(&final_prompt)
                                                            + crate::conversation_memory::estimate_tokens(&last_streamed)) as u32,
                                                    );
                                                    web_rec.updated_at_ms = crate::persistence::now_ms();
                                                    if let Some(db) = &db_opt {
                                                        let _ = db.upsert_web_conversation_session(&web_rec);
                                                    }

                                                    diag.streaming_completed = true;
                                                    diag.log_stage("completed");
                                                    let _ = ui_tx.send(BackendEvent::BrowserAgentResponse {
                                                        message_id: message_id.clone(),
                                                        session_id: active_session_id.clone(),
                                                        provider: provider.clone(),
                                                        text: last_streamed,
                                                        status_step: Some("Completed".into()),
                                                        is_final: true,
                                                        blocks: last_blocks,
                                                        thread_url: if web_rec.provider_thread_url.is_empty() { None } else { Some(web_rec.provider_thread_url) },
                                                        epoch: Some(web_rec.active_epoch),
                                                        context_refreshed,
                                                    });
                                                    return;
                                                }
                                            } else {
                                                idle_done_polls = 0;
                                            }
                                        } else {
                                            idle_done_polls = 0;
                                        }
                                    }

                                    diag.log_stage(if last_read_err.is_some() { "response_read_failed" } else { "response_timeout" });
                                    let _ = ui_tx.send(BackendEvent::BrowserAgentDeliveryFailed {
                                        message_id,
                                        provider,
                                        error: last_read_err.unwrap_or_else(|| {
                                            if grok_usage_limit.visible && !diag.response_detected {
                                                GROK_USAGE_LIMIT_WITHOUT_REPLY.into()
                                            } else {
                                                "Common timed out waiting for a finished reply. Inspect the browser chat before retrying.".into()
                                            }
                                        }),
                                        is_auth_error: false,
                                        attachment_deliveries: if deliveries.is_empty() { None } else { Some(deliveries) },
                                    });
                                }));
                            }
                            BackendCommand::TestLocalEndpoint {
                                request_id,
                                endpoint_url,
                                protocol,
                                api_key,
                                allow_non_loopback,
                            } => {
                                let ui_tx = ui_tx_cmd.clone();
                                tokio::spawn(async move {
                                    match crate::local_models::test_and_discover_models(
                                        &endpoint_url,
                                        protocol,
                                        api_key.as_deref(),
                                        allow_non_loopback,
                                    )
                                    .await
                                    {
                                        Ok((norm, models)) => {
                                            let _ = ui_tx.send(BackendEvent::LocalEndpointProbeResult {
                                                request_id,
                                                normalized_url: norm.base_url,
                                                models,
                                                error: None,
                                            });
                                        }
                                        Err(e) => {
                                            let _ = ui_tx.send(BackendEvent::LocalEndpointProbeResult {
                                                request_id,
                                                normalized_url: endpoint_url,
                                                models: Vec::new(),
                                                error: Some(e.user_message()),
                                            });
                                        }
                                    }
                                });
                            }
                            BackendCommand::CancelLocalGeneration { message_id: _, generation_id } => {
                                let cancel_map = local_cancel_flags.clone();
                                tokio::spawn(async move {
                                    let g = cancel_map.lock().await;
                                    if let Some(flag) = g.get(&generation_id) {
                                        flag.store(true, std::sync::atomic::Ordering::Relaxed);
                                    }
                                });
                            }
                            BackendCommand::SendLocalModelPrompt {
                                message_id,
                                generation_id,
                                room_id,
                                room_title,
                                participant_id,
                                profile,
                                api_key,
                                system_prompt,
                                prompt,
                                attachments,
                                allow_vision_override,
                                strip_unsupported,
                                continuation_prefix,
                            } => {
                                let ui_tx = ui_tx_cmd.clone();
                                let db_opt = worker_db.clone();
                                let prov_sems = local_provider_sems.clone();
                                let prof_sems = local_profile_sems.clone();
                                let cancel_map = local_cancel_flags.clone();
                                active_work.push(tokio::spawn(async move {
                                    let cancel_flag = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
                                    {
                                        let mut cg = cancel_map.lock().await;
                                        cg.insert(generation_id.clone(), cancel_flag.clone());
                                    }
                                    // 1. Acquire per-provider and per-model-instance concurrency slots cleanly (multiple distinct models run concurrently!)
                                    let conn_key = profile.provider_connection_id();
                                    let prof_limit = profile.effective_concurrency_limit() as usize;
                                    let prov_sem = {
                                        let mut g = prov_sems.lock().await;
                                        g.entry(conn_key)
                                            .or_insert_with(|| std::sync::Arc::new(tokio::sync::Semaphore::new(4)))
                                            .clone()
                                    };
                                    let prof_sem = {
                                        let mut g = prof_sems.lock().await;
                                        g.entry(profile.id.clone())
                                            .or_insert_with(|| std::sync::Arc::new(tokio::sync::Semaphore::new(prof_limit)))
                                            .clone()
                                    };

                                    let mut permit_prof = prof_sem.clone().try_acquire_owned().ok();
                                    if permit_prof.is_none() {
                                        let _ = ui_tx.send(BackendEvent::LocalModelResponse {
                                            message_id: message_id.clone(),
                                            generation_id: generation_id.clone(),
                                            room_id: room_id.clone(),
                                            participant_id: participant_id.clone(),
                                            profile_id: profile.id.clone(),
                                            text: String::new(),
                                            thinking_text: String::new(),
                                            status_stage: "Queued".into(),
                                            generation_status: "queued".into(),
                                            interrupted_partial: false,
                                            is_final: false,
                                            error: None,
                                            attachment_deliveries: None,
                                            memory_snapshot: None,
                                            tool_calls: Vec::new(),
                                            tool_results: Vec::new(),
                                            provider_metadata: None,
                                        });
                                        permit_prof = prof_sem.acquire_owned().await.ok();
                                    }
                                    let _permit_prov = prov_sem.acquire_owned().await.ok();
                                    let _permit_prof = permit_prof;

                                    let client = match crate::local_models::build_local_http_client() {
                                        Ok(c) => c,
                                        Err(e) => {
                                            cancel_map.lock().await.remove(&generation_id);
                                            let _ = ui_tx.send(BackendEvent::LocalModelResponse {
                                                message_id,
                                                generation_id,
                                                room_id,
                                                participant_id,
                                                profile_id: profile.id,
                                                text: String::new(),
                                                thinking_text: String::new(),
                                                status_stage: "Failed".into(),
                                                generation_status: "failed".into(),
                                                interrupted_partial: false,
                                                is_final: true,
                                                error: Some(e.user_message()),
                                                attachment_deliveries: None,
                                                memory_snapshot: None,
                                                tool_calls: Vec::new(),
                                                tool_results: Vec::new(),
                                                provider_metadata: None,
                                            });
                                            return;
                                        }
                                    };

                                    // 2. Preprocess & validate attachments against verified model capability + budget
                                    let vision_allowed = profile.capabilities.vision || allow_vision_override;
                                    let ctx_chars_budget = ((profile.capabilities.context_length as usize) * 2).min(48_000).max(4_000);
                                    let mut vision_images: Vec<crate::local_models::LocalAttachmentImage> = Vec::new();
                                    let mut extracted_sections: Vec<String> = Vec::new();
                                    let mut deliveries: Vec<AttachmentDeliveryRecord> = Vec::new();

                                    if !attachments.is_empty() {
                                        let _ = ui_tx.send(BackendEvent::LocalModelResponse {
                                            message_id: message_id.clone(),
                                            generation_id: generation_id.clone(),
                                            room_id: room_id.clone(),
                                            participant_id: participant_id.clone(),
                                            profile_id: profile.id.clone(),
                                            text: String::new(),
                                            thinking_text: String::new(),
                                            status_stage: "PreparingAttachment".into(),
                                            generation_status: "preparing".into(),
                                            interrupted_partial: false,
                                            is_final: false,
                                            error: None,
                                            attachment_deliveries: None,
                                            memory_snapshot: None,
                                            tool_calls: Vec::new(),
                                            tool_results: Vec::new(),
                                            provider_metadata: None,
                                        });
                                        let per_file_budget = ctx_chars_budget / attachments.len().max(1);
                                        for att in &attachments {
                                            let preps = crate::preprocessors::prepare_attachment_for_model(
                                                att,
                                                vision_allowed,
                                                profile.capabilities.audio,
                                                profile.capabilities.video,
                                                per_file_budget,
                                            );
                                            for prep in preps {
                                                match prep {
                                                    crate::preprocessors::PreparedPayload::ImageBase64 { filename, mime_type, base64_data, .. } => {
                                                        vision_images.push(crate::local_models::LocalAttachmentImage {
                                                            mime_type,
                                                            base64_data,
                                                        });
                                                        deliveries.push(AttachmentDeliveryRecord {
                                                            attachment_id: att.id.clone(),
                                                            filename,
                                                            recipient_id: participant_id.clone(),
                                                            recipient_name: profile.display_name.clone(),
                                                            mode: "VisionBase64".into(),
                                                            state: "AttachmentAccepted".into(),
                                                            detail: "Prepared multimodal image payload".into(),
                                                        });
                                                    }
                                                    crate::preprocessors::PreparedPayload::TextExtract { filename, label, text, truncated, original_chars } => {
                                                        extracted_sections.push(format!("### Attachment: {} ({})\n{}", filename, label, text));
                                                        deliveries.push(AttachmentDeliveryRecord {
                                                            attachment_id: att.id.clone(),
                                                            filename,
                                                            recipient_id: participant_id.clone(),
                                                            recipient_name: profile.display_name.clone(),
                                                            mode: "ExtractedText".into(),
                                                            state: "Preprocessed".into(),
                                                            detail: if truncated {
                                                                format!("Extracted & bounded to fit context (from {} chars)", original_chars)
                                                            } else {
                                                                format!("Extracted {} chars cleanly", original_chars)
                                                            },
                                                        });
                                                    }
                                                    crate::preprocessors::PreparedPayload::Unsupported { filename, reason } => {
                                                        deliveries.push(AttachmentDeliveryRecord {
                                                            attachment_id: att.id.clone(),
                                                            filename: filename.clone(),
                                                            recipient_id: participant_id.clone(),
                                                            recipient_name: profile.display_name.clone(),
                                                            mode: "Blocked".into(),
                                                            state: "Unsupported".into(),
                                                            detail: reason.clone(),
                                                        });
                                                        if !strip_unsupported {
                                                            cancel_map.lock().await.remove(&generation_id);
                                                            if let Some(db) = &db_opt {
                                                                let _ = db.upsert_attachment_deliveries(&message_id, &deliveries);
                                                            }
                                                            let _ = ui_tx.send(BackendEvent::LocalModelResponse {
                                                                message_id,
                                                                generation_id,
                                                                room_id,
                                                                participant_id,
                                                                profile_id: profile.id,
                                                                text: String::new(),
                                                                thinking_text: String::new(),
                                                                status_stage: "Unsupported".into(),
                                                                generation_status: "failed".into(),
                                                                interrupted_partial: false,
                                                                is_final: true,
                                                                error: Some(format!("Cannot send '{}' to {}: {}", filename, profile.display_name, reason)),
                                                                attachment_deliveries: Some(deliveries),
                                                                memory_snapshot: None,
                                                                tool_calls: Vec::new(),
                                                                tool_results: Vec::new(),
                                                                provider_metadata: None,
                                                            });
                                                            return;
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                        if let Some(db) = &db_opt {
                                            let _ = db.upsert_attachment_deliveries(&message_id, &deliveries);
                                        }
                                    }

                                    // 3. Load independent per-(room_id, participant_id) 4-exchange window + rolling Markdown summary
                                    let completed_exchanges = db_opt
                                        .as_ref()
                                        .and_then(|db| db.load_completed_local_exchanges(&room_id, &participant_id).ok())
                                        .unwrap_or_default();
                                    let mem_root = crate::conversation_memory::default_app_data_root();
                                    let (summary_md_opt, history_pairs, initial_snapshot) =
                                        crate::conversation_memory::assemble_local_prompt_window(
                                            &mem_root,
                                            &room_id,
                                            &room_title,
                                            &participant_id,
                                            &profile.display_name,
                                            &profile.model_id,
                                            profile.capabilities.context_length,
                                            &completed_exchanges,
                                        );

                                    let mut full_system = system_prompt.unwrap_or_default();
                                    if let Some(ref sum) = summary_md_opt {
                                        if !full_system.is_empty() {
                                            full_system.push_str("\n\n");
                                        }
                                        full_system.push_str("### Earlier Room Conversation Memory (Preserved Summary)\n");
                                        full_system.push_str(sum);
                                    }

                                    let mut effective_user_prompt = if extracted_sections.is_empty() {
                                        prompt.clone()
                                    } else {
                                        format!("{}\n\n{}", prompt, extracted_sections.join("\n\n"))
                                    };
                                    let cont_pref = continuation_prefix.clone().unwrap_or_default();
                                    if !cont_pref.trim().is_empty() {
                                        effective_user_prompt.push_str("\n\n[Continue cleanly from your interrupted partial answer below without repeating what was already generated:]\n");
                                        effective_user_prompt.push_str(&cont_pref);
                                    }

                                    let mut last_emit = std::time::Instant::now() - std::time::Duration::from_millis(100);
                                    let ui_tx_delta = ui_tx.clone();
                                    let mid_delta = message_id.clone();
                                    let gid_delta = generation_id.clone();
                                    let rid_delta = room_id.clone();
                                    let partid_delta = participant_id.clone();
                                    let pid_delta = profile.id.clone();
                                    let deliv_delta = if deliveries.is_empty() { None } else { Some(deliveries.clone()) };
                                    let cont_delta = cont_pref.clone();

                                    let res = crate::local_models::execute_local_chat_completion_events(
                                        &client,
                                        &profile,
                                        api_key.as_deref(),
                                        if full_system.trim().is_empty() { None } else { Some(full_system.as_str()) },
                                        &history_pairs,
                                        &effective_user_prompt,
                                        &vision_images,
                                        Some(cancel_flag.clone()),
                                        |ev, bufs| {
                                            let is_phase_boundary = matches!(
                                                ev,
                                                crate::local_models::LocalStreamEvent::ThinkingStarted
                                                    | crate::local_models::LocalStreamEvent::ThinkingCompleted
                                                    | crate::local_models::LocalStreamEvent::ResponseStarted
                                                    | crate::local_models::LocalStreamEvent::ToolCallCompleted { .. }
                                                    | crate::local_models::LocalStreamEvent::ToolResult { .. }
                                                    | crate::local_models::LocalStreamEvent::GenerationCancelled
                                            );
                                            if is_phase_boundary || last_emit.elapsed().as_millis() >= 60 {
                                                last_emit = std::time::Instant::now();
                                                let combined = if cont_delta.is_empty() {
                                                    bufs.final_response_buffer.clone()
                                                } else if bufs.final_response_buffer.is_empty() {
                                                    cont_delta.clone()
                                                } else {
                                                    format!("{}{}", cont_delta, bufs.final_response_buffer)
                                                };
                                                let (stage, gen_st) = if bufs.generation_status == "cancelled" {
                                                    ("Cancelled", "cancelled")
                                                } else if bufs.generation_status == "streaming" || !bufs.final_response_buffer.is_empty() {
                                                    ("Generating", "streaming")
                                                } else {
                                                    ("Thinking", "thinking")
                                                };
                                                let _ = ui_tx_delta.send(BackendEvent::LocalModelResponse {
                                                    message_id: mid_delta.clone(),
                                                    generation_id: gid_delta.clone(),
                                                    room_id: rid_delta.clone(),
                                                    participant_id: partid_delta.clone(),
                                                    profile_id: pid_delta.clone(),
                                                    text: combined,
                                                    thinking_text: bufs.thinking_buffer.clone(),
                                                    status_stage: stage.into(),
                                                    generation_status: gen_st.into(),
                                                    interrupted_partial: false,
                                                    is_final: false,
                                                    error: None,
                                                    attachment_deliveries: deliv_delta.clone(),
                                                    memory_snapshot: None,
                                                    tool_calls: bufs.tool_call_buffer.clone(),
                                                    tool_results: bufs.tool_result_buffer.clone(),
                                                    provider_metadata: bufs.provider_metadata.clone(),
                                                });
                                            }
                                        },
                                    )
                                    .await;

                                    cancel_map.lock().await.remove(&generation_id);

                                    match res {
                                        Ok(outcome) => {
                                            let full_text = if cont_pref.is_empty() {
                                                outcome.text
                                            } else {
                                                format!("{}{}", cont_pref, outcome.text)
                                            };
                                            if outcome.generation_status == "cancelled" {
                                                let _ = ui_tx.send(BackendEvent::LocalModelResponse {
                                                    message_id,
                                                    generation_id,
                                                    room_id,
                                                    participant_id,
                                                    profile_id: profile.id,
                                                    text: full_text,
                                                    thinking_text: outcome.thinking_text,
                                                    status_stage: "Cancelled".into(),
                                                    generation_status: "cancelled".into(),
                                                    interrupted_partial: false,
                                                    is_final: true,
                                                    error: None,
                                                    attachment_deliveries: if deliveries.is_empty() { None } else { Some(deliveries) },
                                                    memory_snapshot: initial_snapshot,
                                                    tool_calls: outcome.tool_calls,
                                                    tool_results: outcome.tool_results,
                                                    provider_metadata: outcome.provider_metadata,
                                                });
                                            } else if outcome.interrupted {
                                                let _ = ui_tx.send(BackendEvent::LocalModelResponse {
                                                    message_id,
                                                    generation_id,
                                                    room_id,
                                                    participant_id,
                                                    profile_id: profile.id,
                                                    text: full_text,
                                                    thinking_text: outcome.thinking_text,
                                                    status_stage: "Interrupted".into(),
                                                    generation_status: "interrupted".into(),
                                                    interrupted_partial: true,
                                                    is_final: true,
                                                    error: outcome.interrupt_reason,
                                                    attachment_deliveries: if deliveries.is_empty() { None } else { Some(deliveries) },
                                                    memory_snapshot: initial_snapshot,
                                                    tool_calls: outcome.tool_calls,
                                                    tool_results: outcome.tool_results,
                                                    provider_metadata: outcome.provider_metadata,
                                                });
                                            } else {
                                                let att_note = attachments
                                                    .iter()
                                                    .map(|a| format!("{} ({})", a.filename, a.mime_type))
                                                    .collect::<Vec<_>>()
                                                    .join(", ");
                                                let tool_calls_json = serde_json::to_string(&outcome.tool_calls).unwrap_or_else(|_| "[]".into());
                                                let meta_json = outcome
                                                    .provider_metadata
                                                    .as_ref()
                                                    .map(|m| m.to_string())
                                                    .unwrap_or_default();
                                                let mut final_snap = initial_snapshot;
                                                if let Some(db) = &db_opt {
                                                    let _ = db.record_local_exchange_rich(
                                                        &room_id,
                                                        &participant_id,
                                                        &format!("usr-turn-{}", generation_id),
                                                        &message_id,
                                                        &prompt,
                                                        &full_text,
                                                        &outcome.thinking_text,
                                                        &att_note,
                                                        &tool_calls_json,
                                                        &outcome.generation_status,
                                                        &meta_json,
                                                        true,
                                                    );
                                                    if let Ok(updated_exchanges) = db.load_completed_local_exchanges(&room_id, &participant_id) {
                                                        let (_, _, snap) = crate::conversation_memory::assemble_local_prompt_window(
                                                            &mem_root,
                                                            &room_id,
                                                            &room_title,
                                                            &participant_id,
                                                            &profile.display_name,
                                                            &profile.model_id,
                                                            profile.capabilities.context_length,
                                                            &updated_exchanges,
                                                        );
                                                        if snap.is_some() {
                                                            final_snap = snap;
                                                        }
                                                    }
                                                }
                                                let _ = ui_tx.send(BackendEvent::LocalModelResponse {
                                                    message_id,
                                                    generation_id,
                                                    room_id,
                                                    participant_id,
                                                    profile_id: profile.id,
                                                    text: full_text,
                                                    thinking_text: outcome.thinking_text,
                                                    status_stage: "Completed".into(),
                                                    generation_status: outcome.generation_status,
                                                    interrupted_partial: false,
                                                    is_final: true,
                                                    error: None,
                                                    attachment_deliveries: if deliveries.is_empty() { None } else { Some(deliveries) },
                                                    memory_snapshot: final_snap,
                                                    tool_calls: outcome.tool_calls,
                                                    tool_results: outcome.tool_results,
                                                    provider_metadata: outcome.provider_metadata,
                                                });
                                            }
                                        }
                                        Err(e) => {
                                            let _ = ui_tx.send(BackendEvent::LocalModelResponse {
                                                message_id,
                                                generation_id,
                                                room_id,
                                                participant_id,
                                                profile_id: profile.id,
                                                text: String::new(),
                                                thinking_text: String::new(),
                                                status_stage: "Failed".into(),
                                                generation_status: "failed".into(),
                                                interrupted_partial: false,
                                                is_final: true,
                                                error: Some(crate::local_models::redact_secret(
                                                    &e.user_message(),
                                                    api_key.as_deref(),
                                                )),
                                                attachment_deliveries: if deliveries.is_empty() { None } else { Some(deliveries) },
                                                memory_snapshot: initial_snapshot,
                                                tool_calls: Vec::new(),
                                                tool_results: Vec::new(),
                                                provider_metadata: None,
                                            });
                                        }
                                    }
                                }));
                            }
                            other => {
                                let _ = grpc_cmd_tx.send(other).await;
                            }
                        }
                    }
                });

                let port = std::env::var("GLOBAL_CHAT_PORT").ok().and_then(|p| p.parse::<u16>().ok()).filter(|p| *p > 0).unwrap_or(50051);
                let addr = format!("http://127.0.0.1:{port}");

                loop {
                    let _ = ui_tx.send(BackendEvent::ConnectionFailed(format!("Connecting to 127.0.0.1:{port}…")));
                    match tonic::transport::Endpoint::from_shared(addr.clone()).expect("valid loopback endpoint").connect().await {
                        Ok(channel) => {
                            let credential = std::env::var("GLOBAL_CHAT_SESSION_TOKEN").unwrap_or_default();
                            if credential.len() < 43 {
                                let _ = ui_tx.send(BackendEvent::ConnectionFailed("Start with run_global_chat.bat to authenticate the backend".into()));
                                break;
                            }
                            let auth: tonic::metadata::MetadataValue<_> = format!("Bearer {credential}").parse().expect("Invalid session credential");
                            let mut client = ChatOrchestratorClient::with_interceptor(channel, move |mut request: tonic::Request<()>| {
                                request.metadata_mut().insert("authorization", auth.clone());
                                Ok(request)
                            }).max_decoding_message_size(8*1024*1024).max_encoding_message_size(8*1024*1024);
                            if client.handshake(HandshakeRequest { client_protocol_version: 1, client_build: "gpui/0.1.0".into() }).await.is_err() {
                                let _ = ui_tx.send(BackendEvent::ConnectionFailed("Backend authentication failed".into()));
                                tokio::time::sleep(std::time::Duration::from_secs(5)).await;
                                continue;
                            }
                            let _ = ui_tx.send(BackendEvent::Connected(addr.clone()));

                            // 1. Fetch Rooms & Direct Messages dynamically from SQLite DB
                            let rooms_req = ListRoomsRequest { include_archived: false };
                            let mut active_room_id = "room-global-control".to_string();
                            let mut active_room_title = "Launch room".to_string();
                            let mut room_map = HashMap::new();

                            if let Ok(resp) = client.list_rooms(rooms_req).await {
                                let mut spaces = Vec::new();
                                let mut dms = Vec::new();
                                for r in resp.into_inner().rooms {
                                    room_map.insert(r.title.clone(), r.id.clone());
                                    if r.room_kind == 1 { // ROOM_KIND_DIRECT
                                        dms.push((r.title, false));
                                    } else {
                                        if spaces.is_empty() {
                                            active_room_id = r.id.clone();
                                            active_room_title = r.title.clone();
                                        }
                                        spaces.push((r.title, None));
                                    }
                                }
                                if spaces.is_empty() {
                                    spaces.push(("Launch room".into(), None));
                                    room_map.insert("Launch room".into(), "room-global-control".into());
                                }
                                let mut initial_shared_files = Vec::new();
                                if let Some(room_id) = room_map.get(&active_room_title) {
                                    // Room metadata check
                                }
                                let _ = ui_tx.send(BackendEvent::RoomsLoaded {
                                    spaces,
                                    dms,
                                    room_map: room_map.clone(),
                                    default_active_room: Some(active_room_title.clone()),
                                });
                                if !initial_shared_files.is_empty() {
                                    let _ = ui_tx.send(BackendEvent::SharedContextLoaded { room_id: active_room_id.clone(), files: initial_shared_files });
                                }
                            }

                            // 2. Fetch Participants dynamically from SQLite DB
                            let parts_req = ListParticipantsRequest { room_id: active_room_id.clone() };
                            if let Ok(resp) = client.list_participants(parts_req).await {
                                let mut ui_parts = Vec::new();
                                for p in resp.into_inner().participants {
                                    let st = match p.principal_type {
                                        1 => "HUMAN",
                                        2 => "PRIMARY_AI",
                                        3 => "EXTERNAL_AGENT",
                                        _ => "SYSTEM",
                                    };
                                    let role = if st == "HUMAN" {
                                        if p.handle == "@user" || p.id.contains("user") || p.display_name == "Operator" {
                                            "Operator / Founder"
                                        } else {
                                            "Workspace Member"
                                        }
                                    } else if st == "PRIMARY_AI" {
                                        "Strategy & Orchestration"
                                    } else {
                                        if p.display_name.contains("GPU") || p.model_identifier.contains("ornith") || p.provider_kind == "LOCAL" {
                                            "Hardware & Inference"
                                        } else if p.display_name.contains("Browser") {
                                            "Browser & Web Tasks"
                                        } else if p.display_name.contains("Reasoner") || p.provider_kind == "GEMINI" {
                                            "Data & Analysis"
                                        } else {
                                            "Autonomous Agent"
                                        }
                                    };
                                    let model = if p.provider_kind == "MCP" || p.provider_kind == "REMOTE" {
                                        if !p.model_identifier.is_empty()
                                            && !p.model_identifier.eq_ignore_ascii_case("MCP")
                                            && !p.model_identifier.eq_ignore_ascii_case("REMOTE")
                                        {
                                            format!("{} · {}", p.provider_kind, p.model_identifier)
                                        } else {
                                            p.provider_kind
                                        }
                                    } else if !p.model_identifier.is_empty() {
                                        if p.model_identifier.contains("ornith") {
                                            "RTX 5070 Ti (Ornith-9B)".to_string()
                                        } else {
                                            p.model_identifier
                                        }
                                    } else {
                                        p.provider_kind
                                    };
                                    ui_parts.push(UiParticipant {
                                        id: p.id,
                                        display_name: p.display_name,
                                        handle: p.handle,
                                        principal_type: st.into(),
                                        role_title: role.into(),
                                        provider_model: model,
                                        is_online: true,
                                    });
                                }
                                let _ = ui_tx.send(BackendEvent::ParticipantsLoaded { room_id: active_room_id.clone(), participants: ui_parts });
                            }

                            // 3. Fetch Recent Messages from SQLite DB
                            let fetch_req = FetchMessagesRequest {
                                room_id: active_room_id.clone(),
                                before_room_seq: None,
                                limit: 50,
                            };
                            if let Ok(resp) = client.fetch_messages(fetch_req).await {
                                let mut loaded_msgs = Vec::new();
                                for m in resp.into_inner().messages {
                                    let st = match m.sender_type {
                                        1 => "HUMAN",
                                        2 => "PRIMARY_AI",
                                        3 => "EXTERNAL_AGENT",
                                        _ => "SYSTEM",
                                    };
                                    let mut tools = Vec::new();
                                    for t in m.tool_calls {
                                        let _ = ui_tx.send(BackendEvent::ToolUpdated(t.clone()));
                                        tools.push(UiToolCall::from(&t));
                                    }
                                    loaded_msgs.push(UiMessage {
                                        id: m.id,
                                        sender: m.sender_id,
                                        sender_type: st.into(),
                                        badge: if st == "HUMAN" { "HUMAN".into() } else { "AI".into() },
                                        role_subtitle: "".into(),
                                        text: m.content_text,
                                        timestamp: crate::time::format_local_ms(m.created_at_ms),
                                        created_at_ms: m.created_at_ms,
                                        parent_message_id: if m.parent_message_id.is_empty() { None } else { Some(m.parent_message_id) },
                                        items: vec![],
                                        tools,
                                        ..Default::default()
                                    });
                                }
                                let _ = ui_tx.send(BackendEvent::MessagesLoaded {
                                    room_title: active_room_title,
                                    messages: loaded_msgs,
                                });
                            }

                            // 3. Bi-directional Stream for real-time collaboration
                            let (sub_tx, sub_rx) = tokio::sync::mpsc::channel::<ClientStreamEvent>(128);
                            let _ = sub_tx.send(ClientStreamEvent { trace_id: "subscribe".into(), event: Some(client_stream_event::Event::SubscribeRoom(SubscribeRoomCommand { room_id: active_room_id.clone(), resume_after_room_seq: None })) }).await;
                            for rid in room_map.values() {
                                if rid != &active_room_id {
                                    let _ = sub_tx.send(ClientStreamEvent { trace_id: "subscribe".into(), event: Some(client_stream_event::Event::SubscribeRoom(SubscribeRoomCommand { room_id: rid.clone(), resume_after_room_seq: None })) }).await;
                                }
                            }
                            let outbound = tokio_stream::wrappers::ReceiverStream::new(sub_rx);

                            if let Ok(stream_resp) = client.stream_events(outbound).await {
                                let mut inbound = stream_resp.into_inner();
                                loop {
                                    tokio::select! {
                                        incoming = inbound.message() => {
                                            match incoming {
                                                Ok(Some(ev)) => {
                                                    if let Some(event) = ev.event {
                                                        match event {
                                                            server_stream_event::Event::MessageCreated(rec) => {
                                                                let st = match rec.sender_type {
                                                                    1 => "HUMAN",
                                                                    2 => "PRIMARY_AI",
                                                                    3 => "EXTERNAL_AGENT",
                                                                    _ => "SYSTEM",
                                                                };
                                                                let metadata: serde_json::Value = serde_json::from_str(&rec.metadata_json).unwrap_or_default();
                                                                let _ = ui_tx.send(BackendEvent::MessageReceived { room_id: rec.room_id, message: UiMessage {
                                                                    id: rec.id,
                                                                    sender: metadata["sender_display"].as_str().unwrap_or(&rec.sender_id).to_string(),
                                                                    sender_type: st.into(),
                                                                    badge: if st == "HUMAN" { "HUMAN".into() } else { "AI".into() },
                                                                    role_subtitle: "".into(),
                                                                    text: rec.content_text,
                                                                    timestamp: "Now".into(),
                                                                    created_at_ms: rec.created_at_ms,
                                                                    parent_message_id: if rec.parent_message_id.is_empty() {None} else {Some(rec.parent_message_id)},
                                                                    recipient_ids: serde_json::from_value(metadata["recipient_ids"].clone()).unwrap_or_default(),
                                                                    ..Default::default()
                                                                }});
                                                            }
                                                            server_stream_event::Event::TextDelta(delta) => {
                                                                let _ = ui_tx.send(BackendEvent::TextDelta {
                                                                    message_id: delta.message_id,
                                                                    text: delta.delta_text,
                                                                });
                                                            }
                                                            server_stream_event::Event::MessageFinalized(fin) => {
                                                                let _ = ui_tx.send(BackendEvent::TextDelta {
                                                                    message_id: fin.id,
                                                                    text: fin.content_text,
                                                                });
                                                            }
                                                            server_stream_event::Event::ToolCallUpdated(t) => {
                                                                let _ = ui_tx.send(BackendEvent::ToolUpdated(t));
                                                            }
                                                            _ => {}
                                                        }
                                                    }
                                                }
                                                _ => break,
                                            }
                                        }
                                        cmd = grpc_cmd_rx.recv() => {
                                            match cmd {
                                                Some(BackendCommand::DecideTool(decision)) => {
                                                    let mut client = client.clone();
                                                    let events = ui_tx.clone();
                                                    tokio::spawn(async move {
                                                        let id = decision.tool_call_id.clone();
                                                        let mut request = tonic::Request::new(decision);
                                                        request.set_timeout(std::time::Duration::from_secs(8));
                                                        let accepted = client.submit_tool_approval(request).await.is_ok();
                                                        let _ = events.send(BackendEvent::ApprovalFinished { id, accepted });
                                                    });
                                                }
                                                Some(BackendCommand::StreamEvent(ev)) => {
                                                    let _ = sub_tx.send(ev).await;
                                                }
                                                Some(BackendCommand::RefreshHarness) => {
                                                    let mut cl = client.clone();
                                                    let events = ui_tx.clone();
                                                    tokio::spawn(async move {
                                                        let event = async {
                                                            let profiles = cl.list_harness_agents(ListHarnessAgentsRequest {}).await?.into_inner();
                                                            let providers = cl.list_harness_providers(ListHarnessProvidersRequest {}).await?.into_inner().providers;
                                                            let runs = cl.list_harness_runs(ListHarnessRunsRequest {
                                                                agent_id: String::new(),
                                                                room_id: String::new(),
                                                            }).await?.into_inner().runs.into_iter().filter(|run| run.room_id.is_empty()).collect();
                                                            Ok::<_, tonic::Status>(BackendEvent::HarnessLoaded {
                                                                agents: profiles.agents, providers, runs,
                                                                default_workspace: profiles.default_workspace_path,
                                                            })
                                                        }.await.unwrap_or_else(|error| BackendEvent::HarnessLoadFailed(error.message().to_string()));
                                                        let _ = events.send(event);
                                                    });
                                                }
                                                Some(BackendCommand::SaveHarnessProvider(request)) => {
                                                    let mut cl = client.clone();
                                                    let events = ui_tx.clone();
                                                    tokio::spawn(async move {
                                                        let event = match cl.upsert_harness_provider(request).await {
                                                            Ok(reply) => reply.into_inner().provider.map(BackendEvent::HarnessProviderSaved)
                                                                .unwrap_or_else(|| BackendEvent::HarnessActionFailed("Provider was not returned by the server.".into())),
                                                            Err(error) => BackendEvent::HarnessActionFailed(error.message().to_string()),
                                                        };
                                                        let _ = events.send(event);
                                                    });
                                                }
                                                Some(BackendCommand::SaveHarnessAgent(request)) => {
                                                    let mut cl = client.clone();
                                                    let events = ui_tx.clone();
                                                    tokio::spawn(async move {
                                                        let event = match cl.upsert_harness_agent(request).await {
                                                            Ok(reply) => reply.into_inner().agent.map(BackendEvent::HarnessAgentSaved)
                                                                .unwrap_or_else(|| BackendEvent::HarnessActionFailed("Agent was not returned by the server.".into())),
                                                            Err(error) => BackendEvent::HarnessActionFailed(error.message().to_string()),
                                                        };
                                                        let _ = events.send(event);
                                                    });
                                                }
                                                Some(BackendCommand::StartHarnessRun(request)) => {
                                                    let mut cl = client.clone();
                                                    let events = ui_tx.clone();
                                                    tokio::spawn(async move {
                                                        let event = match cl.start_harness_run(request).await {
                                                            Ok(reply) => {
                                                                let reply = reply.into_inner();
                                                                match reply.run {
                                                                    Some(run) => BackendEvent::HarnessRunAccepted { run, agent: reply.agent },
                                                                    None => BackendEvent::HarnessActionFailed("Run was not returned by the server.".into()),
                                                                }
                                                            }
                                                            Err(error) => BackendEvent::HarnessActionFailed(error.message().to_string()),
                                                        };
                                                        let _ = events.send(event);
                                                    });
                                                }
                                                Some(BackendCommand::WatchHarnessRun { run_id }) => {
                                                    let mut cl = client.clone();
                                                    let events = ui_tx.clone();
                                                    tokio::spawn(async move {
                                                        for _ in 0..900 {
                                                            let request = GetHarnessRunRequest { run_id: run_id.clone() };
                                                            let Ok(response) = cl.get_harness_run(request).await else { break };
                                                            let Some(run) = response.into_inner().run else { break };
                                                            let state = run.state.clone();
                                                            let _ = events.send(BackendEvent::HarnessRunUpdated(run));
                                                            if matches!(state.as_str(), "COMPLETED" | "FAILED" | "CANCELLED" | "RECOVERY_REQUIRED") {
                                                                break;
                                                            }
                                                            tokio::time::sleep(std::time::Duration::from_millis(800)).await;
                                                        }
                                                    });
                                                }
                                                Some(BackendCommand::StopHarnessRun { run_id }) => {
                                                    let mut cl = client.clone();
                                                    let events = ui_tx.clone();
                                                    tokio::spawn(async move {
                                                        let request = StopHarnessRunRequest { run_id };
                                                        let event = match cl.stop_harness_run(request).await {
                                                            Ok(reply) => reply.into_inner().run.map(BackendEvent::HarnessRunUpdated)
                                                                .unwrap_or_else(|| BackendEvent::HarnessActionFailed("Run was not returned by the server.".into())),
                                                            Err(error) => BackendEvent::HarnessActionFailed(error.message().to_string()),
                                                        };
                                                        let _ = events.send(event);
                                                    });
                                                }
                                                Some(BackendCommand::RegisterParticipant(req)) => {
                                                    let mut cl = client.clone();
                                                    tokio::spawn(async move {
                                                        let _ = cl.register_participant(req).await;
                                                    });
                                                }
                                                Some(BackendCommand::FetchRoomParticipants(target_room_id)) => {
                                                    let mut cl = client.clone();
                                                    let ui_tx_clone = ui_tx.clone();
                                                    tokio::spawn(async move {
                                                        let parts_req = ListParticipantsRequest { room_id: target_room_id.clone() };
                                                        if let Ok(resp) = cl.list_participants(parts_req).await {
                                                            let mut ui_parts = Vec::new();
                                                            for p in resp.into_inner().participants {
                                                                let st = match p.principal_type {
                                                                    1 => "HUMAN",
                                                                    2 => "PRIMARY_AI",
                                                                    3 => "EXTERNAL_AGENT",
                                                                    _ => "SYSTEM",
                                                                };
                                                                let role = if st == "HUMAN" {
                                                                    if p.handle == "@user" || p.id.contains("user") || p.display_name == "Operator" {
                                                                        "Operator / Founder"
                                                                    } else {
                                                                        "Workspace Member"
                                                                    }
                                                                } else if st == "PRIMARY_AI" {
                                                                    "Strategy & Orchestration"
                                                                } else {
                                                                    if p.display_name.contains("GPU") || p.model_identifier.contains("ornith") || p.provider_kind == "LOCAL" {
                                                                        "Hardware & Inference"
                                                                    } else if p.display_name.contains("Browser") {
                                                                        "Browser & Web Tasks"
                                                                    } else if p.display_name.contains("Reasoner") || p.provider_kind == "GEMINI" {
                                                                        "Data & Analysis"
                                                                    } else {
                                                                        "Autonomous Agent"
                                                                    }
                                                                };
                                                                let model = if p.provider_kind == "MCP" || p.provider_kind == "REMOTE" {
                                                                    if !p.model_identifier.is_empty()
                                                                        && !p.model_identifier.eq_ignore_ascii_case("MCP")
                                                                        && !p.model_identifier.eq_ignore_ascii_case("REMOTE")
                                                                    {
                                                                        format!("{} · {}", p.provider_kind, p.model_identifier)
                                                                    } else {
                                                                        p.provider_kind
                                                                    }
                                                                } else if !p.model_identifier.is_empty() {
                                                                    if p.model_identifier.contains("ornith") {
                                                                        "RTX 5070 Ti (Ornith-9B)".to_string()
                                                                    } else {
                                                                        p.model_identifier
                                                                    }
                                                                } else {
                                                                    p.provider_kind
                                                                };
                                                                ui_parts.push(UiParticipant {
                                                                    id: p.id,
                                                                    display_name: p.display_name,
                                                                    handle: p.handle,
                                                                    principal_type: st.into(),
                                                                    role_title: role.into(),
                                                                    provider_model: model,
                                                                    is_online: true,
                                                                });
                                                            }
                                                            let _ = ui_tx_clone.send(BackendEvent::ParticipantsLoaded { room_id: target_room_id, participants: ui_parts });
                                                        }
                                                    });
                                                }
                                                Some(BackendCommand::FetchRoomMessages(target_room_id)) => {
                                                    let _ = sub_tx.send(ClientStreamEvent { trace_id: "subscribe".into(), event: Some(client_stream_event::Event::SubscribeRoom(SubscribeRoomCommand { room_id: target_room_id.clone(), resume_after_room_seq: None })) }).await;
                                                    let mut cl = client.clone();
                                                    let ui_tx_clone = ui_tx.clone();
                                                    tokio::spawn(async move {
                                                        let fetch_req = FetchMessagesRequest {
                                                            room_id: target_room_id.clone(),
                                                            before_room_seq: None,
                                                            limit: 50,
                                                        };
                                                        if let Ok(resp) = cl.fetch_messages(fetch_req).await {
                                                            let mut msgs = Vec::new();
                                                            for m in resp.into_inner().messages {
                                                                let st = match m.sender_type {
                                                                    1 => "HUMAN",
                                                                    2 => "PRIMARY_AI",
                                                                    3 => "EXTERNAL_AGENT",
                                                                    _ => "SYSTEM",
                                                                };
                                                                for tool in &m.tool_calls {
                                                                    let _ = ui_tx_clone.send(BackendEvent::ToolUpdated(tool.clone()));
                                                                }
                                                                msgs.push(UiMessage {
                                                                    tools: m.tool_calls.iter().map(UiToolCall::from).collect(),
                                                                    id: m.id,
                                                                    sender: m.sender_id,
                                                                    sender_type: st.into(),
                                                                    badge: if st == "HUMAN" { "HUMAN".into() } else { "AI".into() },
                                                                    role_subtitle: "".into(),
                                                                    text: m.content_text,
                                                                    timestamp: crate::time::format_local_ms(m.created_at_ms),
                                        created_at_ms: m.created_at_ms,
                                        parent_message_id: if m.parent_message_id.is_empty() { None } else { Some(m.parent_message_id) },
                                                                    ..Default::default()
                                                                });
                                                            }
                                                            let _ = ui_tx_clone.send(BackendEvent::MessagesLoaded {
                                                                room_title: target_room_id,
                                                                messages: msgs,
                                                            });
                                                        }
                                                    });
                                                }
                                                _ => {}
                                            }
                                        }
                                    }
                                }
                            }
                            let _ = ui_tx.send(BackendEvent::ConnectionFailed("Room stream disconnected. Reconnecting…".into()));
                        }
                        Err(e) => {
                            let _ = ui_tx.send(BackendEvent::ConnectionFailed(format!("Reconnecting... ({e})")));
                        }
                    }
                    tokio::time::sleep(Duration::from_secs(2)).await;
                }
            });
        });

        let local_db = crate::persistence::LocalDb::open(&crate::persistence::LocalDb::resolve_db_path()).ok();
        let persisted = local_db
            .as_ref()
            .and_then(|db| db.load_workspace_state().ok());

        let initial_operator = vec![crate::persistence::default_operator_participant()];
        let (
            init_active_room,
            init_rooms,
            init_dms,
            init_room_ids,
            init_room_metadata,
            init_room_shared_context,
            init_inbox_items,
            mut initial_room_participants,
            mut history,
            initial_participants,
            initial_messages,
            init_scheduled,
            init_local_models,
            init_web_sessions,
        ) = if let Some(ws) = persisted {
            let act_room = ws.default_active_room.clone();
            let act_parts = ws
                .room_participants
                .get(&act_room)
                .cloned()
                .unwrap_or_else(|| initial_operator.clone());
            let act_msgs = ws
                .channel_history
                .get(&act_room)
                .cloned()
                .unwrap_or_default();
            let spaces = if ws.spaces.is_empty() {
                vec![("Launch room".into(), None)]
            } else {
                ws.spaces
            };
            let mut rids = ws.room_ids;
            if !rids.contains_key("Launch room") {
                rids.insert("Launch room".into(), "room-global-control".into());
            }
            (
                act_room,
                spaces,
                ws.dms,
                rids,
                ws.room_metadata,
                ws.room_shared_context,
                ws.inbox_items,
                ws.room_participants,
                ws.channel_history,
                act_parts,
                act_msgs,
                ws.scheduled_messages,
                ws.local_models,
                ws.web_sessions,
            )
        } else {
            let mut map = HashMap::new();
            map.insert("Launch room".into(), "room-global-control".into());
            let mut rp = HashMap::new();
            rp.insert("Launch room".into(), initial_operator.clone());
            let mut h = HashMap::new();
            h.insert("Launch room".into(), Vec::new());
            (
                "Launch room".into(),
                vec![("Launch room".into(), None)],
                Vec::new(),
                map,
                HashMap::new(),
                HashMap::new(),
                Vec::new(),
                rp,
                h,
                initial_operator,
                Vec::new(),
                Vec::new(),
                Vec::new(),
                Vec::new(),
            )
        };
        let initial_scheduled = init_scheduled;
        let initial_local_models = init_local_models;
        let mut init_web_ses_map = HashMap::new();
        for w in init_web_sessions {
            init_web_ses_map.insert(w.session_key.clone(), w);
        }
        let initial_shared_files = init_room_shared_context
            .get(&init_active_room)
            .cloned()
            .unwrap_or_default();
        let _ = (&mut initial_room_participants, &mut history);
        let initial_workspace: Vec<(String, String, String, bool)> = Vec::new();

        let godmode_demo_messages = vec![
            UiMessage {
                id: "gm-demo-0".into(),
                sender: "Alex Morgan".into(),
                sender_type: "HUMAN".into(),
                badge: "YOU".into(),
                role_subtitle: "You".into(),
                text: "⚡ Simultaneous Broadcast: What is the optimal architecture for autonomous AI agents with total founder control?".into(),
                timestamp: "10:30 AM".into(),
                ..Default::default()
            },
            UiMessage {
                id: "gm-demo-1".into(),
                sender: "Atlas".into(),
                sender_type: "PRIMARY_AI".into(),
                badge: "CLAUDE 3.7".into(),
                role_subtitle: "Strategy & Systems".into(),
                text: "Claude 3.7 Sonnet: Establish non-bypassable architectural invariants at the orchestrator boundary. Every mutation must pass a deterministic validator before task completion.".into(),
                timestamp: "10:30 AM".into(),
                items: vec![
                    ("Architectural Invariant".into(), "Explicit boundary contracts; writes outside scope are denied.".into()),
                    ("Validation Gate".into(), "Stateful acceptance criteria gate completion.".into()),
                ],
                card_title: Some("Invariants & Boundaries".into()),
                footer_note: Some("01 Deterministic contracts".into()),
                ..Default::default()
            },
            UiMessage {
                id: "gm-demo-2".into(),
                sender: "Nova".into(),
                sender_type: "EXTERNAL_AGENT".into(),
                badge: "GPT-4.1".into(),
                role_subtitle: "Creative & Execution".into(),
                text: "ChatGPT (GPT-4.1): Empower the founder with instant interruptibility and visual telemetry. The UI must feel like a real-time cockpit rather than a black-box queue.".into(),
                timestamp: "10:30 AM".into(),
                items: vec![
                    ("Ergonomics".into(), "Single-keystroke kill switches and live tool introspection.".into()),
                    ("Speed".into(), "Stream tokens directly over HTTP/2 gRPC with zero UI hitching.".into()),
                ],
                card_title: Some("Cockpit Telemetry".into()),
                footer_note: Some("02 Real-time ergonomics".into()),
                ..Default::default()
            },
            UiMessage {
                id: "gm-demo-3".into(),
                sender: "Orbit".into(),
                sender_type: "EXTERNAL_AGENT".into(),
                badge: "GEMINI 2.5".into(),
                role_subtitle: "Multimodal Analytics".into(),
                text: "Gemini 2.5 Pro: Benchmark against 2M context windows with multimodal grounding. Parallel subagent fan-outs yield a 3.4x throughput gain.".into(),
                timestamp: "10:30 AM".into(),
                items: vec![
                    ("Throughput Benchmark".into(), "12,400 messages/sec sustained over SQLite WAL.".into()),
                    ("Multimodal Verification".into(), "Direct image, screenshot, and diagram ingestion.".into()),
                ],
                card_title: Some("Multimodal Scalability".into()),
                footer_note: Some("03 2M token context".into()),
                ..Default::default()
            },
            UiMessage {
                id: "gm-demo-4".into(),
                sender: "Sovereign Rig".into(),
                sender_type: "EXTERNAL_AGENT".into(),
                badge: "RTX 5070 TI".into(),
                role_subtitle: "Ornith-9B Local GPU".into(),
                text: "Sovereign RTX 5070 Ti Rig: Running natively on local 16GB GDDR7 hardware (Compute 12.0). 100% offline, zero cloud telemetry, unconstrained founder override.".into(),
                timestamp: "10:30 AM".into(),
                items: vec![
                    ("Hardware Status".into(), "NVIDIA GeForce RTX 5070 Ti, 4.2 GB / 16.0 GB VRAM.".into()),
                    ("Sovereign Privacy".into(), "Zero bytes sent to third-party APIs. Total founder ownership.".into()),
                ],
                card_title: Some("Hardware Invariants".into()),
                footer_note: Some("04 Zero cloud egress".into()),
                ..Default::default()
            },
        ];
        let _ = godmode_demo_messages;
        let gm_rooms = HashSet::new();
        let composer_placeholder = crate::components::composer::composer_placeholder_for_room(&init_active_room);
        let composer_editor = cx.new(|cx| crate::components::composer_editor::ComposerEditor::new(composer_placeholder, cx));
        let composer_sub = cx.subscribe(&composer_editor, |this, _, event, cx| {
            use crate::components::composer_editor::ComposerEditorEvent;
            match event {
                ComposerEditorEvent::Submit => {
                    this.submit_composer_message(cx);
                }
                ComposerEditorEvent::Changed(txt) => {
                    this.input_text = txt.clone();
                    this.room_drafts.insert(this.active_room.clone(), txt.clone());
                    this.persist_ui_prefs();
                    this.sync_mention_menu_with_editor(false, cx);
                    cx.notify();
                }
                ComposerEditorEvent::AtTyped => {
                    this.open_tag_menu_from_at(cx);
                }
                ComposerEditorEvent::MentionNavUp => {
                    this.move_tag_menu_selection(-1, cx);
                }
                ComposerEditorEvent::MentionNavDown => {
                    this.move_tag_menu_selection(1, cx);
                }
                ComposerEditorEvent::MentionConfirm => {
                    this.confirm_highlighted_tag_menu_item(cx);
                }
                ComposerEditorEvent::MentionDismiss => {
                    this.close_tag_menu(cx);
                }
                ComposerEditorEvent::RemoveLastChipRequested => {
                    this.remove_last_recipient_chip(cx);
                }
                ComposerEditorEvent::CursorMoved => {
                    this.sync_mention_menu_with_editor(false, cx);
                    cx.notify();
                }
                ComposerEditorEvent::GeometryChanged => {
                    cx.notify();
                }
                ComposerEditorEvent::PasteImage(img) => {
                    this.attach_clipboard_image(img, cx);
                }
            }
        });
        let (def_sched_date, def_sched_time) = default_schedule_date_time(15);
        let command_editor = cx.new(|cx| crate::components::composer_editor::ComposerEditor::new("Search rooms, teammates, and actions…", cx));
        let command_sub = cx.subscribe(&command_editor, |this, _, event, cx| {
            if let crate::components::composer_editor::ComposerEditorEvent::Changed(text) = event {
                this.command_query = text.clone(); this.command_index = 0; cx.notify();
            }
        });
        let harness_editor = cx.new(|cx| crate::components::composer_editor::ComposerEditor::new("Describe what you want to work on…", cx));
        let harness_sub = cx.subscribe(&harness_editor, |this, _, event, cx| {
            if let crate::components::composer_editor::ComposerEditorEvent::Changed(text) = event {
                this.harness_prompt = text.clone();
                cx.notify();
            }
        });
        let harness_search = cx.new(|cx| crate::components::composer_editor::ComposerEditor::new("Find a session…", cx));
        let harness_activity_search = cx.new(|cx| crate::components::composer_editor::ComposerEditor::new("Search activity…", cx));
        let harness_picker_search = cx.new(|cx| crate::components::composer_editor::ComposerEditor::new("Search options…", cx));
        let harness_search_subscriptions = [&harness_search, &harness_activity_search, &harness_picker_search].map(|editor| {
            cx.subscribe(editor, |_, _, event, cx| {
                if matches!(event, crate::components::composer_editor::ComposerEditorEvent::Changed(_)) {
                    cx.notify();
                }
            })
        });
        let search_editor = cx.new(|cx| crate::components::composer_editor::ComposerEditor::new("Search text, person, date, or filename…", cx));
        let search_sub = cx.subscribe(&search_editor, |this, _, event, cx| {
            if let crate::components::composer_editor::ComposerEditorEvent::Changed(text) = event {
                this.search_query = text.clone(); this.search_index = 0; cx.notify();
            }
        });
        let thread_editor = cx.new(|cx| crate::components::composer_editor::ComposerEditor::new("Reply in thread…", cx));
        let thread_sub = cx.subscribe(&thread_editor, |this, _, event, cx| {
            if let crate::components::composer_editor::ComposerEditorEvent::Submit = event {
                this.submit_thread_reply(cx);
            }
        });
        let ui_prefs = crate::persistence::load_ui_prefs_from_path(
            &crate::persistence::ui_prefs_file_path(),
        )
        .unwrap_or_default();

        let mut app = Self {
            focus_handle: cx.focus_handle(),
            messages: initial_messages,
            participants: initial_participants,
            status_text: "Connecting to local backend…".into(),
            is_connected: false,
            relay_next_poll: std::time::Instant::now(),
            relay_next_roster_refresh: std::time::Instant::now(),
            relay_backoff_until: None,
            relay_in_flight: false,
            relay_epoch: 0,
            relay_leases: HashMap::new(),
            participant_provider_kinds: HashMap::new(),
            input_text: "".into(),
            active_room: init_active_room,
            active_modal: ActiveModal::None,

            current_workspace: "Suwon si".into(),
            workspace_mode: ui_prefs.workspace_mode,
            harness_agents: Vec::new(),
            harness_providers: Vec::new(),
            harness_runs: Vec::new(),
            harness_selected_agent: None,
            harness_default_workspace: String::new(),
            harness_workspaces: ui_prefs.harness_workspaces,
            harness_workspace: ui_prefs.harness_workspace,
            harness_model: ui_prefs.harness_model,
            harness_tools_open: false,
            harness_more_tools: false,
            harness_browser_editor: None,
            harness_menu_bounds: [Bounds::default(); 7],
            harness_selected_session: None,
            harness_page: crate::components::harness::HarnessPage::Sessions,
            harness_activity: false,
            harness_selected_run: None,
            harness_details: false,
            harness_history_open: false,
            harness_menu: None,
            harness_rail_collapsed: false,
            harness_search_open: false,
            harness_search,
            harness_activity_search,
            harness_picker_search,
            _harness_search_subscriptions: harness_search_subscriptions,
            harness_activity_by_turn: false,
            harness_transcript_scroll: ScrollHandle::new(),
            harness_prompt: String::new(),
            harness_notice: String::new(),
            harness_editor: harness_editor.clone(),
            _harness_sub: harness_sub,
            harness_setup: None,
            harness_loading: false,
            harness_loaded: false,
            harness_busy: false,
            search_query: "".into(),
            search_active: false,
            audience_mode: "Room message".into(),
            response_mode: "Only when mentioned".into(),
            room_context_expanded: false,
            command_editor, _command_sub: command_sub,
            search_editor, _search_sub: search_sub, search_index: 0,
            room_scroll_positions: HashMap::new(), last_read_count: 0, pending_scroll_message: None,
            command_open: false, command_query: String::new(), command_index: 0,
            navigation_editors_bound: false,
            room_drafts: ui_prefs.room_drafts.clone(), density: ui_prefs.density.min(2),
            spaces_collapsed: ui_prefs.spaces_collapsed, dms_collapsed: ui_prefs.dms_collapsed,
            personal_collapsed: ui_prefs.personal_collapsed,
            people_collapsed: ui_prefs.people_collapsed,
            roster_collapsed: ui_prefs.roster_collapsed,
            shared_context_collapsed: ui_prefs.shared_context_collapsed,
            space_filter: SpaceFilter::All,
            appearance: ui_prefs.appearance,
            theme_palette: ui_prefs.theme_palette,
            accent: ui_prefs.accent,
            left_width: (ui_prefs.left_width as f32).clamp(190., 340.),
            right_width: (ui_prefs.right_width as f32).clamp(240., 420.),
            visible_left: ui_prefs.left_sidebar_open,
            visible_right: ui_prefs.right_sidebar_open,
            left_dockable: true,
            right_dockable: true,
            left_overlay_open: false,
            right_overlay_open: false,
            left_width_anim: SidebarSlideState::settled(if ui_prefs.left_sidebar_open {
                if ui_prefs.left_sidebar_rail {
                    crate::theme::LEFT_SIDEBAR_RAIL_WIDTH
                } else {
                    (ui_prefs.left_width as f32).clamp(190., 340.)
                }
            } else {
                0.0
            }),
            right_width_anim: SidebarSlideState::settled(
                if ui_prefs.right_sidebar_open && ui_prefs.workspace_mode != WorkspaceMode::Harness {
                    (ui_prefs.right_width as f32).clamp(240., 420.)
                } else {
                    0.0
                },
            ),
            left_overlay_anim: SidebarSlideState::settled(0.0),
            right_overlay_anim: SidebarSlideState::settled(0.0),
            section_anim_gens: [0; 7],
            room_panel: RoomPanel::Roster,
            resizing_panel: None,
            left_sidebar_open: ui_prefs.left_sidebar_open,
            left_sidebar_rail: ui_prefs.left_sidebar_rail,
            active_input_field: ActiveInputField::ChatMessage,
            right_sidebar_open: ui_prefs.right_sidebar_open,
            toast_message: None,
            replying_to: None,
            replying_to_id: None,
            editing_message_id: None,
            active_thread_root_id: None,
            thread_editor,
            _thread_sub: thread_sub,
            active_msg_menu: None,
            audience_menu_open: false,
            tag_menu_open: false,
            emoji_picker_open: false,
            composer_add_menu_open: false,
            is_text_selected: false,
            channel_history: history,
            room_participants: initial_room_participants,
            follow_latest: true,
            pending_latest: false,
            feed_scroll_handle: ScrollHandle::new(),
            feed_list_state: ListState::new(0, ListAlignment::Bottom, px(300.0)),
            feed_list_count: 0,
            feed_list_key: String::new(),
            sidebar_scroll_handle: ScrollHandle::new(),
            right_sidebar_scroll_handle: ScrollHandle::new(),
            rooms: init_rooms,
            direct_messages: init_dms,
            room_ids: init_room_ids,
            typing_user: None,

            godmode_rooms: gm_rooms,
            godmode_models: [false, false, false, false],
            godmode_grid_view: false,
            prompt_critic_open: false,
            prompt_critic_text: "".into(),
            godmode_gemini_verified: false,
            godmode_gpt_verified: false,
            godmode_claude_verified: false,
            godmode_sovereign_verified: false,
            godmode_perplexity_verified: false,

            invite_step: InviteStep::ChooseType,
            ai_subtab: AiSubTab::ProviderAccount,
            human_subtab: HumanSubTab::Email,

            ai_provider_index: 0,
            ai_tool_exec: true,
            ai_web_search: true,

            ai_apikey_provider: 0,
            ai_provider_menu_open: false,
            mcp_client_index: 0,
            mcp_client_menu_open: false,
            mcp_skills_open: true,
            mcp_skill_flags: [true, true, true, false],
            mcp_setup_busy: false,
            mcp_connections: std::collections::HashMap::new(),
            external_execution: Default::default(),
            ai_apikey_name: "".into(),
            ai_apikey_key: "".into(),
            ai_apikey_model: "claude-3-7-sonnet".into(),
            ai_apikey_handle: "".into(),
            ai_key_revealed: false,

            ai_local_preset: 0,
            ai_local_protocol: crate::local_models::LocalProtocol::OllamaNative,
            ai_local_endpoint: "http://localhost:11434".into(),
            ai_local_host: "localhost".into(),
            ai_local_port: "11434".into(),
            ai_local_path: "".into(),
            ai_local_scheme: "http".into(),
            ai_local_url_split_mode: false,
            ai_local_allow_remote: false,
            ai_local_model: "llama3.3:latest".into(),
            ai_local_handle: "@ollama".into(),
            ai_local_name: "Ollama Local".into(),
            ai_local_desc: "".into(),
            ai_local_avatar: "🦙".into(),
            ai_local_api_key: String::new(),
            ai_local_api_key_visible: false,
            ai_local_caps: crate::local_models::ModelCapabilities::default(),
            ai_local_ctx_input: "32768".into(),
            ai_local_discovered_models: Vec::new(),
            ai_local_model_filter: String::new(),
            ai_local_probe_seq: 0,
            ai_local_probe_in_flight: false,
            ai_local_probe_status: None,
            ai_local_probe_error: None,
            ai_local_connect_error: None,
            ai_local_tested_model_id: None,
            ai_local_add_to_room_on_connect: true,
            connected_local_models: initial_local_models,
            local_model_list_scroll: ScrollHandle::new(),

            human_email: "colleague@acme.com".into(),
            human_role: "Observer".into(),
            invite_link_copied: false,
            workspace_directory: initial_workspace,
            shared_files: initial_shared_files,

            ollama_enabled: true,
            ollama_model: "llama3.3:latest".into(),
            lmstudio_enabled: true,
            lmstudio_model: "deepseek-r1:14b".into(),
            openai_enabled: true,
            openai_model: "gpt-4.1".into(),
            anthropic_enabled: true,
            anthropic_model: "claude-3-7-sonnet".into(),
            local_gpu_active: true,

            awaiting_approval: Default::default(),
            submitting_approval: Default::default(),
            cmd_tx: Some(cmd_tx),
            event_rx: ui_rx,

            local_server_port: None,
            local_server_token: None,
            browser_sessions: {
                HashMap::new()
            },
            post_login_choice_provider: None,
            provider_auth_states: {
                let mut map = HashMap::new();
                map.insert("sovereign".to_string(), ProviderAuthState::Authenticated);
                let base_dir = crate::webview::WebViewManager::resolve_profiles_dir();
                let persisted_auth_map: HashMap<String, PersistedProviderAuthRecord> = local_db
                    .as_ref()
                    .and_then(|db| db.load_provider_auth_records().ok())
                    .unwrap_or_default()
                    .into_iter()
                    .map(|r| (r.provider_id.clone(), r))
                    .collect();
                for prov in crate::webview::ProviderType::ALL {
                    let p_str = prov.as_str().to_string();
                    let p_dir = base_dir.join(prov.as_str());
                    let disk = crate::webview::SessionVerifier::verify_session_detailed(&p_dir, *prov);
                    let persisted = persisted_auth_map.get(&p_str);
                    let (reconciled, reason) = crate::persistence::LocalDb::reconcile_startup_auth_state(
                        persisted,
                        disk.state,
                        disk.db_locked,
                    );
                    if let Some(p) = persisted {
                        if p.auth_status != reconciled {
                            crate::types::log_auth_lifecycle(
                                "startup_ui_reconcile",
                                &p_str,
                                &p_str,
                                p.verification_attempt_id.as_deref(),
                                p.auth_status,
                                reconciled,
                                reason,
                                reason,
                            );
                            if let Some(ref db) = local_db {
                                let _ = db.upsert_provider_auth_record(&PersistedProviderAuthRecord {
                                    provider_id: p_str.clone(),
                                    browser_profile_id: p_str.clone(),
                                    auth_status: reconciled,
                                    last_verified_at_ms: if reconciled == ProviderAuthState::Authenticated { p.last_verified_at_ms } else { None },
                                    verification_method: "startup_reconcile".into(),
                                    verification_attempt_id: p.verification_attempt_id.clone(),
                                    session_validity_info: reason.into(),
                                    last_verification_result: format!("Reconciled on startup ({})", reason),
                                    updated_at_ms: crate::persistence::now_ms(),
                                });
                            }
                        }
                    }
                    map.insert(p_str, reconciled);
                }
                map
            },
            active_auth_attempts: HashMap::new(),
            provider_visibility_prefs: crate::webview::manager::WebViewManager::load_default_visibility_prefs(),
            browser_debug_mode: false,
            local_db,

            composer_editor,
            _composer_sub: Some(composer_sub),
            recipient_mode: RecipientMode::None,
            selected_recipient_ids: Vec::new(),
            everyone_selected: false,
            tag_menu_selected_idx: 0,
            tag_menu_opened_from_button: false,
            tag_menu_scroll_handle: ScrollHandle::new(),
            composer_box_bounds: Bounds::default(),
            add_btn_bounds: Bounds::default(),
            audience_btn_bounds: Bounds::default(),
            room_row_bounds: HashMap::new(),
            pending_attachments: Vec::new(),
            room_attachment_drafts: ui_prefs.attachment_drafts.clone(),
            attachment_picker_in_flight: false,
            scheduled_messages: initial_scheduled,
            reaction_picker_msg_id: None,
            sched_date: def_sched_date,
            sched_time: def_sched_time,
            sched_tab_queue: false,
            editing_schedule_id: None,
            last_schedule_tick: None,

            room_metadata: init_room_metadata,
            room_shared_context: init_room_shared_context,
            room_context_menu: None,
            room_modal_target: None,
            room_form_name: String::new(),
            room_form_desc: String::new(),
            room_form_avatar: None,
            room_create_in_flight: false,
            room_create_error: None,
            room_created_banner: None,
            toast_set_at: None,
            room_manage_tab_ais: false,

            shared_context_search: String::new(),
            shared_context_filter: "ALL".into(),
            shared_context_sort_desc: ui_prefs.shared_context_sort_mode == SharedContextSort::Newest,
            shared_context_sort_mode: ui_prefs.shared_context_sort_mode,
            context_manager_open: false,
            context_upload_in_flight: false,
            selected_shared_file_ids: HashSet::new(),
            room_quick_menu_open: false,
            person_menu_participant_id: None,
            sc_sort_menu_open: false,
            sc_upload_menu_open: false,
            shared_file_menu_id: None,
            agent_config_target_id: None,
            agent_config_instructions: String::new(),
            agent_config_task: String::new(),
            agent_config_model_draft: String::new(),
            rename_file_target_id: None,
            rename_file_draft: String::new(),
            pending_destructive_action: None,
            viewer_file: None,
            viewer_siblings: Vec::new(),
            viewer_preview: None,
            viewer_zoom: 1.0,
            viewer_fit_mode: true,
            viewer_pan: (0.0, 0.0),
            viewer_rotation: 0,
            viewer_pdf_page: 0,
            viewer_pdf_thumbs: Vec::new(),
            viewer_cached_image: None,
            viewer_sheet_idx: 0,
            viewer_slide_idx: 0,
            viewer_search_query: String::new(),
            viewer_fullscreen: false,
            viewer_loading: false,
            viewer_error: None,
            viewer_media_playing: false,

            inbox_items: init_inbox_items,
            inbox_filter_unread: false,
            highlighted_message_id: None,
            overlay_anchor: gpui::point(px(200.0), px(200.0)),

            vision_override_participants: HashSet::new(),
            web_conversation_sessions: init_web_ses_map,
            local_memory_snapshots: HashMap::new(),
            local_active_slots: HashMap::new(),
            local_queued_slots: HashMap::new(),
            context_inspector_target: None,
            active_generation_ids: HashMap::new(),

            expanded_msg_details: HashSet::new(),
            expanded_ai_details: HashSet::new(),
            expanded_thinking_messages: HashSet::new(),
            expanded_tool_messages: HashSet::new(),
            workspace_menu_open: false,
            header_participants_open: false,
            palette_menu_open: false,
            ai_card_menu_participant_id: None,
            dismissed_overlays_on_down: None,
            workspace_btn_bounds: Bounds::default(),
            header_participants_bounds: Bounds::default(),
            palette_btn_bounds: Bounds::default(),
            saved_prompts: ui_prefs.saved_prompts.clone(),
            prompt_lib_category: "All".into(),
            prompt_lib_search: String::new(),
            prompt_lib_new_open: false,
            prompt_lib_new_title: String::new(),
            prompt_lib_new_category: "Custom".into(),
            prompt_lib_new_body: String::new(),
            selected_chat_list: None,
            custom_chat_lists: ui_prefs.custom_chat_lists.clone(),
            room_list_tags: ui_prefs.room_list_tags.clone(),
            archived_rooms: ui_prefs.archived_rooms.iter().cloned().collect(),
            new_chat_list_open: false,
            new_chat_list_name: String::new(),
            new_chat_list_color: 0x0ea5e9,
            docs_modal_search: String::new(),
            docs_modal_filter: "All".into(),
            history_modal_search: String::new(),
            reduced_motion: ui_prefs.reduced_motion || crate::theme::prefers_reduced_motion_default(),
        };
        // Runtime jobs are not resumed by loading history. Preserve partial content,
        // but never present a previous process's saved activity as a live generation.
        for message in app.messages.iter_mut().chain(app.channel_history.values_mut().flatten()) {
            if matches!(message.activity_state.as_deref(), Some("Queued" | "Thinking" | "Generating" | "Streaming" | "Running")) {
                message.activity_state = Some("Interrupted".into());
            }
        }
        app.process_due_scheduled_messages(true, cx);
        app.pending_attachments = app.room_attachment_drafts.remove(&app.active_room).unwrap_or_default();
        if let Some(draft) = app.room_drafts.get(&app.active_room).cloned() {
            app.input_text = draft.clone();
            app.composer_editor.update(cx, |ed, cx| ed.set_text(draft, cx));
        }
        app
    }

    pub fn persist_ui_prefs(&self) {
        let mut attachment_drafts = self.room_attachment_drafts.clone();
        attachment_drafts.insert(self.active_room.clone(), self.pending_attachments.clone());
        let prefs = crate::persistence::PersistedUiPrefs {
            attachment_drafts, reduced_motion: self.reduced_motion,
            spaces_collapsed: self.spaces_collapsed, dms_collapsed: self.dms_collapsed,
            personal_collapsed: self.personal_collapsed,
            people_collapsed: self.people_collapsed,
            roster_collapsed: self.roster_collapsed,
            shared_context_collapsed: self.shared_context_collapsed,
            shared_context_sort_mode: self.shared_context_sort_mode,
            appearance: self.appearance,
            theme_palette: self.theme_palette,
            accent: self.accent,
            room_drafts: self.room_drafts.clone(), density: self.density,
            saved_prompts: self.saved_prompts.clone(),
            custom_chat_lists: self.custom_chat_lists.clone(),
            room_list_tags: self.room_list_tags.clone(),
            archived_rooms: self.archived_rooms.iter().cloned().collect(),
            left_width: self.left_width as u32,
            right_width: self.right_width as u32,
            left_sidebar_open: self.left_sidebar_open,
            left_sidebar_rail: self.left_sidebar_rail,
            right_sidebar_open: self.right_sidebar_open,
            workspace_mode: self.workspace_mode,
            harness_workspaces: self.harness_workspaces.clone(),
            harness_workspace: self.harness_workspace.clone(),
            harness_model: self.harness_model.clone(),
        };
        crate::persistence::queue_ui_preferences(prefs);
    }
}

impl Render for GlobalChatApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if !self.navigation_editors_bound {
            self.bind_navigation_editors(window, cx);
            self.navigation_editors_bound = true;
        }
        crate::theme::apply_appearance(self.appearance, window.appearance());
        crate::theme::apply_theme_palette(self.theme_palette);
        crate::theme::apply_accent(self.accent);
        let vp = window.viewport_size();
        let vp_w: f32 = vp.width.into();
        let vp_h: f32 = vp.height.into();
        let compact_panels = false;
        let effective_left_w = if self.left_sidebar_rail {
            crate::theme::LEFT_SIDEBAR_RAIL_WIDTH
        } else {
            self.left_width
        };
        let is_harness = self.workspace_mode == WorkspaceMode::Harness;
        let (can_dock_left, can_dock_right) = crate::theme::can_dock_sidebars(
            vp_w,
            self.left_sidebar_open,
            effective_left_w,
            self.right_width,
        );
        self.left_dockable = can_dock_left;
        self.right_dockable = can_dock_right;
        self.visible_left = !is_harness && self.left_sidebar_open && can_dock_left;
        self.visible_right = !is_harness && self.right_sidebar_open && can_dock_right;
        if can_dock_left || is_harness {
            self.left_overlay_open = false;
        }
        if can_dock_right || is_harness {
            self.right_overlay_open = false;
        }

        let left_target_w = if self.visible_left { effective_left_w } else { 0.0 };
        let right_target_w = if self.visible_right { self.right_width } else { 0.0 };
        if matches!(self.resizing_panel, Some((true, _, _))) {
            self.left_width_anim.snap(left_target_w);
        } else {
            self.left_width_anim.set_target(left_target_w, self.reduced_motion);
        }
        if matches!(self.resizing_panel, Some((false, _, _))) {
            self.right_width_anim.snap(right_target_w);
        } else {
            self.right_width_anim.set_target(right_target_w, self.reduced_motion);
        }

        let drawer_left_target = if self.left_overlay_open && !can_dock_left {
            (vp_w - 40.0).clamp(220.0, self.left_width.max(256.0))
        } else {
            0.0
        };
        let drawer_right_target = if self.right_overlay_open && !can_dock_right && !is_harness {
            (vp_w - 40.0).clamp(240.0, self.right_width.max(300.0))
        } else {
            0.0
        };
        self.left_overlay_anim.set_target(drawer_left_target, self.reduced_motion);
        self.right_overlay_anim.set_target(drawer_right_target, self.reduced_motion);

        let anim_left = self.left_width_anim.step(crate::theme::SIDEBAR_SLIDE_MS, self.reduced_motion);
        let anim_right = self.right_width_anim.step(crate::theme::SIDEBAR_SLIDE_MS, self.reduced_motion);
        let anim_ov_left = self.left_overlay_anim.step(crate::theme::SIDEBAR_SLIDE_MS, self.reduced_motion);
        let anim_ov_right = self.right_overlay_anim.step(crate::theme::SIDEBAR_SLIDE_MS, self.reduced_motion);
        if anim_left || anim_right || anim_ov_left || anim_ov_right {
            window.request_animation_frame();
        }

        let cur_left_w = if is_harness { 0.0 } else { self.left_width_anim.value };
        let use_rail_left = self.left_sidebar_rail && cur_left_w <= crate::theme::LEFT_SIDEBAR_RAIL_WIDTH + 4.0;
        let left_inner_w = if use_rail_left {
            crate::theme::LEFT_SIDEBAR_RAIL_WIDTH
        } else {
            self.left_width
        };
        let left_offset_x = -(left_inner_w - cur_left_w).max(0.0);
        let left_opacity = 0.25 + 0.75 * (cur_left_w / left_inner_w.max(1.0)).clamp(0.0, 1.0);

        let cur_right_w = if is_harness { 0.0 } else { self.right_width_anim.value };
        let right_inner_w = self.right_width;
        let right_opacity = 0.25 + 0.75 * (cur_right_w / right_inner_w.max(1.0)).clamp(0.0, 1.0);
        let right_settled_open = self.visible_right && cur_right_w >= right_inner_w - 0.5;

        let ov_left_w = if is_harness { 0.0 } else { self.left_overlay_anim.value };
        let ov_right_w = if is_harness { 0.0 } else { self.right_overlay_anim.value };
        let ov_left_inner = (vp_w - 40.0).clamp(220.0, self.left_width.max(256.0));
        let ov_right_inner = (vp_w - 40.0).clamp(240.0, self.right_width.max(300.0));
        let has_drawer_overlay = ov_left_w >= 0.5 || ov_right_w >= 0.5;
        let drawer_backdrop_alpha = (ov_left_w / ov_left_inner.max(1.0))
            .max(ov_right_w / ov_right_inner.max(1.0))
            .clamp(0.0, 1.0);

        let modal_open = !is_harness
            && (self.active_modal != ActiveModal::None || self.post_login_choice_provider.is_some());

        div()
            .id("tandem-root")
            .font_family("Inter")
            .text_color(rgb(crate::theme::INK_PRIMARY()))
            .on_mouse_move(cx.listener(|this, event: &MouseMoveEvent, _, cx| {
                if let Some((left, start, width)) = this.resizing_panel {
                    if !event.dragging() { this.resizing_panel = None; this.persist_ui_prefs(); return; }
                    let delta = f32::from(event.position.x) - start;
                    if left { this.left_width = (width + delta).clamp(190., 340.); }
                    else { this.right_width = (width - delta).clamp(240., 420.); }
                    cx.notify();
                }
            }))
            .on_mouse_up(MouseButton::Left, cx.listener(|this, _, _, _| {
                this.dismissed_overlays_on_down = None;
                if this.resizing_panel.take().is_some() { this.persist_ui_prefs(); }
            }))
            .key_context(if is_harness { "tandem-harness" } else { "tandem-chat" })
            .capture_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                this.handle_capture_key_down(event, window, cx);
            }))
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, _, cx| {
                this.handle_key_down(event, cx);
            }))
            .flex()
            .flex_col()
            .size_full()
            .overflow_hidden()
            .bg(rgb(crate::theme::BG_CANVAS()))
            // Dedicated Top Chrome Row (no ancestor .track_focus so Windows WM_NCLBUTTONDOWN/Min/Max/Close work natively)
            .child(self.render_window_chrome_bar(window, compact_panels, vp_w, cx))
            // Main Three-Column Workspace Body (single owner of app focus handle while idle)
            .child(
                div()
                    .id("tandem-workspace-body")
                    .when(!modal_open && !self.command_open, |el| el.track_focus(&self.focus_handle))
                    .flex_1()
                    .min_h(px(0.0))
                    .w_full()
                    .flex()
                    .flex_row()
                    .overflow_hidden()
                    .when(cur_left_w >= 0.5, |panel| {
                        let p = panel.child(
                            div()
                                .w(px(cur_left_w))
                                .h_full()
                                .flex_shrink_0()
                                .overflow_hidden()
                                .opacity(left_opacity)
                                .child(
                                    div()
                                        .w(px(left_inner_w))
                                        .h_full()
                                        .ml(px(left_offset_x))
                                        .child(self.render_left_sidebar_view(compact_panels, use_rail_left, false, cx)),
                                ),
                        );
                        if self.visible_left && !self.left_sidebar_rail && cur_left_w >= left_inner_w - 1.0 {
                            p.child(self.render_panel_resizer(true, cx))
                        } else {
                            p
                        }
                    })
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(360.0))
                            .min_h(px(0.0))
                            .flex()
                            .flex_col()
                            .h_full()
                            .overflow_hidden()
                            .bg(rgb(crate::theme::BG_CANVAS()))
                            .when(is_harness, |center| center.child(self.render_harness_workspace(vp_w, cx)))
                            .when(!is_harness, |center| {
                                center
                                    .child(self.render_inline_search_bar(cx))
                                    .child(self.render_messages_stream(cx))
                                    .child(self.render_composer(cx))
                            }),
                    )
                    .when(cur_right_w >= 0.5, |body| {
                        let b = if right_settled_open {
                            body.child(self.render_panel_resizer(false, cx))
                        } else {
                            body
                        };
                        b.child(
                            div()
                                .w(px(cur_right_w))
                                .h_full()
                                .flex_shrink_0()
                                .overflow_hidden()
                                .opacity(right_opacity)
                                .child(
                                    div()
                                        .w(px(right_inner_w))
                                        .h_full()
                                        .child(self.render_right_sidebar_view(compact_panels, false, cx)),
                                ),
                        )
                    }),
            )
            .when(has_drawer_overlay && !modal_open, |root| {
                let left_ov_alpha = (ov_left_w / ov_left_inner.max(1.0)).clamp(0.0, 1.0);
                let right_ov_alpha = (ov_right_w / ov_right_inner.max(1.0)).clamp(0.0, 1.0);
                root.child(
                    div()
                        .id("sidebar-drawer-layer")
                        .absolute()
                        .inset_0()
                        .child(
                            div()
                                .id("sidebar-drawer-backdrop")
                                .absolute()
                                .top(px(crate::theme::HEADER_HEIGHT))
                                .bottom_0()
                                .left_0()
                                .right_0()
                                .occlude()
                                .bg(rgba(crate::theme::DRAWER_BACKDROP()))
                                .opacity(drawer_backdrop_alpha)
                                .on_mouse_down(MouseButton::Left, cx.listener(|this, _, _, cx| {
                                    this.left_overlay_open = false;
                                    this.right_overlay_open = false;
                                    cx.notify();
                                })),
                        )
                        .when(ov_left_w >= 0.5, |layer| {
                            layer.child(
                                div()
                                    .id("left-sidebar-overlay-drawer")
                                    .absolute()
                                    .top_0()
                                    .bottom_0()
                                    .left_0()
                                    .w(px(ov_left_w))
                                    .overflow_hidden()
                                    .opacity(0.25 + 0.75 * left_ov_alpha)
                                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                                    .child(
                                        div()
                                            .w(px(ov_left_inner))
                                            .h_full()
                                            .ml(px(-(ov_left_inner - ov_left_w).max(0.0)))
                                            .flex()
                                            .flex_col()
                                            .child(self.render_left_chrome_slot_view(compact_panels, false, true, cx))
                                            .child(self.render_left_sidebar_view(compact_panels, false, true, cx)),
                                    ),
                            )
                        })
                        .when(ov_right_w >= 0.5, |layer| {
                            layer.child(
                                div()
                                    .id("right-sidebar-overlay-drawer")
                                    .absolute()
                                    .top(px(crate::theme::HEADER_HEIGHT))
                                    .bottom_0()
                                    .right_0()
                                    .w(px(ov_right_w))
                                    .overflow_hidden()
                                    .opacity(0.25 + 0.75 * right_ov_alpha)
                                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                                    .child(
                                        div()
                                            .w(px(ov_right_inner))
                                            .h_full()
                                            .child(self.render_right_sidebar_view(compact_panels, true, cx)),
                                    ),
                            )
                        }),
                )
            })
            .when(modal_open, |root| {
                root.child(
                    div()
                        .id("modal-focus-scope")
                        .track_focus(&self.focus_handle)
                        .absolute()
                        .inset_0()
                        .when(self.active_modal == ActiveModal::ScheduleMessage, |parent| {
                            parent.child(self.render_schedule_modal(vp_w, vp_h, cx))
                        })
                        .when(
                            matches!(
                                self.active_modal,
                                ActiveModal::Invite | ActiveModal::Settings | ActiveModal::DirectMessagePicker
                            ),
                            |parent| parent.child(self.render_invite_modal(vp_w, vp_h, cx)),
                        )
                        .when(
                            matches!(
                                self.active_modal,
                                ActiveModal::CreateRoom
                                    | ActiveModal::EditRoomName
                                    | ActiveModal::EditRoomDescription
                                    | ActiveModal::ManageRoomMembers
                                    | ActiveModal::ManageAiTeammates
                                    | ActiveModal::ConfirmDisbandRoom
                                    | ActiveModal::Inbox
                                    | ActiveModal::ContextInspector
                                    | ActiveModal::PromptLibrary
                                    | ActiveModal::Documents
                                    | ActiveModal::History
                            ),
                            |parent| parent.child(self.render_room_management_modals(vp_w, vp_h, cx)),
                        )
                        .when(self.active_modal == ActiveModal::FileViewer, |parent| {
                            parent.child(self.render_file_viewer_modal(vp_w, vp_h, cx))
                        })
                        .when(self.post_login_choice_provider.is_some(), |parent| {
                            parent.child(self.render_post_login_modal(vp_w, vp_h, cx))
                        }),
                )
            })
            .child(self.render_floating_overlays(window, cx))
            .when(!is_harness && self.command_open, |root| root.child(self.render_command_palette(window, cx)))
    }
}
