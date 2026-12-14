use gpui::{prelude::*, *};
use crate::state::GlobalChatApp;
use crate::types::*;
use crate::time::*;

impl GlobalChatApp {
    /// Window-level key capture before focused children (e.g., `ComposerEditor`) so
    /// Escape/overlay dismissal and active modal typing always take precedence.
    pub fn handle_capture_key_down(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if self.workspace_mode == WorkspaceMode::Harness {
            let key = event.keystroke.key.as_str();
            let mods = &event.keystroke.modifiers;
            if key == "b" && mods.control && mods.alt && !mods.shift {
                self.harness_tools_open = !self.harness_tools_open;
                self.harness_menu = None;
                cx.stop_propagation();
                cx.notify();
            } else if key == "escape" && (self.workspace_menu_open || self.palette_menu_open || self.harness_menu.is_some()) {
                self.harness_menu = None;
                self.dismiss_all_floating_overlays();
                cx.stop_propagation();
                cx.notify();
            } else if key == "enter"
                && (mods.control || mods.platform)
                && self.harness_editor.read(cx).focus_handle.is_focused(window)
            {
                self.start_harness_task(self.harness_selected_session.is_some(), cx);
                cx.stop_propagation();
            }
            return;
        }
        let key = &event.keystroke.key;
        let mods = &event.keystroke.modifiers;
        if (mods.control || mods.platform) && key.eq_ignore_ascii_case("f") && self.active_modal == ActiveModal::None {
            self.search_active = true;
            self.active_input_field = ActiveInputField::SearchWorkspace;
            self.search_editor.update(cx, |ed, cx| ed.set_text(self.search_query.clone(), cx));
            window.focus(&self.search_editor.read(cx).focus_handle);
            cx.stop_propagation(); cx.notify(); return;
        }
        if (mods.control || mods.platform) && !mods.shift && key.eq_ignore_ascii_case("k") && self.active_modal == ActiveModal::None {
            self.dismiss_all_floating_overlays();
            self.command_open = !self.command_open;
            self.command_query.clear(); self.command_index = 0;
            self.command_editor.update(cx, |ed, cx| ed.clear(cx));
            let fh = if self.command_open { self.command_editor.read(cx).focus_handle.clone() } else { self.composer_editor.read(cx).focus_handle.clone() };
            window.focus(&fh);
            cx.stop_propagation(); cx.notify(); return;
        }

        if self.command_open {
            match key.as_str() {
                "escape" => { self.command_open = false; let fh = self.composer_editor.read(cx).focus_handle.clone(); window.focus(&fh); },
                "up" => self.command_index = self.command_index.saturating_sub(1),
                "down" => self.command_index = (self.command_index + 1).min(self.command_items().len().saturating_sub(1)),
                "enter" => { if let Some((_, action)) = self.command_items().get(self.command_index).cloned() { self.execute_palette_command(&action, window, cx); } },
                _ => return,
            }
            if !self.command_open && self.active_modal == ActiveModal::None && !self.search_active {
                let fh = self.composer_editor.read(cx).focus_handle.clone(); window.focus(&fh);
            }
            cx.stop_propagation(); cx.notify(); return;
        }

        if key == "escape"
            && (self.audience_menu_open
                || self.tag_menu_open
                || self.emoji_picker_open
                || self.composer_add_menu_open
                || self.workspace_menu_open
                || self.header_participants_open
                || self.palette_menu_open
                || self.ai_card_menu_participant_id.is_some()
                || self.room_quick_menu_open
                || self.person_menu_participant_id.is_some()
                || self.sc_sort_menu_open
                || self.sc_upload_menu_open
                || self.shared_file_menu_id.is_some()
                || self.room_context_menu.is_some()
                || self.active_msg_menu.is_some()
                || self.reaction_picker_msg_id.is_some()
                || self.editing_message_id.is_some()
                || self.new_chat_list_open
                || self.search_active
                || self.left_overlay_open
                || self.right_overlay_open
                || self.active_modal != ActiveModal::None)
        {
            self.handle_key_down(event, cx);
            if self.active_modal == ActiveModal::None && !self.search_active {
                let fh = self.composer_editor.read(cx).focus_handle.clone();
                window.focus(&fh);
            }
            cx.stop_propagation();
            return;
        }

        if self.search_active && self.search_editor.read(cx).focus_handle.is_focused(window) {
            if key == "enter" { self.navigate_search_result(if mods.shift { -1 } else { 1 }, cx); cx.stop_propagation(); }
            return;
        }
        if key == "up"
            && !mods.control
            && !mods.alt
            && !mods.shift
            && !mods.platform
            && self.active_modal == ActiveModal::None
            && !self.tag_menu_open
            && !self.command_open
            && self.editing_message_id.is_none()
            && self.composer_editor.read(cx).focus_handle.is_focused(window)
            && self.composer_editor.read(cx).text().is_empty()
        {
            if let Some(last_id) = self
                .messages
                .iter()
                .rev()
                .find(|m| crate::components::messages::is_self_chat_sender(&self.participants, m) && !m.text.trim().is_empty())
                .map(|m| m.id.clone())
            {
                self.begin_edit_message(&last_id, cx);
                cx.stop_propagation();
                return;
            }
        }
        if self.active_input_field == ActiveInputField::SharedContextSearch
            || (self.new_chat_list_open && self.active_input_field == ActiveInputField::NewChatListName)
        {
            if key == "enter" && self.new_chat_list_open {
                self.create_custom_chat_list(cx);
                cx.stop_propagation();
                return;
            }
            if !self.focus_handle.is_focused(window) {
                window.focus(&self.focus_handle);
            }
            return;
        }

        if self.active_modal != ActiveModal::None
            && matches!(
                self.active_input_field,
                ActiveInputField::ModalTeammateName
                    | ActiveInputField::ModalApiKey
                    | ActiveInputField::ModalHumanEmail
                    | ActiveInputField::ModalLocalEndpointUrl
                    | ActiveInputField::ModalLocalHost
                    | ActiveInputField::ModalLocalPort
                    | ActiveInputField::ModalLocalPath
                    | ActiveInputField::ModalLocalModelId
                    | ActiveInputField::ModalLocalModelFilter
                    | ActiveInputField::ModalLocalTeammateName
                    | ActiveInputField::ModalLocalDescription
                    | ActiveInputField::ModalLocalContextLength
                    | ActiveInputField::ModalLocalApiKey
                    | ActiveInputField::ModalScheduleDate
                    | ActiveInputField::ModalScheduleTime
                    | ActiveInputField::ModalRoomName
                    | ActiveInputField::ModalRoomDescription
                    | ActiveInputField::FileViewerSearch
                    | ActiveInputField::PromptLibrarySearch
                    | ActiveInputField::PromptTitleInput
                    | ActiveInputField::PromptBodyInput
                    | ActiveInputField::DocumentsModalSearch
                    | ActiveInputField::HistoryModalSearch
                    | ActiveInputField::AgentConfigInstructions
                    | ActiveInputField::AgentConfigTask
                    | ActiveInputField::AgentConfigModel
                    | ActiveInputField::RenameSharedFileInput
            )
        {
            if !self.focus_handle.is_focused(window) {
                window.focus(&self.focus_handle);
            }
        }
    }

