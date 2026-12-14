use std::collections::HashMap;
use std::path::{Path, PathBuf};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use crate::conversation_memory::{ExchangeEntry, WebConversationRecord};
use crate::types::{
    AttachmentDeliveryRecord, ComposerAttachment, InboxItem, LocalToolCallRecord,
    LocalToolResultRecord, MessageReaction, PersistedProviderAuthRecord, ProviderAuthState,
    ResponseBlock, RetryableDispatchMeta, RoomMetadata, ScheduledMessageRecord, UiMessage,
    UiParticipant, UiSharedFile,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DmCandidate {
    pub participant: UiParticipant,
    pub last_interaction_ms: i64,
    pub last_room_title: String,
}

#[derive(Clone, Debug, Default)]
pub struct PersistedWorkspace {
    pub spaces: Vec<(String, Option<usize>)>,
    pub dms: Vec<(String, bool)>,
    pub room_ids: HashMap<String, String>,
    pub room_metadata: HashMap<String, RoomMetadata>,
    pub room_participants: HashMap<String, Vec<UiParticipant>>,
    pub channel_history: HashMap<String, Vec<UiMessage>>,
    pub room_shared_context: HashMap<String, Vec<UiSharedFile>>,
    pub inbox_items: Vec<InboxItem>,
    pub scheduled_messages: Vec<ScheduledMessageRecord>,
    pub local_models: Vec<crate::local_models::LocalModelProfile>,
    pub web_sessions: Vec<WebConversationRecord>,
    pub default_active_room: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct PersistedParticipantConfig {
    #[serde(default)]
    pub role_title: String,
    #[serde(default)]
    pub provider_model: String,
    #[serde(default)]
    pub is_online: bool,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct PersistedMessageMeta {
    #[serde(default)]
    pub parent_message_id: Option<String>,
    #[serde(default)]
    pub sender_display: String,
    #[serde(default)]
    pub badge: String,
    #[serde(default)]
    pub role_subtitle: String,
    #[serde(default)]
    pub timestamp: String,
    #[serde(default)]
    pub card_title: Option<String>,
    #[serde(default)]
    pub footer_note: Option<String>,
    #[serde(default)]
    pub items: Vec<(String, String)>,
    #[serde(default)]
    pub reply_to: Option<(String, String)>,
    #[serde(default)]
    pub blocks: Vec<ResponseBlock>,
    #[serde(default)]
    pub activity_state: Option<String>,
    #[serde(default)]
    pub attachments: Vec<ComposerAttachment>,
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

pub fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

pub fn is_self_participant(p: &UiParticipant) -> bool {
    let h = p.handle.to_lowercase();
    p.id == "user-primary"
        || p.id == "user-anurag"
        || p.id == "usr-current-operator"
        || h == "@user"
        || h == "@operator"
}

pub fn is_external_mcp_participant(p: &UiParticipant) -> bool {
    let upper = p.provider_model.trim().to_ascii_uppercase();
    upper == "MCP"
        || upper == "REMOTE"
        || upper.starts_with("MCP ·")
        || upper.starts_with("REMOTE ·")
}

pub fn clean_text_for_mention_parsing(text: &str) -> String {
    let mut stripped_lines = Vec::new();
    let mut in_fence = false;
    for line in text.lines() {
        let trimmed = line.trim_start();
        if trimmed.starts_with("```") {
            in_fence = !in_fence;
            stripped_lines.push(" ");
            continue;
        }
        if in_fence || trimmed.starts_with('>') {
            stripped_lines.push(" ");
            continue;
        }
        stripped_lines.push(line);
    }
    let joined = stripped_lines.join("\n");
    let mut out = String::with_capacity(joined.len());
    let mut in_code = false;
    for ch in joined.chars() {
        if ch == '`' {
            in_code = !in_code;
            out.push(' ');
        } else if !in_code {
            out.push(ch);
        }
    }
    out
}

pub fn contains_mention_token(lower_clean: &str, token: &str) -> bool {
    let bare = token.trim().trim_start_matches('@').to_lowercase();
    if bare.is_empty() {
        return false;
    }
    let needle = format!("@{bare}");
    let mut start = 0;
    while let Some(rel) = lower_clean[start..].find(&needle) {
        let pos = start + rel;
        let before_ok = pos == 0
            || lower_clean[..pos]
                .chars()
                .next_back()
                .map(|c| !c.is_ascii_alphanumeric() && c != '_' && c != '.')
                .unwrap_or(true);
        let end = pos + needle.len();
        let after_ok = end == lower_clean.len()
            || lower_clean[end..]
                .chars()
                .next()
                .map(|c| !c.is_ascii_alphanumeric() && c != '_' && c != '-')
                .unwrap_or(true);
        if before_ok && after_ok {
            return true;
        }
        start = pos + 1;
    }
    false
}

pub fn default_operator_participant() -> UiParticipant {
    UiParticipant {
        id: "usr-current-operator".into(),
        display_name: "Operator".into(),
        handle: "@operator".into(),
        principal_type: "HUMAN".into(),
        role_title: "Operator / Founder (You)".into(),
        provider_model: "Active (You)".into(),
        is_online: true,
    }
}

pub fn message_targets_participant(content: &str, p: &UiParticipant) -> bool {
    let lower = clean_text_for_mention_parsing(content).to_lowercase();
    if contains_mention_token(&lower, "everyone") || contains_mention_token(&lower, "all") {
        return true;
    }
    let handle_clean = p.handle.trim_start_matches('@').to_lowercase();
    let name_lower = p.display_name.to_lowercase();
    let first_word = name_lower.split_whitespace().next().unwrap_or("");
    let prov_lower = p.provider_model.to_lowercase();

    if (!handle_clean.is_empty() && contains_mention_token(&lower, &handle_clean))
        || (!name_lower.is_empty() && contains_mention_token(&lower, &name_lower))
    {
        return true;
    }
    if is_external_mcp_participant(p) {
        return false;
    }
    (!first_word.is_empty() && contains_mention_token(&lower, first_word))
        || (contains_mention_token(&lower, "grok") && (name_lower.contains("grok") || prov_lower.contains("grok")))
        || (contains_mention_token(&lower, "claude") && (name_lower.contains("claude") || prov_lower.contains("claude") || name_lower == "atlas"))
        || (contains_mention_token(&lower, "gemini") && (name_lower.contains("gemini") || prov_lower.contains("gemini") || name_lower == "orbit"))
        || ((contains_mention_token(&lower, "gpt") || contains_mention_token(&lower, "chatgpt")) && (name_lower.contains("gpt") || prov_lower.contains("gpt") || name_lower == "nova"))
        || (contains_mention_token(&lower, "deepseek") && (name_lower.contains("deepseek") || prov_lower.contains("deepseek")))
        || (contains_mention_token(&lower, "kimi") && (name_lower.contains("kimi") || prov_lower.contains("kimi")))
        || ((contains_mention_token(&lower, "zai") || contains_mention_token(&lower, "glm")) && (name_lower.contains("zai") || prov_lower.contains("zai")))
        || (contains_mention_token(&lower, "mistral") && (name_lower.contains("mistral") || prov_lower.contains("mistral")))
        || (contains_mention_token(&lower, "qwen") && (name_lower.contains("qwen") || prov_lower.contains("qwen")))
        || (contains_mention_token(&lower, "perplexity") && (name_lower.contains("perplexity") || prov_lower.contains("perplexity")))
        || (contains_mention_token(&lower, "genspark") && (name_lower.contains("genspark") || prov_lower.contains("genspark")))
        || ((contains_mention_token(&lower, "meta") || contains_mention_token(&lower, "llama")) && (name_lower.contains("meta") || prov_lower.contains("meta")))
        || ((contains_mention_token(&lower, "sovereign") || contains_mention_token(&lower, "gpu") || contains_mention_token(&lower, "rtx"))
            && (name_lower.contains("sovereign") || prov_lower.contains("sovereign") || prov_lower.contains("rtx")))
}

#[derive(Clone, Debug)]
pub struct LocalDb {
    db_path: PathBuf,
}

impl LocalDb {
    pub fn resolve_db_path() -> PathBuf {
        if let Ok(custom) = std::env::var("GLOBAL_CHAT_DB_PATH") {
            let p = PathBuf::from(custom);
            if let Some(parent) = p.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            return p;
        }
        let candidates = [
            PathBuf::from("backend/data/db/chat.db"),
            PathBuf::from("../backend/data/db/chat.db"),
            PathBuf::from(r"c:\Users\Anurag\Desktop\ai\Global chat\backend\data\db\chat.db"),
        ];
        for cand in &candidates {
            if cand.exists() {
                return cand.clone();
            }
        }
        let fallback = PathBuf::from(".app_data/chat.db");
        if let Some(parent) = fallback.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        fallback
    }

    pub fn open(path: &Path) -> anyhow::Result<Self> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let db = Self {
            db_path: path.to_path_buf(),
        };
        let conn = db.connect()?;
        Self::init_schema(&conn)?;
        db.seed_defaults_if_needed(&conn)?;
        Ok(db)
    }

    fn connect(&self) -> anyhow::Result<Connection> {
        let conn = Connection::open(&self.db_path)?;
        conn.execute_batch(
            "PRAGMA foreign_keys = ON;
             PRAGMA journal_mode = WAL;
             PRAGMA synchronous = NORMAL;
             PRAGMA busy_timeout = 5000;",
        )?;
        Ok(conn)
    }

    fn init_schema(conn: &Connection) -> anyhow::Result<()> {
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS participants (
                id                  TEXT    PRIMARY KEY,
                principal_type      TEXT    NOT NULL CHECK (principal_type IN ('HUMAN', 'PRIMARY_AI', 'EXTERNAL_AGENT', 'SYSTEM')),
                display_name        TEXT    NOT NULL,
                handle              TEXT    NOT NULL UNIQUE,
                provider_kind       TEXT    NOT NULL DEFAULT 'LOCAL',
                model_identifier    TEXT,
                tool_allowlist_json TEXT    NOT NULL DEFAULT '[]' CHECK (json_valid(tool_allowlist_json)),
                config_json         TEXT    NOT NULL DEFAULT '{}' CHECK (json_valid(config_json)),
                is_active           INTEGER NOT NULL DEFAULT 1 CHECK (is_active IN (0, 1)),
                created_at_ms       INTEGER NOT NULL,
                updated_at_ms       INTEGER NOT NULL
            ) STRICT;

            CREATE TABLE IF NOT EXISTS rooms (
                id                          TEXT    PRIMARY KEY,
                title                       TEXT    NOT NULL,
                room_kind                   TEXT    NOT NULL DEFAULT 'MULTI_AGENT' CHECK (room_kind IN ('DIRECT', 'MULTI_AGENT', 'GLOBAL_CHANNEL')),
                max_consecutive_agent_hops  INTEGER NOT NULL DEFAULT 8  CHECK (max_consecutive_agent_hops BETWEEN 1 AND 100),
                max_tool_calls_per_turn     INTEGER NOT NULL DEFAULT 12 CHECK (max_tool_calls_per_turn BETWEEN 0 AND 200),
                is_archived                 INTEGER NOT NULL DEFAULT 0  CHECK (is_archived IN (0, 1)),
                metadata_json               TEXT    NOT NULL DEFAULT '{}' CHECK (json_valid(metadata_json)),
                created_at_ms               INTEGER NOT NULL,
                updated_at_ms               INTEGER NOT NULL
            ) STRICT;

            CREATE TABLE IF NOT EXISTS room_participants (
                room_id          TEXT    NOT NULL REFERENCES rooms(id) ON DELETE CASCADE,
                participant_id   TEXT    NOT NULL REFERENCES participants(id) ON DELETE RESTRICT,
                room_role        TEXT    NOT NULL DEFAULT 'MEMBER' CHECK (room_role IN ('OWNER', 'MODERATOR', 'MEMBER', 'OBSERVER')),
                can_invoke_tools INTEGER NOT NULL DEFAULT 1 CHECK (can_invoke_tools IN (0, 1)),
                joined_at_ms     INTEGER NOT NULL,
                PRIMARY KEY (room_id, participant_id)
            ) STRICT;

            CREATE TABLE IF NOT EXISTS messages (
                id                  TEXT    PRIMARY KEY,
                room_id             TEXT    NOT NULL REFERENCES rooms(id) ON DELETE CASCADE,
                room_seq            INTEGER NOT NULL,
                sender_id           TEXT    NOT NULL REFERENCES participants(id) ON DELETE RESTRICT,
                sender_type         TEXT    NOT NULL CHECK (sender_type IN ('HUMAN', 'PRIMARY_AI', 'EXTERNAL_AGENT', 'SYSTEM')),
                parent_message_id   TEXT    REFERENCES messages(id) ON DELETE SET NULL,
                message_kind        TEXT    NOT NULL DEFAULT 'TEXT' CHECK (message_kind IN ('TEXT', 'TOOL_BUNDLE', 'MEDIA', 'SYSTEM_EVENT')),
                status              TEXT    NOT NULL DEFAULT 'STREAMING' CHECK (status IN ('STREAMING', 'COMPLETED', 'INTERRUPTED', 'FAILED')),
                content_text        TEXT    NOT NULL DEFAULT '',
                metadata_json       TEXT    NOT NULL DEFAULT '{}' CHECK (json_valid(metadata_json)),
                trace_id            TEXT    NOT NULL,
                created_at_ms       INTEGER NOT NULL,
                updated_at_ms       INTEGER NOT NULL,
                UNIQUE (room_id, room_seq)
            ) STRICT;

            CREATE TABLE IF NOT EXISTS message_reactions (
                message_id      TEXT    NOT NULL REFERENCES messages(id) ON DELETE CASCADE,
                participant_id  TEXT    NOT NULL REFERENCES participants(id) ON DELETE CASCADE,
                emoji           TEXT    NOT NULL,
                created_at_ms   INTEGER NOT NULL,
                PRIMARY KEY (message_id, participant_id, emoji)
            ) STRICT;

            CREATE TABLE IF NOT EXISTS scheduled_messages (
                id                  TEXT    PRIMARY KEY,
                room_id             TEXT    NOT NULL REFERENCES rooms(id) ON DELETE CASCADE,
                room_title          TEXT    NOT NULL,
                sender_id           TEXT    NOT NULL REFERENCES participants(id) ON DELETE RESTRICT,
                content_text        TEXT    NOT NULL DEFAULT '',
                everyone_selected   INTEGER NOT NULL DEFAULT 0 CHECK (everyone_selected IN (0, 1)),
                recipient_ids_json  TEXT    NOT NULL DEFAULT '[]' CHECK (json_valid(recipient_ids_json)),
                attachments_json    TEXT    NOT NULL DEFAULT '[]' CHECK (json_valid(attachments_json)),
                scheduled_at_ms     INTEGER NOT NULL,
                timezone_label      TEXT    NOT NULL DEFAULT 'Local',
                status              TEXT    NOT NULL DEFAULT 'PENDING' CHECK (status IN ('PENDING', 'SENDING', 'SENT', 'FAILED', 'CANCELLED')),
                delivered_delayed   INTEGER NOT NULL DEFAULT 0 CHECK (delivered_delayed IN (0, 1)),
                error_message       TEXT,
                created_at_ms       INTEGER NOT NULL,
                sent_at_ms          INTEGER
            ) STRICT;

            CREATE TABLE IF NOT EXISTS shared_context_items (
                id              TEXT    NOT NULL,
                room_id         TEXT    NOT NULL REFERENCES rooms(id) ON DELETE CASCADE,
                message_id      TEXT    NOT NULL DEFAULT '',
                room_kind       TEXT    NOT NULL DEFAULT 'MULTI_AGENT' CHECK (room_kind IN ('DIRECT', 'MULTI_AGENT', 'GLOBAL_CHANNEL')),
                sender_id       TEXT    NOT NULL DEFAULT '',
                sender_name     TEXT    NOT NULL DEFAULT '',
                filename        TEXT    NOT NULL,
                mime_type       TEXT    NOT NULL,
                media_kind      TEXT    NOT NULL,
                byte_size       INTEGER NOT NULL,
                local_path      TEXT    NOT NULL,
                is_pinned       INTEGER NOT NULL DEFAULT 0 CHECK (is_pinned IN (0, 1)),
                is_removed      INTEGER NOT NULL DEFAULT 0 CHECK (is_removed IN (0, 1)),
                created_at_ms   INTEGER NOT NULL,
                PRIMARY KEY (room_id, id)
            ) STRICT;

            CREATE INDEX IF NOT EXISTS idx_shared_context_room
                ON shared_context_items(room_id, room_kind, is_removed, created_at_ms DESC);

            CREATE TABLE IF NOT EXISTS inbox_items (
                id              TEXT    PRIMARY KEY,
                category        TEXT    NOT NULL CHECK (category IN ('DM', 'MENTION', 'AI_RESPONSE', 'ROOM_MESSAGE', 'INVITE')),
                room_id         TEXT    NOT NULL,
                room_title      TEXT    NOT NULL,
                message_id      TEXT    NOT NULL DEFAULT '',
                sender_id       TEXT    NOT NULL DEFAULT '',
                sender_name     TEXT    NOT NULL,
                title           TEXT    NOT NULL,
                preview         TEXT    NOT NULL,
                is_read         INTEGER NOT NULL DEFAULT 0 CHECK (is_read IN (0, 1)),
                is_dismissed    INTEGER NOT NULL DEFAULT 0 CHECK (is_dismissed IN (0, 1)),
                created_at_ms   INTEGER NOT NULL
            ) STRICT;

            CREATE TABLE IF NOT EXISTS local_model_endpoints (
                id              TEXT    PRIMARY KEY,
                profile_json    TEXT    NOT NULL CHECK (json_valid(profile_json)),
                updated_at_ms   INTEGER NOT NULL
            ) STRICT;

            CREATE TABLE IF NOT EXISTS managed_attachments (
                id                       TEXT    PRIMARY KEY,
                room_id                  TEXT    NOT NULL,
                message_id               TEXT    NOT NULL DEFAULT '',
                sha256_hash              TEXT    NOT NULL,
                original_filename        TEXT    NOT NULL,
                mime_type                TEXT    NOT NULL,
                ext                      TEXT    NOT NULL,
                category                 TEXT    NOT NULL,
                byte_size                INTEGER NOT NULL,
                storage_path             TEXT    NOT NULL,
                upload_state             TEXT    NOT NULL DEFAULT 'Staged',
                processing_state         TEXT    NOT NULL DEFAULT 'Ready',
                intended_recipients_json TEXT    NOT NULL DEFAULT '[]' CHECK (json_valid(intended_recipients_json)),
                created_at_ms            INTEGER NOT NULL,
                updated_at_ms            INTEGER NOT NULL
            ) STRICT;

            CREATE TABLE IF NOT EXISTS attachment_deliveries (
                message_id      TEXT    NOT NULL,
                attachment_id   TEXT    NOT NULL,
                recipient_id    TEXT    NOT NULL,
                recipient_name  TEXT    NOT NULL DEFAULT '',
                mode            TEXT    NOT NULL,
                state           TEXT    NOT NULL,
                detail          TEXT    NOT NULL DEFAULT '',
                updated_at_ms   INTEGER NOT NULL,
                PRIMARY KEY (message_id, attachment_id, recipient_id)
            ) STRICT;

            CREATE TABLE IF NOT EXISTS web_conversation_sessions (
                session_key              TEXT    PRIMARY KEY,
                room_id                  TEXT    NOT NULL,
                participant_id           TEXT    NOT NULL,
                provider                 TEXT    NOT NULL,
                provider_thread_url      TEXT    NOT NULL DEFAULT '',
                cdp_target_id            TEXT    NOT NULL DEFAULT '',
                active_epoch             INTEGER NOT NULL DEFAULT 1,
                turn_count               INTEGER NOT NULL DEFAULT 0,
                estimated_tokens         INTEGER NOT NULL DEFAULT 0,
                rollover_threshold_tokens INTEGER NOT NULL DEFAULT 28000,
                last_summary_text        TEXT    NOT NULL DEFAULT '',
                rolled_over_from_url     TEXT    NOT NULL DEFAULT '',
                status                   TEXT    NOT NULL DEFAULT 'Ready',
                updated_at_ms            INTEGER NOT NULL
            ) STRICT;

            CREATE TABLE IF NOT EXISTS local_conversation_exchanges (
                seq               INTEGER PRIMARY KEY AUTOINCREMENT,
                room_id           TEXT    NOT NULL,
                participant_id    TEXT    NOT NULL,
                user_msg_id       TEXT    NOT NULL,
                assistant_msg_id  TEXT    NOT NULL DEFAULT '',
                user_text         TEXT    NOT NULL,
                assistant_text    TEXT    NOT NULL DEFAULT '',
                attachments_note  TEXT    NOT NULL DEFAULT '',
                status            TEXT    NOT NULL DEFAULT 'COMPLETED',
                created_at_ms     INTEGER NOT NULL
            ) STRICT;

            CREATE INDEX IF NOT EXISTS idx_local_exchanges_room_agent
                ON local_conversation_exchanges(room_id, participant_id, status, seq ASC);

            CREATE TABLE IF NOT EXISTS provider_auth_records (
                provider_id              TEXT    PRIMARY KEY,
                browser_profile_id       TEXT    NOT NULL,
                auth_status              TEXT    NOT NULL,
                last_verified_at_ms      INTEGER,
                verification_method      TEXT    NOT NULL DEFAULT '',
                verification_attempt_id  TEXT,
                session_validity_info    TEXT    NOT NULL DEFAULT '',
                last_verification_result TEXT    NOT NULL DEFAULT '',
                updated_at_ms            INTEGER NOT NULL
            ) STRICT;",
        )?;

        // Additive backwards-compatible migration for separated thinking / tool / metadata columns
        let mut has_thinking_col = false;
        let mut has_gen_status_col = false;
        let mut has_tools_col = false;
        let mut has_meta_col = false;
        if let Ok(mut stmt) = conn.prepare("PRAGMA table_info(local_conversation_exchanges)") {
            if let Ok(rows) = stmt.query_map([], |r| r.get::<_, String>(1)) {
                for name in rows.flatten() {
                    match name.as_str() {
                        "thinking_content" => has_thinking_col = true,
                        "generation_status" => has_gen_status_col = true,
                        "tool_calls_json" => has_tools_col = true,
                        "provider_metadata_json" => has_meta_col = true,
                        _ => {}
                    }
                }
            }
        }
        if !has_thinking_col {
            conn.execute("ALTER TABLE local_conversation_exchanges ADD COLUMN thinking_content TEXT NOT NULL DEFAULT ''", [])?;
        }
        if !has_gen_status_col {
            conn.execute("ALTER TABLE local_conversation_exchanges ADD COLUMN generation_status TEXT NOT NULL DEFAULT 'completed'", [])?;
        }
        if !has_tools_col {
            conn.execute("ALTER TABLE local_conversation_exchanges ADD COLUMN tool_calls_json TEXT NOT NULL DEFAULT '[]'", [])?;
        }
        if !has_meta_col {
            conn.execute("ALTER TABLE local_conversation_exchanges ADD COLUMN provider_metadata_json TEXT NOT NULL DEFAULT ''", [])?;
        }
        // Repair built-in Web agents whose active catalog row (id LIKE 'agent-%', '...(Web)') was
        // previously misclassified as provider_kind='MCP' by id-prefix matching.
        let repair_ts = now_ms();
        conn.execute(
            "UPDATE participants
             SET provider_kind = CASE
                 WHEN LOWER(COALESCE(model_identifier,'')) LIKE '%grok%' OR LOWER(display_name) LIKE '%grok%' THEN 'GROK'
                 WHEN LOWER(COALESCE(model_identifier,'')) LIKE '%claude%' THEN 'CLAUDE'
                 WHEN LOWER(COALESCE(model_identifier,'')) LIKE '%gemini%' THEN 'GEMINI'
                 WHEN LOWER(COALESCE(model_identifier,'')) LIKE '%gpt%' OR LOWER(COALESCE(model_identifier,'')) LIKE '%chatgpt%' THEN 'OPENAI'
                 ELSE 'WEB'
             END,
             updated_at_ms = ?1
             WHERE is_active = 1
               AND provider_kind = 'MCP'
               AND id LIKE 'agent-%'
               AND LOWER(COALESCE(model_identifier,'')) LIKE '%(web)%'",
            params![repair_ts],
        )?;
        Ok(())
    }

    fn seed_defaults_if_needed(&self, conn: &Connection) -> anyhow::Result<()> {
        let ts = now_ms();
        conn.execute(
            "INSERT OR IGNORE INTO participants
             (id, principal_type, display_name, handle, provider_kind, model_identifier, config_json, is_active, created_at_ms, updated_at_ms)
             VALUES ('system', 'SYSTEM', 'System', '@system', 'LOCAL', NULL, '{}', 1, ?1, ?1)",
            params![ts],
        )?;

        let has_operator: bool = conn
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM participants WHERE id IN ('user-primary', 'user-anurag', 'usr-current-operator') OR LOWER(handle) IN ('@user', '@operator'))",
                [],
                |r| r.get(0),
            )
            .unwrap_or(false);

        if !has_operator {
            conn.execute(
                "INSERT OR IGNORE INTO participants
                 (id, principal_type, display_name, handle, provider_kind, model_identifier, config_json, is_active, created_at_ms, updated_at_ms)
                 VALUES ('usr-current-operator', 'HUMAN', 'Operator', '@operator', 'LOCAL', NULL, ?1, 1, ?2, ?2)",
                params![
                    serde_json::to_string(&PersistedParticipantConfig {
                        role_title: "Operator / Founder (You)".into(),
                        provider_model: "Active (You)".into(),
                        is_online: true,
                    })?,
                    ts
                ],
            )?;
        }

        let room_count: i64 = conn
            .query_row("SELECT COUNT(*) FROM rooms WHERE is_archived = 0", [], |r| r.get(0))
            .unwrap_or(0);
        if room_count == 0 {
            let op_id = self.resolve_operator_id(conn);
            let default_meta = serde_json::to_string(&RoomMetadata {
                avatar_path: None,
                description: "A few good minds. One shared context.".into(),
                owner_id: op_id.clone(),
                is_muted: false,
                is_pinned: false,
                created_at_ms: ts,
                ..Default::default()
            })?;
            conn.execute(
                "INSERT OR IGNORE INTO rooms (id, title, room_kind, metadata_json, created_at_ms, updated_at_ms)
                 VALUES ('room-global-control', 'Launch room', 'MULTI_AGENT', ?1, ?2, ?2)",
                params![default_meta, ts],
            )?;
            conn.execute(
                "INSERT OR IGNORE INTO room_participants (room_id, participant_id, room_role, can_invoke_tools, joined_at_ms)
                 VALUES ('room-global-control', ?1, 'OWNER', 1, ?2)",
                params![op_id, ts],
            )?;
        }
        Ok(())
    }

    fn resolve_operator_id(&self, conn: &Connection) -> String {
        conn.query_row(
            "SELECT id FROM participants
             WHERE id IN ('user-primary', 'user-anurag', 'usr-current-operator')
                OR LOWER(handle) IN ('@user', '@operator')
             ORDER BY CASE
                 WHEN id = 'user-primary' OR LOWER(handle) = '@user' THEN 0
                 WHEN id = 'user-anurag' THEN 1
                 WHEN id = 'usr-current-operator' OR LOWER(handle) = '@operator' THEN 2
                 ELSE 3
             END
             LIMIT 1",
            [],
            |r| r.get::<_, String>(0),
        )
        .unwrap_or_else(|_| "usr-current-operator".into())
    }

    fn normalize_principal_type(pt: &str) -> &'static str {
        match pt {
            "HUMAN" => "HUMAN",
            "PRIMARY_AI" => "PRIMARY_AI",
            "SYSTEM" => "SYSTEM",
            _ => "EXTERNAL_AGENT",
        }
    }

    fn derive_provider_kind(p: &UiParticipant) -> String {
        let pm = p.provider_model.to_lowercase();
        let dn = p.display_name.to_lowercase();
        if is_external_mcp_participant(p) {
            "MCP".into()
        } else if p.principal_type == "HUMAN" {
            "LOCAL".into()
        } else if pm.contains("lm studio")
            || pm.contains("lmstudio")
            || pm.contains("ollama")
            || pm.contains("vllm")
            || pm.contains("localai")
            || pm.contains("llama.cpp")
            || pm.starts_with("local:")
            || pm.contains("rtx")
            || pm.contains("local")
            || dn.contains("sovereign")
            || dn.contains("lm studio")
            || dn.contains("lmstudio")
        {
            "LOCAL".into()
        } else if pm.contains("grok") || dn.contains("grok") {
            "GROK".into()
        } else if pm.contains("gemini") || dn.contains("gemini") {
            "GEMINI".into()
        } else if pm.contains("claude") || dn.contains("claude") {
            "CLAUDE".into()
        } else if pm.contains("gpt") || pm.contains("chatgpt") || dn.contains("chatgpt") {
            "OPENAI".into()
        } else {
            "WEB".into()
        }
    }

    /// Upserts a canonical participant row (deduplicating on ID or handle so adding across multiple rooms reuses the exact same identity).
    pub fn upsert_participant(&self, p: &UiParticipant) -> anyhow::Result<UiParticipant> {
        let conn = self.connect()?;
        self.upsert_participant_conn(&conn, p)
    }

    fn upsert_participant_conn(&self, conn: &Connection, p: &UiParticipant) -> anyhow::Result<UiParticipant> {
        let ts = now_ms();
        let norm_pt = Self::normalize_principal_type(&p.principal_type);
        let handle = if p.handle.trim().is_empty() {
            format!("@{}", p.display_name.to_lowercase().replace(' ', "-"))
        } else if p.handle.starts_with('@') {
            p.handle.clone()
        } else {
            format!("@{}", p.handle)
        };

        // Check existing canonical row by id, handle, or operator identity
        let existing_id: Option<String> = if is_self_participant(p) {
            Some(self.resolve_operator_id(conn))
        } else {
            conn.query_row(
                "SELECT id FROM participants WHERE id = ?1 OR LOWER(handle) = LOWER(?2) LIMIT 1",
                params![p.id, handle],
                |r| r.get(0),
            )
            .optional()?
        };

        let canonical_id = existing_id.unwrap_or_else(|| {
            if p.id.trim().is_empty() {
                format!("part-{}", crate::time::uuid_simple())
            } else {
                p.id.clone()
            }
        });

        let cfg = serde_json::to_string(&PersistedParticipantConfig {
            role_title: p.role_title.clone(),
            provider_model: p.provider_model.clone(),
            is_online: p.is_online,
        })?;
        let prov_kind = Self::derive_provider_kind(p);
        let model_id = if p.provider_model.trim().is_empty() {
            None
        } else {
            Some(p.provider_model.clone())
        };

        let exists_by_id: bool = conn
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM participants WHERE id = ?1)",
                params![canonical_id],
                |r| r.get(0),
            )
            .unwrap_or(false);

        if exists_by_id {
            conn.execute(
                "UPDATE participants
                 SET principal_type = CASE WHEN provider_kind IN ('MCP','REMOTE') THEN principal_type ELSE ?2 END,
                     display_name = ?3,
                     provider_kind = CASE WHEN provider_kind IN ('MCP','REMOTE') THEN provider_kind ELSE ?4 END,
                     model_identifier = COALESCE(?5, model_identifier),
                     config_json = ?6,
                     is_active = CASE WHEN provider_kind IN ('MCP','REMOTE') THEN is_active ELSE 1 END,
                     updated_at_ms = ?7
                 WHERE id = ?1",
                params![canonical_id, norm_pt, p.display_name, prov_kind, model_id, cfg, ts],
            )?;
        } else {
            conn.execute(
                "INSERT INTO participants
                 (id, principal_type, display_name, handle, provider_kind, model_identifier, config_json, is_active, created_at_ms, updated_at_ms)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 1, ?8, ?8)",
                params![canonical_id, norm_pt, p.display_name, handle, prov_kind, model_id, cfg, ts],
            )?;
        }

        let mut out = p.clone();
        out.id = canonical_id;
        out.handle = handle;
        Ok(out)
    }

    pub fn ensure_room(&self, room_id: Option<&str>, title: &str, room_kind: &str) -> anyhow::Result<String> {
        let conn = self.connect()?;
        self.ensure_room_conn(&conn, room_id, title, room_kind)
    }

    fn ensure_room_conn(&self, conn: &Connection, room_id: Option<&str>, title: &str, room_kind: &str) -> anyhow::Result<String> {
        let ts = now_ms();
        let existing: Option<String> = if let Some(id) = room_id {
            conn.query_row("SELECT id FROM rooms WHERE id = ?1", params![id], |r| r.get(0))
                .optional()?
        } else {
            conn.query_row(
                "SELECT id FROM rooms WHERE LOWER(title) = LOWER(?1) AND room_kind = ?2 AND is_archived = 0 LIMIT 1",
                params![title, room_kind],
                |r| r.get(0),
            )
            .optional()?
        };

        if let Some(id) = existing {
            conn.execute("UPDATE rooms SET updated_at_ms = ?2 WHERE id = ?1", params![id, ts])?;
            return Ok(id);
        }

        let new_id = room_id
            .filter(|s| !s.trim().is_empty())
            .map(ToString::to_string)
            .unwrap_or_else(|| {
                let prefix = if room_kind == "DIRECT" { "dm" } else { "room" };
                format!("{}-{}", prefix, crate::time::uuid_simple())
            });

        let op_id = self.resolve_operator_id(conn);
        let meta_json = serde_json::to_string(&RoomMetadata {
            avatar_path: None,
            description: if room_kind == "DIRECT" {
                "Direct encrypted conversation.".into()
            } else {
                "Shared collaboration room.".into()
            },
            owner_id: op_id.clone(),
            is_muted: false,
            is_pinned: false,
            created_at_ms: ts,
            ..Default::default()
        })?;
        conn.execute(
            "INSERT INTO rooms (id, title, room_kind, metadata_json, created_at_ms, updated_at_ms)
             VALUES (?1, ?2, ?3, ?4, ?5, ?5)",
            params![new_id, title, room_kind, meta_json, ts],
        )?;

        // Automatically ensure the Operator belongs to any created room
        conn.execute(
            "INSERT OR IGNORE INTO room_participants (room_id, participant_id, room_role, can_invoke_tools, joined_at_ms)
             VALUES (?1, ?2, 'OWNER', 1, ?3)",
            params![new_id, op_id, ts],
        )?;

        Ok(new_id)
    }

    pub fn add_participant_to_room(&self, room_id: &str, room_title: &str, room_kind: &str, p: &UiParticipant) -> anyhow::Result<(String, UiParticipant)> {
        let conn = self.connect()?;
        let rid = self.ensure_room_conn(&conn, if room_id.is_empty() { None } else { Some(room_id) }, room_title, room_kind)?;
        let canonical = self.upsert_participant_conn(&conn, p)?;
        let ts = now_ms();
        conn.execute(
            "INSERT OR IGNORE INTO room_participants (room_id, participant_id, room_role, can_invoke_tools, joined_at_ms)
             VALUES (?1, ?2, 'MEMBER', ?3, ?4)",
            params![rid, canonical.id, !is_external_mcp_participant(&canonical), ts],
        )?;
        Ok((rid, canonical))
    }

    pub fn remove_participant_from_room(&self, room_id: &str, participant: &UiParticipant) -> anyhow::Result<()> {
        let conn = self.connect()?;
        let target_id: Option<String> = conn
            .query_row(
                "SELECT id FROM participants WHERE id = ?1 OR LOWER(handle) = LOWER(?2) LIMIT 1",
                params![participant.id, participant.handle],
                |r| r.get(0),
            )
            .optional()?;
        if let Some(pid) = target_id {
            conn.execute(
                "DELETE FROM room_participants WHERE room_id = ?1 AND participant_id = ?2",
                params![room_id, pid],
            )?;
        }
        Ok(())
    }

    pub fn upsert_message(&self, room_id: &str, room_title: &str, room_kind: &str, msg: &UiMessage, sender_participant: Option<&UiParticipant>) -> anyhow::Result<()> {
        let mut connection = self.connect()?;
        let conn = connection.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        let rid = self.ensure_room_conn(&conn, if room_id.is_empty() { None } else { Some(room_id) }, room_title, room_kind)?;
        let ts = now_ms();

        let sender_id = if msg.sender_type == "SYSTEM" {
            "system".to_string()
        } else if let Some(sp) = sender_participant {
            self.upsert_participant_conn(&conn, sp)?.id
        } else if msg.sender_type == "HUMAN" && msg.sender == "Operator" {
            self.resolve_operator_id(&conn)
        } else {
            let found: Option<String> = conn
                .query_row(
                    "SELECT id FROM participants WHERE LOWER(display_name) = LOWER(?1) OR LOWER(id) = LOWER(?1) LIMIT 1",
                    params![msg.sender],
                    |r| r.get(0),
                )
                .optional()?;
            if let Some(fid) = found {
                fid
            } else {
                let synth = UiParticipant {
                    id: format!("part-{}", crate::time::uuid_simple()),
                    display_name: msg.sender.clone(),
                    handle: format!("@{}", msg.sender.to_lowercase().replace(' ', "_")),
                    principal_type: msg.sender_type.clone(),
                    role_title: msg.role_subtitle.clone(),
                    provider_model: msg.badge.clone(),
                    is_online: true,
                };
                self.upsert_participant_conn(&conn, &synth)?.id
            }
        };

        let meta = serde_json::to_string(&PersistedMessageMeta {
            parent_message_id: msg.parent_message_id.clone(),
            sender_display: msg.sender.clone(),
            badge: msg.badge.clone(),
            role_subtitle: msg.role_subtitle.clone(),
            timestamp: msg.timestamp.clone(),
            card_title: msg.card_title.clone(),
            footer_note: msg.footer_note.clone(),
            items: msg.items.clone(),
            reply_to: msg.reply_to.clone(),
            blocks: msg.blocks.clone(),
            activity_state: msg.activity_state.clone(),
            attachments: msg.attachments.clone(),
            recipient_labels: msg.recipient_labels.clone(),
            recipient_ids: msg.recipient_ids.clone(),
            scheduled_delayed: msg.scheduled_delayed,
            generation_id: msg.generation_id.clone(),
            attachment_deliveries: msg.attachment_deliveries.clone(),
            context_refreshed: msg.context_refreshed,
            retry_meta: msg.retry_meta.clone(),
            thinking_content: msg.thinking_content.clone(),
            generation_status: msg.generation_status.clone(),
            tool_calls_info: msg.tool_calls_info.clone(),
            tool_results_info: msg.tool_results_info.clone(),
            provider_metadata: msg.provider_metadata.clone(),
            edited_at_ms: msg.edited_at_ms,
        })?;

        let status = match msg.activity_state.as_deref() {
            Some("Thinking") | Some("Searching") | Some("Processing") | Some("Generating")
            | Some("Queued") | Some("CheckingCapabilities") | Some("PreparingAttachment")
            | Some("Uploading") => "STREAMING",
            Some("Interrupted") | Some("Cancelled") => "INTERRUPTED",
            Some("Failed") | Some("Unsupported") | Some("RetryRequired") => "FAILED",
            _ => "COMPLETED",
        };
        let norm_st = Self::normalize_principal_type(&msg.sender_type);
        let msg_kind = if msg.sender_type == "SYSTEM" {
            "SYSTEM_EVENT"
        } else if !msg.attachments.is_empty() {
            "MEDIA"
        } else {
            "TEXT"
        };

        let existing: Option<i64> = conn
            .query_row("SELECT room_seq FROM messages WHERE id = ?1", params![msg.id], |r| r.get(0))
            .optional()?;

        if existing.is_some() {
            conn.execute(
                "UPDATE messages
                 SET status = ?2, content_text = ?3, metadata_json = json_patch(metadata_json, ?4), updated_at_ms = ?5, parent_message_id = COALESCE(?6, parent_message_id)
                 WHERE id = ?1",
                params![msg.id, status, msg.text, meta, ts, msg.parent_message_id],
            )?;
        } else {
            let next_seq: i64 = conn
                .query_row(
                    "SELECT COALESCE(MAX(room_seq), 0) + 1 FROM messages WHERE room_id = ?1",
                    params![rid],
                    |r| r.get(0),
                )
                .unwrap_or(1);
            conn.execute(
                "INSERT INTO messages
                 (id, room_id, room_seq, sender_id, sender_type, message_kind, status, content_text, metadata_json, trace_id, created_at_ms, updated_at_ms, parent_message_id)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?11, ?12)",
                params![
                    msg.id,
                    rid,
                    next_seq,
                    sender_id,
                    norm_st,
                    msg_kind,
                    status,
                    msg.text,
                    meta,
                    format!("trace-{}", msg.id),
                    ts,
                    msg.parent_message_id
                ],
            )?;
        }

        // Auto-register any message attachments into room-scoped SHARED CONTEXT (never mixing DMs & Group rooms)
        for att in &msg.attachments {
            let _ = Self::register_shared_context_conn(
                &conn,
                &rid,
                room_kind,
                &msg.id,
                &sender_id,
                &msg.sender,
                att,
                ts,
            );
        }

        conn.commit()?;
        Ok(())
    }

    pub fn load_workspace_state(&self) -> anyhow::Result<PersistedWorkspace> {
        let conn = self.connect()?;
        let mut ws = PersistedWorkspace::default();

        let mut room_stmt = conn.prepare(
            "SELECT id, title, room_kind, metadata_json, created_at_ms FROM rooms WHERE is_archived = 0 ORDER BY CASE WHEN id = 'room-global-control' THEN 0 ELSE 1 END, created_at_ms ASC",
        )?;
        let room_rows = room_stmt.query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, i64>(4)?,
            ))
        })?;

        let mut all_rooms = Vec::new();
        for row in room_rows {
            all_rooms.push(row?);
        }

        let op_default = self.resolve_operator_id(&conn);
        let mut space_entries: Vec<(String, bool, bool, i64)> = Vec::new();
        for (rid, title, rkind, meta_json, created_ms) in &all_rooms {
            ws.room_ids.insert(title.clone(), rid.clone());
            let mut meta: RoomMetadata = serde_json::from_str(meta_json).unwrap_or_default();
            if meta.owner_id.is_empty() {
                meta.owner_id = op_default.clone();
            }
            if meta.created_at_ms <= 0 {
                meta.created_at_ms = *created_ms;
            }
            ws.room_metadata.insert(title.clone(), meta.clone());

            if rkind == "DIRECT" {
                let dm_label = title.strip_prefix("DM: ").unwrap_or(title).to_string();
                if !ws.dms.iter().any(|(d, _)| d == &dm_label) {
                    ws.dms.push((dm_label, true));
                }
            } else if !space_entries.iter().any(|(s, _, _, _)| s == title) {
                space_entries.push((title.clone(), meta.is_pinned, rid == "room-global-control", *created_ms));
            }
        }
        // Keep pinned rooms at top, then default Launch room, then creation order
        space_entries.sort_by(|a, b| {
            b.1.cmp(&a.1)
                .then_with(|| b.2.cmp(&a.2))
                .then_with(|| a.3.cmp(&b.3))
        });
        ws.spaces = space_entries.into_iter().map(|(t, _, _, _)| (t, None)).collect();

        if let Some((first_space, _)) = ws.spaces.first() {
            ws.default_active_room = first_space.clone();
        } else {
            ws.default_active_room = "Launch room".into();
        }

        // Load participants per room
        for (rid, title, _, _, _) in &all_rooms {
            let mut p_stmt = conn.prepare(
                "SELECT p.id, p.principal_type, p.display_name, p.handle, p.provider_kind, COALESCE(p.model_identifier, ''), p.config_json
                 FROM room_participants rp
                 JOIN participants p ON p.id = rp.participant_id
                 WHERE rp.room_id = ?1 AND p.is_active = 1 AND p.id != 'system'
                 ORDER BY CASE
                     WHEN p.id = 'user-primary' OR LOWER(p.handle) = '@user' THEN 0
                     WHEN p.id = 'user-anurag' THEN 1
                     WHEN p.id = 'usr-current-operator' OR LOWER(p.handle) = '@operator' THEN 2
                     ELSE 3
                 END, rp.joined_at_ms ASC",
            )?;
            let mut list = Vec::new();
            let p_rows = p_stmt.query_map(params![rid], |r| {
                let id: String = r.get(0)?;
                let pt: String = r.get(1)?;
                let dn: String = r.get(2)?;
                let hd: String = r.get(3)?;
                let pk: String = r.get(4)?;
                let mi: String = r.get(5)?;
                let cfg_str: String = r.get(6)?;
                Ok((id, pt, dn, hd, pk, mi, cfg_str))
            })?;
            for pr in p_rows {
                let (id, pt, dn, hd, pk, mi, cfg_str) = pr?;
                let cfg: PersistedParticipantConfig = serde_json::from_str(&cfg_str).unwrap_or_default();
                let role_title = if !cfg.role_title.is_empty() {
                    cfg.role_title
                } else if id == "user-primary" || id == "user-anurag" || id == "usr-current-operator" {
                    "Operator / Founder (You)".into()
                } else if pt == "HUMAN" {
                    "Workspace Member".into()
                } else {
                    "Autonomous Agent".into()
                };
                let provider_model = if pk == "MCP" || pk == "REMOTE" {
                    if !mi.is_empty() && !mi.eq_ignore_ascii_case("MCP") && !mi.eq_ignore_ascii_case("REMOTE") {
                        format!("{pk} · {mi}")
                    } else {
                        pk
                    }
                } else if !cfg.provider_model.is_empty() {
                    cfg.provider_model
                } else if !mi.is_empty() {
                    mi
                } else if pt == "HUMAN" {
                    "Online".into()
                } else {
                    pk
                };
                list.push(UiParticipant {
                    id,
                    display_name: dn,
                    handle: hd,
                    principal_type: pt,
                    role_title,
                    provider_model,
                    is_online: true,
                });
            }
            if !list.iter().any(is_self_participant) {
                list.insert(0, default_operator_participant());
            }
            ws.room_participants.insert(title.clone(), list);
        }

        // Load all message reactions grouped by message_id
        let mut reactions_by_msg: HashMap<String, Vec<MessageReaction>> = HashMap::new();
        {
            let mut r_stmt = conn.prepare(
                "SELECT mr.message_id, mr.emoji, mr.participant_id, COALESCE(p.display_name, mr.participant_id), mr.created_at_ms
                 FROM message_reactions mr
                 LEFT JOIN participants p ON p.id = mr.participant_id
                 ORDER BY mr.created_at_ms ASC",
            )?;
            let r_rows = r_stmt.query_map([], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    MessageReaction {
                        emoji: r.get(1)?,
                        participant_id: r.get(2)?,
                        participant_name: r.get(3)?,
                        created_at_ms: r.get(4)?,
                    },
                ))
            })?;
            for rr in r_rows {
                let (mid, reaction) = rr?;
                reactions_by_msg.entry(mid).or_default().push(reaction);
            }
        }

        // Load messages per room and backfill/hydrate strictly scoped shared context items
        for (rid, title, rkind, _, _) in &all_rooms {
            let mut m_stmt = conn.prepare(
                "SELECT m.id, m.sender_id, m.sender_type, m.content_text, m.metadata_json, COALESCE(p.display_name, m.sender_id), m.created_at_ms
                 FROM messages m
                 LEFT JOIN participants p ON p.id = m.sender_id
                 WHERE m.room_id = ?1
                 ORDER BY m.room_seq ASC",
            )?;
            let mut msgs = Vec::new();
            let m_rows = m_stmt.query_map(params![rid], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, String>(3)?,
                    r.get::<_, String>(4)?,
                    r.get::<_, String>(5)?,
                    r.get::<_, i64>(6)?,
                ))
            })?;
            for mr in m_rows {
                let (id, sender_id, st, content_text, meta_str, join_name, msg_ts) = mr?;
                let meta: PersistedMessageMeta = serde_json::from_str(&meta_str).unwrap_or_default();
                let sender = if !meta.sender_display.is_empty() {
                    meta.sender_display
                } else {
                    join_name
                };
                let badge = if !meta.badge.is_empty() {
                    meta.badge
                } else if st == "HUMAN" {
                    "YOU".into()
                } else if st == "SYSTEM" {
                    "SYSTEM".into()
                } else {
                    "AI".into()
                };
                for att in &meta.attachments {
                    let _ = Self::register_shared_context_conn(
                        &conn,
                        rid,
                        rkind,
                        &id,
                        &sender_id,
                        &sender,
                        att,
                        msg_ts,
                    );
                }
                let reactions = reactions_by_msg.remove(&id).unwrap_or_default();
                msgs.push(UiMessage {
                    created_at_ms: msg_ts, parent_message_id: meta.parent_message_id,
                    id,
                    sender,
                    sender_type: st,
                    badge,
                    role_subtitle: meta.role_subtitle,
                    text: content_text,
                    timestamp: if meta.timestamp.is_empty() { "Saved".into() } else { meta.timestamp },
                    items: meta.items,
                    tools: Vec::new(),
                    reply_to: meta.reply_to,
                    card_title: meta.card_title,
                    footer_note: meta.footer_note,
                    blocks: meta.blocks,
                    activity_state: meta.activity_state,
                    attachments: meta.attachments,
                    reactions,
                    recipient_labels: meta.recipient_labels,
                    recipient_ids: meta.recipient_ids,
                    scheduled_delayed: meta.scheduled_delayed,
                    generation_id: meta.generation_id,
                    attachment_deliveries: meta.attachment_deliveries,
                    context_refreshed: meta.context_refreshed,
                    retry_meta: meta.retry_meta,
                    thinking_content: meta.thinking_content,
                    generation_status: meta.generation_status,
                    tool_calls_info: meta.tool_calls_info,
                    tool_results_info: meta.tool_results_info,
                    provider_metadata: meta.provider_metadata,
                    edited_at_ms: meta.edited_at_ms,
                });
            }
            ws.channel_history.insert(title.clone(), msgs);
            let ctx_items = Self::load_room_shared_context_conn(&conn, rid, rkind).unwrap_or_default();
            ws.room_shared_context.insert(title.clone(), ctx_items);
        }

        ws.inbox_items = Self::list_inbox_items_conn(&conn).unwrap_or_default();
        ws.scheduled_messages = Self::list_scheduled_messages_conn(&conn, None)?;
        ws.local_models = Self::list_local_model_profiles_conn(&conn).unwrap_or_default();
        ws.web_sessions = Self::list_web_conversation_sessions_conn(&conn).unwrap_or_default();

        Ok(ws)
    }

    pub fn toggle_reaction(
        &self,
        message_id: &str,
        participant_id: &str,
        participant_name: Option<&str>,
        emoji: &str,
    ) -> anyhow::Result<(bool, Vec<MessageReaction>)> {
        let conn = self.connect()?;
        let pid = if participant_id.is_empty()
            || participant_id == "usr-current-operator"
            || participant_id == "user-anurag"
        {
            self.resolve_operator_id(&conn)
        } else {
            let exists: bool = conn
                .query_row(
                    "SELECT EXISTS(SELECT 1 FROM participants WHERE id = ?1)",
                    params![participant_id],
                    |r| r.get(0),
                )
                .unwrap_or(false);
            if exists {
                participant_id.to_string()
            } else {
                let synth = UiParticipant {
                    id: participant_id.to_string(),
                    display_name: participant_name.unwrap_or(participant_id).to_string(),
                    handle: format!("@{}", participant_id.to_lowercase().replace(' ', "_")),
                    principal_type: "HUMAN".into(),
                    role_title: "Workspace Member".into(),
                    provider_model: "Online".into(),
                    is_online: true,
                };
                self.upsert_participant_conn(&conn, &synth)?.id
            }
        };

        let existing: bool = conn
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM message_reactions WHERE message_id = ?1 AND participant_id = ?2 AND emoji = ?3)",
                params![message_id, pid, emoji],
                |r| r.get(0),
            )
            .unwrap_or(false);

        let added = if existing {
            conn.execute(
                "DELETE FROM message_reactions WHERE message_id = ?1 AND participant_id = ?2 AND emoji = ?3",
                params![message_id, pid, emoji],
            )?;
            false
        } else {
            conn.execute(
                "INSERT INTO message_reactions (message_id, participant_id, emoji, created_at_ms)
                 VALUES (?1, ?2, ?3, ?4)",
                params![message_id, pid, emoji, now_ms()],
            )?;
            true
        };

        let reactions = Self::get_reactions_for_message_conn(&conn, message_id)?;
        Ok((added, reactions))
    }

    pub fn get_reactions_for_message(&self, message_id: &str) -> anyhow::Result<Vec<MessageReaction>> {
        let conn = self.connect()?;
        Self::get_reactions_for_message_conn(&conn, message_id)
    }

    fn get_reactions_for_message_conn(conn: &Connection, message_id: &str) -> anyhow::Result<Vec<MessageReaction>> {
        let mut stmt = conn.prepare(
            "SELECT mr.emoji, mr.participant_id, COALESCE(p.display_name, mr.participant_id), mr.created_at_ms
             FROM message_reactions mr
             LEFT JOIN participants p ON p.id = mr.participant_id
             WHERE mr.message_id = ?1
             ORDER BY mr.created_at_ms ASC",
        )?;
        let rows = stmt.query_map(params![message_id], |r| {
            Ok(MessageReaction {
                emoji: r.get(0)?,
                participant_id: r.get(1)?,
                participant_name: r.get(2)?,
                created_at_ms: r.get(3)?,
            })
        })?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }

    pub fn insert_scheduled_message(&self, rec: &ScheduledMessageRecord) -> anyhow::Result<ScheduledMessageRecord> {
        let conn = self.connect()?;
        let rid = self.ensure_room_conn(
            &conn,
            if rec.room_id.is_empty() { None } else { Some(rec.room_id.as_str()) },
            &rec.room_title,
            if rec.room_title.starts_with("DM:") { "DIRECT" } else { "MULTI_AGENT" },
        )?;
        let sender_id = if rec.sender_id.is_empty()
            || rec.sender_id == "usr-current-operator"
            || rec.sender_id == "user-anurag"
        {
            self.resolve_operator_id(&conn)
        } else {
            rec.sender_id.clone()
        };

        let id = if rec.id.is_empty() {
            format!("sched-{}", crate::time::uuid_simple())
        } else {
            rec.id.clone()
        };
        let created_at = if rec.created_at_ms > 0 { rec.created_at_ms } else { now_ms() };
        let recipients_json = serde_json::to_string(&rec.recipient_ids)?;
        let attachments_json = serde_json::to_string(&rec.attachments)?;

        conn.execute(
            "INSERT INTO scheduled_messages
             (id, room_id, room_title, sender_id, content_text, everyone_selected, recipient_ids_json, attachments_json, scheduled_at_ms, timezone_label, status, delivered_delayed, error_message, created_at_ms, sent_at_ms)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)",
            params![
                id,
                rid,
                rec.room_title,
                sender_id,
                rec.content_text,
                if rec.everyone_selected { 1i64 } else { 0i64 },
                recipients_json,
                attachments_json,
                rec.scheduled_at_ms,
                if rec.timezone_label.is_empty() { "Local" } else { &rec.timezone_label },
                if rec.status.is_empty() { "PENDING" } else { &rec.status },
                if rec.delivered_delayed { 1i64 } else { 0i64 },
                rec.error_message,
                created_at,
                rec.sent_at_ms,
            ],
        )?;

        let mut stored = rec.clone();
        stored.id = id;
        stored.room_id = rid;
        stored.sender_id = sender_id;
        stored.created_at_ms = created_at;
        Ok(stored)
    }

    pub fn list_scheduled_messages(&self, room_id: Option<&str>) -> anyhow::Result<Vec<ScheduledMessageRecord>> {
        let conn = self.connect()?;
        Self::list_scheduled_messages_conn(&conn, room_id)
    }

    fn list_scheduled_messages_conn(conn: &Connection, room_id: Option<&str>) -> anyhow::Result<Vec<ScheduledMessageRecord>> {
        let sql = if room_id.is_some() {
            "SELECT id, room_id, room_title, sender_id, content_text, everyone_selected, recipient_ids_json, attachments_json, scheduled_at_ms, timezone_label, status, delivered_delayed, error_message, created_at_ms, sent_at_ms
             FROM scheduled_messages
             WHERE room_id = ?1 AND status != 'CANCELLED'
             ORDER BY scheduled_at_ms ASC"
        } else {
            "SELECT id, room_id, room_title, sender_id, content_text, everyone_selected, recipient_ids_json, attachments_json, scheduled_at_ms, timezone_label, status, delivered_delayed, error_message, created_at_ms, sent_at_ms
             FROM scheduled_messages
             WHERE status != 'CANCELLED'
             ORDER BY scheduled_at_ms ASC"
        };
        let mut stmt = conn.prepare(sql)?;
        let map_row = |r: &rusqlite::Row<'_>| -> rusqlite::Result<ScheduledMessageRecord> {
            let rec_json: String = r.get(6)?;
            let att_json: String = r.get(7)?;
            Ok(ScheduledMessageRecord {
                id: r.get(0)?,
                room_id: r.get(1)?,
                room_title: r.get(2)?,
                sender_id: r.get(3)?,
                content_text: r.get(4)?,
                everyone_selected: r.get::<_, i64>(5)? != 0,
                recipient_ids: serde_json::from_str(&rec_json).unwrap_or_default(),
                attachments: serde_json::from_str(&att_json).unwrap_or_default(),
                scheduled_at_ms: r.get(8)?,
                timezone_label: r.get(9)?,
                status: r.get(10)?,
                delivered_delayed: r.get::<_, i64>(11)? != 0,
                error_message: r.get(12)?,
                created_at_ms: r.get(13)?,
                sent_at_ms: r.get(14)?,
            })
        };
        let mut out = Vec::new();
        if let Some(rid) = room_id {
            for row in stmt.query_map(params![rid], map_row)? {
                out.push(row?);
            }
        } else {
            for row in stmt.query_map([], map_row)? {
                out.push(row?);
            }
        }
        Ok(out)
    }

    pub fn update_scheduled_message(&self, id: &str, new_text: &str, new_scheduled_at_ms: i64) -> anyhow::Result<bool> {
        let conn = self.connect()?;
        let changed = conn.execute(
            "UPDATE scheduled_messages
             SET content_text = ?2, scheduled_at_ms = ?3, status = 'PENDING', error_message = NULL
             WHERE id = ?1 AND status IN ('PENDING', 'FAILED')",
            params![id, new_text, new_scheduled_at_ms],
        )?;
        Ok(changed > 0)
    }

    pub fn cancel_scheduled_message(&self, id: &str) -> anyhow::Result<bool> {
        let conn = self.connect()?;
        let changed = conn.execute(
            "UPDATE scheduled_messages SET status = 'CANCELLED' WHERE id = ?1 AND status IN ('PENDING', 'FAILED')",
            params![id],
        )?;
        Ok(changed > 0)
    }

    pub fn claim_due_scheduled_messages(&self, now_ms_val: i64) -> anyhow::Result<Vec<ScheduledMessageRecord>> {
        let mut conn = self.connect()?;
        let tx = conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        let mut due = Vec::new();
        {
            let mut stmt = tx.prepare(
                "SELECT id, room_id, room_title, sender_id, content_text, everyone_selected, recipient_ids_json, attachments_json, scheduled_at_ms, timezone_label, status, delivered_delayed, error_message, created_at_ms, sent_at_ms
                 FROM scheduled_messages
                 WHERE status = 'PENDING' AND scheduled_at_ms <= ?1
                 ORDER BY scheduled_at_ms ASC",
            )?;
            let rows = stmt.query_map(params![now_ms_val], |r| {
                let rec_json: String = r.get(6)?;
                let att_json: String = r.get(7)?;
                let sched_ms: i64 = r.get(8)?;
                let is_delayed = (now_ms_val - sched_ms) > 5_000;
                Ok(ScheduledMessageRecord {
                    id: r.get(0)?,
                    room_id: r.get(1)?,
                    room_title: r.get(2)?,
                    sender_id: r.get(3)?,
                    content_text: r.get(4)?,
                    everyone_selected: r.get::<_, i64>(5)? != 0,
                    recipient_ids: serde_json::from_str(&rec_json).unwrap_or_default(),
                    attachments: serde_json::from_str(&att_json).unwrap_or_default(),
                    scheduled_at_ms: sched_ms,
                    timezone_label: r.get(9)?,
                    status: "SENDING".into(),
                    delivered_delayed: is_delayed,
                    error_message: r.get(12)?,
                    created_at_ms: r.get(13)?,
                    sent_at_ms: r.get(14)?,
                })
            })?;
            for row in rows {
                due.push(row?);
            }
        }
        for item in &due {
            tx.execute(
                "UPDATE scheduled_messages
                 SET status = 'SENDING', delivered_delayed = ?2
                 WHERE id = ?1",
                params![item.id, if item.delivered_delayed { 1i64 } else { 0i64 }],
            )?;
        }
        tx.commit()?;
        Ok(due)
    }

    pub fn mark_scheduled_result(&self, id: &str, success: bool, error_msg: Option<&str>, sent_ts: i64) -> anyhow::Result<()> {
        let conn = self.connect()?;
        if success {
            conn.execute(
                "UPDATE scheduled_messages
                 SET status = 'SENT', sent_at_ms = ?2, error_message = NULL
                 WHERE id = ?1",
                params![id, sent_ts],
            )?;
        } else {
            conn.execute(
                "UPDATE scheduled_messages
                 SET status = 'FAILED', error_message = ?2
                 WHERE id = ?1",
                params![id, error_msg],
            )?;
        }
        Ok(())
    }

    /// Returns deduplicated humans & AI teammates with whom the user has actually interacted in shared group rooms,
    /// sorted by most recent interaction timestamp (descending), excluding self and unadded catalog/directory entries.
    pub fn query_dm_eligible_participants(&self) -> anyhow::Result<Vec<DmCandidate>> {
        let conn = self.connect()?;
        let mut p_stmt = conn.prepare(
            "SELECT DISTINCT p.id, p.principal_type, p.display_name, p.handle, COALESCE(p.model_identifier, p.provider_kind), p.config_json
             FROM room_participants rp
             JOIN rooms r ON r.id = rp.room_id
             JOIN participants p ON p.id = rp.participant_id
             WHERE r.is_archived = 0 AND r.room_kind != 'DIRECT' AND p.is_active = 1 AND p.id != 'system'",
        )?;

        let mut group_participants = Vec::new();
        for row in p_stmt.query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, String>(4)?,
                r.get::<_, String>(5)?,
            ))
        })? {
            let (id, pt, dn, hd, pm, cfg_str) = row?;
            let cfg: PersistedParticipantConfig = serde_json::from_str(&cfg_str).unwrap_or_default();
            let p = UiParticipant {
                id,
                display_name: dn,
                handle: hd,
                principal_type: pt,
                role_title: cfg.role_title,
                provider_model: if !cfg.provider_model.is_empty() { cfg.provider_model } else { pm },
                is_online: true,
            };
            if !is_self_participant(&p) {
                group_participants.push(p);
            }
        }

        // Fetch group-room messages joined with room_participants to detect real interactions accurately
        let mut m_stmt = conn.prepare(
            "SELECT m.room_id, r.title, m.sender_id, m.sender_type, m.content_text, m.metadata_json, m.created_at_ms
             FROM messages m
             JOIN rooms r ON r.id = m.room_id
             WHERE r.is_archived = 0 AND r.room_kind != 'DIRECT'
             ORDER BY m.created_at_ms DESC",
        )?;

        struct MsgRow {
            room_id: String,
            room_title: String,
            sender_id: String,
            sender_type: String,
            content_text: String,
            sender_display: String,
            created_at_ms: i64,
        }

        let mut msgs = Vec::new();
        for row in m_stmt.query_map([], |r| {
            let meta_str: String = r.get(5)?;
            let meta: PersistedMessageMeta = serde_json::from_str(&meta_str).unwrap_or_default();
            Ok(MsgRow {
                room_id: r.get(0)?,
                room_title: r.get(1)?,
                sender_id: r.get(2)?,
                sender_type: r.get(3)?,
                content_text: r.get(4)?,
                sender_display: meta.sender_display,
                created_at_ms: r.get(6)?,
            })
        })? {
            msgs.push(row?);
        }

        // Map participant memberships per room
        let mut rp_stmt = conn.prepare("SELECT room_id, participant_id FROM room_participants")?;
        let mut memberships: std::collections::HashSet<(String, String)> = std::collections::HashSet::new();
        for row in rp_stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))? {
            memberships.insert(row?);
        }

        let mut best: HashMap<String, DmCandidate> = HashMap::new();
        for p in group_participants {
            for m in &msgs {
                if !memberships.contains(&(m.room_id.clone(), p.id.clone())) {
                    continue;
                }
                let is_sender = m.sender_id == p.id
                    || (!m.sender_display.is_empty() && m.sender_display.eq_ignore_ascii_case(&p.display_name));
                let is_human_targeting_p = m.sender_type == "HUMAN" && message_targets_participant(&m.content_text, &p);

                if is_sender || is_human_targeting_p {
                    let entry = best.entry(p.id.clone()).or_insert_with(|| DmCandidate {
                        participant: p.clone(),
                        last_interaction_ms: m.created_at_ms,
                        last_room_title: m.room_title.clone(),
                    });
                    if m.created_at_ms > entry.last_interaction_ms {
                        entry.last_interaction_ms = m.created_at_ms;
                        entry.last_room_title = m.room_title.clone();
                    }
                }
            }
        }

        let mut list: Vec<DmCandidate> = best.into_values().collect();
        list.sort_by(|a, b| b.last_interaction_ms.cmp(&a.last_interaction_ms));
        Ok(list)
    }

    // =========================================================================
    // Room Creation, Metadata, Archive / Leave, Shared Context & Inbox Queries
    // =========================================================================

    pub fn create_room_with_metadata(
        &self,
        title: &str,
        description: &str,
        avatar_path: Option<&str>,
        owner_id: &str,
    ) -> anyhow::Result<(String, RoomMetadata)> {
        let trimmed = title.trim();
        let char_count = trimmed.chars().count();
        if char_count == 0 || char_count > 60 {
            anyhow::bail!("Room name must be 1–60 characters.");
        }
        let mut conn = self.connect()?;
        let tx = conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;

        let dup: bool = tx
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM rooms WHERE LOWER(title) = LOWER(?1) AND room_kind != 'DIRECT' AND is_archived = 0)",
                params![trimmed],
                |r| r.get(0),
            )
            .unwrap_or(false);
        if dup {
            anyhow::bail!("A room named '{}' already exists.", trimmed);
        }

        let ts = now_ms();
        let rid = format!("room-{}", crate::time::uuid_simple());

        // Resolve a valid FK participant row for owner inside the atomic transaction
        let resolved_owner: String = if !owner_id.trim().is_empty() {
            let exists: Option<String> = tx
                .query_row(
                    "SELECT id FROM participants WHERE id = ?1 LIMIT 1",
                    params![owner_id.trim()],
                    |r| r.get(0),
                )
                .optional()?;
            if let Some(found) = exists {
                found
            } else {
                tx.query_row(
                    "SELECT id FROM participants
                     WHERE id IN ('user-primary', 'user-anurag', 'usr-current-operator') OR LOWER(handle) IN ('@user', '@operator')
                     ORDER BY CASE
                         WHEN id = 'user-primary' OR LOWER(handle) = '@user' THEN 0
                         WHEN id = 'user-anurag' THEN 1
                         WHEN id = 'usr-current-operator' OR LOWER(handle) = '@operator' THEN 2
                         ELSE 3
                     END
                     LIMIT 1",
                    [],
                    |r| r.get::<_, String>(0),
                )
                .unwrap_or_default()
            }
        } else {
            tx.query_row(
                "SELECT id FROM participants
                 WHERE id IN ('user-primary', 'user-anurag', 'usr-current-operator') OR LOWER(handle) IN ('@user', '@operator')
                 ORDER BY CASE
                     WHEN id = 'user-primary' OR LOWER(handle) = '@user' THEN 0
                     WHEN id = 'user-anurag' THEN 1
                     WHEN id = 'usr-current-operator' OR LOWER(handle) = '@operator' THEN 2
                     ELSE 3
                 END
                 LIMIT 1",
                [],
                |r| r.get::<_, String>(0),
            )
            .unwrap_or_default()
        };

        let final_owner = if resolved_owner.is_empty() {
            let op = default_operator_participant();
            tx.execute(
                "INSERT OR IGNORE INTO participants
                 (id, principal_type, display_name, handle, provider_kind, model_identifier, config_json, is_active, created_at_ms, updated_at_ms)
                 VALUES (?1, 'HUMAN', ?2, ?3, 'LOCAL', NULL, ?4, 1, ?5, ?5)",
                params![
                    op.id,
                    op.display_name,
                    op.handle,
                    serde_json::to_string(&PersistedParticipantConfig {
                        role_title: op.role_title.clone(),
                        provider_model: op.provider_model.clone(),
                        is_online: true,
                    })?,
                    ts
                ],
            )?;
            op.id
        } else {
            resolved_owner
        };

        let meta = RoomMetadata {
            avatar_path: avatar_path.map(ToString::to_string),
            description: description.trim().to_string(),
            owner_id: final_owner.clone(),
            is_muted: false,
            is_pinned: false,
            created_at_ms: ts,
            ..Default::default()
        };
        let meta_json = serde_json::to_string(&meta)?;
        tx.execute(
            "INSERT INTO rooms (id, title, room_kind, metadata_json, created_at_ms, updated_at_ms)
             VALUES (?1, ?2, 'MULTI_AGENT', ?3, ?4, ?4)",
            params![rid, trimmed, meta_json, ts],
        )?;
        tx.execute(
            "INSERT OR IGNORE INTO room_participants (room_id, participant_id, room_role, can_invoke_tools, joined_at_ms)
             VALUES (?1, ?2, 'OWNER', 1, ?3)",
            params![rid, final_owner, ts],
        )?;
        tx.commit()?;
        Ok((rid, meta))
    }

    pub fn upsert_local_model_profile(&self, profile: &crate::local_models::LocalModelProfile) -> anyhow::Result<()> {
        let conn = self.connect()?;
        let json = serde_json::to_string(profile)?;
        conn.execute(
            "INSERT INTO local_model_endpoints (id, profile_json, updated_at_ms)
             VALUES (?1, ?2, ?3)
             ON CONFLICT(id) DO UPDATE SET profile_json = excluded.profile_json, updated_at_ms = excluded.updated_at_ms",
            params![profile.id, json, profile.updated_at_ms],
        )?;
        Ok(())
    }

    pub fn delete_local_model_profile(&self, profile_id: &str) -> anyhow::Result<()> {
        let conn = self.connect()?;
        conn.execute("DELETE FROM local_model_endpoints WHERE id = ?1", params![profile_id])?;
        Ok(())
    }

    fn list_local_model_profiles_conn(conn: &Connection) -> anyhow::Result<Vec<crate::local_models::LocalModelProfile>> {
        let mut stmt = conn.prepare("SELECT profile_json FROM local_model_endpoints ORDER BY updated_at_ms DESC")?;
        let rows = stmt.query_map([], |r| r.get::<_, String>(0))?;
        let mut out = Vec::new();
        for r in rows {
            if let Ok(prof) = serde_json::from_str::<crate::local_models::LocalModelProfile>(&r?) {
                out.push(prof);
            }
        }
        Ok(out)
    }

    pub fn rename_room(&self, room_id: &str, new_title: &str) -> anyhow::Result<()> {
        let trimmed = new_title.trim();
        let char_count = trimmed.chars().count();
        if char_count == 0 || char_count > 60 {
            anyhow::bail!("Room name must be 1–60 characters.");
        }
        let conn = self.connect()?;
        let dup: bool = conn
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM rooms WHERE LOWER(title) = LOWER(?1) AND id != ?2 AND room_kind != 'DIRECT' AND is_archived = 0)",
                params![trimmed, room_id],
                |r| r.get(0),
            )
            .unwrap_or(false);
        if dup {
            anyhow::bail!("Another room named '{}' already exists.", trimmed);
        }
        conn.execute(
            "UPDATE rooms SET title = ?2, updated_at_ms = ?3 WHERE id = ?1",
            params![room_id, trimmed, now_ms()],
        )?;
        Ok(())
    }

    pub fn save_room_metadata(&self, room_id: &str, meta: &RoomMetadata) -> anyhow::Result<()> {
        let mut conn = self.connect()?;
        let tx = conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        let stored: String = tx.query_row(
            "SELECT metadata_json FROM rooms WHERE id = ?1",
            params![room_id],
            |row| row.get(0),
        )?;
        let mut fields: serde_json::Map<String, serde_json::Value> = serde_json::from_str(&stored)?;
        let serde_json::Value::Object(mut updates) = serde_json::to_value(meta)? else {
            anyhow::bail!("Room metadata must be an object");
        };
        updates.remove("owner_id");
        updates.remove("created_at_ms");
        fields.extend(updates);
        tx.execute(
            "UPDATE rooms SET metadata_json = ?2, updated_at_ms = ?3 WHERE id = ?1",
            params![room_id, serde_json::to_string(&fields)?, now_ms()],
        )?;
        tx.commit()?;
        Ok(())
    }

    pub fn archive_or_leave_room(&self, room_id: &str, participant_id: &str, disband: bool) -> anyhow::Result<()> {
        if room_id == "room-global-control" && disband {
            anyhow::bail!("Default 'Launch room' workspace cannot be disbanded.");
        }
        let conn = self.connect()?;
        if disband {
            conn.execute(
                "UPDATE rooms SET is_archived = 1, updated_at_ms = ?2 WHERE id = ?1",
                params![room_id, now_ms()],
            )?;
        } else {
            conn.execute(
                "DELETE FROM room_participants WHERE room_id = ?1 AND participant_id = ?2",
                params![room_id, participant_id],
            )?;
            let remaining_humans: i64 = conn
                .query_row(
                    "SELECT COUNT(*) FROM room_participants rp JOIN participants p ON p.id = rp.participant_id WHERE rp.room_id = ?1 AND p.principal_type = 'HUMAN'",
                    params![room_id],
                    |r| r.get(0),
                )
                .unwrap_or(0);
            if remaining_humans == 0 && room_id != "room-global-control" {
                conn.execute(
                    "UPDATE rooms SET is_archived = 1, updated_at_ms = ?2 WHERE id = ?1",
                    params![room_id, now_ms()],
                )?;
            }
        }
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    fn register_shared_context_conn(
        conn: &Connection,
        room_id: &str,
        room_kind: &str,
        message_id: &str,
        sender_id: &str,
        sender_name: &str,
        att: &ComposerAttachment,
        ts_ms: i64,
    ) -> anyhow::Result<()> {
        let kind = crate::attachments::classify_media_kind(&att.ext.to_ascii_lowercase(), att.is_image);
        conn.execute(
            "INSERT OR IGNORE INTO shared_context_items
             (id, room_id, message_id, room_kind, sender_id, sender_name, filename, mime_type, media_kind, byte_size, local_path, is_pinned, is_removed, created_at_ms)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, 0, 0, ?12)",
            params![
                att.id,
                room_id,
                message_id,
                room_kind,
                sender_id,
                sender_name,
                att.filename,
                att.mime_type,
                kind,
                att.byte_size as i64,
                att.local_path,
                ts_ms,
            ],
        )?;
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub fn register_shared_context_attachment(
        &self,
        room_id: &str,
        room_kind: &str,
        message_id: &str,
        sender_id: &str,
        sender_name: &str,
        att: &ComposerAttachment,
    ) -> anyhow::Result<()> {
        let conn = self.connect()?;
        Self::register_shared_context_conn(&conn, room_id, room_kind, message_id, sender_id, sender_name, att, now_ms())
    }

    pub fn load_room_shared_context(&self, room_id: &str, room_kind: &str) -> anyhow::Result<Vec<UiSharedFile>> {
        let conn = self.connect()?;
        Self::load_room_shared_context_conn(&conn, room_id, room_kind)
    }

    fn load_room_shared_context_conn(conn: &Connection, room_id: &str, room_kind: &str) -> anyhow::Result<Vec<UiSharedFile>> {
        let sql = if room_kind == "DIRECT" {
            "SELECT id, room_id, message_id, filename, media_kind, mime_type, local_path, sender_name, byte_size, created_at_ms, is_pinned
             FROM shared_context_items
             WHERE room_id = ?1 AND room_kind = 'DIRECT' AND is_removed = 0
             ORDER BY is_pinned DESC, created_at_ms DESC"
        } else {
            "SELECT id, room_id, message_id, filename, media_kind, mime_type, local_path, sender_name, byte_size, created_at_ms, is_pinned
             FROM shared_context_items
             WHERE room_id = ?1 AND room_kind != 'DIRECT' AND is_removed = 0
             ORDER BY is_pinned DESC, created_at_ms DESC"
        };
        let mut stmt = conn.prepare(sql)?;
        let rows = stmt.query_map(params![room_id], |r| {
            let id: String = r.get(0)?;
            let rid: String = r.get(1)?;
            let mid: String = r.get(2)?;
            let fname: String = r.get(3)?;
            let kind: String = r.get(4)?;
            let mime: String = r.get(5)?;
            let lpath: String = r.get(6)?;
            let sname: String = r.get(7)?;
            let bsz: i64 = r.get(8)?;
            let cts: i64 = r.get(9)?;
            let pinned: bool = r.get::<_, i64>(10)? != 0;
            let size_label = crate::attachments::format_bytes(bsz.max(0) as u64);
            let info = if sname.is_empty() {
                size_label
            } else {
                format!("{} • {}", sname, size_label)
            };
            Ok(UiSharedFile {
                id,
                room_id: rid,
                message_id: mid,
                filename: fname,
                file_type: kind.clone(),
                mime_type: mime,
                local_path: lpath,
                sender_name: sname,
                byte_size: bsz.max(0) as u64,
                created_at_ms: cts,
                size_or_info: info,
                is_pinned: pinned,
                icon: crate::attachments::icon_for_media_kind(&kind).to_string(),
            })
        })?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    pub fn toggle_shared_context_pin(&self, room_id: &str, att_id: &str) -> anyhow::Result<bool> {
        let conn = self.connect()?;
        let cur: bool = conn
            .query_row(
                "SELECT is_pinned FROM shared_context_items WHERE room_id = ?1 AND id = ?2",
                params![room_id, att_id],
                |r| Ok(r.get::<_, i64>(0)? != 0),
            )
            .unwrap_or(false);
        let next = !cur;
        conn.execute(
            "UPDATE shared_context_items SET is_pinned = ?3 WHERE room_id = ?1 AND id = ?2",
            params![room_id, att_id, if next { 1i64 } else { 0i64 }],
        )?;
        Ok(next)
    }

    pub fn remove_shared_context_item(&self, room_id: &str, att_id: &str) -> anyhow::Result<()> {
        let conn = self.connect()?;
        conn.execute(
            "UPDATE shared_context_items SET is_removed = 1 WHERE room_id = ?1 AND id = ?2",
            params![room_id, att_id],
        )?;
        Ok(())
    }

    pub fn rename_shared_context_item(&self, room_id: &str, att_id: &str, new_filename: &str) -> anyhow::Result<()> {
        let trimmed = new_filename.trim();
        if trimmed.is_empty() {
            anyhow::bail!("Filename cannot be empty");
        }
        let conn = self.connect()?;
        conn.execute(
            "UPDATE shared_context_items SET filename = ?3 WHERE room_id = ?1 AND id = ?2",
            params![room_id, att_id, trimmed],
        )?;
        Ok(())
    }

    pub fn insert_inbox_item(&self, item: &InboxItem) -> anyhow::Result<()> {
        let conn = self.connect()?;
        let id = if item.id.is_empty() {
            format!("inb-{}", crate::time::uuid_simple())
        } else {
            item.id.clone()
        };
        let ts = if item.created_at_ms > 0 { item.created_at_ms } else { now_ms() };
        conn.execute(
            "INSERT OR IGNORE INTO inbox_items
             (id, category, room_id, room_title, message_id, sender_id, sender_name, title, preview, is_read, is_dismissed, created_at_ms)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
            params![
                id,
                item.category,
                item.room_id,
                item.room_title,
                item.message_id,
                item.sender_id,
                item.sender_name,
                item.title,
                item.preview,
                if item.is_read { 1i64 } else { 0i64 },
                if item.is_dismissed { 1i64 } else { 0i64 },
                ts,
            ],
        )?;
        Ok(())
    }

    pub fn list_inbox_items(&self) -> anyhow::Result<Vec<InboxItem>> {
        let conn = self.connect()?;
        Self::list_inbox_items_conn(&conn)
    }

    fn list_inbox_items_conn(conn: &Connection) -> anyhow::Result<Vec<InboxItem>> {
        let mut stmt = conn.prepare(
            "SELECT id, category, room_id, room_title, message_id, sender_id, sender_name, title, preview, is_read, is_dismissed, created_at_ms
             FROM inbox_items
             WHERE is_dismissed = 0
             ORDER BY created_at_ms DESC
             LIMIT 200",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok(InboxItem {
                id: r.get(0)?,
                category: r.get(1)?,
                room_id: r.get(2)?,
                room_title: r.get(3)?,
                message_id: r.get(4)?,
                sender_id: r.get(5)?,
                sender_name: r.get(6)?,
                title: r.get(7)?,
                preview: r.get(8)?,
                is_read: r.get::<_, i64>(9)? != 0,
                is_dismissed: r.get::<_, i64>(10)? != 0,
                created_at_ms: r.get(11)?,
            })
        })?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    pub fn set_inbox_item_read(&self, id: &str, is_read: bool) -> anyhow::Result<()> {
        let conn = self.connect()?;
        conn.execute(
            "UPDATE inbox_items SET is_read = ?2 WHERE id = ?1",
            params![id, if is_read { 1i64 } else { 0i64 }],
        )?;
        Ok(())
    }

    pub fn mark_all_inbox_read(&self) -> anyhow::Result<()> {
        let conn = self.connect()?;
        conn.execute("UPDATE inbox_items SET is_read = 1 WHERE is_dismissed = 0", [])?;
        Ok(())
    }

    pub fn dismiss_inbox_item(&self, id: &str) -> anyhow::Result<()> {
        let conn = self.connect()?;
        conn.execute("UPDATE inbox_items SET is_dismissed = 1 WHERE id = ?1", params![id])?;
        Ok(())
    }

    pub fn clear_read_inbox_items(&self) -> anyhow::Result<()> {
        let conn = self.connect()?;
        conn.execute("UPDATE inbox_items SET is_dismissed = 1 WHERE is_read = 1", [])?;
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PersistedWindowBounds {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    #[serde(default)]
    pub maximized: bool,
}

impl Default for PersistedWindowBounds {
    fn default() -> Self {
        Self {
            x: 100.0,
            y: 80.0,
            width: 1260.0,
            height: 840.0,
            maximized: false,
        }
    }
}

fn workspace_preferences_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap_or(Path::new(".")).join(".app_data")
}

