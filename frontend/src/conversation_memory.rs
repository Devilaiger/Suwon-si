use std::path::{Path, PathBuf};
use serde::{Deserialize, Serialize};

use crate::persistence::now_ms;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExchangeEntry {
    pub seq: i64,
    pub user_msg_id: String,
    pub assistant_msg_id: String,
    pub user_text: String,
    pub assistant_text: String,
    pub attachments_note: String,
    pub created_at_ms: i64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct SummaryMetadata {
    pub version: u32,
    pub room_id: String,
    pub participant_id: String,
    pub model_id: String,
    pub model_context_limit: u32,
    pub updated_at_ms: i64,
    pub last_summarized_seq: i64,
    pub total_exchanges_seen: usize,
    pub retained_recent_exchanges: usize,
    pub estimated_summary_tokens: usize,
    pub rollover_count: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LocalSummarySnapshot {
    pub room_id: String,
    pub participant_id: String,
    pub summary_md: String,
    pub metadata: SummaryMetadata,
    pub summary_path: String,
    pub metadata_path: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WebConversationRecord {
    pub session_key: String, // "<room_id>::<participant_id>"
    pub room_id: String,
    pub participant_id: String,
    pub provider: String,
    pub provider_thread_url: String,
    pub cdp_target_id: String,
    pub active_epoch: u32,
    pub turn_count: u32,
    pub estimated_tokens: u32,
    pub rollover_threshold_tokens: u32,
    pub last_summary_text: String,
    pub rolled_over_from_url: String,
    pub status: String,
    pub updated_at_ms: i64,
}

impl WebConversationRecord {
    pub fn make_key(room_id: &str, participant_id: &str) -> String {
        format!("{}::{}", room_id.trim(), participant_id.trim())
    }

    pub fn new(room_id: &str, participant_id: &str, provider: &str, threshold_tokens: u32) -> Self {
        Self {
            session_key: Self::make_key(room_id, participant_id),
            room_id: room_id.to_string(),
            participant_id: participant_id.to_string(),
            provider: provider.to_string(),
            provider_thread_url: String::new(),
            cdp_target_id: String::new(),
            active_epoch: 1,
            turn_count: 0,
            estimated_tokens: 0,
            rollover_threshold_tokens: threshold_tokens.max(2000),
            last_summary_text: String::new(),
            rolled_over_from_url: String::new(),
            status: "Ready".into(),
            updated_at_ms: now_ms(),
        }
    }
}

pub fn sanitize_path_segment(raw: &str) -> String {
    let clean: String = raw
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let trimmed = clean.trim_matches('_');
    if trimmed.is_empty() {
        "default".into()
    } else {
        trimmed.chars().take(72).collect()
    }
}

pub fn local_context_dir(base_storage_dir: &Path, room_id: &str, participant_id: &str) -> PathBuf {
    base_storage_dir
        .join("conversations")
        .join(sanitize_path_segment(room_id))
        .join("agents")
        .join(sanitize_path_segment(participant_id))
        .join("context")
}

pub fn default_app_data_root() -> PathBuf {
    PathBuf::from(".app_data")
}

pub fn estimate_tokens(text: &str) -> usize {
    if text.is_empty() {
        0
    } else {
        (text.chars().count() as f64 / 3.5).ceil() as usize
    }
}

pub fn atomic_write_file(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let tmp = path.with_extension(format!(
        "{}.tmp",
        path.extension().and_then(|e| e.to_str()).unwrap_or("dat")
    ));
    {
        use std::io::Write;
        let mut f = std::fs::File::create(&tmp)?;
        f.write_all(bytes)?;
        f.sync_all()?;
    }
    std::fs::rename(&tmp, path)?;
    Ok(())
}

pub fn load_local_summary_snapshot(
    base_storage_dir: &Path,
    room_id: &str,
    participant_id: &str,
) -> Option<LocalSummarySnapshot> {
    let dir = local_context_dir(base_storage_dir, room_id, participant_id);
    let md_path = dir.join("conversation_summary.md");
    let meta_path = dir.join("summary_metadata.json");
    if !md_path.is_file() && !meta_path.is_file() {
        return None;
    }
    let summary_md = std::fs::read_to_string(&md_path).unwrap_or_default();
    let metadata = std::fs::read_to_string(&meta_path)
        .ok()
        .and_then(|s| serde_json::from_str::<SummaryMetadata>(&s).ok())
        .unwrap_or_else(|| SummaryMetadata {
            room_id: room_id.to_string(),
            participant_id: participant_id.to_string(),
            ..Default::default()
        });
    Some(LocalSummarySnapshot {
        room_id: room_id.to_string(),
        participant_id: participant_id.to_string(),
        summary_md,
        metadata,
        summary_path: md_path.to_string_lossy().to_string(),
        metadata_path: meta_path.to_string_lossy().to_string(),
    })
}

pub fn save_local_summary_snapshot(
    base_storage_dir: &Path,
    room_id: &str,
    participant_id: &str,
    summary_md: &str,
    metadata: &SummaryMetadata,
) -> Result<LocalSummarySnapshot, String> {
    let dir = local_context_dir(base_storage_dir, room_id, participant_id);
    let md_path = dir.join("conversation_summary.md");
    let meta_path = dir.join("summary_metadata.json");
    atomic_write_file(&md_path, summary_md.as_bytes())
        .map_err(|e| format!("Failed writing conversation_summary.md: {}", e))?;
    let meta_json = serde_json::to_string_pretty(metadata)
        .map_err(|e| format!("Failed serializing summary metadata: {}", e))?;
    atomic_write_file(&meta_path, meta_json.as_bytes())
        .map_err(|e| format!("Failed writing summary_metadata.json: {}", e))?;
    Ok(LocalSummarySnapshot {
        room_id: room_id.to_string(),
        participant_id: participant_id.to_string(),
        summary_md: summary_md.to_string(),
        metadata: metadata.clone(),
        summary_path: md_path.to_string_lossy().to_string(),
        metadata_path: meta_path.to_string_lossy().to_string(),
    })
}

/// Deterministic structured Markdown merger for older exchanges when rolling outside the 4-exchange verbatim window
/// (used both offline and as guaranteed fallback if LLM summarization call cannot run).
pub fn merge_exchanges_into_markdown(
    prior_summary_md: &str,
    newly_aged_exchanges: &[ExchangeEntry],
    room_title: &str,
    agent_name: &str,
    version: u32,
) -> String {
    if newly_aged_exchanges.is_empty() && !prior_summary_md.trim().is_empty() {
        return prior_summary_md.to_string();
    }

    let mut topic_lines = Vec::new();
    let mut facts_decisions = Vec::new();
    let mut prefs_constraints = Vec::new();
    let mut files_discussed = Vec::new();
    let mut open_tasks = Vec::new();

    // Preserve previous bullet items concisely while keeping bounded summary length
    let mut cur_sec = "";
    for line in prior_summary_md.lines() {
        let tr = line.trim();
        if tr.starts_with("## ") {
            cur_sec = tr;
            continue;
        }
        if !tr.starts_with("- ") {
            continue;
        }
        let item = tr.to_string();
        match cur_sec {
            "## Topic & Goal" => topic_lines.push(item),
            "## Key Facts & Decisions" => facts_decisions.push(item),
            "## User Preferences & Constraints" => prefs_constraints.push(item),
            "## Files & Entities Discussed" => files_discussed.push(item),
            "## Open Tasks & Unresolved Questions" => open_tasks.push(item),
            _ => facts_decisions.push(item),
        }
    }

    for ex in newly_aged_exchanges {
        let user_short: String = ex.user_text.replace('\n', " ").chars().take(180).collect();
        let ai_short: String = ex.assistant_text.replace('\n', " ").chars().take(220).collect();
        let low = ex.user_text.to_lowercase();

        if topic_lines.is_empty() && !user_short.trim().is_empty() {
            topic_lines.push(format!("- Initial focus: {}", user_short.trim()));
        }
        if low.contains("must") || low.contains("prefer") || low.contains("never") || low.contains("always") || low.contains("only") {
            prefs_constraints.push(format!("- Exchange #{}: {}", ex.seq, user_short.trim()));
        }
        if !ex.attachments_note.trim().is_empty() {
            files_discussed.push(format!("- {}", ex.attachments_note.trim()));
        }
        if ex.user_text.contains('?') {
            let status_ans = if ai_short.trim().is_empty() {
                "pending".to_string()
            } else {
                format!("addressed ({})", ai_short.trim().chars().take(120).collect::<String>())
            };
            open_tasks.push(format!("- Q(#{}): {} -> {}", ex.seq, user_short.trim().chars().take(100).collect::<String>(), status_ans));
        }
        facts_decisions.push(format!(
            "- [Turn #{}] User: {} | {}: {}",
            ex.seq,
            user_short.trim(),
            agent_name,
            ai_short.trim()
        ));
    }

    // Keep each section bounded to avoid unbounded growth across long sessions
    let clamp = |mut v: Vec<String>, max_n: usize| -> Vec<String> {
        let mut deduped = Vec::new();
        for item in v.drain(..) {
            if !deduped.contains(&item) {
                deduped.push(item);
            }
        }
        if deduped.len() > max_n {
            deduped.drain(..deduped.len() - max_n);
        }
        deduped
    };

    let topics = clamp(topic_lines, 4);
    let facts = clamp(facts_decisions, 12);
    let prefs = clamp(prefs_constraints, 6);
    let files = clamp(files_discussed, 10);
    let open = clamp(open_tasks, 6);

    let fmt_list = |items: Vec<String>, empty_msg: &str| -> String {
        if items.is_empty() {
            format!("- {}\n", empty_msg)
        } else {
            format!("{}\n", items.join("\n"))
        }
    };

    format!(
        "# Conversation Memory — {} ({}) [v{}]\n\n\
        ## Topic & Goal\n{}\n\
        ## Key Facts & Decisions\n{}\n\
        ## User Preferences & Constraints\n{}\n\
        ## Files & Entities Discussed\n{}\n\
        ## Open Tasks & Unresolved Questions\n{}",
        room_title,
        agent_name,
        version,
        fmt_list(topics, "Ongoing discussion in room"),
        fmt_list(facts, "None recorded yet"),
        fmt_list(prefs, "None explicitly specified"),
        fmt_list(files, "None attached yet"),
        fmt_list(open, "None open"),
    )
}

pub const LOCAL_VERBATIM_EXCHANGE_WINDOW: usize = 4;

/// Builds bounded message list for local model inference:
/// [system_prompt + rolled summary (if any)] + [up to 4 latest completed exchanges verbatim] + [current user turn].
/// Automatically respects `model_context_limit` so older/huge summaries or exceeding verbatim turns get compacted rather than failing.
pub fn assemble_local_prompt_window(
    base_storage_dir: &Path,
    room_id: &str,
    room_title: &str,
    participant_id: &str,
    agent_name: &str,
    model_id: &str,
    model_context_limit: u32,
    completed_exchanges: &[ExchangeEntry],
) -> (Option<String>, Vec<(String, String)>, Option<LocalSummarySnapshot>) {
    let existing = load_local_summary_snapshot(base_storage_dir, room_id, participant_id);
    let mut summary_md = existing
        .as_ref()
        .map(|s| s.summary_md.clone())
        .unwrap_or_default();
    let mut meta = existing
        .as_ref()
        .map(|s| s.metadata.clone())
        .unwrap_or_else(|| SummaryMetadata {
            version: 0,
            room_id: room_id.to_string(),
            participant_id: participant_id.to_string(),
            model_id: model_id.to_string(),
            model_context_limit,
            ..Default::default()
        });

    let split_idx = completed_exchanges.len().saturating_sub(LOCAL_VERBATIM_EXCHANGE_WINDOW);
    let older = &completed_exchanges[..split_idx];
    let recent = &completed_exchanges[split_idx..];

    let uncompacted: Vec<ExchangeEntry> = older
        .iter()
        .filter(|e| e.seq > meta.last_summarized_seq)
        .cloned()
        .collect();

    let mut updated_snapshot = existing;
    if !uncompacted.is_empty() {
        let next_ver = meta.version.saturating_add(1).max(1);
        summary_md = merge_exchanges_into_markdown(
            &summary_md,
            &uncompacted,
            room_title,
            agent_name,
            next_ver,
        );
        if let Some(last) = uncompacted.last() {
            meta.last_summarized_seq = last.seq;
        }
        meta.version = next_ver;
        meta.model_id = model_id.to_string();
        meta.model_context_limit = model_context_limit;
        meta.total_exchanges_seen = completed_exchanges.len();
        meta.retained_recent_exchanges = recent.len();
        meta.estimated_summary_tokens = estimate_tokens(&summary_md);
        meta.updated_at_ms = now_ms();
        if let Ok(snap) = save_local_summary_snapshot(
            base_storage_dir,
            room_id,
            participant_id,
            &summary_md,
            &meta,
        ) {
            updated_snapshot = Some(snap);
        }
    }

    // Check context budget: reserve at least ~35% for current prompt + model reply
    let budget_tokens = ((model_context_limit as usize) * 60) / 100;
    let mut history_pairs: Vec<(String, String)> = Vec::new();
    for ex in recent {
        history_pairs.push(("user".into(), ex.user_text.clone()));
        if !ex.assistant_text.trim().is_empty() {
            history_pairs.push(("assistant".into(), ex.assistant_text.clone()));
        }
    }

    let summary_tokens = estimate_tokens(&summary_md);
    let mut history_tokens: usize = history_pairs.iter().map(|(_, t)| estimate_tokens(t)).sum();
    // If small model window is tighter than 4 full exchanges + summary, fold oldest pair into summary & trim cleanly
    while summary_tokens + history_tokens > budget_tokens && history_pairs.len() >= 2 {
        history_pairs.remove(0);
        history_pairs.remove(0);
        history_tokens = history_pairs.iter().map(|(_, t)| estimate_tokens(t)).sum();
    }

    let summary_opt = if summary_md.trim().is_empty() {
        None
    } else {
        Some(summary_md)
    };
    (summary_opt, history_pairs, updated_snapshot)
}

/// Builds a concise rollover continuity prompt for web agents from full room transcript.
pub fn build_web_rollover_summary(
    room_title: &str,
    agent_name: &str,
    history_messages: &[(String, String)],
    epoch: u32,
) -> String {
    let mut lines = Vec::new();
    let total = history_messages.len();
    let keep_start = total.saturating_sub(14);
    if keep_start > 0 {
        // Compress earlier points briefly
        let early: Vec<String> = history_messages[..keep_start]
            .iter()
            .take(6)
            .map(|(role, txt)| format!("- {}: {}", role, txt.replace('\n', " ").chars().take(120).collect::<String>()))
            .collect();
        lines.push("Earlier context:".to_string());
        lines.extend(early);
    }
    lines.push("Recent exchanges:".to_string());
    for (role, txt) in &history_messages[keep_start..] {
        lines.push(format!(
            "- {}: {}",
            role,
            txt.replace('\n', " ").chars().take(240).collect::<String>()
        ));
    }

    format!(
        "[Internal Session Continuity Handoff — Room: #{} | Agent: {} | New Thread Epoch #{}]\n\
        Continuing our prior discussion seamlessly. Do not mention this handoff block unless asked.\n\n{}",
        room_title,
        agent_name,
        epoch,
        lines.join("\n")
    )
}