    pub fn handle_key_down(&mut self, event: &KeyDownEvent, cx: &mut Context<Self>) {
        if self.workspace_mode == WorkspaceMode::Harness {
            return;
        }
        let key = &event.keystroke.key;
        let mods = &event.keystroke.modifiers;

        // smol-ai/godmode signature shortcut: Cmd+Shift+G / Ctrl+Shift+G opens GodMode Model Hub
        if (mods.control || mods.platform) && mods.shift && (key == "G" || key == "g") {
            self.active_modal = ActiveModal::Invite;
            self.invite_step = InviteStep::AiTeammate;
            self.ai_subtab = AiSubTab::GodMode;
            cx.notify();
            return;
        }

        // Context Menu keyboard shortcut (Shift+F10 / ContextMenu / Apps) opens room context menu
        if (mods.shift && key.eq_ignore_ascii_case("f10"))
            || key.eq_ignore_ascii_case("contextmenu")
            || key.eq_ignore_ascii_case("menu")
        {
            self.dismiss_all_floating_overlays();
            self.overlay_anchor = gpui::point(gpui::px(140.0), gpui::px(220.0));
            self.room_context_menu = Some(self.active_room.clone());
            cx.notify();
            return;
        }

        if key == "escape" {
            if self.audience_menu_open {
                self.audience_menu_open = false;
                cx.notify();
                return;
            }
            if self.tag_menu_open {
                self.close_tag_menu(cx);
                return;
            }
            if self.emoji_picker_open {
                self.emoji_picker_open = false;
                cx.notify();
                return;
            }
            if self.composer_add_menu_open {
                self.composer_add_menu_open = false;
                cx.notify();
                return;
            }
            if self.workspace_menu_open
                || self.header_participants_open
                || self.palette_menu_open
                || self.ai_card_menu_participant_id.is_some()
                || self.room_quick_menu_open
                || self.person_menu_participant_id.is_some()
                || self.sc_sort_menu_open
                || self.sc_upload_menu_open
                || self.shared_file_menu_id.is_some()
            {
                self.workspace_menu_open = false;
                self.header_participants_open = false;
                self.palette_menu_open = false;
                self.ai_card_menu_participant_id = None;
                self.room_quick_menu_open = false;
                self.person_menu_participant_id = None;
                self.sc_sort_menu_open = false;
                self.sc_upload_menu_open = false;
                self.shared_file_menu_id = None;
                cx.notify();
                return;
            }
            if self.search_active && self.active_modal == ActiveModal::None {
                self.search_active = false;
                self.search_query.clear();
                self.active_input_field = ActiveInputField::ChatMessage;
                cx.notify();
                return;
            }
            if self.room_context_menu.is_some() {
                self.room_context_menu = None;
                cx.notify();
                return;
            }
            if self.left_overlay_open || self.right_overlay_open {
                self.left_overlay_open = false;
                self.right_overlay_open = false;
                cx.notify();
                return;
            }
            if self.active_msg_menu.is_some() {
                self.active_msg_menu = None;
                cx.notify();
                return;
            }
            if self.reaction_picker_msg_id.is_some() {
                self.reaction_picker_msg_id = None;
                cx.notify();
                return;
            }
            if self.active_modal == ActiveModal::FileViewer {
                self.close_file_viewer(cx);
                return;
            }
            if self.editing_message_id.is_some() {
                self.cancel_edit_message(cx);
                return;
            }
            if self.new_chat_list_open {
                self.new_chat_list_open = false;
                self.new_chat_list_name.clear();
                self.active_input_field = ActiveInputField::ChatMessage;
                cx.notify();
                return;
            }
            if self.replying_to.is_some() {
                self.replying_to = None; self.replying_to_id = None;
                cx.notify();
                return;
            }
            if self.is_text_selected {
                self.is_text_selected = false;
                cx.notify();
                return;
            }
            if self.active_modal != ActiveModal::None {
                self.active_modal = ActiveModal::None;
                self.active_input_field = ActiveInputField::ChatMessage;
                self.room_create_error = None;
                cx.notify();
                return;
            }
            return;
        }

        // Let ComposerEditor handle chat typing, navigation, clipboard, and Enter natively.
        if self.active_modal == ActiveModal::None
            && !(self.search_active && self.active_input_field == ActiveInputField::SearchWorkspace)
            && self.active_input_field != ActiveInputField::SharedContextSearch
        {
            return;
        }

        // Ctrl + A: Select All in active modal/search input
        if mods.control && (key == "a" || key == "A") {
            return;
        }

        let is_invite = self.active_modal == ActiveModal::Invite;
        let is_schedule = self.active_modal == ActiveModal::ScheduleMessage;
        let step = self.invite_step;
        let ai_tab = self.ai_subtab;
        let hum_tab = self.human_subtab;
        let active_field = self.active_input_field;

        if key == "enter" {
            if self.active_modal == ActiveModal::RenameSharedFile {
                self.confirm_rename_shared_file(cx);
                return;
            }
            if self.active_modal == ActiveModal::AgentConfig && self.active_input_field != ActiveInputField::AgentConfigInstructions {
                self.save_agent_config(cx);
                return;
            }
            if self.active_modal == ActiveModal::PromptLibrary && self.prompt_lib_new_open {
                self.save_custom_prompt_template(cx);
                return;
            }
            if self.active_modal == ActiveModal::CreateRoom {
                self.confirm_create_room(cx);
                return;
            }
            if self.active_modal == ActiveModal::EditRoomName {
                self.confirm_edit_room_details(true, cx);
                return;
            }
            if self.active_modal == ActiveModal::EditRoomDescription {
                self.confirm_edit_room_details(false, cx);
                return;
            }
            if is_schedule {
                self.confirm_schedule_message(cx);
                return;
            }
            if is_invite {
                match step {
                    InviteStep::AiTeammate => {
                        if ai_tab == AiSubTab::LocalEndpoint {
                            self.connect_local_model(cx);
                            return;
                        }
                        if ai_tab == AiSubTab::ApiKey {
                            let prov_name = match self.ai_apikey_provider {
                                0 => "Anthropic",
                                1 => "OpenAI",
                                2 => "Google AI",
                                _ => "Anthropic",
                            };
                            let name = if self.ai_apikey_name.trim().is_empty() { "Atlas".to_string() } else { self.ai_apikey_name.trim().to_string() };
                            let handle = format!("@{}", name.to_lowercase().replace(' ', "_"));
                            let model = match self.ai_apikey_provider {
                                0 => "Claude 3.7 Sonnet",
                                1 => "GPT-4.1",
                                _ => "Gemini 2.5 Pro",
                            };
                            let new_p = UiParticipant {
                                id: format!("agent-{}", uuid_simple()),
                                display_name: name.clone(),
                                handle: handle.clone(),
                                principal_type: "EXTERNAL_AGENT".into(),
                                role_title: format!("{} API Connected", prov_name),
                                provider_model: model.into(),
                                is_online: true,
                            };
                            let msg = UiMessage {
                                id: format!("msg-{}", uuid_simple()),
                                sender: "System".into(),
                                sender_type: "SYSTEM".into(),
                                badge: "SYSTEM".into(),
                                role_subtitle: "Integration".into(),
                                text: format!("Connected {} via {} API key into #{}.", name, prov_name, self.active_room),
                                timestamp: current_timestamp(),
                    created_at_ms: crate::persistence::now_ms(),
                                items: vec![
                                    ("Model".into(), model.into()),
                                    ("Key Status".into(), "Encrypted & active in room context".into()),
                                ],
                                ..Default::default()
                            };
                            self.add_or_persist_participant_and_message(new_p, Some(msg));
                            self.active_modal = ActiveModal::None;
                            cx.notify();
                            return;
                        }
                    }
                    InviteStep::HumanTeammate => {
                        if hum_tab == HumanSubTab::Email {
                            let email = if self.human_email.trim().is_empty() { "colleague@acme.com".to_string() } else { self.human_email.trim().to_string() };
                            let name = email.split('@').next().unwrap_or("Teammate").to_string();
                            let capitalized = format!("{}{}", &name[..1].to_uppercase(), &name[1..]);
                            let role = self.human_role.clone();
                            let new_p = UiParticipant {
                                id: format!("usr-{}", uuid_simple()),
                                display_name: capitalized.clone(),
                                handle: format!("@{}", name.to_lowercase()),
                                principal_type: "HUMAN".into(),
                                role_title: role.clone(),
                                provider_model: "Online".into(),
                                is_online: true,
                            };
                            let msg = UiMessage {
                                id: format!("msg-{}", uuid_simple()),
                                sender: "System".into(),
                                sender_type: "SYSTEM".into(),
                                badge: "SYSTEM".into(),
                                role_subtitle: "Workspace Invite".into(),
                                text: format!("Sent invitation to {} ({}). Added as {} to #{}.", capitalized, email, role, self.active_room),
                                timestamp: current_timestamp(),
                    created_at_ms: crate::persistence::now_ms(),
                                ..Default::default()
                            };
                            self.add_or_persist_participant_and_message(new_p, Some(msg));
                            self.active_modal = ActiveModal::None;
                            cx.notify();
                            return;
                        }
                    }
                    _ => {}
                }
            } else if self.search_active {
                self.active_input_field = ActiveInputField::ChatMessage;
                cx.notify();
                return;
            }
        }

        // Determine mutable target string
        let target: &mut String = if matches!(
            self.active_modal,
            ActiveModal::CreateRoom | ActiveModal::EditRoomName | ActiveModal::EditRoomDescription
        ) {
            match active_field {
                ActiveInputField::ModalRoomDescription => &mut self.room_form_desc,
                _ => &mut self.room_form_name,
            }
        } else if self.active_modal == ActiveModal::Documents {
            &mut self.docs_modal_search
        } else if self.active_modal == ActiveModal::History {
            &mut self.history_modal_search
        } else if self.active_modal == ActiveModal::RenameSharedFile {
            &mut self.rename_file_draft
        } else if self.active_modal == ActiveModal::AgentConfig {
            match active_field {
                ActiveInputField::AgentConfigTask => &mut self.agent_config_task,
                ActiveInputField::AgentConfigModel => &mut self.agent_config_model_draft,
                _ => &mut self.agent_config_instructions,
            }
        } else if self.new_chat_list_open && active_field == ActiveInputField::NewChatListName {
            &mut self.new_chat_list_name
        } else if self.active_modal == ActiveModal::PromptLibrary {
            match active_field {
                ActiveInputField::PromptTitleInput => &mut self.prompt_lib_new_title,
                ActiveInputField::PromptBodyInput => &mut self.prompt_lib_new_body,
                _ => &mut self.prompt_lib_search,
            }
        } else if self.active_modal == ActiveModal::FileViewer {
            &mut self.viewer_search_query
        } else if active_field == ActiveInputField::SharedContextSearch {
            &mut self.shared_context_search
        } else if is_schedule {
            match active_field {
                ActiveInputField::ModalScheduleTime => &mut self.sched_time,
                _ => &mut self.sched_date,
            }
        } else if is_invite {
            match step {
                InviteStep::AiTeammate => match ai_tab {
                    AiSubTab::ApiKey => match active_field {
                        ActiveInputField::ModalTeammateName => &mut self.ai_apikey_name,
                        _ => &mut self.ai_apikey_key,
                    },
                    AiSubTab::LocalEndpoint => match active_field {
                        ActiveInputField::ModalLocalEndpointUrl => &mut self.ai_local_endpoint,
                        ActiveInputField::ModalLocalHost => &mut self.ai_local_host,
                        ActiveInputField::ModalLocalPort => &mut self.ai_local_port,
                        ActiveInputField::ModalLocalPath => &mut self.ai_local_path,
                        ActiveInputField::ModalLocalModelId => &mut self.ai_local_model,
                        ActiveInputField::ModalLocalModelFilter => &mut self.ai_local_model_filter,
                        ActiveInputField::ModalLocalTeammateName => &mut self.ai_local_name,
                        ActiveInputField::ModalLocalDescription => &mut self.ai_local_desc,
                        ActiveInputField::ModalLocalContextLength => &mut self.ai_local_ctx_input,
                        ActiveInputField::ModalLocalApiKey => &mut self.ai_local_api_key,
                        _ => &mut self.ai_local_endpoint,
                    },
                    _ => &mut self.ai_apikey_name,
                },
                InviteStep::HumanTeammate => match hum_tab {
                    HumanSubTab::Email => &mut self.human_email,
                    _ => &mut self.input_text,
                },
                _ => &mut self.input_text,
            }
        } else if self.search_active && active_field == ActiveInputField::SearchWorkspace {
            &mut self.search_query
        } else {
            &mut self.input_text
        };

        if self.is_text_selected && self.active_input_field == ActiveInputField::ChatMessage {
            if key == "backspace" || key == "delete" {
                target.clear();
                self.is_text_selected = false;
                cx.notify();
                return;
            } else if mods.control && (key == "c" || key == "C") {
                cx.write_to_clipboard(gpui::ClipboardItem::new_string(target.clone()));
                return;
            } else if mods.control && (key == "x" || key == "X") {
                cx.write_to_clipboard(gpui::ClipboardItem::new_string(target.clone()));
                target.clear();
                self.is_text_selected = false;
                cx.notify();
                return;
            } else if !mods.control && !mods.alt && !mods.platform {
                target.clear();
                self.is_text_selected = false;
            }
        }

        if key == "backspace" {
            if mods.control {
                while let Some(c) = target.pop() {
                    if c.is_whitespace() {
                        break;
                    }
                }
            } else {
                target.pop();
            }
            if active_field == ActiveInputField::ModalRoomName {
                self.room_create_error = None;
            }
            if is_invite
                && ai_tab == AiSubTab::LocalEndpoint
                && matches!(
                    active_field,
                    ActiveInputField::ModalLocalHost
                        | ActiveInputField::ModalLocalPort
                        | ActiveInputField::ModalLocalPath
                )
            {
                self.sync_local_url_from_parts();
            } else if is_invite
                && ai_tab == AiSubTab::LocalEndpoint
                && active_field == ActiveInputField::ModalLocalEndpointUrl
            {
                self.sync_local_parts_from_url();
            } else if is_invite
                && ai_tab == AiSubTab::LocalEndpoint
                && active_field == ActiveInputField::ModalLocalTeammateName
            {
                self.ai_local_handle = crate::local_models::make_local_handle(&self.ai_local_name, &self.ai_local_model);
            }
            cx.notify();
        } else if key == "space" {
            target.push(' ');
            if active_field == ActiveInputField::ModalRoomName {
                self.room_create_error = None;
            }
            cx.notify();
        } else if mods.control && (key == "v" || key == "V") {
            if let Some(item) = cx.read_from_clipboard() {
                if let Some(text) = item.text() {
                    let clean = if matches!(
                        active_field,
                        ActiveInputField::ModalLocalEndpointUrl
                            | ActiveInputField::ModalLocalHost
                            | ActiveInputField::ModalLocalPort
                            | ActiveInputField::ModalLocalApiKey
                            | ActiveInputField::ModalApiKey
                    ) {
                        text.trim().replace(['\r', '\n'], "")
                    } else {
                        text.replace(['\r', '\n'], " ")
                    };
                    target.push_str(&clean);
                    if active_field == ActiveInputField::ModalRoomName {
                        self.room_create_error = None;
                    }
                    if is_invite
                        && ai_tab == AiSubTab::LocalEndpoint
                        && matches!(
                            active_field,
                            ActiveInputField::ModalLocalHost
                                | ActiveInputField::ModalLocalPort
                                | ActiveInputField::ModalLocalPath
                        )
                    {
                        self.sync_local_url_from_parts();
                    } else if is_invite
                        && ai_tab == AiSubTab::LocalEndpoint
                        && active_field == ActiveInputField::ModalLocalEndpointUrl
                    {
                        self.sync_local_parts_from_url();
                    }
                    cx.notify();
                }
            }
        } else if !mods.control && !mods.alt && !mods.platform {
            // Windows typing support including symbols and punctuation
            let to_insert = if let Some(key_char) = &event.keystroke.key_char {
                Some(key_char.clone())
            } else if key.chars().count() == 1 {
                Some(key.clone())
            } else {
                let mapped = match key.as_str() {
                    "exclamation" => "!",
                    "at" => "@",
                    "numbersign" | "hash" => "#",
                    "dollar" => "$",
                    "percent" => "%",
                    "asciicircum" | "caret" => "^",
                    "ampersand" => "&",
                    "asterisk" => "*",
                    "parenleft" => "(",
                    "parenright" => ")",
                    "minus" | "hyphen" => "-",
                    "underscore" => "_",
                    "plus" => "+",
                    "equal" => "=",
                    "bracketleft" => "[",
                    "bracketright" => "]",
                    "braceleft" => "{",
                    "braceright" => "}",
                    "backslash" => "\\",
                    "bar" => "|",
                    "semicolon" => ";",
                    "colon" => ":",
                    "quote" | "apostrophe" => "'",
                    "quotedbl" => "\"",
                    "comma" => ",",
                    "period" => ".",
                    "less" => "<",
                    "greater" => ">",
                    "slash" => "/",
                    "question" => "?",
                    "grave" => "`",
                    "asciitilde" | "tilde" => "~",
                    _ => "",
                };
                if mapped.is_empty() { None } else { Some(mapped.to_string()) }
            };
            if let Some(ins) = to_insert {
                if active_field == ActiveInputField::ModalLocalContextLength || active_field == ActiveInputField::ModalLocalPort {
                    for ch in ins.chars().filter(|c| c.is_ascii_digit()) {
                        target.push(ch);
                    }
                } else {
                    target.push_str(&ins);
                }
                if active_field == ActiveInputField::ModalRoomName {
                    self.room_create_error = None;
                }
                if is_invite
                    && ai_tab == AiSubTab::LocalEndpoint
                    && matches!(
                        active_field,
                        ActiveInputField::ModalLocalHost
                            | ActiveInputField::ModalLocalPort
                            | ActiveInputField::ModalLocalPath
                    )
                {
                    self.sync_local_url_from_parts();
                } else if is_invite
                    && ai_tab == AiSubTab::LocalEndpoint
                    && active_field == ActiveInputField::ModalLocalEndpointUrl
                {
                    self.sync_local_parts_from_url();
                } else if is_invite
                    && ai_tab == AiSubTab::LocalEndpoint
                    && active_field == ActiveInputField::ModalLocalTeammateName
                {
                    self.ai_local_handle = crate::local_models::make_local_handle(&self.ai_local_name, &self.ai_local_model);
                }
                cx.notify();
            }
        }
    }

}