pub fn window_bounds_file_path() -> PathBuf {
    if let Ok(custom) = std::env::var("GLOBAL_CHAT_WINDOW_BOUNDS_PATH") {
        let p = PathBuf::from(custom);
        if let Some(parent) = p.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        return p;
    }
    workspace_preferences_dir().join("window_bounds.json")
}

fn default_density() -> u32 { 1 }
fn default_left_width() -> u32 { 240 }
fn default_right_width() -> u32 { 300 }

fn default_true_pref() -> bool {
    true
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PersistedUiPrefs {
    #[serde(default)]
    pub appearance: crate::theme::Appearance,
    #[serde(default)]
    pub theme_palette: crate::theme::ThemePalette,
    #[serde(default)]
    pub accent: crate::theme::AccentColor,
    #[serde(default)]
    pub room_drafts: HashMap<String, String>,
    #[serde(default)]
    pub attachment_drafts: HashMap<String, Vec<ComposerAttachment>>,
    #[serde(default)]
    pub saved_prompts: Vec<crate::types::SavedPromptTemplate>,
    #[serde(default)]
    pub custom_chat_lists: Vec<crate::types::ChatListDef>,
    #[serde(default)]
    pub room_list_tags: HashMap<String, Vec<String>>,
    #[serde(default)]
    pub archived_rooms: Vec<String>,
    #[serde(default)]
    pub reduced_motion: bool,
    #[serde(default)]
    pub spaces_collapsed: bool,
    #[serde(default)]
    pub dms_collapsed: bool,
    #[serde(default)]
    pub personal_collapsed: bool,
    #[serde(default)]
    pub people_collapsed: bool,
    #[serde(default)]
    pub roster_collapsed: bool,
    #[serde(default)]
    pub shared_context_collapsed: bool,
    #[serde(default)]
    pub shared_context_sort_mode: crate::types::SharedContextSort,
    #[serde(default = "default_density")]
    pub density: u32,
    #[serde(default = "default_left_width")]
    pub left_width: u32,
    #[serde(default = "default_right_width")]
    pub right_width: u32,
    #[serde(default = "default_true_pref")]
    pub left_sidebar_open: bool,
    #[serde(default)]
    pub left_sidebar_rail: bool,
    #[serde(default = "default_true_pref")]
    pub right_sidebar_open: bool,
    #[serde(default)]
    pub workspace_mode: crate::types::WorkspaceMode,
    #[serde(default)]
    pub harness_workspaces: Vec<String>,
    #[serde(default)]
    pub harness_workspace: Option<String>,
    #[serde(default)]
    pub harness_model: Option<(String, String)>,
}

impl Default for PersistedUiPrefs {
    fn default() -> Self {
        Self {
            left_sidebar_open: true,
            left_sidebar_rail: false,
            right_sidebar_open: true,
            workspace_mode: crate::types::WorkspaceMode::ChatRoom,
            harness_workspaces: Vec::new(),
            harness_workspace: None,
            harness_model: None,
            appearance: crate::theme::Appearance::Dark,
            theme_palette: crate::theme::ThemePalette::MidnightViolet,
            accent: crate::theme::AccentColor::Violet,
            room_drafts: HashMap::new(), attachment_drafts: HashMap::new(), saved_prompts: Vec::new(),
            custom_chat_lists: Vec::new(),
            room_list_tags: HashMap::new(),
            archived_rooms: Vec::new(),
            reduced_motion: false, density: 1,
            spaces_collapsed: false, dms_collapsed: false, personal_collapsed: false,
            people_collapsed: false, roster_collapsed: false, shared_context_collapsed: false,
            shared_context_sort_mode: crate::types::SharedContextSort::Newest,
            left_width: 240,
            right_width: 300,
        }
    }
}

pub fn ui_prefs_file_path() -> PathBuf {
    if let Ok(custom) = std::env::var("GLOBAL_CHAT_UI_PREFS_PATH") {
        let p = PathBuf::from(custom);
        if let Some(parent) = p.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        return p;
    }
    workspace_preferences_dir().join("ui_prefs.json")
}

pub fn save_ui_prefs_to_path(path: &Path, prefs: &PersistedUiPrefs) -> anyhow::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    atomic_write_preferences(path, serde_json::to_string_pretty(prefs)?.as_bytes())?;
    Ok(())
}

