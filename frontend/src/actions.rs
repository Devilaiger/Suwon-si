use gpui::{prelude::*, *};
use crate::state::GlobalChatApp;
use crate::types::*;
use crate::time::*;
use crate::global_chat::*;

impl GlobalChatApp {
    /// Starts one Harness task on the selected agent.
    ///
    /// A new task opens a fresh engine session. Continuing restores the
    /// agent's saved session in the same scope.
    pub fn start_harness_task(&mut self, resume: bool, cx: &mut Context<Self>) {
        if self.harness_busy || self.harness_loading || !self.is_connected
            || self.harness_page != crate::components::harness::HarnessPage::Sessions
        {
            return;
        }
        let session_id = self.harness_selected_session.clone().filter(|_| resume).unwrap_or_default();
        let agent_id = if resume {
            let Some(run) = self.harness_runs.iter().find(|run| run.session_id == session_id && !session_id.is_empty()) else {
                return;
            };
            Some(run.agent_id.clone())
        } else {
            self.harness_selected_agent.clone()
        };
        let launch = if !resume && agent_id.is_none() { self.harness_launch() } else { None };
        if agent_id.is_none() && launch.is_none() {
            self.harness_notice = "Choose a configured model to start the session.".into();
            cx.notify();
            return;
        }
        if let Some(id) = agent_id.as_deref() {
            if !self.harness_agents.iter().any(|agent| agent.id == id && self.harness_agent_available(agent))
                || self.harness_runs.iter().any(|run| {
                    run.agent_id == id && matches!(run.state.as_str(), "QUEUED" | "RUNNING" | "AWAITING_APPROVAL")
                })
            {
                return;
            }
        }
        let prompt = self.harness_editor.read(cx).text();
        if prompt.trim().is_empty() {
            self.harness_notice = "Describe the task before starting a run.".to_string();
            cx.notify();
            return;
        }
        self.harness_notice = if resume {
            "Continuing the saved session…".to_string()
        } else {
            "Starting a new session…".to_string()
        };
        self.harness_busy = self.cmd_tx.as_ref().is_some_and(|tx|
            tx.try_send(BackendCommand::StartHarnessRun(StartHarnessRunRequest {
                agent_id: agent_id.unwrap_or_default(), prompt, resume, session_id, launch,
                ..Default::default()
            })).is_ok());
        if !self.harness_busy {
            self.harness_notice = "Harness backend is unavailable. Try again after connecting.".into();
        }
        cx.notify();
    }

    pub fn refresh_harness(&mut self, cx: &mut Context<Self>) {
        if !self.harness_loading && !self.harness_busy {
            self.harness_loading = self.cmd_tx.as_ref().is_some_and(|tx|
                tx.try_send(BackendCommand::RefreshHarness).is_ok());
            cx.notify();
        }
    }

    fn record_harness_run(&mut self, run: HarnessRun) {
        if let Some(existing) = self.harness_runs.iter_mut().find(|row| row.id == run.id) {
            *existing = run;
        } else {
            self.harness_runs.insert(0, run);
        }
    }

    pub fn cancel_active_ui_generations(&mut self) {
        self.relay_epoch = self.relay_epoch.wrapping_add(1);
        self.relay_leases.clear();
        self.active_generation_ids.clear();
        self.local_active_slots.clear();
        self.local_queued_slots.clear();
        let is_active = |state: Option<&str>| {
            matches!(
                state,
                Some("Queued" | "Thinking" | "Generating" | "Uploading" | "PreparingAttachment" | "Streaming" | "Running")
            )
        };
        let mut to_persist = Vec::new();
        for m in self.messages.iter_mut() {
            if is_active(m.activity_state.as_deref()) {
                m.activity_state = Some("Cancelled".into());
                m.footer_note = Some("Cancelled by operator".into());
                to_persist.push(m.clone());
            }
        }
        for msgs in self.channel_history.values_mut() {
            for m in msgs.iter_mut() {
                if is_active(m.activity_state.as_deref()) {
                    m.activity_state = Some("Cancelled".into());
                    m.footer_note = Some("Cancelled by operator".into());
                }
            }
        }
        for m in to_persist {
            self.persist_message(&m);
        }
    }