pub fn load_ui_prefs_from_path(path: &Path) -> Option<PersistedUiPrefs> {
    let raw = std::fs::read_to_string(path).ok()?;
    serde_json::from_str::<PersistedUiPrefs>(&raw).ok()
}

/// Validates saved window geometry against active monitor rectangles `(x, y, width, height)`.
/// Ensures minimum usable dimensions and keeps the top caption area reachable on-screen.
pub fn validate_window_bounds_against_monitors(
    saved: &PersistedWindowBounds,
    monitors: &[(f32, f32, f32, f32)],
) -> Option<PersistedWindowBounds> {
    if !saved.x.is_finite()
        || !saved.y.is_finite()
        || !saved.width.is_finite()
        || !saved.height.is_finite()
    {
        return None;
    }

    let w = saved.width.clamp(720.0, 3840.0);
    let h = saved.height.clamp(520.0, 2160.0);
    if saved.width < 320.0 || saved.height < 240.0 {
        return None;
    }

    if monitors.is_empty() {
        return Some(PersistedWindowBounds {
            x: saved.x,
            y: saved.y,
            width: w,
            height: h,
            maximized: saved.maximized,
        });
    }

    let on_any_monitor = monitors.iter().any(|&(mx, my, mw, mh)| {
        let overlap_x = (saved.x + w).min(mx + mw) - saved.x.max(mx);
        let top_bar_bottom = saved.y + 44.0;
        let overlap_caption_y = top_bar_bottom.min(my + mh) - saved.y.max(my);
        overlap_x >= 100.0 && overlap_caption_y >= 24.0
    });

    if on_any_monitor {
        return Some(PersistedWindowBounds {
            x: saved.x,
            y: saved.y,
            width: w,
            height: h,
            maximized: saved.maximized,
        });
    }

    let (mx, my, mw, mh) = monitors[0];
    let clamped_w = w.min(mw.max(720.0));
    let clamped_h = h.min(mh.max(520.0));
    let cx = mx + ((mw - clamped_w) * 0.5).max(0.0);
    let cy = my + ((mh - clamped_h) * 0.5).max(0.0);
    Some(PersistedWindowBounds {
        x: cx,
        y: cy,
        width: clamped_w,
        height: clamped_h,
        maximized: saved.maximized,
    })
}

pub fn save_window_bounds_to_path(path: &Path, bounds: &PersistedWindowBounds) -> anyhow::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let json = serde_json::to_string_pretty(bounds)?;
    atomic_write_preferences(path, json.as_bytes())?;
    Ok(())
}

pub fn load_window_bounds_from_path(path: &Path) -> Option<PersistedWindowBounds> {
    let raw = std::fs::read_to_string(path).ok()?;
    serde_json::from_str::<PersistedWindowBounds>(&raw).ok()
}

impl LocalDb {
    pub fn record_managed_attachment(
        &self,
        room_id: &str,
        message_id: &str,
        att: &ComposerAttachment,
        intended_recipients: &[String],
    ) -> anyhow::Result<()> {
        let conn = self.connect()?;
        let ts = now_ms();
        let recips_json = serde_json::to_string(intended_recipients)?;
        let cat = if att.category.is_empty() {
            crate::attachments::classify_media_kind(&att.ext.to_ascii_lowercase(), att.is_image).to_string()
        } else {
            att.category.clone()
        };
        let storage_path = if !att.storage_ref.is_empty() {
            att.storage_ref.clone()
        } else {
            att.local_path.clone()
        };
        conn.execute(
            "INSERT INTO managed_attachments
             (id, room_id, message_id, sha256_hash, original_filename, mime_type, ext, category, byte_size, storage_path, upload_state, processing_state, intended_recipients_json, created_at_ms, updated_at_ms)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, 'Staged', 'Ready', ?11, ?12, ?12)
             ON CONFLICT(id) DO UPDATE SET
               message_id = excluded.message_id,
               intended_recipients_json = excluded.intended_recipients_json,
               updated_at_ms = excluded.updated_at_ms",
            params![
                att.id,
                room_id,
                message_id,
                att.sha256_hash,
                att.filename,
                att.mime_type,
                att.ext,
                cat,
                att.byte_size as i64,
                storage_path,
                recips_json,
                ts,
            ],
        )?;
        Ok(())
    }

    pub fn upsert_attachment_deliveries(
        &self,
        message_id: &str,
        records: &[AttachmentDeliveryRecord],
    ) -> anyhow::Result<()> {
        let conn = self.connect()?;
        let ts = now_ms();
        for rec in records {
            conn.execute(
                "INSERT INTO attachment_deliveries
                 (message_id, attachment_id, recipient_id, recipient_name, mode, state, detail, updated_at_ms)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
                 ON CONFLICT(message_id, attachment_id, recipient_id) DO UPDATE SET
                   state = excluded.state,
                   mode = excluded.mode,
                   detail = excluded.detail,
                   updated_at_ms = excluded.updated_at_ms",
                params![
                    message_id,
                    rec.attachment_id,
                    rec.recipient_id,
                    rec.recipient_name,
                    rec.mode,
                    rec.state,
                    rec.detail,
                    ts,
                ],
            )?;
        }
        Ok(())
    }

    pub fn upsert_web_conversation_session(&self, rec: &WebConversationRecord) -> anyhow::Result<()> {
        let conn = self.connect()?;
        conn.execute(
            "INSERT INTO web_conversation_sessions
             (session_key, room_id, participant_id, provider, provider_thread_url, cdp_target_id, active_epoch, turn_count, estimated_tokens, rollover_threshold_tokens, last_summary_text, rolled_over_from_url, status, updated_at_ms)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)
             ON CONFLICT(session_key) DO UPDATE SET
               provider_thread_url = excluded.provider_thread_url,
               cdp_target_id = excluded.cdp_target_id,
               active_epoch = excluded.active_epoch,
               turn_count = excluded.turn_count,
               estimated_tokens = excluded.estimated_tokens,
               rollover_threshold_tokens = excluded.rollover_threshold_tokens,
               last_summary_text = excluded.last_summary_text,
               rolled_over_from_url = excluded.rolled_over_from_url,
               status = excluded.status,
               updated_at_ms = excluded.updated_at_ms",
            params![
                rec.session_key,
                rec.room_id,
                rec.participant_id,
                rec.provider,
                rec.provider_thread_url,
                rec.cdp_target_id,
                rec.active_epoch as i64,
                rec.turn_count as i64,
                rec.estimated_tokens as i64,
                rec.rollover_threshold_tokens as i64,
                rec.last_summary_text,
                rec.rolled_over_from_url,
                rec.status,
                rec.updated_at_ms,
            ],
        )?;
        Ok(())
    }

    pub fn get_web_conversation_session(
        &self,
        room_id: &str,
        participant_id: &str,
    ) -> anyhow::Result<Option<WebConversationRecord>> {
        let conn = self.connect()?;
        let key = WebConversationRecord::make_key(room_id, participant_id);
        let row = conn
            .query_row(
                "SELECT session_key, room_id, participant_id, provider, provider_thread_url, cdp_target_id, active_epoch, turn_count, estimated_tokens, rollover_threshold_tokens, last_summary_text, rolled_over_from_url, status, updated_at_ms
                 FROM web_conversation_sessions WHERE session_key = ?1",
                params![key],
                |r| {
                    Ok(WebConversationRecord {
                        session_key: r.get(0)?,
                        room_id: r.get(1)?,
                        participant_id: r.get(2)?,
                        provider: r.get(3)?,
                        provider_thread_url: r.get(4)?,
                        cdp_target_id: r.get(5)?,
                        active_epoch: r.get::<_, i64>(6)?.max(1) as u32,
                        turn_count: r.get::<_, i64>(7)?.max(0) as u32,
                        estimated_tokens: r.get::<_, i64>(8)?.max(0) as u32,
                        rollover_threshold_tokens: r.get::<_, i64>(9)?.max(2000) as u32,
                        last_summary_text: r.get(10)?,
                        rolled_over_from_url: r.get(11)?,
                        status: r.get(12)?,
                        updated_at_ms: r.get(13)?,
                    })
                },
            )
            .optional()?;
        Ok(row)
    }

    fn list_web_conversation_sessions_conn(conn: &Connection) -> anyhow::Result<Vec<WebConversationRecord>> {
        let mut stmt = conn.prepare(
            "SELECT session_key, room_id, participant_id, provider, provider_thread_url, cdp_target_id, active_epoch, turn_count, estimated_tokens, rollover_threshold_tokens, last_summary_text, rolled_over_from_url, status, updated_at_ms
             FROM web_conversation_sessions ORDER BY updated_at_ms DESC",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok(WebConversationRecord {
                session_key: r.get(0)?,
                room_id: r.get(1)?,
                participant_id: r.get(2)?,
                provider: r.get(3)?,
                provider_thread_url: r.get(4)?,
                cdp_target_id: r.get(5)?,
                active_epoch: r.get::<_, i64>(6)?.max(1) as u32,
                turn_count: r.get::<_, i64>(7)?.max(0) as u32,
                estimated_tokens: r.get::<_, i64>(8)?.max(0) as u32,
                rollover_threshold_tokens: r.get::<_, i64>(9)?.max(2000) as u32,
                last_summary_text: r.get(10)?,
                rolled_over_from_url: r.get(11)?,
                status: r.get(12)?,
                updated_at_ms: r.get(13)?,
            })
        })?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    pub fn record_local_exchange(
        &self,
        room_id: &str,
        participant_id: &str,
        user_msg_id: &str,
        assistant_msg_id: &str,
        user_text: &str,
        assistant_text: &str,
        attachments_note: &str,
        completed: bool,
    ) -> anyhow::Result<i64> {
        let st = if completed { "completed" } else { "interrupted" };
        self.record_local_exchange_rich(
            room_id,
            participant_id,
            user_msg_id,
            assistant_msg_id,
            user_text,
            assistant_text,
            "",
            attachments_note,
            "[]",
            st,
            "",
            completed,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub fn record_local_exchange_rich(
        &self,
        room_id: &str,
        participant_id: &str,
        user_msg_id: &str,
        assistant_msg_id: &str,
        user_text: &str,
        assistant_text: &str,
        thinking_content: &str,
        attachments_note: &str,
        tool_calls_json: &str,
        generation_status: &str,
        provider_metadata_json: &str,
        completed: bool,
    ) -> anyhow::Result<i64> {
        let conn = self.connect()?;
        let ts = now_ms();
        let status = if completed { "COMPLETED" } else { "INTERRUPTED" };
        conn.execute(
            "INSERT INTO local_conversation_exchanges
             (room_id, participant_id, user_msg_id, assistant_msg_id, user_text, assistant_text, attachments_note, status, created_at_ms, thinking_content, generation_status, tool_calls_json, provider_metadata_json)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
            params![
                room_id,
                participant_id,
                user_msg_id,
                assistant_msg_id,
                user_text,
                assistant_text,
                attachments_note,
                status,
                ts,
                thinking_content,
                generation_status,
                tool_calls_json,
                provider_metadata_json,
            ],
        )?;
        Ok(conn.last_insert_rowid())
    }

    pub fn load_completed_local_exchanges(
        &self,
        room_id: &str,
        participant_id: &str,
    ) -> anyhow::Result<Vec<ExchangeEntry>> {
        let conn = self.connect()?;
        let mut stmt = conn.prepare(
            "SELECT seq, user_msg_id, assistant_msg_id, user_text, assistant_text, attachments_note, created_at_ms
             FROM local_conversation_exchanges
             WHERE room_id = ?1 AND participant_id = ?2 AND status = 'COMPLETED'
             ORDER BY seq ASC",
        )?;
        let rows = stmt.query_map(params![room_id, participant_id], |r| {
            Ok(ExchangeEntry {
                seq: r.get(0)?,
                user_msg_id: r.get(1)?,
                assistant_msg_id: r.get(2)?,
                user_text: r.get(3)?,
                assistant_text: r.get(4)?,
                attachments_note: r.get(5)?,
                created_at_ms: r.get(6)?,
            })
        })?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    /// Persists structured provider authentication & verification metadata without secrets or raw tokens.
    pub fn upsert_provider_auth_record(&self, rec: &PersistedProviderAuthRecord) -> anyhow::Result<()> {
        let conn = self.connect()?;
        let status_str = rec.auth_status.as_str();
        conn.execute(
            "INSERT INTO provider_auth_records
             (provider_id, browser_profile_id, auth_status, last_verified_at_ms, verification_method, verification_attempt_id, session_validity_info, last_verification_result, updated_at_ms)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
             ON CONFLICT(provider_id) DO UPDATE SET
               browser_profile_id = excluded.browser_profile_id,
               auth_status = excluded.auth_status,
               last_verified_at_ms = CASE
                   WHEN excluded.last_verified_at_ms IS NOT NULL THEN excluded.last_verified_at_ms
                   WHEN excluded.auth_status != 'Authenticated' THEN NULL
                   ELSE provider_auth_records.last_verified_at_ms
               END,
               verification_method = excluded.verification_method,
               verification_attempt_id = excluded.verification_attempt_id,
               session_validity_info = excluded.session_validity_info,
               last_verification_result = excluded.last_verification_result,
               updated_at_ms = excluded.updated_at_ms",
            params![
                rec.provider_id,
                rec.browser_profile_id,
                status_str,
                rec.last_verified_at_ms,
                rec.verification_method,
                rec.verification_attempt_id,
                rec.session_validity_info,
                rec.last_verification_result,
                rec.updated_at_ms,
            ],
        )?;
        Ok(())
    }

    pub fn load_provider_auth_records(&self) -> anyhow::Result<Vec<PersistedProviderAuthRecord>> {
        let conn = self.connect()?;
        let mut stmt = conn.prepare(
            "SELECT provider_id, browser_profile_id, auth_status, last_verified_at_ms, verification_method, verification_attempt_id, session_validity_info, last_verification_result, updated_at_ms
             FROM provider_auth_records",
        )?;
        let rows = stmt.query_map([], |r| {
            let status_raw: String = r.get(2)?;
            Ok(PersistedProviderAuthRecord {
                provider_id: r.get(0)?,
                browser_profile_id: r.get(1)?,
                auth_status: ProviderAuthState::from_persisted_str(&status_raw),
                last_verified_at_ms: r.get(3)?,
                verification_method: r.get(4)?,
                verification_attempt_id: r.get(5)?,
                session_validity_info: r.get(6)?,
                last_verification_result: r.get(7)?,
                updated_at_ms: r.get(8)?,
            })
        })?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    /// Reconciles persisted auth metadata against live profile cookie inspection on startup.
    /// Never blindly trusts `Authenticated` without valid non-guest session proof, and never
    /// promotes cancelled or locked profiles to `Authenticated`.
    pub fn reconcile_startup_auth_state(
        persisted: Option<&PersistedProviderAuthRecord>,
        cookie_eval: ProviderAuthState,
        db_locked: bool,
    ) -> (ProviderAuthState, &'static str) {
        if db_locked {
            return (
                ProviderAuthState::VerificationPending,
                "startup_profile_locked_pending_live_verification",
            );
        }
        if cookie_eval == ProviderAuthState::SessionExpired {
            return (
                ProviderAuthState::SessionExpired,
                "expired_provider_session_tokens",
            );
        }
        if cookie_eval != ProviderAuthState::Authenticated {
            return match persisted.map(|p| p.auth_status) {
                Some(ProviderAuthState::LoginCancelled) => (
                    ProviderAuthState::LoginCancelled,
                    "persisted_login_cancelled_unauthenticated",
                ),
                Some(ProviderAuthState::AuthenticationFailed) => (
                    ProviderAuthState::AuthenticationFailed,
                    "persisted_auth_failed_unauthenticated",
                ),
                _ => (
                    ProviderAuthState::LoginRequired,
                    "no_verified_provider_session_cookies",
                ),
            };
        }
        if let Some(p) = persisted {
            if matches!(
                p.auth_status,
                ProviderAuthState::LoginCancelled | ProviderAuthState::AuthenticationFailed
            ) && p.last_verified_at_ms.is_none()
            {
                return (
                    p.auth_status,
                    "cancelled_or_failed_attempt_never_restored_as_verified",
                );
            }
            return (
                ProviderAuthState::Authenticated,
                "revalidated_persisted_session_with_profile_tokens",
            );
        }
        (
            ProviderAuthState::Authenticated,
            "validated_profile_auth_cookies",
        )
    }
}

/// Replace a small preference file only after the complete new value reaches disk.
fn atomic_write_preferences(path: &Path, bytes: &[u8]) -> anyhow::Result<()> {
    use std::io::Write;
    let temporary = path.with_extension("tmp");
    let mut file = std::fs::File::create(&temporary)?;
    file.write_all(bytes)?;
    file.sync_all()?;
    drop(file);
    std::fs::rename(&temporary, path)?;
    Ok(())
}

enum PreferenceWrite {
    Ui(PersistedUiPrefs),
    Bounds(PathBuf, PersistedWindowBounds),
    Flush(tokio::sync::oneshot::Sender<()>),
}

fn preference_writer() -> &'static std::sync::mpsc::Sender<PreferenceWrite> {
    static WRITER: std::sync::OnceLock<std::sync::mpsc::Sender<PreferenceWrite>> = std::sync::OnceLock::new();
    WRITER.get_or_init(|| {
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            while let Ok(first) = rx.recv() {
                let mut prefs = None;
                let mut bounds = None;
                let mut acknowledgements = Vec::new();
                for request in std::iter::once(first).chain(rx.try_iter()) {
                    match request {
                        PreferenceWrite::Ui(value) => prefs = Some(value),
                        PreferenceWrite::Bounds(path, value) => bounds = Some((path, value)),
                        PreferenceWrite::Flush(done) => acknowledgements.push(done),
                    }
                }
                if let Some(prefs) = prefs {
                    if let Err(e) = save_ui_prefs_to_path(&ui_prefs_file_path(), &prefs) { eprintln!("Cannot save UI preferences: {e}"); }
                }
                if let Some((path, bounds)) = bounds {
                    if let Err(e) = save_window_bounds_to_path(&path, &bounds) { eprintln!("Cannot save geometry: {e}"); }
                }
                for done in acknowledgements { let _ = done.send(()); }
            }
        });
        tx
    })
}

pub fn queue_ui_preferences(prefs: PersistedUiPrefs) {
    let _ = preference_writer().send(PreferenceWrite::Ui(prefs));
}

pub fn queue_window_bounds(path: PathBuf, bounds: PersistedWindowBounds) {
    let _ = preference_writer().send(PreferenceWrite::Bounds(path, bounds));
}

pub async fn flush_preferences() {
    let (tx, rx) = tokio::sync::oneshot::channel();
    if preference_writer().send(PreferenceWrite::Flush(tx)).is_ok() { let _ = rx.await; }
}