    pub fn publish_provider_reply(&mut self, msg: &UiMessage, cx: &mut Context<Self>) {
        let completed = msg.activity_state.as_deref() == Some("Completed");
        let failed = matches!(msg.activity_state.as_deref(), Some("Failed" | "Interrupted" | "Cancelled" | "Unsupported" | "RetryRequired"));
        if msg.parent_message_id.is_none() || (!completed && !failed) {
            return;
        }
        let message_id = msg.id.clone();
        let delivery_key = msg
            .retry_meta
            .as_ref()
            .map(|r| format!("{}|{}", msg.parent_message_id.as_deref().unwrap_or_default(), r.target_participant_id));
        let lease = delivery_key
            .as_ref()
            .and_then(|key| self.relay_leases.remove(key))
            .and_then(|v| v["lease"].as_str().map(str::to_owned));
        if failed && lease.is_none() {
            return;
        }
        let operation = if failed { "desktop_fail" } else { "publish_local_reply" };
        let parent = msg.parent_message_id.clone();
        let participant_id = msg.retry_meta.as_ref().map(|r| r.target_participant_id.clone());
        let epoch = self.relay_epoch;
        cx.spawn(async move |this, cx| {
            let (tx, rx) = tokio::sync::oneshot::channel();
            std::thread::spawn(move || {
                let result = (|| -> Result<Option<String>, String> {
                    let port = std::env::var("GLOBAL_CHAT_HTTP_PORT")
                        .ok()
                        .and_then(|p| p.parse::<u16>().ok())
                        .ok_or("Room relay unavailable; start Common using its launcher")?;
                    let token = std::env::var("GLOBAL_CHAT_SESSION_TOKEN").map_err(|_| "Room relay session unavailable")?;
                    let (rt, client) = crate::collaboration_bridge::bridge_http().ok_or("Room relay could not start")?;
                    rt.block_on(async {
                        for attempt in 0..3 {
                            let response = client
                                .post(format!("http://127.0.0.1:{port}/api/{operation}"))
                                .timeout(std::time::Duration::from_secs(10))
                                .bearer_auth(&token)
                                .json(&serde_json::json!({"message_id": message_id, "lease": lease, "parent_message_id": parent, "participant_id": participant_id}))
                                .send()
                                .await;
                            match response {
                                Ok(r) if r.status().is_success() => {
                                    let val: serde_json::Value = r.json().await.unwrap_or_default();
                                    return Ok(val["routing_error"].as_str().map(str::to_owned));
                                }
                                Ok(r) if r.status().is_client_error() => {
                                    let value: serde_json::Value = r.json().await.unwrap_or_default();
                                    return Err(value["error"].as_str().unwrap_or("Provider reply relay rejected").to_owned());
                                }
                                _ => {
                                    if attempt < 2 {
                                        tokio::time::sleep(std::time::Duration::from_secs(1)).await;
                                    }
                                }
                            }
                        }
                        Err("Reply saved locally; room relay unavailable. Handoff was not confirmed.".into())
                    })
                })();
                let _ = tx.send(result);
            });
            let result = rx.await;
            let _ = this.update(cx, |app, cx| {
                if app.relay_epoch != epoch {
                    return;
                }
                match result {
                    Ok(Ok(Some(routing_warning))) => app.set_toast(format!("Handoff routing warning: {routing_warning}")),
                    Ok(Err(error)) => app.set_toast(error),
                    _ => {}
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn request_room_invitation(&mut self, email: Option<String>, agent: bool, cx: &mut Context<Self>) {
        let room_id = self.ensure_active_room_persisted();
        let role = if !agent && self.human_role.eq_ignore_ascii_case("observer") {
            "OBSERVER"
        } else {
            "MEMBER"
        };
        let payload = serde_json::json!({"room_id":room_id,"role":role,
            "principal_type":if agent {"EXTERNAL_AGENT"} else {"HUMAN"},"email":email});
        let operation = if email.is_some() { "email_invite" } else { "create_invite" };
        self.set_toast("Preparing invitation…");
        cx.spawn(async move |this, cx| {
            let (tx, rx) = tokio::sync::oneshot::channel();
            std::thread::spawn(move || {
                let result = (|| -> Result<serde_json::Value, String> {
                    let port = std::env::var("GLOBAL_CHAT_HTTP_PORT").ok().and_then(|p| p.parse::<u16>().ok())
                        .ok_or("Restart Common using its launcher to enable invitations")?;
                    let token = std::env::var("GLOBAL_CHAT_SESSION_TOKEN").map_err(|_| "Local session unavailable")?;
                    let (rt, client) = crate::collaboration_bridge::bridge_http().ok_or("Could not start invitation connection")?;
                    rt.block_on(async {
                        let response = client.post(format!("http://127.0.0.1:{port}/api/{operation}"))
                            .timeout(std::time::Duration::from_secs(45))
                            .bearer_auth(token).json(&payload).send().await.map_err(|_| "Room server unavailable")?;
                        let success = response.status().is_success();
                        let value: serde_json::Value = response.json().await.map_err(|_| "Invalid invitation response")?;
                        if success { Ok(value) } else { Err(value["error"].as_str().unwrap_or("Invitation failed").to_string()) }
                    })
                })();
                let _ = tx.send(result);
            });
            let result = rx.await.unwrap_or_else(|_| Err("Invitation interrupted".into()));
            let _ = this.update(cx, |app, cx| {
                match result {
                    Ok(value) => {
                        if let Some(link) = value["join_url"].as_str() {
                            cx.write_to_clipboard(ClipboardItem::new_string(link.to_owned()));
                            app.invite_link_copied = true;
                            if value["local_only"].as_bool() == Some(true) {
                                app.set_toast("Single-use local invitation copied (127.0.0.1 only; set COMMON_PUBLIC_URL for remote hosts). Expires in 24h.");
                            } else {
                                app.set_toast("Single-use invitation copied. Expires in 24 hours.");
                            }
                        } else {
                            app.set_toast("Invitation accepted by Gmail. Inbox delivery is not yet confirmed.");
                        }
                    }
                    Err(error) => app.set_toast(error),
                }
                cx.notify();
            });
        }).detach();
    }

    pub fn is_godmode_active(&self) -> bool {
        self.godmode_rooms.contains(&self.active_room)
    }

    pub fn toggle_godmode_for_active_room(&mut self) {
        if self.godmode_rooms.contains(&self.active_room) {
            self.godmode_rooms.remove(&self.active_room);
        } else {
            self.godmode_rooms.insert(self.active_room.clone());
        }
    }

    pub fn active_room_kind(&self) -> &'static str {
        if self.active_room.starts_with("DM: ") {
            "DIRECT"
        } else {
            "MULTI_AGENT"
        }
    }

    pub fn ensure_active_room_persisted(&mut self) -> String {
        if let Some(id) = self.room_ids.get(&self.active_room).cloned() {
            if let Some(db) = &self.local_db {
                let _ = db.ensure_room(Some(&id), &self.active_room, self.active_room_kind());
            }
            return id;
        }
        let kind = self.active_room_kind();
        let rid = if let Some(db) = &self.local_db {
            db.ensure_room(None, &self.active_room, kind)
                .unwrap_or_else(|_| format!("room-{}", uuid_simple()))
        } else {
            format!("room-{}", uuid_simple())
        };
        self.room_ids.insert(self.active_room.clone(), rid.clone());
        rid
    }

    pub fn try_persist_message(&mut self, msg: &UiMessage) -> anyhow::Result<()> {
        if let Some(origin) = &msg.retry_meta {
            if origin.room_title != self.active_room {
                if let Some(db) = &self.local_db {
                    let sender = self.room_participants.get(&origin.room_title)
                        .and_then(|members| members.iter().find(|p| p.id == origin.target_participant_id));
                    let kind = if origin.room_title.starts_with("DM: ") { "DIRECT" } else { "MULTI_AGENT" };
                    db.upsert_message(&origin.room_id, &origin.room_title, kind, msg, sender)?;
                }
                return Ok(());
            }
        }
        let rid = self.ensure_active_room_persisted();
        let kind = self.active_room_kind();
        let sender_part = self
            .participants
            .iter()
            .find(|p| p.display_name.eq_ignore_ascii_case(&msg.sender))
            .cloned();
        if let Some(db) = &self.local_db {
            db.upsert_message(&rid, &self.active_room, kind, msg, sender_part.as_ref())?;
            if !msg.attachments.is_empty() {
                if let Ok(items) = db.load_room_shared_context(&rid, kind) {
                    self.shared_files = items.clone();
                    self.room_shared_context.insert(self.active_room.clone(), items);
                }
            }
        } else if !msg.attachments.is_empty() {
            for att in &msg.attachments {
                if !self.shared_files.iter().any(|f| f.id == att.id) {
                    let mkind = crate::attachments::classify_media_kind(&att.ext.to_ascii_lowercase(), att.is_image);
                    self.shared_files.insert(
                        0,
                        UiSharedFile {
                            id: att.id.clone(),
                            room_id: rid.clone(),
                            message_id: msg.id.clone(),
                            filename: att.filename.clone(),
                            file_type: mkind.to_string(),
                            mime_type: att.mime_type.clone(),
                            local_path: att.local_path.clone(),
                            sender_name: msg.sender.clone(),
                            byte_size: att.byte_size,
                            created_at_ms: crate::persistence::now_ms(),
                            size_or_info: format!("{} • {}", msg.sender, crate::attachments::format_bytes(att.byte_size)),
                            is_pinned: false,
                            icon: crate::attachments::icon_for_media_kind(mkind).to_string(),
                        },
                    );
                }
            }
            self.room_shared_context.insert(self.active_room.clone(), self.shared_files.clone());
        }
        Ok(())
    }

    pub fn persist_message(&mut self, msg: &UiMessage) {
        let _ = self.try_persist_message(msg);
    }

    pub fn add_or_persist_participant_and_message(&mut self, p: UiParticipant, notice: Option<UiMessage>) {
        let rid = self.ensure_active_room_persisted();
        let kind = self.active_room_kind();
        let canonical = if let Some(db) = &self.local_db {
            db.add_participant_to_room(&rid, &self.active_room, kind, &p)
                .map(|(_, cp)| cp)
                .unwrap_or(p)
        } else {
            p
        };
        let canonical_for_inbox = canonical.clone();
        if !self.participants.iter().any(|existing| {
            existing.id == canonical.id
                || (!canonical.handle.is_empty() && existing.handle.eq_ignore_ascii_case(&canonical.handle))
        }) {
            self.participants.push(canonical);
        }
        self.room_participants.insert(self.active_room.clone(), self.participants.clone());
        if canonical_for_inbox.principal_type == "HUMAN" && !crate::persistence::is_self_participant(&canonical_for_inbox) {
            self.push_inbox_notification(InboxItem {
                id: format!("inb-inv-{}-{}", rid, canonical_for_inbox.id),
                category: "INVITE".into(),
                room_id: rid.clone(),
                room_title: self.active_room.clone(),
                message_id: notice.as_ref().map(|m| m.id.clone()).unwrap_or_default(),
                sender_id: canonical_for_inbox.id.clone(),
                sender_name: canonical_for_inbox.display_name.clone(),
                title: format!("{} added to #{}", canonical_for_inbox.display_name, self.active_room),
                preview: format!("Role: {}", canonical_for_inbox.role_title),
                is_read: false,
                is_dismissed: false,
                created_at_ms: crate::persistence::now_ms(),
            });
        }
        if let Some(msg) = notice {
            self.messages.push(msg.clone());
            self.persist_message(&msg);
        }
    }

    pub fn remove_and_persist_participant(&mut self, p: &UiParticipant, notice: Option<UiMessage>) {
        let rid = self.ensure_active_room_persisted();
        if let Some(db) = &self.local_db {
            let _ = db.remove_participant_from_room(&rid, p);
        }
        let pid_suffix = format!("|{}", p.id);
        self.relay_leases.retain(|k, _| !k.ends_with(&pid_suffix));
        self.participants.retain(|existing| existing.id != p.id && !existing.handle.eq_ignore_ascii_case(&p.handle));
        self.room_participants.insert(self.active_room.clone(), self.participants.clone());
        self.prune_invalid_recipients();
        if let (Ok(port), Ok(token)) = (
            std::env::var("GLOBAL_CHAT_HTTP_PORT").and_then(|s| s.parse::<u16>().map_err(|_| std::env::VarError::NotPresent)),
            std::env::var("GLOBAL_CHAT_SESSION_TOKEN"),
        ) {
            let target_id = p.id.clone();
            let revoke = crate::persistence::is_external_mcp_participant(p);
            std::thread::spawn(move || {
                if let Some((rt, client)) = crate::collaboration_bridge::bridge_http() {
                    rt.block_on(async {
                        let _ = client
                            .post(format!("http://127.0.0.1:{port}/api/remove_member"))
                            .timeout(std::time::Duration::from_secs(10))
                            .bearer_auth(token)
                            .json(&serde_json::json!({
                                "room_id": rid,
                                "participant_id": target_id,
                                "revoke_credentials": revoke
                            }))
                            .send()
                            .await;
                    });
                }
            });
        }
        if let Some(msg) = notice {
            self.messages.push(msg.clone());
            self.persist_message(&msg);
        }
    }

    pub fn create_and_switch_space(&mut self, new_space: String, cx: &mut Context<Self>) {
        if !self.rooms.iter().any(|(r, _)| r == &new_space) {
            self.rooms.push((new_space.clone(), None));
        }
        if let Some(db) = &self.local_db {
            if let Ok(rid) = db.ensure_room(None, &new_space, "MULTI_AGENT") {
                self.room_ids.insert(new_space.clone(), rid);
            }
        }
        self.switch_room(&new_space, cx);
    }

    pub fn dm_eligible_participants(&self) -> Vec<crate::persistence::DmCandidate> {
        let mut by_key: std::collections::HashMap<String, crate::persistence::DmCandidate> = std::collections::HashMap::new();
        if let Some(db) = &self.local_db {
            if let Ok(rows) = db.query_dm_eligible_participants() {
                for row in rows {
                    by_key.insert(row.participant.handle.to_lowercase(), row);
                }
            }
        }
        // Merge live current in-memory group room state in case current turn hasn't flushed to DB yet
        let mut seq_ts = crate::persistence::now_ms();
        let all_group_rooms: Vec<(String, Vec<UiMessage>)> = self
            .channel_history
            .iter()
            .filter(|(title, _)| !title.starts_with("DM: "))
            .map(|(t, ms)| (t.clone(), ms.clone()))
            .chain(if !self.active_room.starts_with("DM: ") {
                vec![(self.active_room.clone(), self.messages.clone())]
            } else {
                Vec::new()
            })
            .collect();

        for (room_title, msgs) in all_group_rooms {
            let parts = if room_title == self.active_room {
                &self.participants
            } else if let Some(rp) = self.room_participants.get(&room_title) {
                rp
            } else {
                continue;
            };
            for p in parts {
                if p.principal_type == "SYSTEM" || crate::persistence::is_self_participant(p) {
                    continue;
                }
                for m in &msgs {
                    seq_ts += 1;
                    let is_sender = m.sender_type != "HUMAN" && m.sender.eq_ignore_ascii_case(&p.display_name)
                        || (m.sender_type == "HUMAN" && !crate::persistence::is_self_participant(p) && m.sender.eq_ignore_ascii_case(&p.display_name));
                    let is_human_targeting = m.sender_type == "HUMAN" && crate::persistence::message_targets_participant(&m.text, p);
                    if is_sender || is_human_targeting {
                        let key = p.handle.to_lowercase();
                        by_key
                            .entry(key)
                            .and_modify(|e| {
                                if seq_ts > e.last_interaction_ms {
                                    e.last_interaction_ms = seq_ts;
                                    e.last_room_title = room_title.clone();
                                }
                            })
                            .or_insert_with(|| crate::persistence::DmCandidate {
                                participant: p.clone(),
                                last_interaction_ms: seq_ts,
                                last_room_title: room_title.clone(),
                            });
                    }
                }
            }
        }

        let mut list: Vec<crate::persistence::DmCandidate> = by_key.into_values().collect();
        list.sort_by(|a, b| b.last_interaction_ms.cmp(&a.last_interaction_ms));
        list
    }

    pub fn open_or_resume_dm(&mut self, target: &UiParticipant, cx: &mut Context<Self>) {
        if crate::persistence::is_self_participant(target) {
            return;
        }
        // Save current room first
        if !self.search_active {
            self.room_scroll_positions.insert(self.active_room.clone(), (self.feed_list_state.logical_scroll_top(), self.follow_latest, self.last_read_count));
        }
        self.channel_history.insert(self.active_room.clone(), self.messages.clone());
        self.room_participants.insert(self.active_room.clone(), self.participants.clone());

        let dm_label = target.display_name.clone();
        let dm_room_title = format!("DM: {}", dm_label);
        if !self.direct_messages.iter().any(|(d, _)| d.eq_ignore_ascii_case(&dm_label)) {
            self.direct_messages.push((dm_label.clone(), target.is_online));
        }

        let mut canonical_target = target.clone();
        if let Some(db) = &self.local_db {
            if let Ok(rid) = db.ensure_room(None, &dm_room_title, "DIRECT") {
                self.room_ids.insert(dm_room_title.clone(), rid.clone());
                if let Ok((_, cp)) = db.add_participant_to_room(&rid, &dm_room_title, "DIRECT", target) {
                    canonical_target = cp;
                }
            }
        }

        let op = crate::persistence::default_operator_participant();
        let dm_parts = self.room_participants.entry(dm_room_title.clone()).or_insert_with(|| {
            vec![op, canonical_target.clone()]
        });
        if !dm_parts.iter().any(|p| p.id == canonical_target.id || p.handle.eq_ignore_ascii_case(&canonical_target.handle)) {
            dm_parts.push(canonical_target);
        }

        self.active_modal = ActiveModal::None;
        self.switch_room(&dm_room_title, cx);
    }

    pub fn toggle_left_sidebar(&mut self, cx: &mut Context<Self>) {
        if self.left_dockable {
            self.left_sidebar_open = !self.left_sidebar_open;
            self.left_overlay_open = false;
            self.persist_ui_prefs();
        } else {
            self.left_overlay_open = !self.left_overlay_open;
            self.right_overlay_open = false;
        }
        cx.notify();
    }

    pub fn toggle_right_sidebar(&mut self, cx: &mut Context<Self>) {
        if self.workspace_mode == WorkspaceMode::Harness {
            return;
        }
        if self.right_dockable {
            self.right_sidebar_open = !self.right_sidebar_open;
            self.right_overlay_open = false;
            self.persist_ui_prefs();
        } else {
            self.right_overlay_open = !self.right_overlay_open;
            self.left_overlay_open = false;
        }
        cx.notify();
    }

    pub fn set_workspace_mode(
        &mut self,
        mode: WorkspaceMode,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.workspace_mode = mode;
        self.dismiss_all_floating_overlays();
        self.command_open = false;
        self.left_overlay_open = false;
        self.right_overlay_open = false;
        self.resizing_panel = None;
        self.persist_ui_prefs();
        match mode {
            WorkspaceMode::ChatRoom => {
                self.active_input_field = ActiveInputField::ChatMessage;
                let fh = self.composer_editor.read(cx).focus_handle.clone();
                window.focus(&fh);
            }
            WorkspaceMode::Harness => {
                window.focus(&self.focus_handle);
                self.refresh_harness(cx);
            }
        }
        cx.notify();
    }

    pub fn switch_room(&mut self, new_room: &str, cx: &mut Context<Self>) {
        if self.active_room == new_room {
            if self.workspace_mode != WorkspaceMode::ChatRoom {
                self.workspace_mode = WorkspaceMode::ChatRoom;
                self.persist_ui_prefs();
                cx.notify();
            }
            return;
        }
        let mode_changed = self.workspace_mode != WorkspaceMode::ChatRoom;
        self.workspace_mode = WorkspaceMode::ChatRoom;
        self.channel_history.insert(self.active_room.clone(), self.messages.clone());
        self.room_participants.insert(self.active_room.clone(), self.participants.clone());
        self.room_drafts.insert(self.active_room.clone(), self.composer_editor.read(cx).text());
        self.room_attachment_drafts.insert(self.active_room.clone(), std::mem::take(&mut self.pending_attachments));
        self.pending_attachments = self.room_attachment_drafts.remove(new_room).unwrap_or_default();
        self.active_room = new_room.to_string();
        let draft = self.room_drafts.get(new_room).cloned().unwrap_or_default();
        self.input_text = draft.clone();
        self.composer_editor.update(cx, |ed, cx| ed.set_text(draft, cx));
        self.search_active = false; self.search_query.clear();
        self.replying_to = None; self.replying_to_id = None;
        self.editing_message_id = None;
        self.active_thread_root_id = None;
        if self.room_panel == RoomPanel::Thread {
            self.room_panel = RoomPanel::Roster;
        }
        self.follow_latest = true;
        self.pending_latest = false;

        if let Some(saved) = self.channel_history.get(new_room) {
            self.messages = saved.clone();
            if let Some(room_id) = self.room_ids.get(new_room) {
                if let Some(tx) = &self.cmd_tx {
                    let _ = tx.try_send(BackendCommand::FetchRoomParticipants(room_id.clone()));
                    if self.local_db.is_none() {
                        let _ = tx.try_send(BackendCommand::FetchRoomMessages(room_id.clone()));
                    }
                }
            }
        } else {
            self.messages = Vec::new();
            if let Some(room_id) = self.room_ids.get(new_room) {
                if let Some(tx) = &self.cmd_tx {
                    let _ = tx.try_send(BackendCommand::FetchRoomParticipants(room_id.clone()));
                    if self.local_db.is_none() {
                        let _ = tx.try_send(BackendCommand::FetchRoomMessages(room_id.clone()));
                    }
                }
            }
        }

        if let Some(parts) = self.room_participants.get(new_room) {
            self.participants = parts.clone();
        } else {
            let default_parts = vec![crate::persistence::default_operator_participant()];
            self.participants = default_parts;
        }

        // Strict room-scoped Shared Context switching (isolating DM files vs Group room files)
        let rkind = if new_room.starts_with("DM: ") { "DIRECT" } else { "MULTI_AGENT" };
        if let Some(rid) = self.room_ids.get(new_room).cloned() {
            if let Some(db) = &self.local_db {
                if let Ok(items) = db.load_room_shared_context(&rid, rkind) {
                    self.shared_files = items.clone();
                    self.room_shared_context.insert(new_room.to_string(), items);
                }
            } else {
                self.shared_files = self.room_shared_context.get(new_room).cloned().unwrap_or_default();
            }
        } else {
            self.shared_files = self.room_shared_context.get(new_room).cloned().unwrap_or_default();
        }

        // Room-scoped recipient selections reset when changing rooms to prevent cross-room leaks
        self.selected_recipient_ids.clear();
        self.everyone_selected = false;
        self.recipient_mode = RecipientMode::None;
        self.refresh_audience_mode_label();
        self.audience_menu_open = false;
        self.tag_menu_open = false;
        self.tag_menu_opened_from_button = false;
        self.tag_menu_selected_idx = 0;
        self.emoji_picker_open = false;
        self.composer_add_menu_open = false;
        self.reaction_picker_msg_id = None;
        self.active_msg_menu = None;
        self.room_context_menu = None;
        self.ai_card_menu_participant_id = None;
        self.room_quick_menu_open = false;
        self.person_menu_participant_id = None;
        self.sc_sort_menu_open = false;
        self.sc_upload_menu_open = false;
        self.shared_file_menu_id = None;
        self.selected_shared_file_ids.clear();
        self.context_manager_open = false;
        let new_ph = crate::components::composer::composer_placeholder_for_room(new_room);
        self.composer_editor.update(cx, |ed, cx| {
            ed.placeholder = new_ph;
            ed.set_mention_popup_open(false);
            cx.notify();
        });

        self.feed_list_key.clear();
        self.pending_scroll_message = None;
        self.follow_latest = self.room_scroll_positions.get(new_room).map(|p| p.1).unwrap_or(true);
        self.last_read_count = self.room_scroll_positions.get(new_room).map(|p| p.2).unwrap_or(self.messages.len());
        if mode_changed {
            self.persist_ui_prefs();
        }
        cx.notify();
    }

    pub fn poll_events(&mut self, cx: &mut Context<Self>) {
        let mut changed = false;
        while let Ok(ev) = self.event_rx.try_recv() {
            changed = true;
            match ev {
                BackendEvent::Connected(addr) => {
                    self.is_connected = true;
                    self.status_text = format!("Connected: {addr}");
                }
                BackendEvent::ConnectionFailed(err) => {
                    self.awaiting_approval.clear();
                    self.submitting_approval.clear();
                    self.is_connected = false;
                    self.status_text = err;
                }
                BackendEvent::ParticipantsLoaded { room_id, participants: mut parts } => {
                    if self.room_ids.get(&self.active_room) != Some(&room_id) { continue; }
                    if self.local_db.is_some() {
                        for part in &mut parts {
                            if !crate::persistence::is_external_mcp_participant(part) {
                                if let Some(existing) = self.participants.iter().find(|p| p.id == part.id) {
                                    if !existing.provider_model.is_empty() {
                                        part.provider_model = existing.provider_model.clone();
                                    }
                                    if !existing.role_title.is_empty() {
                                        part.role_title = existing.role_title.clone();
                                    }
                                }
                            }
                        }
                        self.participants = parts;
                        self.room_participants.insert(self.active_room.clone(), self.participants.clone());
                        self.prune_invalid_recipients();
                        cx.notify();
                        continue;
                    }
                    self.workspace_directory = parts
                        .iter()
                        .filter(|p| p.principal_type == "HUMAN")
                        .map(|p| (p.display_name.clone(), p.handle.clone(), p.role_title.clone(), p.is_online))
                        .collect();
                    if !parts.iter().any(|p| p.id == "usr-current-operator" || p.handle == "@operator" || p.display_name == "Operator") {
                        parts.insert(0, crate::persistence::default_operator_participant());
                    }
                    self.participants = parts;
                    self.room_participants.insert(self.active_room.clone(), self.participants.clone());
                    cx.notify();
                }
                BackendEvent::SharedContextLoaded { room_id, files } => {
                    if self.room_ids.get(&self.active_room) != Some(&room_id) { continue; }
                    if self.local_db.is_some() {
                        continue;
                    }
                    self.shared_files = files;
                    cx.notify();
                }
                BackendEvent::ParticipantAdded(part) => {
                    if !self.participants.iter().any(|p| p.handle == part.handle) {
                        self.participants.push(part);
                        self.room_participants.insert(self.active_room.clone(), self.participants.clone());
                    }
                }
                BackendEvent::MessageReceived { room_id, message: mut msg } => {
                    if let Some(resolved_sender) = self
                        .participants
                        .iter()
                        .chain(self.room_participants.values().flatten())
                        .find(|p| p.id == msg.sender)
                        .map(|p| p.display_name.clone())
                    {
                        msg.sender = resolved_sender;
                    }
                    if self.room_ids.get(&self.active_room) != Some(&room_id) {
                        if let Some((title, _)) = self.room_ids.iter().find(|(_, id)| **id == room_id) {
                            let history = self.channel_history.entry(title.clone()).or_default();
                            if !history.iter().any(|m| m.id == msg.id) { history.push(msg); }
                        }
                        continue;
                    }
                    if !self.messages.iter().any(|m| m.id == msg.id) {
                        self.messages.push(msg.clone());
                        self.channel_history.insert(self.active_room.clone(), self.messages.clone());
                        if self.follow_latest && !self.search_active { self.feed_list_state.scroll_to_reveal_item(self.messages.len().saturating_sub(1)); } else { self.pending_latest = true; }
                    }
                }
                BackendEvent::TextDelta { message_id, text } => {
                    if let Some(m) = self.messages.iter_mut().find(|m| m.id == message_id) {
                        m.text.push_str(&text);
                        if self.follow_latest && !self.search_active { self.feed_list_state.scroll_to_reveal_item(self.messages.len().saturating_sub(1)); } else { self.pending_latest = true; }
                    }
                }
                BackendEvent::HarnessLoaded { agents, providers, runs, default_workspace } => {
                    self.harness_loading = false;
                    self.harness_loaded = true;
                    self.harness_agents = agents;
                    self.harness_providers = providers;
                    self.harness_runs = runs;
                    self.harness_default_workspace = default_workspace;
                    if !self.harness_agents.iter().any(|agent| Some(&agent.id) == self.harness_selected_agent.as_ref()) {
                        self.harness_selected_agent = None;
                    }
                }
                BackendEvent::HarnessLoadFailed(error) => {
                    self.harness_loading = false;
                    self.harness_loaded = true;
                    self.harness_notice = error;
                }
                BackendEvent::HarnessActionFailed(error) => {
                    self.harness_busy = false;
                    self.harness_notice = error;
                }
                BackendEvent::HarnessProviderSaved(provider) => {
                    self.harness_busy = false;
                    self.harness_setup = None;
                    self.harness_notice = "Provider saved.".into();
                    self.harness_providers.push(provider);
                }
                BackendEvent::HarnessAgentSaved(agent) => {
                    self.harness_busy = false;
                    self.harness_setup = None;
                    self.harness_notice = "Agent saved.".into();
                    self.harness_workspace = Some(agent.workspace_path.clone());
                    self.harness_selected_agent = Some(agent.id.clone());
                    self.harness_agents.push(agent);
                }
                BackendEvent::HarnessRunAccepted { run, agent } => {
                    self.harness_busy = false;
                    self.harness_notice.clear();
                    if self.harness_editor.read(cx).text() == run.prompt_text {
                        self.harness_editor.update(cx, |editor, cx| editor.clear(cx));
                    }
                    self.harness_selected_session = Some(run.session_id.clone());
                    self.harness_selected_run = None;
                    self.harness_menu = None;
                    if let Some(agent) = agent {
                        if !self.harness_agents.iter().any(|existing| existing.id == agent.id) {
                            self.harness_agents.push(agent);
                        }
                    }
                    self.harness_transcript_scroll.scroll_to_bottom();
                    if let Some(tx) = &self.cmd_tx {
                        let _ = tx.try_send(BackendCommand::WatchHarnessRun { run_id: run.id.clone() });
                    }
                    self.record_harness_run(run);
                }
                BackendEvent::HarnessRunUpdated(run) => {
                    self.record_harness_run(run);
                }
                BackendEvent::ToolUpdated(tool) => {
                    if tool.state == 3 {
                        self.awaiting_approval.insert(tool.id.clone(), tool.clone());
                    } else {
                        self.awaiting_approval.remove(&tool.id);
                        self.submitting_approval.remove(&tool.id);
                    }
                    let active = self.room_ids.get(&self.active_room) == Some(&tool.room_id);
                    let messages = if active {
                        Some(&mut self.messages)
                    } else {
                        self.room_ids.iter().find(|(_, id)| **id == tool.room_id)
                            .and_then(|(title, _)| self.channel_history.get_mut(title))
                    };
                    if let Some(message) = messages.and_then(|rows| rows.iter_mut().find(|m| m.id == tool.message_id)) {
                        let record = UiToolCall::from(&tool);
                        if let Some(existing) = message.tools.iter_mut().find(|t| t.id == tool.id) {
                            *existing = record;
                        } else {
                            message.tools.push(record);
                        }
                    }
                }
                BackendEvent::ApprovalFinished { id, accepted } => {
                    self.submitting_approval.remove(&id);
                    if accepted { self.awaiting_approval.remove(&id); }
                    self.set_toast(if accepted { "Tool decision recorded." } else { "Decision could not be confirmed. Check the current request before retrying." });
                }
                BackendEvent::RoomsLoaded { spaces, dms, room_map, default_active_room } => {
                    if self.local_db.is_some() {
                        continue;
                    }
                    if !spaces.is_empty() {
                        self.rooms = spaces;
                        if !self.rooms.iter().any(|(r, _)| r == &self.active_room) {
                            if let Some(def) = default_active_room {
                                self.active_room = def;
                            } else {
                                self.active_room = self.rooms[0].0.clone();
                            }
                        }
                    }
                    self.direct_messages = dms;
                    self.room_ids = room_map;
                }
                BackendEvent::MessagesLoaded { room_title, messages } => {
                    if self.local_db.is_some() {
                        continue;
                    }
                    let resolved_title = self
                        .room_ids
                        .iter()
                        .find(|(_, id)| **id == room_title)
                        .map(|(t, _)| t.clone())
                        .unwrap_or_else(|| room_title.clone());
                    self.channel_history.insert(resolved_title.clone(), messages.clone());
                    if self.active_room == resolved_title || self.room_ids.get(&self.active_room) == Some(&room_title) {
                        self.messages = messages;
                        if self.follow_latest && !self.search_active { self.feed_list_state.scroll_to_reveal_item(self.messages.len().saturating_sub(1)); } else { self.pending_latest = true; }
                    }
                }
                BackendEvent::BrowserServerStarted { port, token } => {
                    self.local_server_port = Some(port);
                    self.local_server_token = Some(token);
                    self.status_text = format!("Local browser bridge: 127.0.0.1:{}", port);
                }
                BackendEvent::BrowserSessionUpdated(info) => {
                    let prov_key = info.provider.clone();
                    if let Some(auth) = info.auth_state {
                        let existing_state = self.provider_auth_states.get(&prov_key).copied();
                        let has_active_attempt = self.active_auth_attempts.contains_key(&prov_key);
                        let is_locked_terminal_non_auth = matches!(
                            existing_state,
                            Some(
                                ProviderAuthState::LoginCancelled
                                    | ProviderAuthState::AuthenticationFailed
                                    | ProviderAuthState::VerificationPending
                                    | ProviderAuthState::VerifyingSession
                                    | ProviderAuthState::Authenticating
                            )
                        );
                        // Async session snapshots must NEVER bypass active attempt verification
                        // or overwrite a cancelled/failed login with a stale state.
                        if !has_active_attempt {
                            let suppress_stale_non_auth = is_locked_terminal_non_auth
                                && matches!(
                                    auth,
                                    ProviderAuthState::Disconnected
                                        | ProviderAuthState::Authenticating
                                        | ProviderAuthState::VerificationPending
                                );
                            if !suppress_stale_non_auth
                                && (auth != ProviderAuthState::Authenticated || !is_locked_terminal_non_auth)
                            {
                                self.provider_auth_states.insert(prov_key.clone(), auth);
                            }
                        }
                    }
                    // Preserve user's saved Hidden preference across Debug Mode & Inspect transitions:
                    // only transition memory to Hidden when a window closes while Debug Mode is Off,
                    // never allow async session snapshots to promote Hidden -> Visible unexpectedly.
                    if !info.visibility.is_visible() && !self.browser_debug_mode {
                        self.provider_visibility_prefs.insert(prov_key.clone(), false);
                    }
                    self.browser_sessions.insert(prov_key, info);
                }
                BackendEvent::ProviderAuthStateUpdated { provider, auth_state, reason } => {
                    let prev_state = self
                        .provider_auth_states
                        .get(&provider)
                        .copied()
                        .unwrap_or(ProviderAuthState::Disconnected);
                    if self.active_auth_attempts.contains_key(&provider)
                        && auth_state == ProviderAuthState::Authenticated
                    {
                        crate::types::log_auth_lifecycle(
                            "ui_ignored_unmatched_auth_update",
                            &provider,
                            &provider,
                            self.active_auth_attempts.get(&provider).map(|s| s.as_str()),
                            prev_state,
                            auth_state,
                            "ignored_while_attempt_active",
                            "Awaiting matching BrowserAuthVerified for active attempt_id",
                        );
                    } else {
                        self.provider_auth_states.insert(provider.clone(), auth_state);
                        if auth_state != ProviderAuthState::Authenticated {
                            if let Some((p, _)) = &self.post_login_choice_provider {
                                if p == &provider {
                                    self.post_login_choice_provider = None;
                                }
                            }
                        }
                        if let Some(msg) = reason {
                            if auth_state != ProviderAuthState::Authenticated {
                                self.toast_message = Some(msg);
                            }
                        }
                    }
                }
                BackendEvent::VisibilityPrefsLoaded(prefs) => {
                    for (k, v) in prefs {
                        self.provider_visibility_prefs.insert(k, v);
                    }
                }
                BackendEvent::BrowserAuthVerified { provider, attempt_id } => {
                    let is_matching = self.active_auth_attempts.get(&provider) == Some(&attempt_id);
                    let prev_state = self
                        .provider_auth_states
                        .get(&provider)
                        .copied()
                        .unwrap_or(ProviderAuthState::Disconnected);
                    if is_matching {
                        self.active_auth_attempts.remove(&provider);
                        self.provider_auth_states.insert(provider.clone(), ProviderAuthState::Authenticated);
                        let prov_name = crate::webview::ProviderType::from_str_loose(&provider)
                            .map(|p| p.display_name().to_string())
                            .unwrap_or_else(|| provider.clone());
                        self.post_login_choice_provider = Some((provider.clone(), prov_name.clone()));
                        self.toast_message = Some(format!("✓ {} authenticated successfully!", prov_name));
                        crate::types::log_auth_lifecycle(
                            "ui_auth_verified",
                            &provider,
                            &provider,
                            Some(&attempt_id),
                            prev_state,
                            ProviderAuthState::Authenticated,
                            "verified_and_usable",
                            "Active login attempt verified and unlocked",
                        );
                    } else {
                        crate::types::log_auth_lifecycle(
                            "ui_stale_auth_verified_dropped",
                            &provider,
                            &provider,
                            Some(&attempt_id),
                            prev_state,
                            prev_state,
                            "stale_callback_ignored",
                            "Attempt ID mismatch or no active login attempt",
                        );
                    }
                }
                BackendEvent::BrowserAuthCancelled { provider, attempt_id } => {
                    let is_matching = self.active_auth_attempts.get(&provider) == Some(&attempt_id);
                    let prev_state = self
                        .provider_auth_states
                        .get(&provider)
                        .copied()
                        .unwrap_or(ProviderAuthState::Disconnected);
                    if is_matching {
                        self.active_auth_attempts.remove(&provider);
                        self.provider_auth_states.insert(provider.clone(), ProviderAuthState::LoginCancelled);
                        self.post_login_choice_provider = None;
                        let prov_name = crate::webview::ProviderType::from_str_loose(&provider)
                            .map(|p| p.display_name().to_string())
                            .unwrap_or_else(|| provider.clone());
                        self.toast_message = Some(format!("Login cancelled: {} window closed without authentication.", prov_name));
                        crate::types::log_auth_lifecycle(
                            "ui_auth_cancelled",
                            &provider,
                            &provider,
                            Some(&attempt_id),
                            prev_state,
                            ProviderAuthState::LoginCancelled,
                            "login_cancelled",
                            "WebView closed without verified authentication",
                        );
                    } else {
                        crate::types::log_auth_lifecycle(
                            "ui_stale_auth_cancelled_dropped",
                            &provider,
                            &provider,
                            Some(&attempt_id),
                            prev_state,
                            prev_state,
                            "stale_callback_ignored",
                            "Cancelled callback attempt ID did not match active attempt",
                        );
                    }
                }
                BackendEvent::BrowserAuthFailed { provider, attempt_id, auth_state, reason } => {
                    let is_matching = self.active_auth_attempts.get(&provider) == Some(&attempt_id);
                    let prev_state = self
                        .provider_auth_states
                        .get(&provider)
                        .copied()
                        .unwrap_or(ProviderAuthState::Disconnected);
                    if is_matching {
                        let safe_next_state = if auth_state == ProviderAuthState::Authenticated {
                            ProviderAuthState::AuthenticationFailed
                        } else {
                            auth_state
                        };
                        self.active_auth_attempts.remove(&provider);
                        self.provider_auth_states.insert(provider.clone(), safe_next_state);
                        self.post_login_choice_provider = None;
                        let prov_name = crate::webview::ProviderType::from_str_loose(&provider)
                            .map(|p| p.display_name().to_string())
                            .unwrap_or_else(|| provider.clone());
                        let friendly_reason = if reason == "login_required" || safe_next_state == ProviderAuthState::LoginRequired {
                            "Login incomplete in browser. Please sign in and retry verification."
                        } else {
                            &reason
                        };
                        self.toast_message = Some(format!("{} ({}): {}", prov_name, safe_next_state.as_str(), friendly_reason));
                        crate::types::log_auth_lifecycle(
                            "ui_auth_failed",
                            &provider,
                            &provider,
                            Some(&attempt_id),
                            prev_state,
                            safe_next_state,
                            "verification_failed",
                            friendly_reason,
                        );
                    }
                }
                BackendEvent::BrowserSessionClosed(session_id) => {
                    self.browser_sessions.retain(|_, v| v.id != session_id);
                }
                BackendEvent::BrowserAgentStatus {
                    message_id,
                    provider: _,
                    status,
                    footer,
                    attachment_deliveries,
                    context_refreshed,
                    thread_url,
                    epoch,
                } => {
                    let mut mirror_deliveries: Option<Vec<AttachmentDeliveryRecord>> = None;
                    if let Some(m) = self.messages.iter_mut().find(|m| m.id == message_id) {
                        if m.activity_state.as_deref() == Some("Cancelled") {
                            continue;
                        }
                        m.footer_note = Some(footer);
                        m.activity_state = Some(status.clone());
                        if context_refreshed {
                            m.context_refreshed = true;
                        }
                        if let Some(dels) = attachment_deliveries {
                            m.attachment_deliveries = dels.clone();
                            mirror_deliveries = Some(dels);
                        }
                        if let Some(item) = m.items.iter_mut().find(|(k, _)| k == "Execution State") {
                            item.1 = status;
                        }
                        if let Some(ep) = epoch {
                            if let Some(item) = m.items.iter_mut().find(|(k, _)| k == "Thread Epoch") {
                                item.1 = format!("#{}", ep);
                            } else {
                                m.items.push(("Thread Epoch".into(), format!("#{}", ep)));
                            }
                        }
                        if let Some(url) = thread_url {
                            if let Some(item) = m.items.iter_mut().find(|(k, _)| k == "Thread URL") {
                                item.1 = url;
                            } else {
                                m.items.push(("Thread URL".into(), url));
                            }
                        }
                    }
                    if let Some(dels) = mirror_deliveries {
                        for hm in self.messages.iter_mut() {
                            if !hm.attachments.is_empty() && dels.iter().any(|d| hm.attachments.iter().any(|a| a.id == d.attachment_id)) {
                                hm.attachment_deliveries.retain(|old| !dels.iter().any(|new| new.attachment_id == old.attachment_id && new.recipient_id == old.recipient_id));
                                hm.attachment_deliveries.extend(dels.clone());
                            }
                        }
                    }
                    if self.follow_latest && !self.search_active { self.feed_list_state.scroll_to_reveal_item(self.messages.len().saturating_sub(1)); } else { self.pending_latest = true; }
                }
                BackendEvent::BrowserAgentResponse {
                    message_id,
                    session_id: _,
                    provider,
                    text,
                    status_step,
                    is_final,
                    blocks,
                    thread_url,
                    epoch,
                    context_refreshed,
                } => {
                    let agent_name = crate::webview::ProviderType::from_str_loose(&provider)
                        .map(|p| p.display_name().to_string())
                        .unwrap_or_else(|| "Web Agent".to_string());
                    let mut updated_msg: Option<UiMessage> = None;
                    let mut cancelled_ignored = false;
                    {
                        let target_msg = if !message_id.is_empty() {
                            self.find_message_mut_across_rooms(&message_id)
                        } else {
                            self.messages.iter_mut().rev().find(|m| m.sender == agent_name)
                        };
                        if let Some(m) = target_msg {
                            if m.activity_state.as_deref() == Some("Cancelled") {
                                cancelled_ignored = true;
                            } else {
                                if !text.is_empty() {
                                    m.text = text;
                                }
                                if !blocks.is_empty() {
                                    m.blocks = blocks;
                                }
                            if context_refreshed {
                                m.context_refreshed = true;
                            }
                            if let Some(ep) = epoch {
                                if let Some(item) = m.items.iter_mut().find(|(k, _)| k == "Thread Epoch") {
                                    item.1 = format!("#{}", ep);
                                } else {
                                    m.items.push(("Thread Epoch".into(), format!("#{}", ep)));
                                }
                            }
                            if let Some(ref url) = thread_url {
                                if let Some(item) = m.items.iter_mut().find(|(k, _)| k == "Thread URL") {
                                    item.1 = url.clone();
                                } else {
                                    m.items.push(("Thread URL".into(), url.clone()));
                                }
                            }
                            if is_final {
                                m.activity_state = Some("Completed".into());
                                m.footer_note = Some(if m.context_refreshed {
                                    "✓ Completed • Conversation context refreshed. Previous discussion preserved.".into()
                                } else {
                                    "✓ Completed".into()
                                });
                                if let Some(item) = m.items.iter_mut().find(|(k, _)| k == "Execution State") {
                                    item.1 = "Completed".into();
                                }
                            } else if let Some(step) = status_step {
                                m.activity_state = Some(step.clone());
                                m.footer_note = Some(format!("● {}...", step));
                                if let Some(item) = m.items.iter_mut().find(|(k, _)| k == "Execution State") {
                                    item.1 = step;
                                }
                            }
                            if is_final {
                                updated_msg = Some(m.clone());
                            }
                            }
                        }
                    }
                    if cancelled_ignored {
                        continue;
                    }
                    if let Some(fin_msg) = updated_msg {
                        self.active_generation_ids.remove(&fin_msg.id);
                        self.persist_message(&fin_msg);
                        self.publish_provider_reply(&fin_msg, cx);
                        if let Some(rm) = &fin_msg.retry_meta {
                            let key = crate::conversation_memory::WebConversationRecord::make_key(&rm.room_id, &rm.target_participant_id);
                            let entry = self.web_conversation_sessions.entry(key).or_insert_with(|| {
                                crate::conversation_memory::WebConversationRecord::new(&rm.room_id, &rm.target_participant_id, &provider, 28_000)
                            });
                            if let Some(u) = thread_url.clone() {
                                entry.provider_thread_url = u;
                            }
                            if let Some(ep) = epoch {
                                entry.active_epoch = ep;
                            }
                            entry.turn_count += 1;
                        }
                        if context_refreshed {
                            self.set_toast("Conversation context refreshed. Previous discussion preserved.");
                        }
                        let is_muted = self
                            .room_metadata
                            .get(&self.active_room)
                            .map(|m| m.is_muted)
                            .unwrap_or(false);
                        if !is_muted {
                            let preview = if fin_msg.text.chars().count() > 110 {
                                format!("{}...", fin_msg.text.chars().take(110).collect::<String>())
                            } else {
                                fin_msg.text.clone()
                            };
                            let rid = self.ensure_active_room_persisted();
                            self.push_inbox_notification(InboxItem {
                                id: format!("inb-ai-{}", fin_msg.id),
                                category: if self.active_room.starts_with("DM: ") { "DM".into() } else { "AI_RESPONSE".into() },
                                room_id: rid,
                                room_title: self.active_room.clone(),
                                message_id: fin_msg.id.clone(),
                                sender_id: provider,
                                sender_name: fin_msg.sender.clone(),
                                title: format!("{} replied in {}", fin_msg.sender, self.active_room),
                                preview,
                                is_read: true,
                                is_dismissed: false,
                                created_at_ms: crate::persistence::now_ms(),
                            });
                        }
                    }
                    if self.follow_latest && !self.search_active { self.feed_list_state.scroll_to_reveal_item(self.messages.len().saturating_sub(1)); } else { self.pending_latest = true; }
                }
                BackendEvent::BrowserAgentDeliveryFailed {
                    message_id,
                    provider,
                    error,
                    is_auth_error,
                    attachment_deliveries,
                } => {
                    let prov_display = crate::webview::ProviderType::from_str_loose(&provider)
                        .map(|p| p.display_name().to_string())
                        .unwrap_or_else(|| provider.clone());
                    let mut failed_msg: Option<UiMessage> = None;
                    let mut cancelled_ignored = false;
                    if let Some(m) = self.find_message_mut_across_rooms(&message_id) {
                        if m.activity_state.as_deref() == Some("Cancelled") {
                            cancelled_ignored = true;
                        } else {
                            m.activity_state = Some("Failed".into());
                            m.blocks.clear();
                            if let Some(dels) = attachment_deliveries {
                                m.attachment_deliveries = dels;
                            }
                            if is_auth_error {
                                m.text = format!("⚠️ Authentication Required: {}\n\nPlease click Reconnect on the {} card in the right sidebar.", error, prov_display);
                                m.badge = "REAUTH REQUIRED".into();
                                m.footer_note = Some("⚠️ Delivery Paused — Authentication Required".into());
                                if let Some(item) = m.items.iter_mut().find(|(k, _)| k == "Execution State") {
                                    item.1 = "Authentication Required".into();
                                }
                            } else {
                                m.text = format!("⚠️ Delivery Error: {}\n\nClick Inspect on the {} card to check the browser.", error, prov_display);
                                m.badge = "DELIVERY FAILED".into();
                                m.footer_note = Some("⚠️ Delivery Failed".into());
                                if let Some(item) = m.items.iter_mut().find(|(k, _)| k == "Execution State") {
                                    item.1 = "Failed".into();
                                }
                            }
                            failed_msg = Some(m.clone());
                        }
                    }
                    self.active_generation_ids.remove(&message_id);
                    if cancelled_ignored {
                        continue;
                    }
                    if let Some(fm) = failed_msg {
                        self.persist_message(&fm);
                        self.publish_provider_reply(&fm, cx);
                    }
                    if is_auth_error {
                        self.provider_auth_states.insert(provider, ProviderAuthState::SessionExpired);
                        self.set_toast(format!("Authentication expired for {}. Click Reconnect in the sidebar.", prov_display));
                    } else {
                        self.set_toast(format!("Delivery failed for {}: {}", prov_display, error));
                    }
                    if self.follow_latest && !self.search_active { self.feed_list_state.scroll_to_reveal_item(self.messages.len().saturating_sub(1)); } else { self.pending_latest = true; }
                }
                BackendEvent::LocalEndpointProbeResult {
                    request_id,
                    normalized_url,
                    models,
                    error,
                } => {
                    if request_id == self.ai_local_probe_seq {
                        self.ai_local_probe_in_flight = false;
                        if let Some(err) = error {
                            self.ai_local_probe_error = Some(err);
                            self.ai_local_probe_status = None;
                            self.ai_local_tested_model_id = None;
                        } else {
                            self.ai_local_endpoint = normalized_url.clone();
                            self.ai_local_probe_error = None;
                            let count = models.len();
                            if self.ai_local_model.trim().is_empty() {
                                if let Some(first) = models.first() {
                                    self.ai_local_model = first.id.clone();
                                    self.ai_local_caps = first.capabilities.clone();
                                    self.ai_local_ctx_input = first.capabilities.context_length.to_string();
                                    if self.ai_local_name.trim().is_empty() {
                                        self.ai_local_name = first.display_name.clone();
                                    }
                                    self.ai_local_handle = crate::local_models::make_local_handle(&self.ai_local_name, &first.id);
                                }
                            } else if let Some(matched) = models.iter().find(|m| m.id == self.ai_local_model) {
                                self.ai_local_caps = matched.capabilities.clone();
                                self.ai_local_ctx_input = matched.capabilities.context_length.to_string();
                            }
                            self.ai_local_tested_model_id = if !self.ai_local_model.trim().is_empty()
                                && models.iter().any(|m| m.id == self.ai_local_model.trim())
                            {
                                Some(self.ai_local_model.trim().to_string())
                            } else {
                                None
                            };
                            self.ai_local_discovered_models = models;
                            self.ai_local_probe_status = Some(if count == 0 {
                                format!("Connected to {} (0 models reported — enter a Model ID manually)", normalized_url)
                            } else {
                                format!("Connected to {} • {} model(s) discovered", normalized_url, count)
                            });
                        }
                    }
                }
                BackendEvent::LocalModelResponse {
                    message_id,
                    generation_id,
                    room_id,
                    participant_id,
                    profile_id,
                    text,
                    thinking_text,
                    status_stage,
                    generation_status,
                    interrupted_partial,
                    is_final,
                    error,
                    attachment_deliveries,
                    memory_snapshot,
                    tool_calls,
                    tool_results,
                    provider_metadata,
                } => {
                    // Reject stale chunks belonging to an older generation attempt on this message
                    if let Some(active_gen) = self.active_generation_ids.get(&message_id) {
                        if !generation_id.is_empty() && active_gen != &generation_id {
                            continue;
                        }
                    }
                    let prof_badge_opt = self
                        .connected_local_models
                        .iter()
                        .find(|p| p.id == profile_id)
                        .map(|p| p.preset.spec().badge.to_uppercase());
                    let mut updated_msg: Option<UiMessage> = None;
                    let mut cancelled_ignored = false;
                    let target_msg = self.find_message_mut_across_rooms(&message_id);
                    if let Some(m) = target_msg {
                        if m.activity_state.as_deref() == Some("Cancelled") && status_stage != "Cancelled" {
                            cancelled_ignored = true;
                        } else {
                            if let Some(dels) = attachment_deliveries {
                                m.attachment_deliveries = dels;
                            }
                            m.thinking_content = if thinking_text.trim().is_empty() {
                                None
                            } else {
                                Some(thinking_text.clone())
                            };
                            m.generation_status = if generation_status.is_empty() {
                                None
                            } else {
                                Some(generation_status.clone())
                            };
                            if !tool_calls.is_empty() {
                                m.tool_calls_info = tool_calls;
                            }
                            if !tool_results.is_empty() {
                                m.tool_results_info = tool_results;
                            }
                            if provider_metadata.is_some() {
                                m.provider_metadata = provider_metadata;
                            }

                        if status_stage == "Cancelled" {
                            if !text.is_empty() {
                                m.text = text.clone();
                            } else if m.text.trim().starts_with("● ") {
                                m.text.clear();
                            }
                            m.activity_state = Some("Cancelled".into());
                            m.badge = "CANCELLED".into();
                            m.footer_note = Some("Generation stopped (partial thinking/response preserved).".into());
                            updated_msg = Some(m.clone());
                        } else if interrupted_partial {
                            // CRITICAL: keep ALL partial streamed text visible and mark Interrupted + Retry/Continue!
                            if !text.is_empty() {
                                m.text = text.clone();
                            } else if m.text.trim().starts_with("● ") {
                                m.text.clear();
                            }
                            m.activity_state = Some("Interrupted".into());
                            m.badge = "INTERRUPTED".into();
                            m.footer_note = Some(format!(
                                "⚠ Interrupted mid-stream (partial output preserved): {}",
                                error.clone().unwrap_or_else(|| "Stream interrupted".into())
                            ));
                            updated_msg = Some(m.clone());
                        } else if let Some(ref err) = error {
                            if m.text.trim().is_empty() || m.text.starts_with("● ") {
                                m.text = format!("Local inference failed: {}", err);
                            } else {
                                m.text = format!("{}\n\n[Error: {}]", m.text, err);
                            }
                            m.badge = if status_stage == "Unsupported" {
                                "UNSUPPORTED ATTACHMENT".into()
                            } else {
                                "LOCAL ERROR".into()
                            };
                            m.activity_state = Some(status_stage.clone());
                            m.footer_note = Some("Click Retry or adjust attachments/settings.".into());
                            updated_msg = Some(m.clone());
                            self.set_toast(format!("Local model notice: {}", err));
                        } else {
                            if !text.is_empty() {
                                m.text = text.clone();
                            } else if !thinking_text.is_empty() || is_final {
                                if m.text.trim().starts_with("● ") {
                                    m.text.clear();
                                }
                            }
                            m.activity_state = Some(status_stage.clone());
                            m.footer_note = Some(match status_stage.as_str() {
                                "Queued" => "⏳ Queued behind active model slot...".into(),
                                "PreparingAttachment" => "📄 Preprocessing attachment & context memory...".into(),
                                "Thinking" => "● Thinking...".into(),
                                "Generating" => "● Streaming response...".into(),
                                _ => {
                                    if is_final {
                                        if let Some(ref snap) = memory_snapshot {
                                            format!(
                                                "✓ Completed • Memory v{} ({} recent + summary)",
                                                snap.metadata.version, snap.metadata.retained_recent_exchanges
                                            )
                                        } else {
                                            "✓ Completed (4-exchange rolling memory active)".into()
                                        }
                                    } else {
                                        "● Processing...".into()
                                    }
                                }
                            });
                            if is_final {
                                if let Some(prof_badge) = prof_badge_opt {
                                    m.badge = prof_badge;
                                }
                                updated_msg = Some(m.clone());
                            }
                        }
                        }
                    }
                    if cancelled_ignored {
                        continue;
                    }

                    // Track active/queued status accurately per local model profile
                    match status_stage.as_str() {
                        "Queued" => {
                            *self.local_queued_slots.entry(profile_id.clone()).or_insert(0) += 1;
                        }
                        "Thinking" | "Generating" if !is_final => {
                            self.local_queued_slots.remove(&profile_id);
                            self.local_active_slots.insert(profile_id.clone(), 1);
                        }
                        _ if is_final => {
                            self.local_queued_slots.remove(&profile_id);
                            self.local_active_slots.remove(&profile_id);
                            self.active_generation_ids.remove(&message_id);
                        }
                        _ => {}
                    }

                    if let Some(snap) = memory_snapshot {
                        let mem_key = crate::conversation_memory::WebConversationRecord::make_key(&room_id, &participant_id);
                        self.local_memory_snapshots.insert(mem_key, snap);
                    }
                    if let Some(fin) = updated_msg {
                        self.persist_message(&fin);
                        self.publish_provider_reply(&fin, cx);
                    }
                    if error.is_some() || is_final {
                        if let Some(prof) = self.connected_local_models.iter_mut().find(|p| p.id == profile_id) {
                            prof.status = if error.is_some() && !interrupted_partial {
                                "Error".into()
                            } else if interrupted_partial {
                                "Interrupted".into()
                            } else {
                                "Connected".into()
                            };
                            prof.last_error = error;
                        }
                    }
                    if self.follow_latest && !self.search_active { self.feed_list_state.scroll_to_reveal_item(self.messages.len().saturating_sub(1)); } else { self.pending_latest = true; }
                }
            }
        }
        self.poll_room_deliveries(cx);
        self.poll_external_execution(cx);
        // Expire transient banner after 4s and toast after 6s
        if let Some((_, ts)) = &self.room_created_banner {
            if ts.elapsed().as_secs_f32() >= 4.0 {
                self.room_created_banner = None;
                changed = true;
            }
        }
        if let Some(ts) = self.toast_set_at {
            if ts.elapsed().as_secs_f32() >= 6.0 && self.toast_message.is_some() {
                self.toast_message = None;
                self.toast_set_at = None;
                changed = true;
            }
        }
        let sched_changed = self.process_due_scheduled_messages(false, cx);
        if changed || sched_changed {
            cx.notify();
        }
    }

    pub fn play_demo_story(&mut self, cx: &mut Context<Self>) {
        self.messages.clear();
        self.typing_user = None;
        self.messages.push(UiMessage {
            id: "msg-1".into(),
            sender: "Mira Chen".into(),
            sender_type: "HUMAN".into(),
            badge: "HUMAN".into(),
            role_subtitle: "Product Design".into(),
            text: "We're shipping the new onboarding next week. How can we make the first 5 minutes feel useful, without adding more steps?".into(),
            timestamp: "10:42 AM".into(),
            ..Default::default()
        });
        self.messages.push(UiMessage {
            id: "msg-2".into(),
            sender: "Claude".into(),
            sender_type: "PRIMARY_AI".into(),
            badge: "STRATEGY".into(),
            role_subtitle: "Strategy & research".into(),
            text: "Let people try one real task before asking them to set everything up. Show the value first; collect preferences as they go.".into(),
            timestamp: "12:38 AM".into(),
            card_title: Some("Start with a small win.".into()),
            footer_note: Some("01  One goal → one useful result".into()),
            ..Default::default()
        });
        self.messages.push(UiMessage {
            id: "msg-3".into(),
            sender: "Gemini".into(),
            sender_type: "EXTERNAL_AGENT".into(),
            badge: "EXPLORATION".into(),
            role_subtitle: "Data & analysis".into(),
            text: "Offer 3 starter prompts based on their role. A relevant starting point makes that first action easier than an empty workspace.".into(),
            timestamp: "12:38 AM".into(),
            card_title: Some("Make the blank page disappear.".into()),
            footer_note: Some("02  Less guessing, more doing".into()),
            ..Default::default()
        });
        self.messages.push(UiMessage {
            id: "msg-4".into(),
            sender: "Daniel Park".into(),
            sender_type: "HUMAN".into(),
            badge: "HUMAN".into(),
            role_subtitle: "Engineering".into(),
            text: "These work well together. @GPT, turn them into a simple experiment.".into(),
            timestamp: "10:44 AM".into(),
            ..Default::default()
        });
        self.messages.push(UiMessage {
            id: "msg-5".into(),
            sender: "GPT".into(),
            sender_type: "EXTERNAL_AGENT".into(),
            badge: "SYNTHESIS".into(),
            role_subtitle: "Creative partner".into(),
            text: "Measure: first task completed within 5 minutes. Keep setup optional.".into(),
            timestamp: "12:38 AM".into(),
            card_title: Some("Test a “first win” flow: pick a role → choose a starter → get a result.".into()),
            ..Default::default()
        });
        self.feed_list_state.scroll_to_reveal_item(self.messages.len().saturating_sub(1));
        cx.notify();
    }

    pub fn simulate_mira_typing(&mut self, cx: &mut Context<Self>) {
        if self.typing_user.is_some() {
            self.typing_user = None;
        } else {
            self.typing_user = Some("Mira Chen is typing...".into());
        }
        cx.notify();
    }

    pub fn simulate_alex_typing(&mut self, cx: &mut Context<Self>) {
        if self.typing_user.is_some() {
            self.typing_user = None;
        } else {
            self.typing_user = Some("Alex Morgan is typing...".into());
        }
        cx.notify();
    }

    pub fn clear_conversation(&mut self, cx: &mut Context<Self>) {
        self.messages.clear();
        self.typing_user = None;
        cx.notify();
    }

    // =========================================================================
    // Recipient Selection (@everyone & structured chips, never mutating text)
    // =========================================================================

    pub fn set_toast(&mut self, msg: impl Into<String>) {
        self.toast_message = Some(msg.into());
        self.toast_set_at = Some(std::time::Instant::now());
    }

    pub fn select_everyone_in_room(&mut self, cx: &mut Context<Self>) {
        self.everyone_selected = true;
        self.recipient_mode = RecipientMode::AllRoomAi;
        self.selected_recipient_ids = self
            .participants
            .iter()
            .filter(|p| p.principal_type != "HUMAN" && p.principal_type != "SYSTEM")
            .map(|p| p.id.clone())
            .collect();
        self.refresh_audience_mode_label();
        self.audience_menu_open = false;
        self.tag_menu_open = false;
        self.tag_menu_opened_from_button = false;
        self.composer_add_menu_open = false;
        self.composer_editor.update(cx, |ed, _| ed.set_mention_popup_open(false));
        cx.notify();
    }

    pub fn add_or_select_recipient(&mut self, participant_id: &str, strip_at_token: bool, cx: &mut Context<Self>) {
        if self.everyone_selected || self.recipient_mode == RecipientMode::AllRoomAi {
            self.everyone_selected = false;
            self.selected_recipient_ids.clear();
        }
        if !self.selected_recipient_ids.iter().any(|id| id == participant_id) {
            if let Some(p) = self.participants.iter().find(|p| p.id == participant_id) {
                self.selected_recipient_ids.push(p.id.clone());
            }
        }
        self.recipient_mode = if self.selected_recipient_ids.is_empty() {
            RecipientMode::None
        } else {
            RecipientMode::Selected
        };
        self.refresh_audience_mode_label();
        if strip_at_token {
            self.composer_editor.update(cx, |ed, cx| {
                if let Some((at_idx, _)) = ed.buf.active_at_query() {
                    let cur = ed.buf.cursor_offset();
                    ed.buf.replace_range(at_idx..cur, "", true);
                    cx.notify();
                }
            });
            self.input_text = self.composer_editor.read(cx).text();
        }
        self.tag_menu_open = false;
        self.tag_menu_opened_from_button = false;
        self.tag_menu_selected_idx = 0;
        self.composer_editor.update(cx, |ed, _| ed.set_mention_popup_open(false));
        cx.notify();
    }

    pub fn toggle_recipient_id(&mut self, participant_id: &str, cx: &mut Context<Self>) {
        if self.everyone_selected || self.recipient_mode == RecipientMode::AllRoomAi {
            self.everyone_selected = false;
            self.selected_recipient_ids.clear();
        }
        if let Some(pos) = self.selected_recipient_ids.iter().position(|id| id == participant_id) {
            self.selected_recipient_ids.remove(pos);
        } else if self.participants.iter().any(|p| p.id == participant_id) {
            self.selected_recipient_ids.push(participant_id.to_string());
        }
        self.recipient_mode = if self.selected_recipient_ids.is_empty() {
            RecipientMode::None
        } else {
            RecipientMode::Selected
        };
        self.refresh_audience_mode_label();
        cx.notify();
    }

    pub fn remove_recipient_chip(&mut self, participant_id: Option<&str>, cx: &mut Context<Self>) {
        match participant_id {
            None => {
                self.everyone_selected = false;
                self.selected_recipient_ids.clear();
            }
            Some(pid) => {
                self.everyone_selected = false;
                self.selected_recipient_ids.retain(|id| id != pid);
            }
        }
        self.recipient_mode = if self.selected_recipient_ids.is_empty() {
            RecipientMode::None
        } else {
            RecipientMode::Selected
        };
        self.refresh_audience_mode_label();
        cx.notify();
    }

    pub fn remove_last_recipient_chip(&mut self, cx: &mut Context<Self>) {
        if self.everyone_selected || self.recipient_mode == RecipientMode::AllRoomAi {
            self.clear_all_recipients(cx);
        } else if !self.selected_recipient_ids.is_empty() {
            self.selected_recipient_ids.pop();
            self.recipient_mode = if self.selected_recipient_ids.is_empty() {
                RecipientMode::None
            } else {
                RecipientMode::Selected
            };
            self.refresh_audience_mode_label();
            cx.notify();
        }
    }

    pub fn clear_all_recipients(&mut self, cx: &mut Context<Self>) {
        self.everyone_selected = false;
        self.recipient_mode = RecipientMode::None;
        self.selected_recipient_ids.clear();
        self.refresh_audience_mode_label();
        cx.notify();
    }

    pub fn prune_invalid_recipients(&mut self) {
        self.selected_recipient_ids
            .retain(|id| self.participants.iter().any(|p| &p.id == id && !crate::persistence::is_self_participant(p)));
        if self.everyone_selected || self.recipient_mode == RecipientMode::AllRoomAi {
            self.selected_recipient_ids = self
                .participants
                .iter()
                .filter(|p| p.principal_type != "HUMAN" && p.principal_type != "SYSTEM")
                .map(|p| p.id.clone())
                .collect();
        } else {
            self.recipient_mode = if self.selected_recipient_ids.is_empty() {
                RecipientMode::None
            } else {
                RecipientMode::Selected
            };
        }
        self.refresh_audience_mode_label();
    }

    pub fn refresh_audience_mode_label(&mut self) {
        if self.everyone_selected || self.recipient_mode == RecipientMode::AllRoomAi {
            self.audience_mode = "Everyone in room".into();
        } else if self.selected_recipient_ids.is_empty() {
            self.audience_mode = "Room message".into();
        } else if self.selected_recipient_ids.len() == 1 {
            let pid = &self.selected_recipient_ids[0];
            self.audience_mode = self
                .participants
                .iter()
                .find(|p| &p.id == pid)
                .map(|p| p.display_name.clone())
                .unwrap_or_else(|| "1 selected".into());
        } else {
            self.audience_mode = format!("{} selected", self.selected_recipient_ids.len());
        }
    }

    pub fn filtered_mention_members(&self, query_lower: &str) -> Vec<UiParticipant> {
        let mut seen = std::collections::HashSet::new();
        let mut matching = Vec::new();
        for p in &self.participants {
            if crate::persistence::is_self_participant(p) {
                continue;
            }
            let key = if !p.handle.trim().is_empty() {
                p.handle.trim().to_lowercase()
            } else {
                p.id.to_lowercase()
            };
            if !seen.insert(key) {
                continue;
            }
            if query_lower.is_empty()
                || p.display_name.to_lowercase().contains(query_lower)
                || p.handle.trim_start_matches('@').to_lowercase().contains(query_lower)
                || p.role_title.to_lowercase().contains(query_lower)
            {
                matching.push(p.clone());
            }
        }
        matching
    }

    pub fn open_tag_menu_from_at(&mut self, cx: &mut Context<Self>) {
        self.tag_menu_open = true;
        self.tag_menu_opened_from_button = false;
        self.tag_menu_selected_idx = 0;
        self.audience_menu_open = false;
        self.emoji_picker_open = false;
        self.composer_add_menu_open = false;
        self.composer_editor.update(cx, |ed, _| ed.set_mention_popup_open(true));
        cx.notify();
    }

    pub fn close_tag_menu(&mut self, cx: &mut Context<Self>) {
        self.tag_menu_open = false;
        self.tag_menu_opened_from_button = false;
        self.tag_menu_selected_idx = 0;
        self.composer_editor.update(cx, |ed, _| ed.set_mention_popup_open(false));
        cx.notify();
    }

    pub fn sync_mention_menu_with_editor(&mut self, force_close_if_absent: bool, cx: &mut Context<Self>) {
        let query = self.composer_editor.read(cx).buf.active_at_query();
        match query {
            Some(_) => {
                if self.tag_menu_open {
                    let count = self.mention_option_count(cx);
                    if count == 0 {
                        self.tag_menu_selected_idx = 0;
                    } else if self.tag_menu_selected_idx >= count {
                        self.tag_menu_selected_idx = count - 1;
                    }
                }
            }
            None => {
                if self.tag_menu_open && (force_close_if_absent || !self.tag_menu_opened_from_button) {
                    self.tag_menu_open = false;
                    self.tag_menu_opened_from_button = false;
                    self.tag_menu_selected_idx = 0;
                    self.composer_editor.update(cx, |ed, _| ed.set_mention_popup_open(false));
                }
            }
        }
    }

    pub fn mention_option_count(&self, cx: &App) -> usize {
        let q = self
            .composer_editor
            .read(cx)
            .buf
            .active_at_query()
            .map(|(_, s)| s.to_lowercase())
            .unwrap_or_default();
        let show_everyone = q.is_empty() || "everyone".contains(&q) || "all".contains(&q);
        let members = self.filtered_mention_members(&q);
        (if show_everyone { 1 } else { 0 }) + members.len()
    }

    pub fn move_tag_menu_selection(&mut self, delta: isize, cx: &mut Context<Self>) {
        let count = self.mention_option_count(cx);
        if count == 0 {
            return;
        }
        let cur = self.tag_menu_selected_idx.min(count - 1) as isize;
        let next = (cur + delta).rem_euclid(count as isize) as usize;
        self.tag_menu_selected_idx = next;
        self.tag_menu_scroll_handle.scroll_to_item(next);
        cx.notify();
    }

    pub fn confirm_highlighted_tag_menu_item(&mut self, cx: &mut Context<Self>) {
        let q = self
            .composer_editor
            .read(cx)
            .buf
            .active_at_query()
            .map(|(_, s)| s.to_lowercase())
            .unwrap_or_default();
        let show_everyone = q.is_empty() || "everyone".contains(&q) || "all".contains(&q);
        let members = self.filtered_mention_members(&q);
        let total = (if show_everyone { 1 } else { 0 }) + members.len();
        if total == 0 {
            self.close_tag_menu(cx);
            return;
        }
        let idx = self.tag_menu_selected_idx.min(total - 1);
        if show_everyone && idx == 0 {
            self.select_everyone_in_room(cx);
            self.composer_editor.update(cx, |ed, cx| {
                if let Some((at_idx, _)) = ed.buf.active_at_query() {
                    let cur = ed.buf.cursor_offset();
                    ed.buf.replace_range(at_idx..cur, "", true);
                    cx.notify();
                }
            });
            self.input_text = self.composer_editor.read(cx).text();
        } else {
            let m_idx = if show_everyone { idx - 1 } else { idx };
            if let Some(p) = members.get(m_idx) {
                let pid = p.id.clone();
                self.add_or_select_recipient(&pid, true, cx);
            }
        }
    }

    // =========================================================================
    // Native Windows Attachment Picker & Staged Attachment Controls
    // =========================================================================

    pub fn open_native_attachment_picker(&mut self, cx: &mut Context<Self>) {
        if self.attachment_picker_in_flight {
            return;
        }
        self.attachment_picker_in_flight = true;
        cx.notify();

        let draft_room = self.active_room.clone();
        cx.spawn(async move |this, cx| {
            let (tx, rx) = tokio::sync::oneshot::channel();
            std::thread::spawn(move || {
                let _ = tx.send(crate::attachments::pick_images_or_pdfs_native());
            });
            let picked = rx.await.unwrap_or_else(|_| Err("Picker cancelled".into()));

            let _ = this.update(cx, |app, cx| {
                app.attachment_picker_in_flight = false;
                match picked {
                    Ok(Some(paths)) if !paths.is_empty() => {
                        app.attach_validated_paths_for_room(paths, draft_room, cx);
                    }
                    Ok(_) => {
                        cx.notify();
                    }
                    Err(e) => {
                        app.toast_message = Some(format!("Attachment picker error: {}", e));
                        cx.notify();
                    }
                }
            });
        })
        .detach();
    }

    pub fn attach_validated_paths(&mut self, paths: &[std::path::PathBuf], cx: &mut Context<Self>) {
        self.attach_validated_paths_for_room(paths.to_vec(), self.active_room.clone(), cx);
    }

    fn attach_validated_paths_for_room(&mut self, paths: Vec<std::path::PathBuf>, room: String, cx: &mut Context<Self>) {
        let storage_dir = crate::attachments::attachments_storage_dir();
        self.set_toast("Preparing attachments…");
        cx.spawn(async move |this, cx| {
            let results = cx.background_executor().spawn(async move {
                paths.iter().map(|path| crate::attachments::validate_and_stage_file(path, &storage_dir)).collect::<Vec<_>>()
            }).await;
            let _ = this.update(cx, |app, cx| {
                let mut added = 0;
                let mut error = None;
                for result in results {
                    match result {
                        Ok(att) => {
                            if app.active_room == room { app.pending_attachments.push(att); }
                            else { app.room_attachment_drafts.entry(room.clone()).or_default().push(att); }
                            added += 1;
                        }
                        Err(e) => { if error.is_none() { error = Some(e); } }
                    }
                }
                app.set_toast(match error {
                    Some(e) => format!("Attached {added} file(s); {e}"),
                    None => format!("Attached {added} file(s) to {room}"),
                });
                app.persist_ui_prefs(); cx.notify();
            });
        }).detach();
        cx.notify();
    }

    pub fn attach_clipboard_image(&mut self, img: &gpui::Image, cx: &mut Context<Self>) {
        let storage_dir = crate::attachments::attachments_storage_dir();
        match crate::attachments::stage_clipboard_image(img.format(), img.bytes(), &storage_dir) {
            Ok(att) => {
                self.pending_attachments.push(att);
                self.toast_message = Some("Attached image from clipboard".into());
            }
            Err(e) => {
                self.toast_message = Some(e);
            }
        }
        cx.notify();
    }

    pub fn remove_pending_attachment(&mut self, att_id: &str, cx: &mut Context<Self>) {
        self.pending_attachments.retain(|a| a.id != att_id);
        self.persist_ui_prefs();
        cx.notify();
    }

    // =========================================================================
    // Persistent Message Reactions
    // =========================================================================

    pub fn toggle_message_reaction(&mut self, message_id: &str, emoji: &str, cx: &mut Context<Self>) {
        let op = self
            .participants
            .iter()
            .find(|p| crate::persistence::is_self_participant(p))
            .cloned()
            .unwrap_or_else(crate::persistence::default_operator_participant);

        let updated_list = if let Some(db) = &self.local_db {
            match db.toggle_reaction(message_id, &op.id, Some(&op.display_name), emoji) {
                Ok((_added, list)) => Some(list),
                Err(e) => {
                    self.toast_message = Some(format!("Reaction error: {}", e));
                    None
                }
            }
        } else {
            None
        };

        if let Some(m) = self.messages.iter_mut().find(|m| m.id == message_id) {
            if let Some(list) = updated_list {
                m.reactions = list;
            } else if let Some(pos) = m.reactions.iter().position(|r| r.participant_id == op.id && r.emoji == emoji) {
                m.reactions.remove(pos);
            } else {
                m.reactions.push(MessageReaction {
                    emoji: emoji.to_string(),
                    participant_id: op.id.clone(),
                    participant_name: op.display_name.clone(),
                    created_at_ms: crate::persistence::now_ms(),
                });
            }
        }
        self.channel_history.insert(self.active_room.clone(), self.messages.clone());
        self.reaction_picker_msg_id = None;
        self.active_msg_menu = None;
        cx.notify();
    }

    // =========================================================================
    // Scheduled Messages (Create, Edit, Cancel & Overdue / Background Dispatch)
    // =========================================================================

    pub fn open_schedule_modal(&mut self, open_queue_tab: bool, cx: &mut Context<Self>) {
        if !open_queue_tab {
            let (d, t) = default_schedule_date_time(15);
            self.sched_date = d;
            self.sched_time = t;
        }
        self.sched_tab_queue = open_queue_tab;
        self.editing_schedule_id = None;
        if let Some(db) = &self.local_db {
            if let Ok(list) = db.list_scheduled_messages(None) {
                self.scheduled_messages = list;
            }
        }
        self.active_modal = ActiveModal::ScheduleMessage;
        self.tag_menu_open = false;
        self.audience_menu_open = false;
        self.emoji_picker_open = false;
        self.composer_add_menu_open = false;
        cx.notify();
    }

    pub fn confirm_schedule_message(&mut self, cx: &mut Context<Self>) {
        let scheduled_at_ms = match parse_local_schedule_ms(&self.sched_date, &self.sched_time) {
            Ok(ts) => ts,
            Err(err) => {
                self.toast_message = Some(err);
                cx.notify();
                return;
            }
        };
        if scheduled_at_ms <= crate::persistence::now_ms() - 30_000 {
            self.toast_message = Some("Pick a future date and time to schedule.".into());
            cx.notify();
            return;
        }

        let editor_text = self.composer_editor.read(cx).text();
        let trimmed = editor_text.trim().to_string();

        if let Some(edit_id) = self.editing_schedule_id.clone() {
            let updated_text = if trimmed.is_empty() {
                self.scheduled_messages
                    .iter()
                    .find(|s| s.id == edit_id)
                    .map(|s| s.content_text.clone())
                    .unwrap_or_default()
            } else {
                trimmed
            };
            if let Some(db) = &self.local_db {
                let _ = db.update_scheduled_message(&edit_id, &updated_text, scheduled_at_ms);
                if let Ok(list) = db.list_scheduled_messages(None) {
                    self.scheduled_messages = list;
                }
            }
            self.editing_schedule_id = None;
            self.sched_tab_queue = true;
            self.composer_editor.update(cx, |ed, cx| ed.clear(cx));
            self.input_text.clear();
            self.toast_message = Some(format!("Rescheduled for {}", format_local_ms(scheduled_at_ms)));
            cx.notify();
            return;
        }

        if trimmed.is_empty() && self.pending_attachments.is_empty() {
            self.toast_message = Some("Enter a message or attach a file before scheduling.".into());
            cx.notify();
            return;
        }

        let rid = self.ensure_active_room_persisted();
        let op = self
            .participants
            .iter()
            .find(|p| crate::persistence::is_self_participant(p))
            .cloned()
            .unwrap_or_else(crate::persistence::default_operator_participant);

        let rec = ScheduledMessageRecord {
            id: format!("sched-{}", uuid_simple()),
            room_id: rid,
            room_title: self.active_room.clone(),
            sender_id: op.id,
            content_text: trimmed,
            everyone_selected: self.everyone_selected,
            recipient_ids: self.selected_recipient_ids.clone(),
            attachments: self.pending_attachments.clone(),
            scheduled_at_ms,
            timezone_label: local_timezone_label(),
            status: "PENDING".into(),
            delivered_delayed: false,
            error_message: None,
            created_at_ms: crate::persistence::now_ms(),
            sent_at_ms: None,
        };

        if let Some(db) = &self.local_db {
            match db.insert_scheduled_message(&rec) {
                Ok(_stored) => {
                    if let Ok(list) = db.list_scheduled_messages(None) {
                        self.scheduled_messages = list;
                    }
                    self.composer_editor.update(cx, |ed, cx| ed.clear(cx));
                    self.input_text.clear();
                    self.pending_attachments.clear();
                    self.persist_ui_prefs();
                    self.selected_recipient_ids.clear();
                    self.everyone_selected = false;
                    self.refresh_audience_mode_label();
                    self.active_modal = ActiveModal::None;
                    self.toast_message = Some(format!("Scheduled for {}", format_local_ms(scheduled_at_ms)));
                }
                Err(e) => {
                    self.toast_message = Some(format!("Failed to schedule: {}", e));
                }
            }
        } else {
            self.scheduled_messages.push(rec);
            self.active_modal = ActiveModal::None;
        }
        cx.notify();
    }

    pub fn begin_edit_scheduled(&mut self, sched_id: &str, cx: &mut Context<Self>) {
        if let Some(item) = self.scheduled_messages.iter().find(|s| s.id == sched_id).cloned() {
            self.editing_message_id = None;
            self.editing_schedule_id = Some(item.id);
            self.sched_tab_queue = false;
            if let Some(dt) = chrono::DateTime::from_timestamp_millis(item.scheduled_at_ms) {
                let local = dt.with_timezone(&chrono::Local);
                self.sched_date = local.format("%Y-%m-%d").to_string();
                self.sched_time = local.format("%H:%M").to_string();
            }
            self.composer_editor.update(cx, |ed, cx| ed.set_text(item.content_text, cx));
            cx.notify();
        }
    }

    pub fn cancel_scheduled_item(&mut self, sched_id: &str, cx: &mut Context<Self>) {
        if let Some(db) = &self.local_db {
            let _ = db.cancel_scheduled_message(sched_id);
            if let Ok(list) = db.list_scheduled_messages(None) {
                self.scheduled_messages = list;
            }
        } else {
            self.scheduled_messages.retain(|s| s.id != sched_id);
        }
        self.toast_message = Some("Scheduled message cancelled".into());
        cx.notify();
    }

    pub fn process_due_scheduled_messages(&mut self, force: bool, cx: &mut Context<Self>) -> bool {
        if !force {
            if let Some(last) = self.last_schedule_tick {
                if last.elapsed() < std::time::Duration::from_millis(500) {
                    return false;
                }
            }
        }
        self.last_schedule_tick = Some(std::time::Instant::now());

        let Some(db) = &self.local_db else {
            return false;
        };
        let now = crate::persistence::now_ms();
        let Ok(due) = db.claim_due_scheduled_messages(now) else {
            return false;
        };
        if due.is_empty() {
            return false;
        }

        let original_room = self.active_room.clone();
        for rec in due {
            if rec.room_title != self.active_room {
                self.switch_room(&rec.room_title, cx);
            }
            let res = self.dispatch_submission_internal(
                rec.content_text.clone(),
                rec.attachments.clone(),
                rec.everyone_selected,
                rec.recipient_ids.clone(),
                rec.delivered_delayed,
                Some(current_timestamp()),
                cx,
            );
            if let Some(db2) = &self.local_db {
                match res {
                    Ok(()) => {
                        let _ = db2.mark_scheduled_result(&rec.id, true, None, crate::persistence::now_ms());
                        self.toast_message = Some(if rec.delivered_delayed {
                            format!("Delivered overdue scheduled message to #{}", rec.room_title)
                        } else {
                            format!("Sent scheduled message to #{}", rec.room_title)
                        });
                    }
                    Err(ref e) => {
                        let _ = db2.mark_scheduled_result(&rec.id, false, Some(e), 0);
                        self.toast_message = Some(format!("Scheduled delivery failed: {}", e));
                    }
                }
            }
        }
        if self.active_room != original_room {
            self.switch_room(&original_room, cx);
        }
        if let Some(db2) = &self.local_db {
            if let Ok(list) = db2.list_scheduled_messages(None) {
                self.scheduled_messages = list;
            }
        }
        true
    }

    // =========================================================================
    // Unified Composer Submission & Clearing (Single Path)
    // =========================================================================

    pub fn begin_edit_message(&mut self, msg_id: &str, cx: &mut Context<Self>) {
        let Some(msg) = self.messages.iter().find(|m| m.id == msg_id).cloned() else {
            return;
        };
        if !crate::components::messages::is_self_chat_sender(&self.participants, &msg) {
            return;
        }
        self.editing_schedule_id = None;
        self.replying_to = None;
        self.replying_to_id = None;
        self.editing_message_id = Some(msg.id);
        self.input_text = msg.text.clone();
        self.composer_editor.update(cx, |ed, cx| ed.set_text(msg.text, cx));
        self.active_input_field = ActiveInputField::ChatMessage;
        cx.notify();
    }

    pub fn cancel_edit_message(&mut self, cx: &mut Context<Self>) {
        self.editing_message_id = None;
        let restored = self.room_drafts.get(&self.active_room).cloned().unwrap_or_default();
        self.input_text = restored.clone();
        self.composer_editor.update(cx, |ed, cx| ed.set_text(restored, cx));
        cx.notify();
    }

    pub fn open_thread_for_message(&mut self, msg_id: &str, cx: &mut Context<Self>) {
        if !self.messages.iter().any(|m| m.id == msg_id) {
            return;
        }
        self.active_thread_root_id = Some(msg_id.to_string());
        self.right_sidebar_open = true;
        self.room_panel = RoomPanel::Thread;
        self.persist_ui_prefs();
        cx.notify();
    }

    pub fn format_room_transcript_markdown(room_title: &str, messages: &[UiMessage]) -> String {
        let mut out = format!("# {}\n\n", room_title);
        for m in messages {
            if m.sender_type == "SYSTEM" && m.activity_state.as_deref() != Some("Failed") {
                continue;
            }
            let ts = if m.timestamp.trim().is_empty() { "Saved" } else { m.timestamp.trim() };
            let edited = if m.edited_at_ms.is_some() { " (edited)" } else { "" };
            out.push_str(&format!("### {} · {}{}\n\n{}\n\n", m.sender, ts, edited, m.text.trim()));
        }
        out
    }

    pub fn export_room_markdown(&mut self, cx: &mut Context<Self>) {
        if self.messages.is_empty() {
            self.set_toast("No messages in this room to export.");
            cx.notify();
            return;
        }
        let md = Self::format_room_transcript_markdown(&self.active_room, &self.messages);
        cx.write_to_clipboard(gpui::ClipboardItem::new_string(md));
        self.room_context_menu = None;
        self.set_toast(format!("Copied #{} Markdown transcript to clipboard", self.active_room));
        cx.notify();
    }

    pub fn open_prompt_library(&mut self, prefill_from_composer: bool, cx: &mut Context<Self>) {
        self.dismiss_all_floating_overlays();
        self.active_modal = ActiveModal::PromptLibrary;
        self.prompt_lib_search.clear();
        if prefill_from_composer {
            let draft = self.composer_editor.read(cx).text().trim().to_string();
            if !draft.is_empty() {
                self.prompt_lib_new_open = true;
                self.prompt_lib_new_body = draft;
                if self.prompt_lib_new_title.trim().is_empty() {
                    self.prompt_lib_new_title = "Saved draft prompt".into();
                }
                self.active_input_field = ActiveInputField::PromptTitleInput;
            } else {
                self.prompt_lib_new_open = false;
                self.active_input_field = ActiveInputField::PromptLibrarySearch;
            }
        } else {
            self.prompt_lib_new_open = false;
            self.active_input_field = ActiveInputField::PromptLibrarySearch;
        }
        cx.notify();
    }

    pub fn builtin_prompt_templates() -> Vec<SavedPromptTemplate> {
        vec![
            SavedPromptTemplate {
                id: "builtin-summary-exec".into(),
                title: "Executive summary".into(),
                category: "Summary".into(),
                prompt: "Summarize the key points, decisions, and open questions concisely with bullet points.".into(),
                is_builtin: true,
                created_at_ms: 0,
            },
            SavedPromptTemplate {
                id: "builtin-summary-plan".into(),
                title: "Action plan & owners".into(),
                category: "Summary".into(),
                prompt: "Break this goal into concrete next steps, dependencies, risks, and suggested owners.".into(),
                is_builtin: true,
                created_at_ms: 0,
            },
            SavedPromptTemplate {
                id: "builtin-code-review".into(),
                title: "Code review & edge cases".into(),
                category: "Code".into(),
                prompt: "Review this code for correctness bugs, security issues, edge cases, and simpler structure.".into(),
                is_builtin: true,
                created_at_ms: 0,
            },
            SavedPromptTemplate {
                id: "builtin-code-debug".into(),
                title: "Root-cause diagnosis".into(),
                category: "Code".into(),
                prompt: "Trace the root cause of this failure, explain why it occurs, and propose the minimal surgical fix.".into(),
                is_builtin: true,
                created_at_ms: 0,
            },
            SavedPromptTemplate {
                id: "builtin-design-compare".into(),
                title: "Compare two architectures".into(),
                category: "Design".into(),
                prompt: "Compare two practical architectural approaches for this problem, highlighting tradeoffs and failure modes.".into(),
                is_builtin: true,
                created_at_ms: 0,
            },
            SavedPromptTemplate {
                id: "builtin-design-ui".into(),
                title: "UI & UX polish audit".into(),
                category: "Design".into(),
                prompt: "Critique the visual hierarchy, keyboard accessibility, contrast, and spacing of this interface and suggest focused improvements.".into(),
                is_builtin: true,
                created_at_ms: 0,
            },
            SavedPromptTemplate {
                id: "builtin-research-brief".into(),
                title: "Deep research brief".into(),
                category: "Research".into(),
                prompt: "Investigate this topic thoroughly, verify assumptions, cite concrete evidence, and list unknown gaps.".into(),
                is_builtin: true,
                created_at_ms: 0,
            },
            SavedPromptTemplate {
                id: "builtin-research-critique".into(),
                title: "Challenge assumptions".into(),
                category: "Research".into(),
                prompt: "Play devil's advocate on this proposal: surface hidden risks, counterarguments, and missing edge cases.".into(),
                is_builtin: true,
                created_at_ms: 0,
            },
        ]
    }

    pub fn all_prompt_templates(&self) -> Vec<SavedPromptTemplate> {
        let mut all = self.saved_prompts.clone();
        all.extend(Self::builtin_prompt_templates());
        all
    }

    pub fn save_custom_prompt_template(&mut self, cx: &mut Context<Self>) {
        let title = self.prompt_lib_new_title.trim().to_string();
        let body = self.prompt_lib_new_body.trim().to_string();
        if title.is_empty() || body.is_empty() {
            self.set_toast("Enter both a title and prompt text");
            cx.notify();
            return;
        }
        let category = if self.prompt_lib_new_category.trim().is_empty() {
            "Custom".to_string()
        } else {
            self.prompt_lib_new_category.trim().to_string()
        };
        let item = SavedPromptTemplate {
            id: format!("prompt-{}", uuid_simple()),
            title,
            category,
            prompt: body,
            is_builtin: false,
            created_at_ms: crate::persistence::now_ms(),
        };
        self.saved_prompts.insert(0, item);
        self.prompt_lib_new_open = false;
        self.prompt_lib_new_title.clear();
        self.prompt_lib_new_body.clear();
        self.active_input_field = ActiveInputField::PromptLibrarySearch;
        self.persist_ui_prefs();
        self.set_toast("Saved template to Prompt Library");
        cx.notify();
    }

    pub fn delete_custom_prompt_template(&mut self, id: &str, cx: &mut Context<Self>) {
        let prev = self.saved_prompts.len();
        self.saved_prompts.retain(|p| p.id != id);
        if self.saved_prompts.len() != prev {
            self.persist_ui_prefs();
            self.set_toast("Removed prompt template");
            cx.notify();
        }
    }

    pub fn builtin_chat_lists() -> Vec<ChatListDef> {
        vec![
            ChatListDef { id: "favorites".into(), name: "Favorites".into(), color_hex: 0x14b8a6, is_builtin: true },
            ChatListDef { id: "code".into(), name: "Code".into(), color_hex: 0xf59e0b, is_builtin: true },
            ChatListDef { id: "research".into(), name: "Research".into(), color_hex: 0x10b981, is_builtin: true },
            ChatListDef { id: "archived".into(), name: "Archived".into(), color_hex: 0xf43f5e, is_builtin: true },
        ]
    }

    pub fn all_chat_lists(&self) -> Vec<ChatListDef> {
        let mut out = Self::builtin_chat_lists();
        // Insert custom lists right before Archived so Archived stays last
        let insert_at = out.len().saturating_sub(1);
        for (offset, c) in self.custom_chat_lists.iter().cloned().enumerate() {
            out.insert(insert_at + offset, c);
        }
        out
    }

    pub fn create_custom_chat_list(&mut self, cx: &mut Context<Self>) {
        let name = self.new_chat_list_name.trim().to_string();
        if name.is_empty() {
            self.set_toast("Enter a list name");
            cx.notify();
            return;
        }
        let id = format!("list-{}", uuid_simple());
        let item = ChatListDef {
            id: id.clone(),
            name: name.chars().take(24).collect(),
            color_hex: self.new_chat_list_color,
            is_builtin: false,
        };
        self.custom_chat_lists.push(item);
        self.new_chat_list_open = false;
        self.new_chat_list_name.clear();
        self.active_input_field = ActiveInputField::ChatMessage;
        self.persist_ui_prefs();
        self.set_toast(format!("Created list \"{}\"", name));
        cx.notify();
    }

    pub fn delete_custom_chat_list(&mut self, list_id: &str, cx: &mut Context<Self>) {
        let prev = self.custom_chat_lists.len();
        self.custom_chat_lists.retain(|l| l.id != list_id);
        if self.custom_chat_lists.len() != prev {
            for tags in self.room_list_tags.values_mut() {
                tags.retain(|t| t != list_id);
            }
            if self.selected_chat_list.as_deref() == Some(list_id) {
                self.selected_chat_list = None;
            }
            self.persist_ui_prefs();
            self.set_toast("Removed custom list");
            cx.notify();
        }
    }

    pub fn toggle_room_list_tag(&mut self, room: &str, list_id: &str, cx: &mut Context<Self>) {
        if list_id == "archived" {
            self.toggle_room_archive(room, cx);
            return;
        }
        let tags = self.room_list_tags.entry(room.to_string()).or_default();
        if let Some(pos) = tags.iter().position(|t| t == list_id) {
            tags.remove(pos);
        } else {
            tags.push(list_id.to_string());
        }
        self.persist_ui_prefs();
        cx.notify();
    }

    pub fn toggle_room_archive(&mut self, room: &str, cx: &mut Context<Self>) {
        if self.room_ids.get(room).map(String::as_str) == Some("room-global-control") {
            self.set_toast("Launch room cannot be archived");
            cx.notify();
            return;
        }
        let archived_now = if self.archived_rooms.contains(room) {
            self.archived_rooms.remove(room);
            false
        } else {
            self.archived_rooms.insert(room.to_string());
            true
        };
        self.room_context_menu = None;
        self.persist_ui_prefs();
        self.set_toast(if archived_now {
            format!("Archived #{}", room)
        } else {
            format!("Unarchived #{}", room)
        });
        cx.notify();
    }

    pub fn open_documents_modal(&mut self, cx: &mut Context<Self>) {
        self.dismiss_all_floating_overlays();
        self.active_modal = ActiveModal::Documents;
        self.docs_modal_search.clear();
        self.active_input_field = ActiveInputField::DocumentsModalSearch;
        cx.notify();
    }

    pub fn open_history_modal(&mut self, cx: &mut Context<Self>) {
        self.dismiss_all_floating_overlays();
        self.active_modal = ActiveModal::History;
        self.history_modal_search.clear();
        self.active_input_field = ActiveInputField::HistoryModalSearch;
        cx.notify();
    }

    pub fn apply_starter_prompt(&mut self, prompt: &str, cx: &mut Context<Self>) {
        self.editing_message_id = None;
        self.editing_schedule_id = None;
        self.input_text = prompt.to_string();
        self.composer_editor.update(cx, |ed, cx| ed.set_text(prompt.to_string(), cx));
        self.active_input_field = ActiveInputField::ChatMessage;
        cx.notify();
    }

    pub fn submit_thread_reply(&mut self, cx: &mut Context<Self>) {
        let Some(root_id) = self.active_thread_root_id.clone() else {
            return;
        };
        let text = self.thread_editor.read(cx).text();
        if text.trim().is_empty() {
            return;
        }
        let root_pair = self
            .messages
            .iter()
            .find(|m| m.id == root_id)
            .map(|m| (m.sender.clone(), m.text.clone()));
        self.replying_to = root_pair;
        self.replying_to_id = Some(root_id);
        match self.dispatch_submission_internal(text, Vec::new(), false, Vec::new(), false, None, cx) {
            Ok(()) => {
                self.thread_editor.update(cx, |ed, cx| ed.clear(cx));
                self.feed_list_state.scroll_to_reveal_item(self.messages.len().saturating_sub(1));
            }
            Err(err) => {
                self.set_toast(err);
            }
        }
        cx.notify();
    }

    pub fn submit_composer_message(&mut self, cx: &mut Context<Self>) {
        let text = self.composer_editor.read(cx).text();
        if let Some(edit_id) = self.editing_message_id.clone() {
            let trimmed = text.trim().to_string();
            if trimmed.is_empty() {
                self.set_toast("Edited message cannot be empty.");
                cx.notify();
                return;
            }
            let edited_ms = crate::persistence::now_ms();
            let mut updated_copy = None;
            if let Some(m) = self.messages.iter_mut().find(|m| m.id == edit_id) {
                m.text = trimmed.clone();
                m.edited_at_ms = Some(edited_ms);
                updated_copy = Some(m.clone());
            }
            if let Some(updated) = updated_copy {
                self.channel_history.insert(self.active_room.clone(), self.messages.clone());
                self.persist_message(&updated);
                self.editing_message_id = None;
                self.composer_editor.update(cx, |ed, cx| ed.clear(cx));
                self.input_text.clear();
                self.room_drafts.remove(&self.active_room);
                self.persist_ui_prefs();
                self.set_toast("Message updated in local room history");
            } else {
                self.editing_message_id = None;
            }
            cx.notify();
            return;
        }
        let attachments = self.pending_attachments.clone();
        let everyone = self.everyone_selected;
        let recipients = self.selected_recipient_ids.clone();

        if text.trim().is_empty() && attachments.is_empty() {
            return;
        }

        match self.dispatch_submission_internal(text, attachments, everyone, recipients, false, None, cx) {
            Ok(()) => {
                self.composer_editor.update(cx, |ed, cx| ed.clear(cx));
                self.input_text.clear();
                self.pending_attachments.clear();
                    self.persist_ui_prefs();
                self.selected_recipient_ids.clear();
                self.everyone_selected = false;
                self.refresh_audience_mode_label();
                self.tag_menu_open = false;
                self.audience_menu_open = false;
                self.emoji_picker_open = false;
                self.composer_add_menu_open = false;
                self.feed_list_state.scroll_to_reveal_item(self.messages.len().saturating_sub(1));
            }
            Err(err) => {
                self.toast_message = Some(err);
            }
        }
        cx.notify();
    }

    /// Legacy entry point kept aligned with unified dispatch + composer clearing.
    pub fn send_prompt(&mut self, text: String, cx: &mut Context<Self>) {
        let attachments = self.pending_attachments.clone();
        let everyone = self.everyone_selected;
        let recipients = self.selected_recipient_ids.clone();
        if text.trim().is_empty() && attachments.is_empty() {
            return;
        }
        if let Ok(()) = self.dispatch_submission_internal(text, attachments, everyone, recipients, false, None, cx) {
            self.composer_editor.update(cx, |ed, cx| ed.clear(cx));
            self.input_text.clear();
            self.pending_attachments.clear();
                    self.persist_ui_prefs();
            self.selected_recipient_ids.clear();
            self.everyone_selected = false;
            self.refresh_audience_mode_label();
            self.feed_list_state.scroll_to_reveal_item(self.messages.len().saturating_sub(1));
        }
        cx.notify();
    }

    pub fn dispatch_submission_internal(
        &mut self,
        text: String,
        attachments: Vec<ComposerAttachment>,
        everyone_selected: bool,
        recipient_ids: Vec<String>,
        scheduled_delayed: bool,
        timestamp_override: Option<String>,
        cx: &mut Context<Self>,
    ) -> Result<(), String> {
        let trimmed = text.trim();
        if trimmed.is_empty() && attachments.is_empty() {
            return Err("Message is empty".into());
        }

        let user_msg_id = format!("usr-{}", uuid_simple());
        let content = trimmed.to_string();
        let reply_payload = self.replying_to.clone();
        let reply_id = self.replying_to_id.clone();
        let sender_name = self
            .participants
            .iter()
            .find(|p| crate::persistence::is_self_participant(p))
            .or_else(|| self.participants.iter().find(|p| p.principal_type == "HUMAN"))
            .map(|p| p.display_name.clone())
            .unwrap_or_else(|| "Operator".to_string());

        if let Some(ambig) = find_ambiguous_mention(&self.participants, &content) {
            let msg = format!("Ambiguous mention '@{ambig}' matches multiple room members; use a unique @handle.");
            self.set_toast(msg.clone());
            return Err(msg);
        }

        let mut resolved = resolve_submission_targets(
            &self.participants,
            &self.direct_messages,
            &self.active_room,
            everyone_selected,
            &recipient_ids,
            &content,
        );
        let room_meta = self.room_metadata.get(&self.active_room).cloned().unwrap_or_default();
        let pre_filter_len = resolved.target_ais.len();
        resolved.target_ais.retain(|ai| room_meta.agent_configs.get(&ai.id).map(|c| c.enabled).unwrap_or(true));
        if pre_filter_len > 0 && resolved.target_ais.is_empty() {
            self.set_toast("Targeted agent(s) are currently disabled in Agent Roster.");
        }
        if resolved.target_ais.is_empty() && !resolved.is_everyone && recipient_ids.is_empty() {
            if let Some((default_id, _)) = room_meta.agent_configs.iter().find(|(_, cfg)| cfg.is_default && cfg.enabled) {
                if let Some(default_ai) = self.participants.iter().find(|p| &p.id == default_id && p.principal_type != "HUMAN" && p.principal_type != "SYSTEM") {
                    resolved.target_ais.push(default_ai.clone());
                    resolved.recipient_labels.push(format!("{} (Default)", default_ai.display_name));
                }
            }
        }
        resolved.target_ais.sort_by_key(|ai| room_meta.agent_configs.get(&ai.id).map(|c| c.priority).unwrap_or(100));
        let resolved_recipient_ids: Vec<String> = resolved.target_ais.iter().map(|a| a.id.clone()).collect();

        let user_msg = UiMessage {
            id: user_msg_id.clone(),
            sender: sender_name,
            sender_type: "HUMAN".into(),
            badge: "YOU".into(),
            role_subtitle: "Lead".into(),
            text: content.clone(),
            timestamp: timestamp_override.unwrap_or_else(current_timestamp),
            reply_to: reply_payload,
            parent_message_id: reply_id.clone(),
            created_at_ms: crate::persistence::now_ms(),
            attachments: attachments.clone(),
            recipient_labels: resolved.recipient_labels.clone(),
            recipient_ids: resolved_recipient_ids.clone(),
            scheduled_delayed,
            ..Default::default()
        };

        // Persist human message FIRST; on persistence error preserve composer draft safely
        if let Err(e) = self.try_persist_message(&user_msg) {
            return Err(format!("Failed to save message: {}", e));
        }

        self.replying_to = None; self.replying_to_id = None;
        self.messages.push(user_msg);
        self.channel_history.insert(self.active_room.clone(), self.messages.clone());

        if let Some(tx) = &self.cmd_tx {
            let target_ids_for_cmd: Vec<String> = resolved.target_ais.iter().map(|a| a.id.clone()).collect();
            let cmd = ClientStreamEvent {
                trace_id: format!("trace-{}", uuid_simple()),
                event: Some(client_stream_event::Event::SendMessage(SendHumanMessageCommand {
                    client_nonce: user_msg_id.clone(),
                    room_id: self.room_ids.get(&self.active_room).cloned().unwrap_or_else(|| "room-global-control".into()),
                    content_text: content.clone(),
                    parent_message_id: reply_id.clone().unwrap_or_default(),
                    target_agent_ids: target_ids_for_cmd,
                    attached_media: vec![],
                })),
            };
            let _ = tx.try_send(BackendCommand::StreamEvent(cmd));
        }

        if resolved.target_ais.is_empty() {
            self.feed_list_state.scroll_to_reveal_item(self.messages.len().saturating_sub(1));
            let _ = cx;
            return Ok(());
        }

        let active_room_id = self.ensure_active_room_persisted();
        if let Some(db) = &self.local_db {
            let recips: Vec<String> = resolved.target_ais.iter().map(|a| a.id.clone()).collect();
            for att in &attachments { let _ = db.record_managed_attachment(&active_room_id, &user_msg_id, att, &recips); }
        }
        self.dispatch_provider_targets(active_room_id, self.active_room.clone(), user_msg_id, content,
            attachments, resolved.target_ais, self.participants.clone(), self.messages.clone(), everyone_selected, recipient_ids);
        self.channel_history.insert(self.active_room.clone(), self.messages.clone());
        self.feed_list_state.scroll_to_reveal_item(self.messages.len().saturating_sub(1));
        Ok(())
    }

    pub fn append_provider_message(&mut self, room_id: &str, room_title: &str, target: &UiParticipant, message: UiMessage) {
        if let Some(db) = &self.local_db {
            let kind = if room_title.starts_with("DM: ") { "DIRECT" } else { "MULTI_AGENT" };
            if let Err(error) = db.upsert_message(room_id, room_title, kind, &message, Some(target)) {
                self.set_toast(format!("Could not save provider reply: {error}"));
            }
        }
        if room_title == self.active_room { self.messages.push(message); }
        else { self.channel_history.entry(room_title.into()).or_default().push(message); }
    }

    pub fn dispatch_provider_targets(&mut self, active_room_id: String, active_room_title: String,
        user_msg_id: String, content: String, attachments: Vec<ComposerAttachment>, targets: Vec<UiParticipant>,
        members: Vec<UiParticipant>, history: Vec<UiMessage>, everyone_selected: bool, recipient_ids: Vec<String>) {
        let prompt_for_ai = if !content.is_empty() {
            content.clone()
        } else {
            format!(
                "Please analyze the attached file(s): {}",
                attachments.iter().map(|a| a.filename.as_str()).collect::<Vec<_>>().join(", ")
            )
        };

        // Snapshot prior conversation history in this room for web rollover continuity if needed
        let mut history_context: Vec<(String, String)> = history.iter().rev()
            .filter(|m| m.sender_type == "HUMAN" || m.sender_type == "EXTERNAL_AGENT")
            .take(40).map(|m| (m.sender.clone(), m.text.clone())).collect();
        history_context.reverse();

        let room_meta = self.room_metadata.get(&active_room_title).cloned().unwrap_or_default();
        let active_shared_snapshot = self.shared_files.clone();

        for target in targets {
            let agent_cfg = room_meta.agent_configs.get(&target.id).cloned().unwrap_or_default();
            let base_prompt = format_outgoing_ai_prompt(
                &prompt_for_ai,
                &target,
                everyone_selected,
                &recipient_ids,
            );
            let roster: Vec<_> = members.iter().map(|p| serde_json::json!({
                "id":p.id,"name":p.display_name,"handle":p.handle,"type":p.principal_type,
                "role":p.role_title,"model":p.provider_model
            })).collect();

            let mut extra_directives = String::new();
            if !agent_cfg.custom_instructions.trim().is_empty() {
                extra_directives.push_str(&format!("\nAgent instructions: {}", agent_cfg.custom_instructions.trim()));
            }
            if !agent_cfg.assigned_task.trim().is_empty() {
                extra_directives.push_str(&format!("\nAssigned focus task: {}", agent_cfg.assigned_task.trim()));
            }
            if room_meta.shared_memory_enabled && agent_cfg.memory_enabled {
                if agent_cfg.shared_context_access {
                    let allowed_names: Vec<String> = active_shared_snapshot
                        .iter()
                        .filter(|f| !room_meta.excluded_context_file_ids.iter().any(|ex| ex == &f.id))
                        .filter(|f| room_meta.allows_context_file_for_agent(&f.id, &target.id))
                        .map(|f| if f.is_pinned { format!("{} (pinned)", f.filename) } else { f.filename.clone() })
                        .take(12)
                        .collect();
                    if !allowed_names.is_empty() {
                        extra_directives.push_str(&format!("\nActive Shared Context files: {}", allowed_names.join(", ")));
                    }
                }
            } else {
                extra_directives.push_str("\nShared memory: isolated/disabled for this turn.");
            }

            let collab_line = if room_meta.collaborative_mode {
                format!(
                    "\n\nRoom membership reference data ({} members): {}\nHandoff convention: To delegate to another active AI member after replying, include HANDOFF: @handle or @handle on a standalone line outside code blocks/quotes. Do not tag yourself or invent members.",
                    roster.len(),
                    serde_json::Value::Array(roster)
                )
            } else {
                "\n\nMode: Independent response (answer directly without delegating to other agents).".to_string()
            };
            let formatted_prompt = format!("{base_prompt}{extra_directives}{collab_line}");

            // Check connected local model profiles first before WebView or static fallback
            let matched_local = self.connected_local_models.iter().find(|prof| {
                target.id == prof.id
                    || target.id == format!("local-{}", prof.id)
                    || (!prof.handle.is_empty() && target.handle.eq_ignore_ascii_case(&prof.handle))
                    || (target.provider_model.contains(&prof.endpoint_url) && target.provider_model.contains(&prof.model_id))
            }).cloned();

            if let Some(prof) = matched_local {
                let local_msg_id = format!("local-msg-{}", uuid_simple());
                let gen_id = format!("gen-{}", uuid_simple());
                self.active_generation_ids.insert(local_msg_id.clone(), gen_id.clone());
                let badge = prof.preset.spec().badge.to_uppercase();
                let vision_override = self.vision_override_participants.contains(&prof.id)
                    || self.vision_override_participants.contains(&target.id);
                let local_msg = UiMessage {
                    id: local_msg_id.clone(),
                    parent_message_id: Some(user_msg_id.clone()),
                    sender: target.display_name.clone(),
                    sender_type: "EXTERNAL_AGENT".into(),
                    badge,
                    role_subtitle: format!("{} ({})", prof.model_id, prof.protocol.short_label()),
                    text: format!("● Sending prompt to local model {} at {}...", prof.model_id, prof.endpoint_url),
                    timestamp: current_timestamp(),
                    created_at_ms: crate::persistence::now_ms(),
                    items: vec![
                        ("Endpoint".into(), prof.endpoint_url.clone()),
                        ("Model ID".into(), prof.model_id.clone()),
                        ("Context Window".into(), format!("{} tokens", prof.capabilities.context_length)),
                    ],
                    activity_state: Some("Thinking".into()),
                    footer_note: Some("● Preparing memory & model slot...".into()),
                    generation_id: Some(gen_id.clone()),
                    retry_meta: Some(RetryableDispatchMeta {
                        room_id: active_room_id.clone(),
                        room_title: active_room_title.clone(),
                        target_participant_id: target.id.clone(),
                        target_kind: "LOCAL".into(),
                        original_prompt: formatted_prompt.clone(),
                        attachments: attachments.clone(),
                        continuation_prefix: None,
                        allow_vision_override: vision_override,
                        strip_unsupported_attachments: false,
                    }),
                    ..Default::default()
                };
                self.append_provider_message(&active_room_id, &active_room_title, &target, local_msg);

                let api_key = if prof.has_api_key {
                    crate::local_models::load_endpoint_api_key(&prof.id).ok().flatten()
                } else {
                    None
                };
                if let Some(tx) = &self.cmd_tx {
                    let mut local_sys = format!(
                        "You are {} participating in room #{}. Respond directly, accurately, and concisely.",
                        target.display_name, active_room_title
                    );
                    if !agent_cfg.custom_instructions.trim().is_empty() {
                        local_sys.push_str(&format!("\n\nRole instructions:\n{}", agent_cfg.custom_instructions.trim()));
                    }
                    if !agent_cfg.assigned_task.trim().is_empty() {
                        local_sys.push_str(&format!("\n\nAssigned task:\n{}", agent_cfg.assigned_task.trim()));
                    }
                    let _ = tx.try_send(BackendCommand::SendLocalModelPrompt {
                        message_id: local_msg_id,
                        generation_id: gen_id,
                        room_id: active_room_id.clone(),
                        room_title: active_room_title.clone(),
                        participant_id: target.id.clone(),
                        profile: prof,
                        api_key,
                        system_prompt: Some(local_sys),
                        prompt: formatted_prompt,
                        attachments: attachments.clone(),
                        allow_vision_override: vision_override,
                        strip_unsupported: false,
                        continuation_prefix: None,
                    });
                }
                continue;
            }

            let prov_type = if crate::persistence::is_external_mcp_participant(&target) {
                None
            } else {
                crate::webview::ProviderType::from_str_loose(&target.provider_model)
                    .or_else(|| crate::webview::ProviderType::from_str_loose(&target.display_name))
            };

            if let Some(prov) = prov_type {
                let prov_id = prov.as_str().to_string();
                let prov_display = target.display_name.clone();

                let auth_state = self
                    .provider_auth_states
                    .get(prov.as_str())
                    .copied()
                    .unwrap_or(ProviderAuthState::Disconnected);

                let definitely_unauthenticated = matches!(
                    auth_state,
                    ProviderAuthState::LoginRequired
                        | ProviderAuthState::SessionExpired
                        | ProviderAuthState::Invalid
                        | ProviderAuthState::AuthenticationFailed
                        | ProviderAuthState::LoginCancelled
                );

                if definitely_unauthenticated {
                    let status_desc = auth_state.as_str();
                    let reauth_msg = UiMessage {
                        id: format!("reauth-notice-{}", uuid_simple()),
                        parent_message_id: Some(user_msg_id.clone()),
                        sender: prov_display.clone(),
                        sender_type: "SYSTEM".into(),
                        badge: "REAUTH REQUIRED".into(),
                        role_subtitle: format!("{} • {}", prov_display, status_desc),
                        text: format!("⚠️ {} is currently {}. Reauthenticate to deliver this message.\n\nPending prompt: \"{}\"", prov_display, status_desc.to_lowercase(), prompt_for_ai),
                        timestamp: current_timestamp(),
                    created_at_ms: crate::persistence::now_ms(),
                        items: vec![
                            ("Delivery Status".into(), "Paused (Awaiting Reauthentication)".into()),
                            ("Action Required".into(), format!("Click 'Reconnect' on the {} card in the right sidebar.", prov_display)),
                            ("Saved Prompt".into(), prompt_for_ai.clone()),
                        ],
                        card_title: Some(format!("Delivery Paused — {}", prov_display)),
                        footer_note: Some("Prompt preserved. Reconnect to resume execution.".into()),
                        activity_state: Some("Failed".into()),
                        retry_meta: Some(RetryableDispatchMeta {
                            room_id: active_room_id.clone(), room_title: active_room_title.clone(),
                            target_participant_id: target.id.clone(), target_kind: "WEB".into(),
                            original_prompt: formatted_prompt.clone(), attachments: attachments.clone(),
                            continuation_prefix: None, allow_vision_override: false, strip_unsupported_attachments: false,
                        }),
                        ..Default::default()
                    };
                    self.append_provider_message(&active_room_id, &active_room_title, &target, reauth_msg);
                    self.toast_message = Some(format!("{} requires login. Click Reconnect in the sidebar.", prov_display));
                } else {
                    let ai_msg_id = format!("web-msg-{}-{}", prov_id, uuid_simple());
                    let corr_id = format!("corr-{}-{}", prov_id, uuid_simple());
                    let preferred_visible = if self.browser_debug_mode {
                        Some(true)
                    } else {
                        Some(self.provider_visibility_prefs.get(&prov_id).copied().unwrap_or(false))
                    };
                    let is_hidden_pref = preferred_visible != Some(true);
                    let visibility_label = if is_hidden_pref { "Headless Agent (--headless=new)" } else { "Inspect / Auth Window (Visible)" };

                    let ai_msg = UiMessage {
                        id: ai_msg_id.clone(),
                        parent_message_id: Some(user_msg_id.clone()),
                        sender: prov_display.clone(),
                        sender_type: "EXTERNAL_AGENT".into(),
                        badge: prov_id.to_uppercase(),
                        role_subtitle: format!("WebView Autonomous Agent • #{}", active_room_title),
                        text: if attachments.is_empty() {
                            format!("● Thinking... Routing to isolated {} thread.", prov_display)
                        } else {
                            format!("● Uploading {} attachment(s) to isolated {} thread...", attachments.len(), prov_display)
                        },
                        timestamp: current_timestamp(),
                    created_at_ms: crate::persistence::now_ms(),
                        items: vec![
                            ("Execution State".into(), if attachments.is_empty() { "Thinking".into() } else { "Uploading".into() }),
                            ("Browser Session".into(), visibility_label.into()),
                            ("Correlation ID".into(), corr_id.clone()),
                            ("Directive".into(), prompt_for_ai.clone()),
                        ],
                        card_title: Some(format!("{} Autonomous Web Session", prov_display)),
                        footer_note: Some("● Verifying room thread & bridge...".into()),
                        activity_state: Some(if attachments.is_empty() { "Thinking".into() } else { "Uploading".into() }),
                        retry_meta: Some(RetryableDispatchMeta {
                            room_id: active_room_id.clone(),
                            room_title: active_room_title.clone(),
                            target_participant_id: target.id.clone(),
                            target_kind: "WEB".into(),
                            original_prompt: formatted_prompt.clone(),
                            attachments: attachments.clone(),
                            continuation_prefix: None,
                            allow_vision_override: false,
                            strip_unsupported_attachments: false,
                        }),
                        ..Default::default()
                    };
                    self.append_provider_message(&active_room_id, &active_room_title, &target, ai_msg);

                    self.active_generation_ids.insert(ai_msg_id.clone(), corr_id.clone());
                    if let Some(tx) = &self.cmd_tx {
                        let _ = tx.try_send(BackendCommand::BrowserAgentPrompt {
                            correlation_id: corr_id,
                            message_id: ai_msg_id,
                            room_id: active_room_id.clone(),
                            room_title: active_room_title.clone(),
                            provider: prov_id,
                            participant_id: target.id.clone(),
                            prompt: formatted_prompt.clone(),
                            attachments: attachments.clone(),
                            history_context: history_context.clone(),
                            force_new_thread: false,
                            preferred_visible,
                        });
                    }
                }
            } else {
                // External coding agents consume the authenticated server inbox.
                // Never fabricate a response for a provider without an executor.
                self.set_toast(format!("Message queued for {}. Their agent must be connected to respond.", target.display_name));
            }
        }

    }

    // =========================================================================
    // Priority 2: Room Creation, Customization, Pin/Mute, Leave & Disband
    // =========================================================================

    pub fn is_room_owner(&self, room_title: &str) -> bool {
        let meta_owner = self
            .room_metadata
            .get(room_title)
            .map(|m| m.owner_id.as_str())
            .unwrap_or("");
        meta_owner.is_empty()
            || meta_owner == "user-primary"
            || meta_owner == "usr-current-operator"
            || meta_owner == "user-anurag"
            || self
                .participants
                .iter()
                .any(|p| p.id == meta_owner && crate::persistence::is_self_participant(p))
    }

    pub fn open_create_room_modal(&mut self, cx: &mut Context<Self>) {
        self.room_form_name.clear();
        self.room_form_desc.clear();
        self.room_form_avatar = None;
        self.room_modal_target = None;
        self.room_create_in_flight = false;
        self.room_create_error = None;
        self.room_context_menu = None;
        self.active_modal = ActiveModal::CreateRoom;
        self.active_input_field = ActiveInputField::ModalRoomName;
        cx.notify();
    }

    pub fn open_edit_room_modal(&mut self, room_title: &str, edit_name: bool, cx: &mut Context<Self>) {
        if !self.is_room_owner(room_title) {
            self.set_toast("Only the room owner can edit room details.");
            cx.notify();
            return;
        }
        let meta = self.room_metadata.get(room_title).cloned().unwrap_or_default();
        self.room_modal_target = Some(room_title.to_string());
        self.room_form_name = room_title.to_string();
        self.room_form_desc = meta.description;
        self.room_form_avatar = meta.avatar_path;
        self.room_create_error = None;
        self.room_context_menu = None;
        if edit_name {
            self.active_modal = ActiveModal::EditRoomName;
            self.active_input_field = ActiveInputField::ModalRoomName;
        } else {
            self.active_modal = ActiveModal::EditRoomDescription;
            self.active_input_field = ActiveInputField::ModalRoomDescription;
        }
        cx.notify();
    }

    pub fn open_manage_room_modal(&mut self, room_title: &str, focus_ais: bool, cx: &mut Context<Self>) {
        self.switch_room(room_title, cx);
        self.room_modal_target = Some(room_title.to_string());
        self.room_manage_tab_ais = focus_ais;
        self.active_modal = if focus_ais {
            ActiveModal::ManageAiTeammates
        } else {
            ActiveModal::ManageRoomMembers
        };
        self.room_context_menu = None;
        cx.notify();
    }

    pub fn open_manage_ai_teammates_modal(&mut self, room_title: &str, cx: &mut Context<Self>) {
        self.open_manage_room_modal(room_title, true, cx);
    }

    pub fn open_disband_room_modal(&mut self, room_title: &str, cx: &mut Context<Self>) {
        if self.room_ids.get(room_title).map(String::as_str) == Some("room-global-control") {
            self.toast_message = Some("Default 'Launch room' cannot be disbanded.".into());
            self.room_context_menu = None;
            cx.notify();
            return;
        }
        if !self.is_room_owner(room_title) {
            self.toast_message = Some("Only the room owner can disband this room.".into());
            self.room_context_menu = None;
            cx.notify();
            return;
        }
        self.room_modal_target = Some(room_title.to_string());
        self.room_context_menu = None;
        self.active_modal = ActiveModal::ConfirmDisbandRoom;
        cx.notify();
    }

    pub fn pick_room_picture_native(&mut self, direct_room_title: Option<String>, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let (tx, rx) = tokio::sync::oneshot::channel();
            std::thread::spawn(move || {
                let res = crate::attachments::pick_single_image_native()
                    .and_then(|opt| match opt {
                        Some(p) => crate::attachments::sanitize_and_stage_room_avatar(&p).map(Some),
                        None => Ok(None),
                    });
                let _ = tx.send(res);
            });
            let outcome = rx.await.unwrap_or_else(|_| Err("Picker cancelled".into()));
            let _ = this.update(cx, |app, cx| {
                match outcome {
                    Ok(Some(staged_path)) => {
                        if let Some(target_room) = direct_room_title {
                            app.update_room_picture(&target_room, Some(staged_path), cx);
                        } else {
                            app.room_form_avatar = Some(staged_path);
                            cx.notify();
                        }
                    }
                    Ok(None) => cx.notify(),
                    Err(e) => {
                        app.toast_message = Some(e);
                        cx.notify();
                    }
                }
            });
        })
        .detach();
    }

    pub fn update_room_picture(&mut self, room_title: &str, new_avatar: Option<String>, cx: &mut Context<Self>) {
        let mut meta = self.room_metadata.get(room_title).cloned().unwrap_or_default();
        meta.avatar_path = new_avatar;
        self.room_metadata.insert(room_title.to_string(), meta.clone());
        if let (Some(db), Some(rid)) = (&self.local_db, self.room_ids.get(room_title)) {
            let _ = db.save_room_metadata(rid, &meta);
        }
        self.toast_message = Some(format!("Updated picture for #{}", room_title));
        cx.notify();
    }

    pub fn confirm_create_room(&mut self, cx: &mut Context<Self>) {
        if self.room_create_in_flight {
            return;
        }
        let name = self.room_form_name.trim().to_string();
        if name.is_empty() {
            let msg = "Please enter a room name.".to_string();
            self.room_create_error = Some(msg.clone());
            self.set_toast(msg);
            cx.notify();
            return;
        }
        if name.chars().count() > 60 {
            let msg = "Room name cannot exceed 60 characters.".to_string();
            self.room_create_error = Some(msg.clone());
            self.set_toast(msg);
            cx.notify();
            return;
        }
        self.room_create_in_flight = true;
        self.room_create_error = None;

        let desc = self.room_form_desc.trim().to_string();
        let avatar = self.room_form_avatar.clone();
        let mut op = self
            .participants
            .iter()
            .find(|p| crate::persistence::is_self_participant(p))
            .cloned()
            .unwrap_or_else(crate::persistence::default_operator_participant);

        let created = if let Some(db) = &self.local_db {
            db.create_room_with_metadata(&name, &desc, avatar.as_deref(), &op.id)
        } else if self.rooms.iter().any(|(r, _)| r.eq_ignore_ascii_case(&name)) {
            Err(anyhow::anyhow!("A room named '{}' already exists.", name))
        } else {
            Ok((
                format!("room-{}", uuid_simple()),
                RoomMetadata {
                    avatar_path: avatar,
                    description: desc,
                    owner_id: op.id.clone(),
                    is_muted: false,
                    is_pinned: false,
                    created_at_ms: crate::persistence::now_ms(),
                    ..Default::default()
                },
            ))
        };

        self.room_create_in_flight = false;
        match created {
            Ok((rid, meta)) => {
                op.id = meta.owner_id.clone();
                self.room_ids.insert(name.clone(), rid);
                self.room_metadata.insert(name.clone(), meta);
                self.rooms.push((name.clone(), None));
                self.sort_spaces_list();
                self.room_participants.insert(name.clone(), vec![op]);
                self.channel_history.insert(name.clone(), Vec::new());
                self.room_shared_context.insert(name.clone(), Vec::new());
                self.active_modal = ActiveModal::None;
                self.active_input_field = ActiveInputField::ChatMessage;
                self.room_form_name.clear();
                self.room_form_desc.clear();
                self.room_form_avatar = None;
                self.room_create_error = None;
                self.room_created_banner = Some((name.clone(), std::time::Instant::now()));
                self.set_toast(format!("Room created successfully • #{}", name));
                self.switch_room(&name, cx);
            }
            Err(e) => {
                let err_msg = format!("{}", e);
                self.room_create_error = Some(err_msg.clone());
                self.set_toast(err_msg);
                cx.notify();
            }
        }
    }

    pub fn confirm_edit_room_details(&mut self, is_name: bool, cx: &mut Context<Self>) {
        let Some(old_title) = self.room_modal_target.clone() else {
            self.active_modal = ActiveModal::None;
            cx.notify();
            return;
        };
        if is_name {
            let new_title = self.room_form_name.trim().to_string();
            let cc = new_title.chars().count();
            if cc == 0 || cc > 60 {
                let msg = "Room name must be 1–60 characters.".to_string();
                self.room_create_error = Some(msg.clone());
                self.set_toast(msg);
                cx.notify();
                return;
            }
            if new_title != old_title {
                if let (Some(db), Some(rid)) = (&self.local_db, self.room_ids.get(&old_title)) {
                    if let Err(e) = db.rename_room(rid, &new_title) {
                        let msg = format!("{}", e);
                        self.room_create_error = Some(msg.clone());
                        self.set_toast(msg);
                        cx.notify();
                        return;
                    }
                }
                if let Some(id) = self.room_ids.remove(&old_title) {
                    self.room_ids.insert(new_title.clone(), id);
                }
                if let Some(m) = self.room_metadata.remove(&old_title) {
                    self.room_metadata.insert(new_title.clone(), m);
                }
                if let Some(parts) = self.room_participants.remove(&old_title) {
                    self.room_participants.insert(new_title.clone(), parts);
                }
                if let Some(hist) = self.channel_history.remove(&old_title) {
                    self.channel_history.insert(new_title.clone(), hist);
                }
                if let Some(ctx) = self.room_shared_context.remove(&old_title) {
                    self.room_shared_context.insert(new_title.clone(), ctx);
                }
                for (r_name, _) in &mut self.rooms {
                    if r_name == &old_title {
                        *r_name = new_title.clone();
                    }
                }
                if self.active_room == old_title {
                    self.active_room = new_title.clone();
                    let new_ph = format!("Message {}...", new_title);
                    self.composer_editor.update(cx, |ed, cx| {
                        ed.placeholder = new_ph;
                        cx.notify();
                    });
                }
                self.set_toast(format!("Renamed room to #{}", new_title));
            }
        } else {
            let mut meta = self.room_metadata.get(&old_title).cloned().unwrap_or_default();
            meta.description = self.room_form_desc.trim().to_string();
            self.room_metadata.insert(old_title.clone(), meta.clone());
            if let (Some(db), Some(rid)) = (&self.local_db, self.room_ids.get(&old_title)) {
                let _ = db.save_room_metadata(rid, &meta);
            }
            self.set_toast(format!("Updated description for #{}", old_title));
        }
        self.room_create_error = None;
        self.active_modal = ActiveModal::None;
        self.active_input_field = ActiveInputField::ChatMessage;
        cx.notify();
    }

    // =========================================================================
    // Extensible Local Model Connection System (Phase 3)
    // =========================================================================

    pub fn select_local_preset(&mut self, idx: usize, cx: &mut Context<Self>) {
        let preset = crate::local_models::LocalProviderPreset::from_index(idx);
        let spec = preset.spec();
        self.ai_local_preset = preset.to_index();
        self.ai_local_protocol = spec.default_protocol;
        self.ai_local_endpoint = spec.default_url.to_string();
        self.sync_local_parts_from_url();
        self.ai_local_name = spec.display_name.to_string();
        if !spec.default_model.is_empty() {
            self.ai_local_model = spec.default_model.to_string();
            self.ai_local_caps = crate::local_models::infer_capabilities_from_model_id(&self.ai_local_model);
            self.ai_local_ctx_input = self.ai_local_caps.context_length.to_string();
        } else {
            self.ai_local_model.clear();
        }
        self.ai_local_handle = crate::local_models::make_local_handle(&self.ai_local_name, &self.ai_local_model);
        self.ai_local_discovered_models.clear();
        self.ai_local_probe_status = None;
        self.ai_local_probe_error = None;
        self.ai_local_connect_error = None;
        self.ai_local_tested_model_id = None;
        cx.notify();
    }

    pub fn sync_local_url_from_parts(&mut self) {
        if let Ok(composed) = crate::local_models::compose_url_from_parts(
            &self.ai_local_scheme,
            &self.ai_local_host,
            &self.ai_local_port,
            &self.ai_local_path,
        ) {
            if self.ai_local_endpoint != composed {
                self.ai_local_tested_model_id = None;
            }
            self.ai_local_endpoint = composed;
        }
    }

    pub fn sync_local_parts_from_url(&mut self) {
        if let Ok(norm) = crate::local_models::validate_and_normalize_endpoint_url(&self.ai_local_endpoint, true) {
            self.ai_local_scheme = norm.scheme;
            self.ai_local_host = norm.host;
            self.ai_local_port = norm.port.map(|p| p.to_string()).unwrap_or_default();
            self.ai_local_path = norm.path_prefix;
        }
    }

    pub fn trigger_local_endpoint_probe(&mut self, cx: &mut Context<Self>) {
        if let Err(err) = crate::local_models::validate_and_normalize_endpoint_url(
            &self.ai_local_endpoint,
            self.ai_local_allow_remote,
        ) {
            self.ai_local_probe_error = Some(err.user_message());
            self.ai_local_probe_status = None;
            cx.notify();
            return;
        }

        self.ai_local_probe_seq = self.ai_local_probe_seq.wrapping_add(1);
        self.ai_local_probe_in_flight = true;
        self.ai_local_probe_error = None;
        self.ai_local_tested_model_id = None;
        self.ai_local_probe_status = Some("Probing endpoint & discovering models...".into());

        let api_key = if self.ai_local_api_key.trim().is_empty() {
            None
        } else {
            Some(self.ai_local_api_key.trim().to_string())
        };

        if let Some(tx) = &self.cmd_tx {
            let _ = tx.try_send(BackendCommand::TestLocalEndpoint {
                request_id: self.ai_local_probe_seq,
                endpoint_url: self.ai_local_endpoint.clone(),
                protocol: self.ai_local_protocol,
                api_key,
                allow_non_loopback: self.ai_local_allow_remote,
            });
        }
        cx.notify();
    }

    pub fn select_discovered_local_model(&mut self, model_id: &str, cx: &mut Context<Self>) {
        if let Some(found) = self
            .ai_local_discovered_models
            .iter()
            .find(|m| m.id == model_id)
            .cloned()
        {
            self.ai_local_model = found.id.clone();
            self.ai_local_caps = found.capabilities.clone();
            self.ai_local_ctx_input = found.capabilities.context_length.to_string();
            let preset_default = crate::local_models::LocalProviderPreset::from_index(self.ai_local_preset)
                .spec()
                .display_name;
            if self.ai_local_name.trim().is_empty() || self.ai_local_name == preset_default {
                self.ai_local_name = found.display_name;
            }
            self.ai_local_handle = crate::local_models::make_local_handle(&self.ai_local_name, &found.id);
            self.ai_local_connect_error = None;
            cx.notify();
        }
    }

    pub fn connect_local_model(&mut self, cx: &mut Context<Self>) {
        let norm = match crate::local_models::validate_and_normalize_endpoint_url(
            &self.ai_local_endpoint,
            self.ai_local_allow_remote,
        ) {
            Ok(n) => n,
            Err(e) => {
                self.ai_local_connect_error = Some(e.user_message());
                cx.notify();
                return;
            }
        };

        let model_id = self.ai_local_model.trim().to_string();
        if model_id.is_empty() {
            self.ai_local_connect_error = Some("Select a discovered model or enter a Model ID.".into());
            cx.notify();
            return;
        }

        let display_name = if self.ai_local_name.trim().is_empty() {
            model_id.clone()
        } else {
            self.ai_local_name.trim().to_string()
        };

        let parsed_ctx = self
            .ai_local_ctx_input
            .trim()
            .parse::<u32>()
            .ok()
            .filter(|&v| v >= 256)
            .unwrap_or(self.ai_local_caps.context_length.max(512));
        let mut caps = self.ai_local_caps.clone();
        caps.context_length = parsed_ctx;
        caps.manual_override = true;

        let preset = crate::local_models::LocalProviderPreset::from_index(self.ai_local_preset);
        let desired_handle = if self.ai_local_handle.trim().is_empty() {
            crate::local_models::make_local_handle(&display_name, &model_id)
        } else {
            self.ai_local_handle.trim().to_string()
        };
        // Only overwrite an existing local profile when BOTH endpoint+model AND display_name match,
        // allowing multiple concurrent agents/personas on the exact same provider endpoint & model!
        let existing_idx = self.connected_local_models.iter().position(|p| {
            p.endpoint_url.eq_ignore_ascii_case(&norm.base_url)
                && p.model_id.eq_ignore_ascii_case(&model_id)
                && p.display_name.eq_ignore_ascii_case(&display_name)
        });

        let profile_id = existing_idx
            .map(|i| self.connected_local_models[i].id.clone())
            .unwrap_or_else(|| format!("local-{}", uuid_simple()));

        let existing_handles: Vec<String> = self
            .connected_local_models
            .iter()
            .enumerate()
            .filter(|(i, _)| Some(*i) != existing_idx)
            .map(|(_, p)| p.handle.clone())
            .collect();
        let handle = crate::local_models::make_unique_local_handle(&desired_handle, &existing_handles);

        let trimmed_key = self.ai_local_api_key.trim().to_string();
        let has_key = if !trimmed_key.is_empty() {
            if let Err(e) = crate::local_models::store_endpoint_api_key(&profile_id, &trimmed_key) {
                self.ai_local_connect_error = Some(e);
                cx.notify();
                return;
            }
            true
        } else {
            existing_idx
                .map(|i| self.connected_local_models[i].has_api_key)
                .unwrap_or(false)
        };

        let handle_used = handle.clone();
        let _ = handle_used;
        let avatar = if self.ai_local_avatar.trim().is_empty() {
            preset.spec().badge.chars().next().unwrap_or('L').to_string()
        } else {
            self.ai_local_avatar.clone()
        };

        let profile = crate::local_models::LocalModelProfile {
            id: profile_id.clone(),
            preset,
            protocol: self.ai_local_protocol,
            endpoint_url: norm.base_url.clone(),
            model_id: model_id.clone(),
            display_name: display_name.clone(),
            handle: handle.clone(),
            description: self.ai_local_desc.trim().to_string(),
            avatar,
            capabilities: caps,
            has_api_key: has_key,
            status: "Connected".into(),
            last_error: None,
            updated_at_ms: crate::persistence::now_ms(),
        };

        if let Some(i) = existing_idx {
            self.connected_local_models[i] = profile.clone();
        } else {
            self.connected_local_models.insert(0, profile.clone());
        }

        if let Some(db) = &self.local_db {
            if let Err(e) = db.upsert_local_model_profile(&profile) {
                self.ai_local_connect_error = Some(format!("Failed saving local model profile: {}", e));
                cx.notify();
                return;
            }
        }

        // Never retain raw API key in form buffer once stored securely in OS Credential Manager
        self.ai_local_api_key.clear();
        self.ai_local_api_key_visible = false;
        self.ai_local_connect_error = None;
        self.ai_local_probe_status = Some(format!("Connected {} ({})", display_name, model_id));

        if self.ai_local_add_to_room_on_connect {
            self.add_local_profile_to_room(&profile_id, cx);
            self.active_modal = ActiveModal::None;
            self.active_input_field = ActiveInputField::ChatMessage;
        }
        self.set_toast(format!("Connected local model: {} ({})", display_name, model_id));
        cx.notify();
    }

    pub fn add_local_profile_to_room(&mut self, profile_id: &str, cx: &mut Context<Self>) {
        let Some(prof) = self.connected_local_models.iter().find(|p| p.id == profile_id).cloned() else {
            return;
        };
        let dup_in_room = self.participants.iter().any(|p| {
            p.id == prof.id
                || p.provider_model == format!("Local: {} ({})", prof.display_name, prof.model_id)
                || p.handle.eq_ignore_ascii_case(&prof.handle)
        });
        if dup_in_room {
            self.set_toast(format!("{} is already in #{}.", prof.display_name, self.active_room));
            cx.notify();
            return;
        }
        let mut role_parts = vec![prof.preset.spec().display_name.to_string(), prof.protocol.short_label().to_string()];
        if prof.capabilities.vision {
            role_parts.push("Vision".into());
        }
        if prof.capabilities.tools {
            role_parts.push("Tools".into());
        }
        let new_p = UiParticipant {
            id: prof.id.clone(),
            display_name: prof.display_name.clone(),
            handle: prof.handle.clone(),
            principal_type: "EXTERNAL_AGENT".into(),
            role_title: if prof.description.is_empty() {
                role_parts.join(" • ")
            } else {
                prof.description.clone()
            },
            provider_model: format!("Local: {} ({})", prof.display_name, prof.model_id),
            is_online: true,
        };
        let msg = UiMessage {
            id: format!("msg-{}", uuid_simple()),
            sender: "System".into(),
            sender_type: "SYSTEM".into(),
            badge: "LOCAL".into(),
            role_subtitle: "Local Model Added".into(),
            text: format!("Added {} ({}) to #{}.", prof.display_name, prof.model_id, self.active_room),
            timestamp: current_timestamp(),
                    created_at_ms: crate::persistence::now_ms(),
            items: vec![
                ("Endpoint".into(), prof.endpoint_url),
                ("Protocol".into(), prof.protocol.label().to_string()),
                ("Context Length".into(), format!("{} tokens", prof.capabilities.context_length)),
            ],
            ..Default::default()
        };
        self.add_or_persist_participant_and_message(new_p, Some(msg));
        self.set_toast(format!("Added {} to #{}", prof.display_name, self.active_room));
        cx.notify();
    }

    pub fn remove_local_model_profile(&mut self, profile_id: &str, cx: &mut Context<Self>) {
        self.connected_local_models.retain(|p| p.id != profile_id);
        let _ = crate::local_models::delete_endpoint_api_key(profile_id);
        if let Some(db) = &self.local_db {
            let _ = db.delete_local_model_profile(profile_id);
        }
        self.set_toast("Disconnected local model profile");
        cx.notify();
    }

    pub fn toggle_room_mute(&mut self, room_title: &str, cx: &mut Context<Self>) {
        let mut meta = self.room_metadata.get(room_title).cloned().unwrap_or_default();
        meta.is_muted = !meta.is_muted;
        self.room_metadata.insert(room_title.to_string(), meta.clone());
        if let (Some(db), Some(rid)) = (&self.local_db, self.room_ids.get(room_title)) {
            let _ = db.save_room_metadata(rid, &meta);
        }
        self.room_context_menu = None;
        self.toast_message = Some(if meta.is_muted {
            format!("Muted notifications for #{}", room_title)
        } else {
            format!("Unmuted notifications for #{}", room_title)
        });
        cx.notify();
    }

    pub fn toggle_room_pin(&mut self, room_title: &str, cx: &mut Context<Self>) {
        let mut meta = self.room_metadata.get(room_title).cloned().unwrap_or_default();
        meta.is_pinned = !meta.is_pinned;
        self.room_metadata.insert(room_title.to_string(), meta.clone());
        if let (Some(db), Some(rid)) = (&self.local_db, self.room_ids.get(room_title)) {
            let _ = db.save_room_metadata(rid, &meta);
        }
        self.sort_spaces_list();
        self.room_context_menu = None;
        self.toast_message = Some(if meta.is_pinned {
            format!("Pinned #{} to top of sidebar", room_title)
        } else {
            format!("Unpinned #{}", room_title)
        });
        cx.notify();
    }

    fn sort_spaces_list(&mut self) {
        let meta_map = &self.room_metadata;
        let ids_map = &self.room_ids;
        self.rooms.sort_by(|a, b| {
            let pin_a = meta_map.get(&a.0).map(|m| m.is_pinned).unwrap_or(false);
            let pin_b = meta_map.get(&b.0).map(|m| m.is_pinned).unwrap_or(false);
            let def_a = ids_map.get(&a.0).map(String::as_str) == Some("room-global-control");
            let def_b = ids_map.get(&b.0).map(String::as_str) == Some("room-global-control");
            let ca = meta_map.get(&a.0).map(|m| m.created_at_ms).unwrap_or(0);
            let cb = meta_map.get(&b.0).map(|m| m.created_at_ms).unwrap_or(0);
            pin_b.cmp(&pin_a).then_with(|| def_b.cmp(&def_a)).then_with(|| ca.cmp(&cb))
        });
    }

    pub fn leave_or_disband_room(&mut self, room_title: &str, disband: bool, cx: &mut Context<Self>) {
        let rid = self.room_ids.get(room_title).cloned().unwrap_or_default();
        if rid == "room-global-control" {
            self.toast_message = Some("Default 'Launch room' cannot be left or disbanded.".into());
            self.active_modal = ActiveModal::None;
            self.room_context_menu = None;
            cx.notify();
            return;
        }
        let op = crate::persistence::default_operator_participant();
        if let Some(db) = &self.local_db {
            if let Err(e) = db.archive_or_leave_room(&rid, &op.id, disband) {
                self.toast_message = Some(format!("{}", e));
                cx.notify();
                return;
            }
        }
        self.rooms.retain(|(r, _)| r != room_title);
        self.room_ids.remove(room_title);
        self.room_metadata.remove(room_title);
        self.room_participants.remove(room_title);
        self.channel_history.remove(room_title);
        self.room_shared_context.remove(room_title);
        self.active_modal = ActiveModal::None;
        self.room_context_menu = None;
        self.room_modal_target = None;
        if self.active_room == room_title {
            let fallback = self
                .rooms
                .first()
                .map(|(r, _)| r.clone())
                .unwrap_or_else(|| "Launch room".into());
            self.active_room.clear();
            self.switch_room(&fallback, cx);
        }
        self.toast_message = Some(if disband {
            format!("Disbanded room #{}", room_title)
        } else {
            format!("Left room #{}", room_title)
        });
        cx.notify();
    }

    // =========================================================================
    // Priority 3: Shared Context Controls & Native In-App File Viewer
    // =========================================================================

    pub fn toggle_shared_file_pin(&mut self, att_id: &str, cx: &mut Context<Self>) {
        if let (Some(db), Some(rid)) = (&self.local_db, self.room_ids.get(&self.active_room)) {
            if let Ok(next) = db.toggle_shared_context_pin(rid, att_id) {
                if let Some(f) = self.shared_files.iter_mut().find(|x| x.id == att_id) {
                    f.is_pinned = next;
                }
            }
        } else if let Some(f) = self.shared_files.iter_mut().find(|x| x.id == att_id) {
            f.is_pinned = !f.is_pinned;
        }
        self.room_shared_context.insert(self.active_room.clone(), self.shared_files.clone());
        cx.notify();
    }

    pub fn remove_shared_file(&mut self, att_id: &str, cx: &mut Context<Self>) {
        if let (Some(db), Some(rid)) = (&self.local_db, self.room_ids.get(&self.active_room)) {
            let _ = db.remove_shared_context_item(rid, att_id);
        }
        self.shared_files.retain(|x| x.id != att_id);
        self.room_shared_context.insert(self.active_room.clone(), self.shared_files.clone());
        self.toast_message = Some("Removed file from room Shared Context".into());
        cx.notify();
    }

    pub fn add_direct_shared_context_files(&mut self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let (tx, rx) = tokio::sync::oneshot::channel();
            std::thread::spawn(move || {
                let _ = tx.send(crate::attachments::pick_images_or_pdfs_native());
            });
            let picked = rx.await.unwrap_or_else(|_| Err("Picker cancelled".into()));
            let _ = this.update(cx, |app, cx| {
                if let Ok(Some(paths)) = picked {
                    let storage_dir = crate::attachments::attachments_storage_dir();
                    let rid = app.ensure_active_room_persisted();
                    let rkind = app.active_room_kind().to_string();
                    let mut count = 0usize;
                    for p in &paths {
                        if let Ok(att) = crate::attachments::validate_and_stage_file(p, &storage_dir) {
                            if let Some(db) = &app.local_db {
                                let _ = db.register_shared_context_attachment(
                                    &rid,
                                    &rkind,
                                    "",
                                    "usr-current-operator",
                                    "Operator",
                                    &att,
                                );
                            }
                            count += 1;
                        }
                    }
                    if let (Some(db), Ok(items)) = (&app.local_db, app.local_db.as_ref().map(|d| d.load_room_shared_context(&rid, &rkind)).transpose()) {
                        let _ = db;
                        if let Some(list) = items {
                            app.shared_files = list.clone();
                            app.room_shared_context.insert(app.active_room.clone(), list);
                        }
                    }
                    if count > 0 {
                        app.toast_message = Some(format!("Indexed {} file(s) into #{} Shared Context", count, app.active_room));
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn open_file_viewer_attachment(&mut self, att: &ComposerAttachment, siblings: &[ComposerAttachment], cx: &mut Context<Self>) {
        let to_shared = |a: &ComposerAttachment| -> UiSharedFile {
            let ext_l = a.ext.to_ascii_lowercase();
            let mk = crate::attachments::classify_media_kind(&ext_l, a.is_image);
            UiSharedFile {
                id: a.id.clone(),
                room_id: self.room_ids.get(&self.active_room).cloned().unwrap_or_default(),
                message_id: String::new(),
                filename: a.filename.clone(),
                file_type: mk.to_string(),
                mime_type: a.mime_type.clone(),
                local_path: a.local_path.clone(),
                sender_name: "Chat".into(),
                byte_size: a.byte_size,
                created_at_ms: crate::persistence::now_ms(),
                size_or_info: crate::attachments::format_bytes(a.byte_size),
                is_pinned: false,
                icon: crate::attachments::icon_for_media_kind(mk).to_string(),
            }
        };
        let target = to_shared(att);
        let sibs: Vec<UiSharedFile> = siblings.iter().map(to_shared).collect();
        self.open_file_viewer_internal(target, sibs, cx);
    }

    pub fn open_file_viewer_shared(&mut self, file: &UiSharedFile, cx: &mut Context<Self>) {
        let sibs = self.shared_files.clone();
        self.open_file_viewer_internal(file.clone(), sibs, cx);
    }

    fn open_file_viewer_internal(&mut self, target: UiSharedFile, sibs: Vec<UiSharedFile>, cx: &mut Context<Self>) {
        let _ = crate::file_preview::mci_control("close gc_media");
        self.viewer_media_playing = false;
        self.viewer_file = Some(target.clone());
        self.viewer_siblings = sibs;
        self.viewer_preview = None;
        self.viewer_cached_image = None;
        self.viewer_zoom = 1.0;
        self.viewer_fit_mode = true;
        self.viewer_pan = (0.0, 0.0);
        self.viewer_rotation = 0;
        self.viewer_pdf_page = 0;
        self.viewer_pdf_thumbs.clear();
        self.viewer_sheet_idx = 0;
        self.viewer_slide_idx = 0;
        self.viewer_search_query.clear();
        self.viewer_fullscreen = false;
        self.viewer_loading = true;
        self.viewer_error = None;
        self.active_modal = ActiveModal::FileViewer;
        self.active_input_field = ActiveInputField::FileViewerSearch;

        self.load_viewer_content_async(target, cx);
        cx.notify();
    }

    fn load_viewer_content_async(&mut self, target: UiSharedFile, cx: &mut Context<Self>) {
        let path = crate::attachments::resolve_existing_local_path(&target.local_path);
        let file_id = target.id.clone();
        let kind = target.file_type.clone();
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .map(|s| s.to_ascii_lowercase())
            .unwrap_or_default();

        cx.spawn(async move |this, cx| {
            let (tx, rx) = tokio::sync::oneshot::channel();
            std::thread::spawn(move || {
                use crate::file_preview::*;
                if !path.exists() {
                    let _ = tx.send(Err("File is missing or moved from local storage.".to_string()));
                    return;
                }
                let decoded: Result<DecodedPreview, String> = match kind.as_str() {
                    "IMAGE" => {
                        if ext == "svg" {
                            std::fs::read_to_string(&path)
                                .map(|raw| DecodedPreview::Image {
                                    path: path.to_string_lossy().to_string(),
                                    png_bytes: None,
                                    width: 800,
                                    height: 600,
                                    rotation_deg: 0,
                                    svg_source: Some(sanitize_svg_text(&raw)),
                                })
                                .map_err(|e| format!("SVG read failed: {}", e))
                        } else {
                            load_image_info_and_rotated_png(&path, 0).map(|(png_bytes, w, h)| DecodedPreview::Image {
                                path: path.to_string_lossy().to_string(),
                                png_bytes,
                                width: w,
                                height: h,
                                rotation_deg: 0,
                                svg_source: None,
                            })
                        }
                    }
                    "PDF" => {
                        let texts = extract_pdf_page_texts(&path);
                        let page_count = get_pdf_page_count(&path).unwrap_or_else(|_| texts.len().max(1));
                        match render_pdf_page_to_png(&path, 0, 1.5) {
                            Ok((png, w, h)) => Ok(DecodedPreview::Pdf {
                                page_count,
                                page_texts: texts,
                                rendered_png: Some(png),
                                rendered_w: w,
                                rendered_h: h,
                                current_page: 0,
                            }),
                            Err(_) => Ok(DecodedPreview::Pdf {
                                page_count,
                                page_texts: texts,
                                rendered_png: None,
                                rendered_w: 800,
                                rendered_h: 1000,
                                current_page: 0,
                            }),
                        }
                    }
                    "DOC" => parse_office_document(&path, &ext).map(|blocks| DecodedPreview::RichDoc {
                        format_label: ext.to_uppercase(),
                        blocks,
                    }),
                    "SHEET" => parse_spreadsheet(&path, &ext).map(|sheets| DecodedPreview::Spreadsheet {
                        format_label: ext.to_uppercase(),
                        sheets,
                    }),
                    "SLIDES" => parse_presentation(&path, &ext).map(|slides| DecodedPreview::Presentation {
                        format_label: ext.to_uppercase(),
                        slides,
                    }),
                    "CODE" => load_text_code_preview(&path, &ext),
                    "AUDIO" | "VIDEO" => Ok(DecodedPreview::Media {
                        kind: kind.clone(),
                        format_label: ext.to_uppercase(),
                        byte_size: target.byte_size,
                    }),
                    "ARCHIVE" => list_zip_entries(&path).map(|entries| DecodedPreview::Archive { entries }),
                    _ => Ok(DecodedPreview::UnsupportedOrBlocked {
                        reason: format!("Format '.{}' has no sandboxed in-app preview renderer. Download a copy to inspect safely.", ext),
                    }),
                };
                let _ = tx.send(decoded);
            });

            let res = rx.await.unwrap_or_else(|_| Err("Preview worker cancelled".into()));
            let _ = this.update(cx, |app, cx| {
                if app.viewer_file.as_ref().map(|f| f.id.as_str()) != Some(file_id.as_str()) {
                    return;
                }
                app.viewer_loading = false;
                match res {
                    Ok(prev) => {
                        app.viewer_cached_image = match &prev {
                            crate::file_preview::DecodedPreview::Image { png_bytes: Some(b), .. }
                            | crate::file_preview::DecodedPreview::Pdf { rendered_png: Some(b), .. } => {
                                Some(std::sync::Arc::new(gpui::Image::from_bytes(gpui::ImageFormat::Png, b.clone())))
                            }
                            _ => None,
                        };
                        app.viewer_preview = Some(prev);
                    }
                    Err(err) => {
                        app.viewer_error = Some(err);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn reload_viewer_pdf_page(&mut self, new_page: usize, cx: &mut Context<Self>) {
        let Some(target) = self.viewer_file.clone() else { return };
        let path = crate::attachments::resolve_existing_local_path(&target.local_path);
        let file_id = target.id.clone();
        let zoom = self.viewer_zoom.clamp(0.5, 2.8) * 1.4;
        self.viewer_pdf_page = new_page;
        self.viewer_loading = true;

        cx.spawn(async move |this, cx| {
            let (tx, rx) = tokio::sync::oneshot::channel();
            std::thread::spawn(move || {
                let _ = tx.send(crate::file_preview::render_pdf_page_to_png(&path, new_page, zoom));
            });
            let res = rx.await.unwrap_or_else(|_| Err("PDF render failed".into()));
            let _ = this.update(cx, |app, cx| {
                if app.viewer_file.as_ref().map(|f| f.id.as_str()) != Some(file_id.as_str()) {
                    return;
                }
                app.viewer_loading = false;
                if let Ok((png, w, h)) = res {
                    app.viewer_cached_image = Some(std::sync::Arc::new(gpui::Image::from_bytes(gpui::ImageFormat::Png, png)));
                    if let Some(crate::file_preview::DecodedPreview::Pdf {
                        rendered_w,
                        rendered_h,
                        current_page,
                        ..
                    }) = &mut app.viewer_preview
                    {
                        *rendered_w = w;
                        *rendered_h = h;
                        *current_page = new_page;
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn rotate_viewer_image(&mut self, cx: &mut Context<Self>) {
        let Some(target) = self.viewer_file.clone() else { return };
        let next_rot = (self.viewer_rotation + 90) % 360;
        self.viewer_rotation = next_rot;
        let path = crate::attachments::resolve_existing_local_path(&target.local_path);
        let file_id = target.id.clone();
        self.viewer_loading = true;
        cx.spawn(async move |this, cx| {
            let (tx, rx) = tokio::sync::oneshot::channel();
            std::thread::spawn(move || {
                let _ = tx.send(crate::file_preview::load_image_info_and_rotated_png(&path, next_rot));
            });
            let res = rx.await.unwrap_or_else(|_| Err("Rotate failed".into()));
            let _ = this.update(cx, |app, cx| {
                if app.viewer_file.as_ref().map(|f| f.id.as_str()) != Some(file_id.as_str()) {
                    return;
                }
                app.viewer_loading = false;
                if let Ok((opt_png, w, h)) = res {
                    app.viewer_cached_image = opt_png.map(|b| std::sync::Arc::new(gpui::Image::from_bytes(gpui::ImageFormat::Png, b)));
                    if let Some(crate::file_preview::DecodedPreview::Image {
                        width,
                        height,
                        rotation_deg,
                        ..
                    }) = &mut app.viewer_preview
                    {
                        *width = w;
                        *height = h;
                        *rotation_deg = next_rot;
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn step_viewer_sibling(&mut self, delta: isize, cx: &mut Context<Self>) {
        let Some(cur_id) = self.viewer_file.as_ref().map(|f| f.id.clone()) else {
            return;
        };
        if self.viewer_siblings.len() <= 1 {
            return;
        }
        let Some(idx) = self.viewer_siblings.iter().position(|f| f.id == cur_id) else {
            return;
        };
        let len = self.viewer_siblings.len() as isize;
        let next_idx = ((idx as isize + delta).rem_euclid(len)) as usize;
        let next_file = self.viewer_siblings[next_idx].clone();
        let sibs = self.viewer_siblings.clone();
        self.open_file_viewer_internal(next_file, sibs, cx);
    }

    pub fn download_shared_file(&mut self, file: &UiSharedFile, cx: &mut Context<Self>) {
        let name = file.filename.clone();
        let src = crate::attachments::resolve_existing_local_path(&file.local_path);
        cx.spawn(async move |this, cx| {
            let (tx, rx) = tokio::sync::oneshot::channel();
            std::thread::spawn(move || {
                let _ = tx.send(crate::attachments::save_file_copy_native(&name, &src));
            });
            let res = rx.await.unwrap_or_else(|_| Err("Save cancelled".into()));
            let _ = this.update(cx, |app, cx| {
                match res {
                    Ok(Some(dest)) => {
                        app.toast_message = Some(format!("Saved copy to {}", dest.display()));
                    }
                    Ok(None) => {}
                    Err(e) => {
                        app.toast_message = Some(format!("Save error: {}", e));
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn toggle_viewer_media_playback(&mut self, cx: &mut Context<Self>) {
        let Some(f) = &self.viewer_file else { return };
        let path_str = crate::attachments::resolve_existing_local_path(&f.local_path).to_string_lossy().replace('"', "");
        if self.viewer_media_playing {
            let _ = crate::file_preview::mci_control("pause gc_media");
            self.viewer_media_playing = false;
        } else {
            let _ = crate::file_preview::mci_control("close gc_media");
            let open_cmd = format!("open \"{}\" alias gc_media", path_str);
            match crate::file_preview::mci_control(&open_cmd).and_then(|_| crate::file_preview::mci_control("play gc_media")) {
                Ok(_) => self.viewer_media_playing = true,
                Err(e) => {
                    self.viewer_media_playing = false;
                    self.toast_message = Some(format!("In-app media codec unavailable ({})", e));
                }
            }
        }
        cx.notify();
    }

    pub fn close_file_viewer(&mut self, cx: &mut Context<Self>) {
        let _ = crate::file_preview::mci_control("close gc_media");
        self.viewer_media_playing = false;
        self.viewer_cached_image = None;
        self.viewer_preview = None;
        self.viewer_file = None;
        self.active_modal = ActiveModal::None;
        self.active_input_field = ActiveInputField::ChatMessage;
        cx.notify();
    }

    // =========================================================================
    // Priority 4: Functional Persistent Inbox
    // =========================================================================

    pub fn inbox_unread_count(&self) -> usize {
        self.inbox_items.iter().filter(|n| !n.is_read && !n.is_dismissed).count()
    }

    pub fn push_inbox_notification(&mut self, item: InboxItem) {
        if let Some(db) = &self.local_db {
            let _ = db.insert_inbox_item(&item);
        }
        if !self.inbox_items.iter().any(|x| x.id == item.id) {
            self.inbox_items.insert(0, item);
        }
    }

    pub fn open_inbox_modal(&mut self, cx: &mut Context<Self>) {
        if let Some(db) = &self.local_db {
            if let Ok(items) = db.list_inbox_items() {
                self.inbox_items = items;
            }
        }
        self.active_modal = ActiveModal::Inbox;
        self.room_context_menu = None;
        self.active_msg_menu = None;
        cx.notify();
    }

    pub fn toggle_inbox_item_read(&mut self, id: &str, cx: &mut Context<Self>) {
        if let Some(item) = self.inbox_items.iter_mut().find(|n| n.id == id) {
            item.is_read = !item.is_read;
            let next = item.is_read;
            if let Some(db) = &self.local_db {
                let _ = db.set_inbox_item_read(id, next);
            }
        }
        cx.notify();
    }

    pub fn mark_all_inbox_read(&mut self, cx: &mut Context<Self>) {
        for item in &mut self.inbox_items {
            item.is_read = true;
        }
        if let Some(db) = &self.local_db {
            let _ = db.mark_all_inbox_read();
        }
        self.toast_message = Some("Marked all notifications read".into());
        cx.notify();
    }

    pub fn dismiss_inbox_item(&mut self, id: &str, cx: &mut Context<Self>) {
        self.inbox_items.retain(|n| n.id != id);
        if let Some(db) = &self.local_db {
            let _ = db.dismiss_inbox_item(id);
        }
        cx.notify();
    }

    pub fn clear_read_inbox_items(&mut self, cx: &mut Context<Self>) {
        self.inbox_items.retain(|n| !n.is_read);
        if let Some(db) = &self.local_db {
            let _ = db.clear_read_inbox_items();
        }
        cx.notify();
    }

    pub fn navigate_to_inbox_item(&mut self, id: &str, cx: &mut Context<Self>) {
        let Some(target) = self.inbox_items.iter().find(|n| n.id == id).cloned() else {
            return;
        };
        if let Some(item) = self.inbox_items.iter_mut().find(|n| n.id == id) {
            item.is_read = true;
        }
        if let Some(db) = &self.local_db {
            let _ = db.set_inbox_item_read(id, true);
        }
        self.active_modal = ActiveModal::None;
        let room_target = target.room_title.clone();
        self.switch_room(&room_target, cx);
        if !target.message_id.is_empty() {
            self.highlighted_message_id = Some(target.message_id.clone());
            if let Some(idx) = self.messages.iter().position(|m| m.id == target.message_id) {
                self.feed_list_state.scroll_to_reveal_item(idx);
            }
        }
        cx.notify();
    }

    pub fn dismiss_all_floating_overlays(&mut self) {
        self.harness_menu = None;
        self.active_msg_menu = None;
        self.reaction_picker_msg_id = None;
        self.room_context_menu = None;
        self.audience_menu_open = false;
        self.tag_menu_open = false;
        self.tag_menu_opened_from_button = false;
        self.emoji_picker_open = false;
        self.composer_add_menu_open = false;
        self.workspace_menu_open = false;
        self.header_participants_open = false;
        self.palette_menu_open = false;
        self.ai_card_menu_participant_id = None;
        self.room_quick_menu_open = false;
        self.person_menu_participant_id = None;
        self.sc_sort_menu_open = false;
        self.sc_upload_menu_open = false;
        self.shared_file_menu_id = None;
        self.dismissed_overlays_on_down = None;
    }

    pub fn dismiss_floating_overlays_on_mouse_down(&mut self, down_pos: Point<Pixels>) {
        let snap = crate::state::DismissedOverlaySnapshot {
            down_pos,
            composer_add_menu_open: self.composer_add_menu_open,
            audience_menu_open: self.audience_menu_open,
            tag_menu_open: self.tag_menu_open,
            emoji_picker_open: self.emoji_picker_open,
            workspace_menu_open: self.workspace_menu_open,
            header_participants_open: self.header_participants_open,
            palette_menu_open: self.palette_menu_open,
            room_context_menu: self.room_context_menu.clone(),
            active_msg_menu: self.active_msg_menu,
            reaction_picker_msg_id: self.reaction_picker_msg_id.clone(),
            ai_card_menu_participant_id: self.ai_card_menu_participant_id.clone(),
            room_quick_menu_open: self.room_quick_menu_open,
            person_menu_participant_id: self.person_menu_participant_id.clone(),
            sc_sort_menu_open: self.sc_sort_menu_open,
            sc_upload_menu_open: self.sc_upload_menu_open,
            shared_file_menu_id: self.shared_file_menu_id.clone(),
        };
        self.dismiss_all_floating_overlays();
        self.dismissed_overlays_on_down = Some(snap);
    }

    /// Returns whether a toggle button click should open its floating overlay.
    /// Keeps the overlay closed if it is currently open or was just dismissed by the
    /// backdrop on the same mouse-down that initiated this click.
    pub fn should_reopen_after_click(
        &mut self,
        ev: &ClickEvent,
        currently_open: bool,
        was_open_on_down: impl FnOnce(&crate::state::DismissedOverlaySnapshot) -> bool,
    ) -> bool {
        let dismissed_snap = self.dismissed_overlays_on_down.take();
        if currently_open {
            return false;
        }
        if let (ClickEvent::Mouse(mc), Some(snap)) = (ev, dismissed_snap.as_ref()) {
            if mc.down.position == snap.down_pos && was_open_on_down(snap) {
                return false;
            }
        }
        true
    }

    pub fn find_message_mut_across_rooms(&mut self, msg_id: &str) -> Option<&mut UiMessage> {
        if let Some(pos) = self.messages.iter().position(|m| m.id == msg_id) {
            return self.messages.get_mut(pos);
        }
        for msgs in self.channel_history.values_mut() {
            if let Some(pos) = msgs.iter().position(|m| m.id == msg_id) {
                return msgs.get_mut(pos);
            }
        }
        None
    }

    pub fn evaluate_composer_compatibility(&self) -> crate::capabilities::PreSendCompatibilityReport {
        if self.pending_attachments.is_empty() {
            return crate::capabilities::PreSendCompatibilityReport::default();
        }
        let text = self.input_text.clone();
        let resolved = resolve_submission_targets(
            &self.participants,
            &self.direct_messages,
            &self.active_room,
            self.everyone_selected,
            &self.selected_recipient_ids,
            &text,
        );
        crate::capabilities::evaluate_attachment_compatibility(
            &resolved.target_ais,
            &self.connected_local_models,
            &self.pending_attachments,
            &self.vision_override_participants,
        )
    }

    pub fn toggle_vision_override_for_participant(&mut self, participant_id: &str, cx: &mut Context<Self>) {
        if self.vision_override_participants.contains(participant_id) {
            self.vision_override_participants.remove(participant_id);
            self.set_toast("Disabled manual Vision override for participant.");
        } else {
            self.vision_override_participants.insert(participant_id.to_string());
            self.set_toast("Enabled manual Vision override — image payload will be sent.");
        }
        cx.notify();
    }

    pub fn open_context_inspector(&mut self, room_id: &str, participant_id: &str, display_name: &str, cx: &mut Context<Self>) {
        let mem_key = crate::conversation_memory::WebConversationRecord::make_key(room_id, participant_id);
        let root = crate::conversation_memory::default_app_data_root();
        if let Some(snap) = crate::conversation_memory::load_local_summary_snapshot(&root, room_id, participant_id) {
            self.local_memory_snapshots.insert(mem_key.clone(), snap);
        }
        if let Some(db) = &self.local_db {
            if let Ok(Some(web)) = db.get_web_conversation_session(room_id, participant_id) {
                self.web_conversation_sessions.insert(mem_key, web);
            }
        }
        self.context_inspector_target = Some((room_id.to_string(), participant_id.to_string(), display_name.to_string()));
        self.active_modal = ActiveModal::ContextInspector;
        cx.notify();
    }

    pub fn retry_or_continue_ai_message(
        &mut self,
        msg_id: &str,
        continue_partial: bool,
        strip_unsupported: bool,
        force_vision: bool,
        force_new_thread: bool,
        cx: &mut Context<Self>,
    ) {
        let Some(existing_msg) = self.messages.iter().find(|m| m.id == msg_id).cloned() else {
            return;
        };
        let Some(mut meta) = existing_msg.retry_meta.clone() else {
            self.set_toast("Retry metadata unavailable for this message.");
            cx.notify();
            return;
        };
        if force_vision {
            meta.allow_vision_override = true;
            self.vision_override_participants.insert(meta.target_participant_id.clone());
        }
        if strip_unsupported {
            meta.strip_unsupported_attachments = true;
        }
        let continuation = if continue_partial {
            Some(existing_msg.text.clone())
        } else {
            None
        };

        if meta.target_kind == "LOCAL" {
            let Some(prof) = self.connected_local_models.iter().find(|p| p.id == meta.target_participant_id).cloned() else {
                self.set_toast("Local model profile no longer connected.");
                cx.notify();
                return;
            };
            let new_gen_id = format!("gen-{}", uuid_simple());
            self.active_generation_ids.insert(msg_id.to_string(), new_gen_id.clone());
            if let Some(m) = self.messages.iter_mut().find(|m| m.id == msg_id) {
                if !continue_partial {
                    m.text = format!("● Retrying {} ({})...", prof.display_name, prof.model_id);
                    m.thinking_content = None;
                    m.tool_calls_info.clear();
                    m.tool_results_info.clear();
                    m.provider_metadata = None;
                }
                m.generation_status = Some("thinking".into());
                m.badge = prof.preset.spec().badge.to_uppercase();
                m.activity_state = Some("Thinking".into());
                m.footer_note = Some(if continue_partial {
                    "● Continuing from preserved partial output...".into()
                } else {
                    "● Retrying local inference...".into()
                });
                m.generation_id = Some(new_gen_id.clone());
                m.retry_meta = Some(meta.clone());
            }
            let api_key = if prof.has_api_key {
                crate::local_models::load_endpoint_api_key(&prof.id).ok().flatten()
            } else {
                None
            };
            if let Some(tx) = &self.cmd_tx {
                let _ = tx.try_send(BackendCommand::SendLocalModelPrompt {
                    message_id: msg_id.to_string(),
                    generation_id: new_gen_id,
                    room_id: meta.room_id,
                    room_title: meta.room_title,
                    participant_id: meta.target_participant_id,
                    profile: prof,
                    api_key,
                    system_prompt: Some(format!(
                        "You are participating in room #{}. Respond directly, accurately, and concisely.",
                        self.active_room
                    )),
                    prompt: meta.original_prompt,
                    attachments: meta.attachments,
                    allow_vision_override: meta.allow_vision_override,
                    strip_unsupported: meta.strip_unsupported_attachments,
                    continuation_prefix: continuation,
                });
            }
        } else {
            let target_opt = self.participants.iter().find(|p| p.id == meta.target_participant_id).cloned();
            let prov_type = target_opt
                .as_ref()
                .and_then(|t| {
                    crate::webview::ProviderType::from_str_loose(&t.provider_model)
                        .or_else(|| crate::webview::ProviderType::from_str_loose(&t.display_name))
                })
                .or_else(|| crate::webview::ProviderType::from_str_loose(&existing_msg.sender));
            let Some(prov) = prov_type else {
                self.set_toast("Cannot determine web provider for retry.");
                cx.notify();
                return;
            };
            let prov_id = prov.as_str().to_string();
            let corr_id = format!("corr-{}-{}", prov_id, uuid_simple());
            let preferred_visible = if self.browser_debug_mode {
                Some(true)
            } else {
                Some(self.provider_visibility_prefs.get(&prov_id).copied().unwrap_or(false))
            };
            let history_context: Vec<(String, String)> = self
                .messages
                .iter()
                .filter(|m| m.sender_type == "HUMAN" || m.sender_type == "EXTERNAL_AGENT")
                .take(40)
                .map(|m| (m.sender.clone(), m.text.clone()))
                .collect();

            if let Some(m) = self.messages.iter_mut().find(|m| m.id == msg_id) {
                m.text = format!("● Retrying {} delivery...", prov.display_name());
                m.badge = prov_id.to_uppercase();
                m.activity_state = Some(if meta.attachments.is_empty() { "Thinking".into() } else { "Uploading".into() });
                m.footer_note = Some("● Retrying isolated web thread delivery...".into());
            }
            if let Some(tx) = &self.cmd_tx {
                let _ = tx.try_send(BackendCommand::BrowserAgentPrompt {
                    correlation_id: corr_id,
                    message_id: msg_id.to_string(),
                    room_id: meta.room_id,
                    room_title: meta.room_title,
                    provider: prov_id,
                    participant_id: meta.target_participant_id,
                    prompt: meta.original_prompt,
                    attachments: meta.attachments,
                    history_context,
                    force_new_thread,
                    preferred_visible,
                });
            }
        }
        cx.notify();
    }

    // =========================================================================
    // Multi-Agent Room Control Center Actions
    // =========================================================================

    pub fn active_room_metadata(&self) -> RoomMetadata {
        self.room_metadata.get(&self.active_room).cloned().unwrap_or_default()
    }

    pub fn save_active_room_metadata(&mut self, meta: RoomMetadata) {
        self.room_metadata.insert(self.active_room.clone(), meta.clone());
        if let (Some(db), Some(rid)) = (&self.local_db, self.room_ids.get(&self.active_room)) {
            let _ = db.save_room_metadata(rid, &meta);
        }
    }

    pub fn agent_config_for(&self, pid: &str) -> AgentRoomConfig {
        self.room_metadata
            .get(&self.active_room)
            .and_then(|m| m.agent_configs.get(pid))
            .cloned()
            .unwrap_or_default()
    }

    pub fn member_role_for(&self, pid: &str, is_self: bool) -> MemberRole {
        if let Some(role) = self
            .room_metadata
            .get(&self.active_room)
            .and_then(|m| m.member_roles.get(pid))
            .copied()
        {
            return role;
        }
        if is_self {
            MemberRole::Owner
        } else {
            MemberRole::Member
        }
    }

    pub fn member_permissions_for(&self, pid: &str, is_self: bool) -> MemberPermissions {
        if let Some(perms) = self
            .room_metadata
            .get(&self.active_room)
            .and_then(|m| m.member_permissions.get(pid))
            .copied()
        {
            return perms;
        }
        self.member_role_for(pid, is_self).default_permissions()
    }

    pub fn set_member_role(&mut self, pid: &str, role: MemberRole, cx: &mut Context<Self>) {
        let mut meta = self.active_room_metadata();
        meta.member_roles.insert(pid.to_string(), role);
        meta.member_permissions.insert(pid.to_string(), role.default_permissions());
        self.save_active_room_metadata(meta);
        self.person_menu_participant_id = None;
        self.set_toast(format!("Updated member role to {}", role.label()));
        cx.notify();
    }

    pub fn toggle_member_permission(&mut self, pid: &str, key: &str, cx: &mut Context<Self>) {
        let is_self = self
            .participants
            .iter()
            .find(|p| p.id == pid)
            .map(crate::persistence::is_self_participant)
            .unwrap_or(false);
        let mut perms = self.member_permissions_for(pid, is_self);
        match key {
            "invite" => perms.can_invite = !perms.can_invite,
            "context" => perms.can_upload_context = !perms.can_upload_context,
            "agents" => perms.can_configure_agents = !perms.can_configure_agents,
            _ => {}
        }
        let mut meta = self.active_room_metadata();
        meta.member_permissions.insert(pid.to_string(), perms);
        self.save_active_room_metadata(meta);
        cx.notify();
    }

    pub fn toggle_room_collaborative_mode(&mut self, cx: &mut Context<Self>) {
        let mut meta = self.active_room_metadata();
        meta.collaborative_mode = !meta.collaborative_mode;
        let collab = meta.collaborative_mode;
        self.save_active_room_metadata(meta);
        self.set_toast(if collab {
            "Coordination: Collaborative (multi-agent handoffs enabled)"
        } else {
            "Coordination: Independent (direct isolated agent replies)"
        });
        cx.notify();
    }

    pub fn toggle_room_shared_memory(&mut self, cx: &mut Context<Self>) {
        let mut meta = self.active_room_metadata();
        meta.shared_memory_enabled = !meta.shared_memory_enabled;
        let on = meta.shared_memory_enabled;
        self.save_active_room_metadata(meta);
        self.set_toast(if on {
            "Room Shared Memory enabled for eligible agents"
        } else {
            "Room Shared Memory paused"
        });
        cx.notify();
    }

    pub fn toggle_agent_enabled(&mut self, pid: &str, cx: &mut Context<Self>) {
        let mut meta = self.active_room_metadata();
        let entry = meta.agent_configs.entry(pid.to_string()).or_default();
        entry.enabled = !entry.enabled;
        let now_on = entry.enabled;
        if !now_on {
            self.selected_recipient_ids.retain(|id| id != pid);
        }
        self.save_active_room_metadata(meta);
        self.ai_card_menu_participant_id = None;
        self.set_toast(if now_on { "Agent enabled in room" } else { "Agent paused in room" });
        cx.notify();
    }

    pub fn set_default_agent(&mut self, pid: &str, cx: &mut Context<Self>) {
        let mut meta = self.active_room_metadata();
        let was_default = meta.agent_configs.get(pid).map(|c| c.is_default).unwrap_or(false);
        for cfg in meta.agent_configs.values_mut() {
            cfg.is_default = false;
        }
        if !was_default {
            let entry = meta.agent_configs.entry(pid.to_string()).or_default();
            entry.is_default = true;
            entry.enabled = true;
        }
        self.save_active_room_metadata(meta);
        self.ai_card_menu_participant_id = None;
        self.set_toast(if was_default {
            "Cleared default room agent"
        } else {
            "Set as default room responder"
        });
        cx.notify();
    }

    pub fn move_agent_priority(&mut self, pid: &str, move_up: bool, cx: &mut Context<Self>) {
        let mut meta = self.active_room_metadata();
        let mut ais: Vec<String> = self
            .participants
            .iter()
            .filter(|p| p.principal_type != "HUMAN" && p.principal_type != "SYSTEM")
            .map(|p| p.id.clone())
            .collect();
        ais.sort_by_key(|id| meta.agent_configs.get(id).map(|c| c.priority).unwrap_or(100));
        if let Some(pos) = ais.iter().position(|id| id == pid) {
            let swap_pos = if move_up && pos > 0 {
                Some(pos - 1)
            } else if !move_up && pos + 1 < ais.len() {
                Some(pos + 1)
            } else {
                None
            };
            if let Some(sp) = swap_pos {
                ais.swap(pos, sp);
            }
            for (idx, id) in ais.iter().enumerate() {
                meta.agent_configs.entry(id.clone()).or_default().priority = (idx as u32 + 1) * 10;
            }
        }
        self.save_active_room_metadata(meta);
        self.ai_card_menu_participant_id = None;
        cx.notify();
    }

    pub fn toggle_agent_context_access(&mut self, pid: &str, cx: &mut Context<Self>) {
        let mut meta = self.active_room_metadata();
        let entry = meta.agent_configs.entry(pid.to_string()).or_default();
        entry.shared_context_access = !entry.shared_context_access;
        let on = entry.shared_context_access;
        self.save_active_room_metadata(meta);
        self.set_toast(if on {
            "Agent granted Shared Context access"
        } else {
            "Agent restricted from Shared Context"
        });
        cx.notify();
    }

    pub fn toggle_agent_memory(&mut self, pid: &str, cx: &mut Context<Self>) {
        let mut meta = self.active_room_metadata();
        let entry = meta.agent_configs.entry(pid.to_string()).or_default();
        entry.memory_enabled = !entry.memory_enabled;
        let on = entry.memory_enabled;
        self.save_active_room_metadata(meta);
        self.set_toast(if on { "Agent memory enabled" } else { "Agent memory isolated" });
        cx.notify();
    }

    pub fn open_agent_config_modal(&mut self, pid: &str, cx: &mut Context<Self>) {
        let Some(p) = self.participants.iter().find(|x| x.id == pid).cloned() else {
            return;
        };
        let cfg = self.agent_config_for(pid);
        self.agent_config_target_id = Some(pid.to_string());
        self.agent_config_instructions = cfg.custom_instructions;
        self.agent_config_task = cfg.assigned_task;
        self.agent_config_model_draft = p.provider_model;
        self.ai_card_menu_participant_id = None;
        self.active_modal = ActiveModal::AgentConfig;
        self.active_input_field = ActiveInputField::AgentConfigInstructions;
        cx.notify();
    }

    pub fn save_agent_config(&mut self, cx: &mut Context<Self>) {
        let Some(pid) = self.agent_config_target_id.clone() else {
            return;
        };
        let new_model = self.agent_config_model_draft.trim().to_string();
        if !new_model.is_empty() {
            if let Some(p) = self.participants.iter_mut().find(|p| p.id == pid) {
                p.provider_model = new_model.clone();
                if let Some(db) = &self.local_db {
                    let _ = db.upsert_participant(p);
                }
            }
            self.room_participants.insert(self.active_room.clone(), self.participants.clone());
            if let Some(lp) = self.connected_local_models.iter_mut().find(|prof| {
                pid == prof.id
                    || pid == format!("local-{}", prof.id)
            }) {
                lp.model_id = new_model;
                if let Some(db) = &self.local_db {
                    let _ = db.upsert_local_model_profile(lp);
                }
            }
        }
        let mut meta = self.active_room_metadata();
        let entry = meta.agent_configs.entry(pid).or_default();
        entry.custom_instructions = self.agent_config_instructions.trim().to_string();
        entry.assigned_task = self.agent_config_task.trim().to_string();
        self.save_active_room_metadata(meta);
        self.active_modal = ActiveModal::None;
        self.active_input_field = ActiveInputField::ChatMessage;
        self.set_toast("Saved agent configuration");
        cx.notify();
    }

    pub fn switch_agent_local_model(&mut self, pid: &str, model_id: &str, cx: &mut Context<Self>) {
        self.agent_config_model_draft = model_id.to_string();
        if let Some(p) = self.participants.iter_mut().find(|p| p.id == pid) {
            p.provider_model = model_id.to_string();
            if let Some(db) = &self.local_db {
                let _ = db.upsert_participant(p);
            }
        }
        if let Some(lp) = self
            .connected_local_models
            .iter_mut()
            .find(|prof| pid == prof.id || pid == format!("local-{}", prof.id))
        {
            lp.model_id = model_id.to_string();
            if let Some(db) = &self.local_db {
                let _ = db.upsert_local_model_profile(lp);
            }
        }
        self.set_toast(format!("Switched model to {}", model_id));
        cx.notify();
    }

    pub fn retry_agent_connection(&mut self, pid: &str, cx: &mut Context<Self>) {
        self.ai_card_menu_participant_id = None;
        let Some(p) = self.participants.iter().find(|x| x.id == pid).cloned() else {
            return;
        };
        if let Some(lp) = self
            .connected_local_models
            .iter()
            .find(|prof| p.id == prof.id || p.id == format!("local-{}", prof.id) || (!prof.handle.is_empty() && p.handle.eq_ignore_ascii_case(&prof.handle)))
            .cloned()
        {
            if let Some(tx) = &self.cmd_tx {
                let api_key = if lp.has_api_key {
                    crate::local_models::load_endpoint_api_key(&lp.id).ok().flatten()
                } else {
                    None
                };
                self.ai_local_probe_seq += 1;
                let _ = tx.try_send(BackendCommand::TestLocalEndpoint {
                    request_id: self.ai_local_probe_seq,
                    endpoint_url: lp.endpoint_url,
                    protocol: lp.protocol,
                    api_key,
                    allow_non_loopback: self.ai_local_allow_remote,
                });
            }
            self.set_toast(format!("Probing {} connection...", p.display_name));
        } else if let Some(prov) = crate::webview::ProviderType::from_str_loose(&p.provider_model)
            .or_else(|| crate::webview::ProviderType::from_str_loose(&p.display_name))
        {
            let prov_id = prov.as_str().to_string();
            let attempt_id = format!("att-retry-{}-{}", prov_id, uuid_simple());
            self.active_auth_attempts.insert(prov_id.clone(), attempt_id.clone());
            self.provider_auth_states.insert(prov_id.clone(), ProviderAuthState::VerifyingSession);
            if let Some(tx) = &self.cmd_tx {
                let _ = tx.try_send(BackendCommand::VerifyBrowserSession {
                    provider: prov_id,
                    attempt_id,
                });
            }
            self.set_toast(format!("Reconnecting {} session...", p.display_name));
        } else {
            self.set_toast(format!("Refreshed {}", p.display_name));
        }
        cx.notify();
    }

    pub fn ingest_shared_context_paths(&mut self, raw_paths: Vec<std::path::PathBuf>, cx: &mut Context<Self>) {
        if raw_paths.is_empty() {
            return;
        }
        let origin_room = self.active_room.clone();
        self.context_upload_in_flight = true;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let (tx, rx) = tokio::sync::oneshot::channel();
            std::thread::spawn(move || {
                let files = crate::attachments::collect_supported_files_from_paths(&raw_paths, 50);
                let _ = tx.send(files);
            });
            let resolved_files = rx.await.unwrap_or_default();
            let _ = this.update(cx, |app, cx| {
                app.context_upload_in_flight = false;
                if app.active_room != origin_room {
                    app.set_toast("Room changed. Select the files again in the intended room.");
                    cx.notify();
                    return;
                }
                if resolved_files.is_empty() {
                    app.set_toast("No supported files found in selection.");
                    cx.notify();
                    return;
                }
                let storage_dir = crate::attachments::attachments_storage_dir();
                let rid = app.ensure_active_room_persisted();
                let rkind = app.active_room_kind().to_string();
                let mut count = 0usize;
                for p in &resolved_files {
                    if let Ok(att) = crate::attachments::validate_and_stage_file(p, &storage_dir) {
                        if let Some(db) = &app.local_db {
                            let _ = db.register_shared_context_attachment(
                                &rid,
                                &rkind,
                                "",
                                "usr-current-operator",
                                "Operator",
                                &att,
                            );
                        }
                        count += 1;
                    }
                }
                if let Some(db) = &app.local_db {
                    if let Ok(list) = db.load_room_shared_context(&rid, &rkind) {
                        app.shared_files = list.clone();
                        app.room_shared_context.insert(app.active_room.clone(), list);
                    }
                }
                if count > 0 {
                    app.set_toast(format!("Indexed {} file(s) into #{} Shared Context", count, app.active_room));
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn add_folder_shared_context(&mut self, cx: &mut Context<Self>) {
        let origin_room = self.active_room.clone();
        self.sc_upload_menu_open = false;
        self.room_quick_menu_open = false;
        cx.spawn(async move |this, cx| {
            let (tx, rx) = tokio::sync::oneshot::channel();
            std::thread::spawn(move || {
                let _ = tx.send(crate::attachments::pick_folder_native());
            });
            let picked = rx.await.unwrap_or_else(|_| Err("Cancelled".into()));
            let _ = this.update(cx, |app, cx| {
                if let Ok(Some(folder)) = picked {
                    if app.active_room == origin_room {
                        app.ingest_shared_context_paths(vec![folder], cx);
                    } else {
                        app.set_toast("Room changed. Open the folder picker in the intended room.");
                        cx.notify();
                    }
                }
            });
        })
        .detach();
    }

    pub fn toggle_shared_file_context_inclusion(&mut self, file_id: &str, cx: &mut Context<Self>) {
        let mut meta = self.active_room_metadata();
        if let Some(pos) = meta.excluded_context_file_ids.iter().position(|id| id == file_id) {
            meta.excluded_context_file_ids.remove(pos);
            self.set_toast("Included file in AI context");
        } else {
            meta.excluded_context_file_ids.push(file_id.to_string());
            self.set_toast("Excluded file from AI context");
        }
        self.save_active_room_metadata(meta);
        self.shared_file_menu_id = None;
        cx.notify();
    }

    pub fn toggle_file_agent_acl(&mut self, file_id: &str, pid: &str, cx: &mut Context<Self>) {
        let mut meta = self.active_room_metadata();
        let all_ai_ids: Vec<String> = self
            .participants
            .iter()
            .filter(|p| p.principal_type != "HUMAN" && p.principal_type != "SYSTEM")
            .map(|p| p.id.clone())
            .collect();
        let entry = meta
            .file_allowed_agents
            .entry(file_id.to_string())
            .or_insert(all_ai_ids);
        if let Some(pos) = entry.iter().position(|id| id == pid) {
            entry.remove(pos);
        } else {
            entry.push(pid.to_string());
        }
        self.save_active_room_metadata(meta);
        cx.notify();
    }

    pub fn open_rename_shared_file(&mut self, file_id: &str, cx: &mut Context<Self>) {
        let Some(fname) = self.shared_files.iter().find(|f| f.id == file_id).map(|f| f.filename.clone()) else {
            return;
        };
        self.rename_file_target_id = Some(file_id.to_string());
        self.rename_file_draft = fname;
        self.shared_file_menu_id = None;
        self.active_modal = ActiveModal::RenameSharedFile;
        self.active_input_field = ActiveInputField::RenameSharedFileInput;
        cx.notify();
    }

    pub fn confirm_rename_shared_file(&mut self, cx: &mut Context<Self>) {
        let Some(fid) = self.rename_file_target_id.clone() else {
            return;
        };
        let next_name = self.rename_file_draft.trim().to_string();
        if next_name.is_empty() {
            self.set_toast("Filename cannot be empty");
            cx.notify();
            return;
        }
        if let (Some(db), Some(rid)) = (&self.local_db, self.room_ids.get(&self.active_room)) {
            let _ = db.rename_shared_context_item(rid, &fid, &next_name);
        }
        if let Some(f) = self.shared_files.iter_mut().find(|f| f.id == fid) {
            f.filename = next_name.clone();
        }
        self.room_shared_context.insert(self.active_room.clone(), self.shared_files.clone());
        self.active_modal = ActiveModal::None;
        self.active_input_field = ActiveInputField::ChatMessage;
        self.set_toast(format!("Renamed file to {}", next_name));
        cx.notify();
    }

    pub fn batch_context_action(&mut self, action: &str, cx: &mut Context<Self>) {
        let ids: Vec<String> = self.selected_shared_file_ids.iter().cloned().collect();
        if ids.is_empty() {
            return;
        }
        let mut meta = self.active_room_metadata();
        match action {
            "include" => {
                meta.excluded_context_file_ids.retain(|id| !ids.contains(id));
                self.save_active_room_metadata(meta);
                self.selected_shared_file_ids.clear();
                self.set_toast(format!("Included {} file(s) in AI context", ids.len()));
            }
            "exclude" => {
                for id in &ids {
                    if !meta.excluded_context_file_ids.contains(id) {
                        meta.excluded_context_file_ids.push(id.clone());
                    }
                }
                self.save_active_room_metadata(meta);
                self.selected_shared_file_ids.clear();
                self.set_toast(format!("Excluded {} file(s) from AI context", ids.len()));
            }
            "remove" => {
                let n = ids.len();
                self.request_destructive_confirmation(
                    PendingDestructiveAction::RemoveSharedFiles {
                        file_ids: ids,
                        summary: format!("Remove {} selected file(s) from #{} Shared Context?", n, self.active_room),
                    },
                    cx,
                );
                return;
            }
            _ => {}
        }
        cx.notify();
    }

    pub fn request_destructive_confirmation(&mut self, action: PendingDestructiveAction, cx: &mut Context<Self>) {
        self.dismiss_all_floating_overlays();
        self.pending_destructive_action = Some(action);
        self.active_modal = ActiveModal::ConfirmAction;
        cx.notify();
    }

    pub fn confirm_destructive_action(&mut self, cx: &mut Context<Self>) {
        let Some(action) = self.pending_destructive_action.take() else {
            self.active_modal = ActiveModal::None;
            cx.notify();
            return;
        };
        match action {
            PendingDestructiveAction::RemoveMember { participant } => {
                let note = UiMessage {
                    id: format!("sys-rm-{}", uuid_simple()),
                    sender: "System".into(),
                    sender_type: "SYSTEM".into(),
                    badge: "SYSTEM".into(),
                    role_subtitle: "Membership".into(),
                    text: format!("Removed {} from #{}.", participant.display_name, self.active_room),
                    timestamp: current_timestamp(),
                    created_at_ms: crate::persistence::now_ms(),
                    ..Default::default()
                };
                self.remove_and_persist_participant(&participant, Some(note));
                self.set_toast(format!("Removed {} from room", participant.display_name));
            }
            PendingDestructiveAction::RemoveAgent { participant } => {
                let note = UiMessage {
                    id: format!("sys-rm-{}", uuid_simple()),
                    sender: "System".into(),
                    sender_type: "SYSTEM".into(),
                    badge: "SYSTEM".into(),
                    role_subtitle: "Room Roster".into(),
                    text: format!("Removed {} from #{}.", participant.display_name, self.active_room),
                    timestamp: current_timestamp(),
                    created_at_ms: crate::persistence::now_ms(),
                    ..Default::default()
                };
                self.remove_and_persist_participant(&participant, Some(note));
                self.set_toast(format!("Removed {} from room", participant.display_name));
            }
            PendingDestructiveAction::RemoveSharedFiles { file_ids, .. } => {
                if let (Some(db), Some(rid)) = (&self.local_db, self.room_ids.get(&self.active_room)) {
                    for fid in &file_ids {
                        let _ = db.remove_shared_context_item(rid, fid);
                    }
                }
                let count = file_ids.len();
                self.shared_files.retain(|f| !file_ids.contains(&f.id));
                self.selected_shared_file_ids.retain(|id| !file_ids.contains(id));
                self.room_shared_context.insert(self.active_room.clone(), self.shared_files.clone());
                self.set_toast(format!("Removed {} file(s) from Shared Context", count));
            }
        }
        self.active_modal = ActiveModal::None;
        cx.notify();
    }

    pub fn export_room_json_bundle(&mut self, cx: &mut Context<Self>) {
        let meta = self.active_room_metadata();
        let bundle = serde_json::json!({
            "room": self.active_room,
            "description": meta.description,
            "collaborative_mode": meta.collaborative_mode,
            "shared_memory_enabled": meta.shared_memory_enabled,
            "members": self.participants,
            "shared_files": self.shared_files.iter().map(|f| serde_json::json!({
                "id": f.id, "filename": f.filename, "type": f.file_type, "bytes": f.byte_size, "pinned": f.is_pinned
            })).collect::<Vec<_>>(),
            "message_count": self.messages.len(),
        });
        if let Ok(json_str) = serde_json::to_string_pretty(&bundle) {
            cx.write_to_clipboard(gpui::ClipboardItem::new_string(json_str));
            self.room_quick_menu_open = false;
            self.set_toast(format!("Copied #{} JSON workspace snapshot to clipboard", self.active_room));
        }
        cx.notify();
    }
}

#[derive(Clone, Debug, Default)]
pub struct ResolvedSubmissionTargets {
    pub target_ais: Vec<UiParticipant>,
    pub recipient_labels: Vec<String>,
    pub is_everyone: bool,
}

/// Pure room-scoped target resolver shared by interactive submission, scheduler, and automated tests.
/// Formats outgoing prompt delivered to an AI connector or local model while keeping
/// the user's visible message body untouched. When a recipient was selected via `@everyone`
/// or a recipient chip above the editor rather than typed inline, prepends `@everyone` or `@<Name>`.
pub fn format_outgoing_ai_prompt(
    base_prompt: &str,
    target: &UiParticipant,
    everyone_selected: bool,
    selected_recipient_ids: &[String],
) -> String {
    let trimmed = base_prompt.trim();
    let lower = trimmed.to_lowercase();
    if everyone_selected {
        if lower.contains("@everyone") || lower.contains("@all") {
            return base_prompt.to_string();
        }
        return if trimmed.is_empty() {
            "@everyone".to_string()
        } else {
            format!("@everyone {}", trimmed)
        };
    }

    let explicitly_selected = selected_recipient_ids.iter().any(|id| id == &target.id);
    if explicitly_selected && !crate::persistence::message_targets_participant(trimmed, target) {
        let mention_prefix = if !target.display_name.trim().is_empty() && !target.display_name.contains(' ') {
            format!("@{}", target.display_name.trim())
        } else if !target.handle.trim().is_empty() {
            let h = target.handle.trim();
            if h.starts_with('@') {
                h.to_string()
            } else {
                format!("@{}", h)
            }
        } else {
            format!("@{}", target.display_name.replace(' ', ""))
        };
        return if trimmed.is_empty() {
            mention_prefix
        } else {
            format!("{} {}", mention_prefix, trimmed)
        };
    }

    base_prompt.to_string()
}

pub fn find_ambiguous_mention(participants: &[UiParticipant], content_text: &str) -> Option<String> {
    let lower = crate::persistence::clean_text_for_mention_parsing(content_text).to_lowercase();
    let active: Vec<&UiParticipant> = participants.iter().filter(|p| p.principal_type != "SYSTEM").collect();
    let explicit_handle_hit = active.iter().any(|p| {
        let h = p.handle.trim_start_matches('@').to_lowercase();
        !h.is_empty() && crate::persistence::contains_mention_token(&lower, &h)
    });
    if explicit_handle_hit {
        return None;
    }
    let mut name_counts: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
    for p in &active {
        let n = p.display_name.trim().to_lowercase();
        if !n.is_empty() {
            *name_counts.entry(n).or_insert(0) += 1;
        }
    }
    for (name, count) in name_counts {
        if count > 1 && crate::persistence::contains_mention_token(&lower, &name) {
            return Some(name);
        }
    }
    None
}

pub fn resolve_submission_targets(
    participants: &[UiParticipant],
    direct_messages: &[(String, bool)],
    active_room: &str,
    everyone_selected: bool,
    selected_recipient_ids: &[String],
    content_text: &str,
) -> ResolvedSubmissionTargets {
    let lower = crate::persistence::clean_text_for_mention_parsing(content_text).to_lowercase();
    let room_ais: Vec<UiParticipant> = participants
        .iter()
        .filter(|p| {
            p.principal_type != "HUMAN"
                && p.principal_type != "SYSTEM"
                && !p.role_title.eq_ignore_ascii_case("OBSERVER")
        })
        .cloned()
        .collect();
    let room_humans: Vec<UiParticipant> = participants
        .iter()
        .filter(|p| p.principal_type == "HUMAN" && !crate::persistence::is_self_participant(p))
        .cloned()
        .collect();

    let mut name_counts: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
    for p in participants.iter().filter(|p| p.principal_type != "SYSTEM") {
        let n = p.display_name.trim().to_lowercase();
        if !n.is_empty() {
            *name_counts.entry(n).or_insert(0) += 1;
        }
    }

    let has_inline_everyone = crate::persistence::contains_mention_token(&lower, "everyone")
        || crate::persistence::contains_mention_token(&lower, "all");
    let mut target_ais: Vec<UiParticipant> = Vec::new();
    let mut recipient_labels: Vec<String> = Vec::new();

    if everyone_selected || has_inline_everyone {
        recipient_labels.push("@everyone".into());
        return ResolvedSubmissionTargets {
            target_ais: room_ais,
            recipient_labels,
            is_everyone: true,
        };
    }

    // 1. Explicit UI chip selections (strictly scoped to current room participants)
    for pid in selected_recipient_ids {
        if let Some(p) = participants.iter().find(|p| &p.id == pid) {
            if !recipient_labels.iter().any(|l| l == &p.display_name) {
                recipient_labels.push(p.display_name.clone());
            }
            if p.principal_type != "HUMAN" && p.principal_type != "SYSTEM" && !p.role_title.eq_ignore_ascii_case("OBSERVER") {
                if !target_ais.iter().any(|t| t.id == p.id) {
                    target_ais.push(p.clone());
                }
            }
        }
    }

    // 2. Inline @mentions in message text (only participants currently added to this room)
    for ai in &room_ais {
        let handle_clean = ai.handle.trim_start_matches('@').to_lowercase();
        let name_lower = ai.display_name.trim().to_lowercase();
        let prov_lower = ai.provider_model.to_lowercase();
        let unique_name = !name_lower.is_empty() && name_counts.get(&name_lower).copied().unwrap_or(0) == 1;

        let handle_hit = !handle_clean.is_empty() && crate::persistence::contains_mention_token(&lower, &handle_clean);
        let name_hit = unique_name && crate::persistence::contains_mention_token(&lower, &name_lower);
        let alias_hit = unique_name
            && !crate::persistence::is_external_mcp_participant(ai)
            && ((crate::persistence::contains_mention_token(&lower, "claude")
                && (name_lower.contains("claude") || prov_lower.contains("claude") || handle_clean.contains("claude") || name_lower == "atlas"))
                || (crate::persistence::contains_mention_token(&lower, "gemini")
                    && (name_lower.contains("gemini") || prov_lower.contains("gemini") || handle_clean.contains("gemini") || name_lower == "orbit"))
                || ((crate::persistence::contains_mention_token(&lower, "gpt") || crate::persistence::contains_mention_token(&lower, "chatgpt"))
                    && (name_lower.contains("gpt") || prov_lower.contains("gpt") || handle_clean.contains("gpt") || name_lower == "nova"))
                || (crate::persistence::contains_mention_token(&lower, "deepseek") && (name_lower.contains("deepseek") || prov_lower.contains("deepseek")))
                || (crate::persistence::contains_mention_token(&lower, "kimi") && (name_lower.contains("kimi") || prov_lower.contains("kimi")))
                || ((crate::persistence::contains_mention_token(&lower, "zai") || crate::persistence::contains_mention_token(&lower, "glm"))
                    && (name_lower.contains("zai") || prov_lower.contains("zai")))
                || (crate::persistence::contains_mention_token(&lower, "grok") && (name_lower.contains("grok") || prov_lower.contains("grok")))
                || (crate::persistence::contains_mention_token(&lower, "mistral") && (name_lower.contains("mistral") || prov_lower.contains("mistral")))
                || (crate::persistence::contains_mention_token(&lower, "qwen") && (name_lower.contains("qwen") || prov_lower.contains("qwen")))
                || (crate::persistence::contains_mention_token(&lower, "perplexity") && (name_lower.contains("perplexity") || prov_lower.contains("perplexity")))
                || (crate::persistence::contains_mention_token(&lower, "genspark") && (name_lower.contains("genspark") || prov_lower.contains("genspark")))
                || ((crate::persistence::contains_mention_token(&lower, "meta") || crate::persistence::contains_mention_token(&lower, "llama"))
                    && (name_lower.contains("meta") || prov_lower.contains("meta")))
                || ((crate::persistence::contains_mention_token(&lower, "sovereign")
                    || crate::persistence::contains_mention_token(&lower, "gpu")
                    || crate::persistence::contains_mention_token(&lower, "rtx"))
                    && (name_lower.contains("sovereign") || prov_lower.contains("sovereign") || prov_lower.contains("rtx"))));

        if handle_hit || name_hit || alias_hit {
            if !target_ais.iter().any(|t| t.id == ai.id) {
                target_ais.push(ai.clone());
            }
            if !recipient_labels.iter().any(|l| l == &ai.display_name) {
                recipient_labels.push(ai.display_name.clone());
            }
        }
    }

    for h in &room_humans {
        let handle_clean = h.handle.trim_start_matches('@').to_lowercase();
        let name_lower = h.display_name.trim().to_lowercase();
        let unique_name = !name_lower.is_empty() && name_counts.get(&name_lower).copied().unwrap_or(0) == 1;
        if (!handle_clean.is_empty() && crate::persistence::contains_mention_token(&lower, &handle_clean))
            || (unique_name && crate::persistence::contains_mention_token(&lower, &name_lower))
        {
            if !recipient_labels.iter().any(|l| l == &h.display_name) {
                recipient_labels.push(h.display_name.clone());
            }
        }
    }

    // 3. Direct Message fallback when chatting in a DM with an AI
    if target_ais.is_empty() && recipient_labels.is_empty() {
        let dm_bare = active_room.strip_prefix("DM: ").unwrap_or(active_room);
        let is_dm_room = active_room.starts_with("DM: ")
            || direct_messages.iter().any(|(dm, _)| dm == dm_bare || dm == active_room)
            || room_ais.iter().any(|ai| ai.display_name == dm_bare || ai.handle == dm_bare);

        if is_dm_room {
            if let Some(dm_ai) = room_ais.iter().find(|ai| ai.display_name == dm_bare || ai.handle == dm_bare) {
                target_ais.push(dm_ai.clone());
            } else if let Some(first_ai) = room_ais.first() {
                target_ais.push(first_ai.clone());
            }
        }
    }

    ResolvedSubmissionTargets {
        target_ais,
        recipient_labels,
        is_everyone: false,
    }
}
