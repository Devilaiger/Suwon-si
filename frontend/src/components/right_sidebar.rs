use gpui::{prelude::*, *};
use crate::components::composer_editor::simple_tooltip;
use crate::state::GlobalChatApp;
use crate::theme::*;
use crate::types::*;

impl GlobalChatApp {
    pub fn render_right_chrome_slot(
        &mut self,
        is_maximized: bool,
        compact: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let panel_w = self.right_width;
        div()
            .flex()
            .flex_row()
            .w(px(panel_w))
            .min_w(px(RIGHT_MIN))
            .flex_shrink_0()
            .h(px(HEADER_HEIGHT))
            .bg(rgb(BG_SIDEBAR_RIGHT()))
            .border_l_1()
            .border_b_1()
            .border_color(rgb(BORDER_HAIRLINE()))
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.0))
                    .h(px(HEADER_HEIGHT - TOP_RESIZE_EDGE_PX))
                    .mt(px(TOP_RESIZE_EDGE_PX))
                    .pl_3p5()
                    .pr_1p5()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_1()
                    .child(
                        div()
                            .flex_1()
                            .h_full()
                            .flex()
                            .items_center()
                            .window_control_area(WindowControlArea::Drag)
                            .text_xs()
                            .font_weight(FontWeight::BOLD)
                            .text_color(rgb(INK_PRIMARY()))
                            .child("In this room"),
                    )
                    .child(
                        div()
                            .id("btn-toggle-in-room")
                            .tooltip(simple_tooltip("Hide room panel"))
                            .cursor_pointer()
                            .flex()
                            .items_center()
                            .justify_center()
                            .size(px(24.0))
                            .flex_shrink_0()
                            .rounded_md()
                            .hover(|s| s.bg(rgb(BG_HOVER())).text_color(rgb(INK_PRIMARY())))
                            .text_xs()
                            .text_color(rgb(INK_MUTED()))
                            .child("▶")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.right_sidebar_open = false;
                                this.persist_ui_prefs();
                                cx.notify();
                            })),
                    )
                    .when(!cfg!(target_os = "macos"), |hdr| {
                        hdr.child(div().w(px(1.0)).h(px(16.0)).bg(rgb(BORDER_HAIRLINE())).mx_0p5())
                            .child(render_windows_caption_controls(is_maximized))
                    }),
            )
    }

    pub fn render_right_sidebar(&mut self, compact: bool, cx: &mut Context<Self>) -> impl IntoElement {
        let humans: Vec<_> = self
            .participants
            .iter()
            .filter(|p| p.principal_type == "HUMAN")
            .cloned()
            .collect();
        let ais: Vec<_> = self
            .participants
            .iter()
            .filter(|p| p.principal_type != "HUMAN")
            .cloned()
            .collect();
        let panel_w = self.right_width;
        let cur_rid = self
            .room_ids
            .get(&self.active_room)
            .cloned()
            .unwrap_or_else(|| "room-global-control".into());

        // Prepare Shared Context filtered/sorted list
        let sc_q = self.shared_context_search.clone();
        let sc_focused = self.active_input_field == ActiveInputField::SharedContextSearch;
        let sc_filter = self.shared_context_filter.clone();
        let sort_desc = self.shared_context_sort_desc;
        let q_low = sc_q.trim().to_lowercase();
        let mut filtered_files: Vec<UiSharedFile> = self
            .shared_files
            .iter()
            .filter(|f| {
                let match_cat = sc_filter == "ALL"
                    || f.file_type == sc_filter
                    || (sc_filter == "DOC"
                        && (f.file_type == "DOC" || f.file_type == "SHEET" || f.file_type == "SLIDES"));
                let match_q = q_low.is_empty()
                    || f.filename.to_lowercase().contains(&q_low)
                    || f.sender_name.to_lowercase().contains(&q_low);
                match_cat && match_q
            })
            .cloned()
            .collect();
        filtered_files.sort_by(|a, b| {
            b.is_pinned.cmp(&a.is_pinned).then_with(|| {
                if sort_desc {
                    b.created_at_ms.cmp(&a.created_at_ms)
                } else {
                    a.created_at_ms.cmp(&b.created_at_ms)
                }
            })
        });

        div()
            .flex()
            .flex_col()
            .w(px(panel_w))
            .min_w(px(RIGHT_MIN))
            .flex_shrink_0()
            .h_full()
            .overflow_hidden()
            .bg(rgb(BG_SIDEBAR_RIGHT()))
            .border_l_1()
            .border_color(rgb(BORDER_HAIRLINE()))
            .child(self.room_panel_tabs(cx))
            .when(self.room_panel != RoomPanel::Roster, |panel| panel.child(self.room_activity()))
            .when(self.room_panel == RoomPanel::Roster, |panel| panel.child(
                div()
                    .flex_1()
                    .min_h(px(0.0))
                    .flex()
                    .flex_col()
                    .gap_3p5()
                    .px_3p5()
                    .py_3()
                    .overflow_hidden()
                    // PEOPLE
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1p5()
                            .flex_shrink_0()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .child(section_label("PEOPLE"))
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap_2()
                                            .child(div().text_xs().text_color(rgb(INK_MUTED())).child(format!("{}", humans.len())))
                                            .child(
                                                div()
                                                    .id("btn-invite-right")
                                                    .cursor_pointer()
                                                    .px_2()
                                                    .py_0p5()
                                                    .rounded_md()
                                                    .bg(rgb(BG_CANVAS()))
                                                    .border_1()
                                                    .border_color(rgb(BORDER_SUBTLE()))
                                                    .hover(|s| s.bg(rgb(BG_SUBTLE())))
                                                    .text_xs()
                                                    .font_weight(FontWeight::MEDIUM)
                                                    .text_color(rgb(INK_PRIMARY()))
                                                    .child("+ Invite")
                                                    .on_click(cx.listener(|this, _, window, cx| {
                                                        this.active_modal = ActiveModal::Invite;
                                                        this.invite_step = InviteStep::ChooseType;
                                                        window.focus(&this.focus_handle);
                                                        cx.notify();
                                                    })),
                                            ),
                                    ),
                            )
                            .children(humans.iter().enumerate().map(|(idx, p)| {
                                let is_you = crate::persistence::is_self_participant(p) || idx == 0;
                                let initial = p.display_name.chars().next().unwrap_or('U').to_uppercase().to_string();
                                let avatar_bg = if is_you { rgb(ACCENT_SOFT_BG()) } else { rgb(crate::theme::BG_SUBTLE()) };
                                let avatar_fg = if is_you { rgb(ACCENT_INK()) } else { rgb(INK_SECONDARY()) };
                                let avatar_border = if is_you { rgb(ACCENT_SOFT_BORDER()) } else { rgb(crate::theme::BORDER_DEFAULT()) };

                                div()
                                    .id(("person-row", idx))
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .gap_2()
                                    .px_1p5()
                                    .py_1()
                                    .rounded_lg()
                                    .hover(|s| s.bg(rgb(BG_SUBTLE())))
                                    .cursor_pointer()
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap_2()
                                            .flex_1()
                                            .min_w(px(0.0))
                                            .overflow_hidden()
                                            .child(
                                                div()
                                                    .flex()
                                                    .items_center()
                                                    .justify_center()
                                                    .size(px(22.0))
                                                    .flex_shrink_0()
                                                    .rounded_full()
                                                    .bg(avatar_bg)
                                                    .border_1()
                                                    .border_color(avatar_border)
                                                    .text_xs()
                                                    .font_weight(FontWeight::BOLD)
                                                    .text_color(avatar_fg)
                                                    .child(initial),
                                            )
                                            .child(
                                                div()
                                                    .flex()
                                                    .flex_col()
                                                    .flex_1()
                                                    .min_w(px(0.0))
                                                    .child(
                                                        div()
                                                            .text_xs()
                                                            .font_weight(FontWeight::SEMIBOLD)
                                                            .text_color(rgb(INK_PRIMARY()))
                                                            .truncate()
                                                            .child(p.display_name.clone()),
                                                    )
                                                    .child(
                                                        div()
                                                            .text_xs()
                                                            .text_color(rgb(INK_MUTED()))
                                                            .truncate()
                                                            .child(p.role_title.clone()),
                                                    ),
                                            ),
                                    )
                                    .child(if is_you {
                                        compact_badge("You", ACCENT_SOFT_BG(), ACCENT_INK(), None).into_any_element()
                                    } else {
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap_1()
                                            .flex_shrink_0()
                                            .child(div().size(px(6.0)).rounded_full().bg(rgb(STATUS_READY_DOT)))
                                            .child(div().text_xs().text_color(rgb(INK_MUTED())).child("Online"))
                                            .into_any_element()
                                    })
                                    .on_click(cx.listener({
                                        let hp = p.clone();
                                        move |this, _, _, cx| {
                                            if !is_you {
                                                this.open_or_resume_dm(&hp, cx);
                                            }
                                        }
                                    }))
                            }))
                            .when(humans.is_empty(), |box_el| {
                                box_el.child(div().text_xs().text_color(rgb(INK_SUBTLE())).child("No human participants"))
                            }),
                    )
                    // Bound the roster independently of the file list.
                    .child(
                        div().p_2().rounded_xl().bg(rgb(BG_ELEVATED())).border_1().border_color(rgb(BORDER_SUBTLE()))
                            .flex()
                            .flex_col()
                            .gap_1p5()
                            .flex_shrink_0()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap_1p5()
                                            .child(div().text_sm().font_weight(FontWeight::BOLD).child("Agent roster"))
                                            .child(div().text_xs().text_color(rgb(INK_MUTED())).child(format!("{}", ais.len()))),
                                    )
                                    .child(
                                        div()
                                            .id("btn-toggle-debug-mode")
                                            .tooltip(simple_tooltip("Toggle visible Browser Debug & expandable message execution details"))
                                            .cursor_pointer()
                                            .px_1p5()
                                            .py_0p5()
                                            .rounded_md()
                                            .bg(if self.browser_debug_mode { rgb(STATUS_WARN_BG()) } else { rgb(BG_SUBTLE()) })
                                            .border_1()
                                            .border_color(if self.browser_debug_mode { rgb(STATUS_WARN_BORDER()) } else { rgb(BORDER_SUBTLE()) })
                                            .text_xs()
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(if self.browser_debug_mode { rgb(STATUS_WARN_INK()) } else { rgb(INK_MUTED()) })
                                            .child(if self.browser_debug_mode { "Debug: On" } else { "Debug: Off" })
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.browser_debug_mode = !this.browser_debug_mode;
                                                if let Some(tx) = &this.cmd_tx {
                                                    let _ = tx.try_send(BackendCommand::SyncDebugBrowserVisibility {
                                                        debug_mode: this.browser_debug_mode,
                                                    });
                                                }
                                                this.set_toast(if this.browser_debug_mode {
                                                    "Debug Mode On: Execution details & visible WebViews enabled."
                                                } else {
                                                    "Debug Mode Off: Restored background Hidden WebViews & clean conversation feed."
                                                });
                                                cx.notify();
                                            })),
                                    ),
                            )
                            .child(
                                div()
                                    .id("ai-teammates-scroll")
                                    .max_h(px(236.0))
                                    .overflow_y_scroll()
                                    .flex()
                                    .flex_col()
                                    .gap_1p5()
                                    .when(ais.is_empty(), |box_el| {
                                        box_el.child(
                                            div()
                                                .p_2p5()
                                                .rounded(px(8.0))
                                                .bg(rgb(BG_CANVAS()))
                                                .border_1()
                                                .border_color(rgb(BORDER_HAIRLINE()))
                                                .text_xs()
                                                .text_color(rgb(INK_SUBTLE()))
                                                .child("No AI teammates in this room yet."),
                                        )
                                    })
                                    .children(ais.iter().enumerate().map(|(idx, p)| {
                                        let local_prof = self
                                            .connected_local_models
                                            .iter()
                                            .find(|prof| {
                                                p.id == prof.id
                                                    || p.id == format!("local-{}", prof.id)
                                                    || (!prof.handle.is_empty() && p.handle.eq_ignore_ascii_case(&prof.handle))
                                                    || (p.provider_model.contains(&prof.endpoint_url) && p.provider_model.contains(&prof.model_id))
                                            })
                                            .cloned();
                                        let is_gpu = local_prof.is_none()
                                            && (p.display_name.contains("GPU")
                                                || p.display_name.contains("Ornith")
                                                || p.provider_model.contains("gpu")
                                                || p.provider_model.contains("RTX"));
                                        let is_atlas = local_prof.is_none() && (p.display_name == "Atlas" || p.provider_model.contains("Claude"));
                                        let is_orbit = local_prof.is_none()
                                            && (p.display_name == "Orbit" || p.provider_model.contains("Gemini") || p.display_name.contains("Reasoner"));

                                        let is_mcp = local_prof.is_none() && crate::persistence::is_external_mcp_participant(p);
                                        let prov_opt = if local_prof.is_none() && !is_mcp {
                                            crate::webview::ProviderType::from_str_loose(&p.provider_model)
                                                .or_else(|| crate::webview::ProviderType::from_str_loose(&p.display_name))
                                        } else {
                                            None
                                        };
                                        let auth_state = prov_opt
                                            .map(|pr| self.provider_auth_states.get(pr.as_str()).copied().unwrap_or(ProviderAuthState::Disconnected))
                                            .unwrap_or(ProviderAuthState::Disconnected);
                                        let web_info = prov_opt.and_then(|pr| self.browser_sessions.get(pr.as_str()).cloned());
                                        let is_web_on = web_info
                                            .as_ref()
                                            .map(|s| s.browser_state == BrowserLifecycleState::Running || s.state == "Connected" || s.state == "Working")
                                            .unwrap_or(false);
                                        let browser_state = web_info.as_ref().map(|s| s.browser_state).unwrap_or(BrowserLifecycleState::Stopped);
                                        let bridge_state = web_info.as_ref().map(|s| s.bridge_state).unwrap_or(JsBridgeState::NotInitialized);
                                        let availability = web_info.as_ref().map(|s| s.availability).unwrap_or(
                                            if auth_state == ProviderAuthState::Authenticated {
                                                ExecutionAvailability::Ready
                                            } else {
                                                ExecutionAvailability::Unavailable
                                            },
                                        );

                                        let (state_text, dot_hex, text_hex) = if let Some(ref lp) = local_prof {
                                            let active_n = self.local_active_slots.get(&lp.id).copied().unwrap_or(0);
                                            let queued_n = self.local_queued_slots.get(&lp.id).copied().unwrap_or(0);
                                            if queued_n > 0 {
                                                (format!("Queued ({})", queued_n), 0xf59e0b, STATUS_WARN_INK())
                                            } else if active_n > 0 {
                                                ("Generating".to_string(), 0x3b82f6, STATUS_INFO_INK())
                                            } else if lp.status == "Error" {
                                                ("Unavailable".to_string(), 0xef4444, STATUS_DANGER_INK())
                                            } else if lp.status == "Interrupted" {
                                                ("Busy".to_string(), 0xf59e0b, STATUS_WARN_INK())
                                            } else {
                                                ("Ready".to_string(), STATUS_READY_DOT, STATUS_READY_INK())
                                            }
                                        } else if is_gpu {
                                            ("Ready".to_string(), STATUS_READY_DOT, STATUS_READY_INK())
                                        } else if prov_opt.is_some() {
                                            let (label, needs_reauth) = derive_teammate_display_status(auth_state, browser_state, bridge_state, availability);
                                            let compact_label = if label == "Restoring browser" {
                                                "Restoring"
                                            } else {
                                                label
                                            };
                                            if auth_state == ProviderAuthState::Authenticated {
                                                if bridge_state == JsBridgeState::Ready && browser_state == BrowserLifecycleState::Running {
                                                    (compact_label.to_string(), STATUS_READY_DOT, STATUS_READY_INK())
                                                } else if bridge_state == JsBridgeState::Disconnected || availability == ExecutionAvailability::Reconnecting {
                                                    ("Restoring".to_string(), 0xf59e0b, STATUS_WARN_INK())
                                                } else {
                                                    (compact_label.to_string(), STATUS_READY_DOT, STATUS_READY_INK())
                                                }
                                            } else if matches!(
                                                auth_state,
                                                ProviderAuthState::Authenticating | ProviderAuthState::VerificationPending | ProviderAuthState::VerifyingSession
                                            ) {
                                                ("Restoring".to_string(), 0xf59e0b, STATUS_WARN_INK())
                                            } else if needs_reauth {
                                                ("Auth Required".to_string(), 0xef4444, STATUS_DANGER_INK())
                                            } else {
                                                ("Unavailable".to_string(), 0x9ca3af, INK_MUTED())
                                            }
                                        } else if is_mcp {
                                            ("External".to_string(), 0x3b82f6, STATUS_INFO_INK())
                                        } else {
                                            ("Ready".to_string(), STATUS_READY_DOT, STATUS_READY_INK())
                                        };

                                        let (type_tag, icon_text, icon_bg, icon_fg, icon_border) = if let Some(ref lp) = local_prof {
                                            let spec_badge = lp.preset.spec().badge;
                                            let concise = if p.display_name.eq_ignore_ascii_case(spec_badge) {
                                                "Local"
                                            } else {
                                                spec_badge
                                            };
                                            (concise, "◇", ACCENT_SOFT_BG(), ACCENT_INK(), ACCENT_SOFT_BORDER())
                                        } else if is_mcp {
                                            ("MCP", "⌘", STATUS_INFO_BG(), STATUS_INFO_INK(), STATUS_INFO_BORDER())
                                        } else if is_gpu {
                                            ("GPU", "◇", STATUS_WARN_BG(), STATUS_WARN_INK(), STATUS_WARN_BORDER())
                                        } else if is_atlas {
                                            ("API", "*", 0xfbf0eb, 0xc86d51, 0xf3dacf)
                                        } else if is_orbit {
                                            ("API", "✦", STATUS_INFO_BG(), STATUS_INFO_INK(), STATUS_INFO_BORDER())
                                        } else if prov_opt.is_some() {
                                            ("Web", "○", ACCENT_SOFT_BG(), ACCENT_INK(), ACCENT_SOFT_BORDER())
                                        } else {
                                            ("AI", "⌘", BG_SUBTLE(), INK_SECONDARY(), BORDER_SUBTLE())
                                        };

                                        let card_grp: SharedString = format!("ai-card-grp-{}", idx).into();
                                        let details_open = self.expanded_ai_details.contains(&p.id);
                                        let pid_details = p.id.clone();
                                        let pid_menu = p.id.clone();
                                        let pid_at = p.id.clone();
                                        let menu_is_open = self.ai_card_menu_participant_id.as_deref() == Some(p.id.as_str());
                                        let needs_primary_cta = prov_opt.is_some() && auth_state != ProviderAuthState::Authenticated;
                                        let secondary_cap = if let Some(ref lp) = local_prof {
                                            lp.model_id.clone()
                                        } else if !p.role_title.trim().is_empty() {
                                            p.role_title.clone()
                                        } else {
                                            p.provider_model.clone()
                                        };

                                        div()
                                            .id(("ai-row", idx))
                                            .group(card_grp.clone())
                                            .flex()
                                            .flex_col()
                                            .gap_1()
                                            .px_2p5()
                                            .py_2()
                                            .rounded_lg()
                                            .bg(rgb(BG_CARD_SUBTLE()))
                                            .border_1()
                                            .border_color(if menu_is_open { rgb(ACCENT_PRIMARY()) } else { rgb(BORDER_SUBTLE()) })
                                            .hover(|s| s.border_color(rgb(BORDER_STRONG())))
                                            // Row 1: Avatar + Name + Short Type + Accessible Non-Color Status
                                            .child(
                                                div()
                                                    .flex()
                                                    .items_center()
                                                    .justify_between()
                                                    .gap_1p5()
                                                    .child(
                                                        div()
                                                            .flex()
                                                            .items_center()
                                                            .gap_1p5()
                                                            .flex_1()
                                                            .min_w(px(0.0))
                                                            .overflow_hidden()
                                                            .child(
                                                                div()
                                                                    .flex()
                                                                    .items_center()
                                                                    .justify_center()
                                                                    .size(px(22.0))
                                                                    .flex_shrink_0()
                                                                    .rounded_md()
                                                                    .bg(rgb(icon_bg))
                                                                    .border_1()
                                                                    .border_color(rgb(icon_border))
                                                                    .text_xs()
                                                                    .font_weight(FontWeight::BOLD)
                                                                    .text_color(rgb(icon_fg))
                                                                    .child(icon_text),
                                                            )
                                                            .child(
                                                                div()
                                                                    .text_xs()
                                                                    .font_weight(FontWeight::BOLD)
                                                                    .text_color(rgb(INK_PRIMARY()))
                                                                    .truncate()
                                                                    .child(p.display_name.clone()),
                                                            )
                                                            .child(compact_badge(type_tag, BG_SUBTLE(), INK_MUTED(), None)),
                                                    )
                                                    .child(
                                                        div()
                                                            .flex()
                                                            .items_center()
                                                            .gap_1()
                                                            .flex_shrink_0()
                                                            .child(div().size(px(6.0)).rounded_full().bg(rgb(dot_hex)))
                                                            .child(
                                                                div()
                                                                    .text_xs()
                                                                    .font_weight(FontWeight::MEDIUM)
                                                                    .text_color(rgb(text_hex))
                                                                    .whitespace_nowrap()
                                                                    .child(state_text.clone()),
                                                            ),
                                                    ),
                                            )
                                            // Row 2: Concise capability/model summary + inline compact actions
                                            .child({
                                                let mut secondary_row = div()
                                                    .flex()
                                                    .items_center()
                                                    .justify_between()
                                                    .gap_1p5()
                                                    .child(
                                                        div()
                                                            .flex_1()
                                                            .min_w(px(0.0))
                                                            .text_xs()
                                                            .text_color(rgb(INK_MUTED()))
                                                            .truncate()
                                                            .child(secondary_cap),
                                                    );

                                                let mut actions = div()
                                                    .flex()
                                                    .items_center()
                                                    .gap_1()
                                                    .flex_shrink_0();
                                                if !needs_primary_cta && !details_open && !menu_is_open {
                                                    actions = actions.opacity(0.0).group_hover(card_grp.clone(), |s| s.opacity(1.0));
                                                }

                                                actions = actions.child(
                                                    div()
                                                        .id(("btn-mention-ai", idx))
                                                        .tooltip(simple_tooltip("Mention with @ in composer"))
                                                        .cursor_pointer()
                                                        .px_1p5()
                                                        .py_0p5()
                                                        .rounded_md()
                                                        .bg(rgb(BG_SUBTLE()))
                                                        .hover(|s| s.bg(rgb(BG_HOVER())))
                                                        .text_xs()
                                                        .font_weight(FontWeight::MEDIUM)
                                                        .text_color(rgb(INK_SECONDARY()))
                                                        .child("@")
                                                        .on_click(cx.listener(move |this, _, window, cx| {
                                                            this.add_or_select_recipient(&pid_at, false, cx);
                                                            this.active_input_field = ActiveInputField::ChatMessage;
                                                            let fh = this.composer_editor.read(cx).focus_handle.clone();
                                                            window.focus(&fh);
                                                            cx.notify();
                                                        })),
                                                );

                                                if let Some(prov) = prov_opt {
                                                    let prov_str = prov.as_str().to_string();
                                                    let prov_url = prov.default_url().to_string();
                                                    let p_disp = p.display_name.clone();
                                                    let p_id_clone = p.id.clone();
                                                    let is_currently_visible = web_info
                                                        .as_ref()
                                                        .map(|s| s.visibility.is_visible())
                                                        .unwrap_or(false);

                                                    let (action_label, action_bg, action_fg, action_hover_bg) = match auth_state {
                                                        ProviderAuthState::Authenticated => {
                                                            if is_web_on && bridge_state == JsBridgeState::Ready {
                                                                if is_currently_visible {
                                                                    ("Hide", STATUS_INFO_BG(), STATUS_INFO_INK(), 0xdbeafe)
                                                                } else {
                                                                    ("Inspect", ACCENT_SOFT_BG(), ACCENT_INK(), 0xdcfce7)
                                                                }
                                                            } else if is_web_on {
                                                                ("Restore", STATUS_WARN_BG(), STATUS_WARN_INK(), 0xfef3c7)
                                                            } else {
                                                                ("Inspect", ACCENT_SOFT_BG(), ACCENT_INK(), 0xdcfce7)
                                                            }
                                                        }
                                                        ProviderAuthState::Authenticating
                                                        | ProviderAuthState::VerificationPending
                                                        | ProviderAuthState::VerifyingSession => {
                                                            ("Verifying", STATUS_WARN_BG(), STATUS_WARN_INK(), 0xfef3c7)
                                                        }
                                                        ProviderAuthState::SessionExpired
                                                        | ProviderAuthState::LoginRequired
                                                        | ProviderAuthState::AuthenticationFailed
                                                        | ProviderAuthState::Invalid => {
                                                            ("Reconnect", STATUS_WARN_BG(), STATUS_WARN_INK(), 0xfef3c7)
                                                        }
                                                        ProviderAuthState::Disconnected | ProviderAuthState::LoginCancelled => {
                                                            ("Login", BG_SUBTLE(), INK_PRIMARY(), BG_HOVER())
                                                        }
                                                    };

                                                    let prov_btn = prov_str.clone();
                                                    let disp_btn = p_disp.clone();
                                                    let id_btn = p_id_clone.clone();
                                                    let url_btn = prov_url.clone();
                                                    actions = actions.child(
                                                        div()
                                                            .id(("btn-open-ai-web", idx))
                                                            .cursor_pointer()
                                                            .px_1p5()
                                                            .py_0p5()
                                                            .rounded_md()
                                                            .bg(rgb(action_bg))
                                                            .hover(move |s| s.bg(rgb(action_hover_bg)))
                                                            .text_xs()
                                                            .font_weight(FontWeight::SEMIBOLD)
                                                            .text_color(rgb(action_fg))
                                                            .child(action_label)
                                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                                if auth_state == ProviderAuthState::Authenticated {
                                                                    if is_currently_visible {
                                                                        this.provider_visibility_prefs.insert(prov_btn.clone(), false);
                                                                        if let Some(tx) = &this.cmd_tx {
                                                                            let _ = tx.try_send(BackendCommand::SetBrowserWindowVisibility {
                                                                                provider: prov_btn.clone(),
                                                                                visible: false,
                                                                            });
                                                                        }
                                                                        this.set_toast(format!("Hid {} browser window to background.", disp_btn));
                                                                    } else {
                                                                        if let Some(tx) = &this.cmd_tx {
                                                                            let _ = tx.try_send(BackendCommand::InspectBrowserSession {
                                                                                provider: prov_btn.clone(),
                                                                                participant_id: Some(id_btn.clone()),
                                                                            });
                                                                        }
                                                                        this.set_toast(format!("Inspecting {} browser window.", disp_btn));
                                                                    }
                                                                } else if matches!(
                                                                    auth_state,
                                                                    ProviderAuthState::Authenticating
                                                                        | ProviderAuthState::VerificationPending
                                                                        | ProviderAuthState::VerifyingSession
                                                                ) {
                                                                    let attempt_id = format!("att-verify-{}-{}", prov_btn, crate::time::uuid_simple());
                                                                    this.active_auth_attempts.insert(prov_btn.clone(), attempt_id.clone());
                                                                    this.provider_auth_states.insert(prov_btn.clone(), ProviderAuthState::VerifyingSession);
                                                                    if let Some(tx) = &this.cmd_tx {
                                                                        let _ = tx.try_send(BackendCommand::VerifyBrowserSession {
                                                                            provider: prov_btn.clone(),
                                                                            attempt_id,
                                                                        });
                                                                    }
                                                                } else {
                                                                    let attempt_id = format!("att-{}-{}", prov_btn, crate::time::uuid_simple());
                                                                    this.active_auth_attempts.insert(prov_btn.clone(), attempt_id.clone());
                                                                    this.provider_auth_states.insert(prov_btn.clone(), ProviderAuthState::Authenticating);
                                                                    if let Some(tx) = &this.cmd_tx {
                                                                        let _ = tx.try_send(BackendCommand::CreateBrowserSession {
                                                                            provider: prov_btn.clone(),
                                                                            initial_url: Some(url_btn.clone()),
                                                                            attempt_id,
                                                                        });
                                                                    }
                                                                    this.set_toast(format!("Opening {} login session...", disp_btn));
                                                                }
                                                                cx.notify();
                                                            })),
                                                    );
                                                } else if local_prof.is_some() {
                                                    let rid_ctx = cur_rid.clone();
                                                    let pid_ctx = p.id.clone();
                                                    let pname_ctx = p.display_name.clone();
                                                    actions = actions.child(
                                                        div()
                                                            .id(("btn-ai-ctx-mem", idx))
                                                            .cursor_pointer()
                                                            .px_1p5()
                                                            .py_0p5()
                                                            .rounded_md()
                                                            .bg(rgb(BG_SUBTLE()))
                                                            .hover(|s| s.bg(rgb(BG_HOVER())))
                                                            .text_xs()
                                                            .text_color(rgb(INK_SECONDARY()))
                                                            .child("Memory")
                                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                                this.open_context_inspector(&rid_ctx, &pid_ctx, &pname_ctx, cx);
                                                            })),
                                                    );
                                                }

                                                actions = actions
                                                    .child(
                                                        div()
                                                            .id(("btn-ai-details", idx))
                                                            .tooltip(simple_tooltip("Inspect technical details"))
                                                            .cursor_pointer()
                                                            .px_1()
                                                            .py_0p5()
                                                            .rounded_md()
                                                            .hover(|s| s.bg(rgb(BG_SUBTLE())))
                                                            .text_xs()
                                                            .text_color(rgb(INK_MUTED()))
                                                            .child(if details_open { "▴" } else { "▾" })
                                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                                if !this.expanded_ai_details.remove(&pid_details) {
                                                                    this.expanded_ai_details.insert(pid_details.clone());
                                                                }
                                                                cx.notify();
                                                            })),
                                                    )
                                                    .child(
                                                        div()
                                                            .id(("btn-ai-card-more", idx))
                                                            .tooltip(simple_tooltip("Configure, inspect thread, or remove"))
                                                            .cursor_pointer()
                                                            .px_1()
                                                            .py_0p5()
                                                            .rounded_md()
                                                            .hover(|s| s.bg(rgb(BG_SUBTLE())).text_color(rgb(INK_PRIMARY())))
                                                            .text_xs()
                                                            .font_weight(FontWeight::BOLD)
                                                            .text_color(rgb(INK_MUTED()))
                                                            .child("•••")
                                                            .on_click(cx.listener(move |this, ev: &ClickEvent, window, cx| {
                                                                let should_open = this.should_reopen_after_click(
                                                                    ev,
                                                                    this.ai_card_menu_participant_id.as_deref() == Some(pid_menu.as_str()),
                                                                    |s| s.ai_card_menu_participant_id.as_deref() == Some(pid_menu.as_str()),
                                                                );
                                                                this.dismiss_all_floating_overlays();
                                                                if should_open {
                                                                    this.overlay_anchor = ev.position();
                                                                    this.ai_card_menu_participant_id = Some(pid_menu.clone());
                                                                }
                                                                window.focus(&this.focus_handle);
                                                                cx.notify();
                                                            })),
                                                    );

                                                secondary_row.child(actions)
                                            })
                                            // Optional Expandable Technical Details Drawer
                                            .when(details_open, |card| {
                                                let mut info_box = div()
                                                    .flex()
                                                    .flex_col()
                                                    .gap_1()
                                                    .p_2()
                                                    .rounded_lg()
                                                    .bg(rgb(BG_SIDEBAR_LEFT()))
                                                    .border_1()
                                                    .border_color(rgb(BORDER_HAIRLINE()));
                                                info_box = info_box.child(
                                                    div()
                                                        .text_xs()
                                                        .text_color(rgb(INK_SECONDARY()))
                                                        .truncate()
                                                        .child(format!("Model: {}", p.provider_model)),
                                                );
                                                if let Some(ref lp) = local_prof {
                                                    info_box = info_box
                                                        .child(
                                                            div()
                                                                .text_xs()
                                                                .text_color(rgb(INK_MUTED()))
                                                                .truncate()
                                                                .child(format!("Endpoint: {}", lp.endpoint_url)),
                                                        )
                                                        .child(
                                                            div()
                                                                .text_xs()
                                                                .text_color(rgb(INK_MUTED()))
                                                                .child(format!(
                                                                    "Context: {} tokens · Vision: {}",
                                                                    lp.capabilities.context_length,
                                                                    if lp.capabilities.vision { "Yes" } else { "Text only" }
                                                                )),
                                                        );
                                                } else if let Some(ref wi) = web_info {
                                                    info_box = info_box
                                                        .child(
                                                            div()
                                                                .text_xs()
                                                                .text_color(rgb(INK_MUTED()))
                                                                .child(format!(
                                                                    "Mode: {} ({}) · Browser: {:?} · CDP: {:?}",
                                                                    wi.operating_mode.as_str(),
                                                                    if wi.headless { "headless" } else { "visible" },
                                                                    wi.browser_state,
                                                                    wi.bridge_state
                                                                )),
                                                        )
                                                        .child(
                                                            div()
                                                                .text_xs()
                                                                .text_color(rgb(INK_SUBTLE()))
                                                                .child(format!(
                                                                    "PID: {} · Windows: {} · Taskbar: {}",
                                                                    wi.browser_pid.map(|p| p.to_string()).unwrap_or_else(|| "none".into()),
                                                                    wi.window_count,
                                                                    wi.taskbar_entry
                                                                )),
                                                        );
                                                }
                                                card.child(info_box)
                                            })
                                    })),
                            ),
                    )
                    // SHARED CONTEXT (flex-1 + independent bounded scroll list)
                    .child(
                        div()
                            .flex_1()
                            .min_h(px(130.0))
                            .flex()
                            .flex_col()
                            .gap_1p5()
                            .overflow_hidden()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .flex_shrink_0()
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap_1p5()
                                            .child(section_label("SHARED CONTEXT"))
                                            .when(!self.shared_files.is_empty(), |hdr| {
                                                hdr.child(div().text_xs().text_color(rgb(INK_MUTED())).child(format!("{}", self.shared_files.len())))
                                            }),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap_1p5()
                                            .child(
                                                div()
                                                    .id("sc-sort-toggle")
                                                    .cursor_pointer()
                                                    .px_1p5()
                                                    .py_0p5()
                                                    .rounded_md()
                                                    .bg(rgb(BG_SUBTLE()))
                                                    .hover(|s| s.bg(rgb(BG_HOVER())))
                                                    .text_xs()
                                                    .text_color(rgb(INK_MUTED()))
                                                    .child(if sort_desc { "Newest" } else { "Oldest" })
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.shared_context_sort_desc = !this.shared_context_sort_desc;
                                                        cx.notify();
                                                    })),
                                            )
                                            .child(
                                                div()
                                                    .id("btn-add-context")
                                                    .tooltip(simple_tooltip("Add files to room Shared Context"))
                                                    .cursor_pointer()
                                                    .flex()
                                                    .items_center()
                                                    .justify_center()
                                                    .size(px(20.0))
                                                    .rounded_md()
                                                    .hover(|s| s.bg(rgb(BG_HOVER())).text_color(rgb(INK_PRIMARY())))
                                                    .text_sm()
                                                    .font_weight(FontWeight::MEDIUM)
                                                    .text_color(rgb(INK_MUTED()))
                                                    .child("+")
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.add_direct_shared_context_files(cx);
                                                    })),
                                            ),
                                    ),
                            )
                            // Compact Search + Category Pills
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap_1p5()
                                    .flex_shrink_0()
                                    .child(
                                        div()
                                            .id("input-shared-ctx-search")
                                            .cursor_text()
                                            .px_2p5()
                                            .py_1()
                                            .rounded_lg()
                                            .bg(rgb(BG_CANVAS()))
                                            .border_1()
                                            .border_color(if sc_focused { rgb(ACCENT_PRIMARY()) } else { rgb(BORDER_SUBTLE()) })
                                            .text_xs()
                                            .text_color(if sc_q.is_empty() { rgb(INK_SUBTLE()) } else { rgb(INK_PRIMARY()) })
                                            .truncate()
                                            .child(if sc_q.is_empty() {
                                                "Filter shared files...".into()
                                            } else if sc_focused {
                                                format!("{}|", sc_q)
                                            } else {
                                                sc_q
                                            })
                                            .on_click(cx.listener(|this, _, window, cx| {
                                                this.active_input_field = ActiveInputField::SharedContextSearch;
                                                window.focus(&this.focus_handle);
                                                cx.notify();
                                            })),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .flex_wrap()
                                            .items_center()
                                            .gap_1()
                                            .children(["ALL", "IMAGE", "PDF", "DOC", "CODE"].iter().enumerate().map(|(fi, &f_key)| {
                                                let active = sc_filter == f_key;
                                                let lbl = match f_key {
                                                    "ALL" => "All",
                                                    "IMAGE" => "Images",
                                                    "PDF" => "PDF",
                                                    "DOC" => "Docs",
                                                    "CODE" => "Code",
                                                    _ => f_key,
                                                };
                                                div()
                                                    .id(("sc-filter", fi))
                                                    .cursor_pointer()
                                                    .px_1p5()
                                                    .py_0p5()
                                                    .rounded_md()
                                                    .bg(if active { rgb(ACCENT_PRIMARY()) } else { rgb(BG_SUBTLE()) })
                                                    .hover(|s| s.bg(rgb(if active { ACCENT_PRIMARY_HOVER() } else { BG_HOVER() })))
                                                    .text_xs()
                                                    .font_weight(if active { FontWeight::SEMIBOLD } else { FontWeight::NORMAL })
                                                    .text_color(if active { rgb(0xffffff) } else { rgb(INK_SECONDARY()) })
                                                    .child(lbl)
                                                    .on_click(cx.listener(move |this, _, _, cx| {
                                                        this.shared_context_filter = f_key.to_string();
                                                        cx.notify();
                                                    }))
                                            })),
                                    ),
                            )
                            // Independent Bounded File Scroll Container
                            .child(
                                div()
                                    .id("shared-context-scroll")
                                    .flex_1()
                                    .min_h(px(0.0))
                                    .overflow_y_scroll()
                                    .flex()
                                    .flex_col()
                                    .gap_1()
                                    .when(filtered_files.is_empty(), |files_box| {
                                        files_box.child(
                                            div()
                                                .flex()
                                                .flex_col()
                                                .items_center()
                                                .justify_center()
                                                .py_4()
                                                .px_2()
                                                .gap_1()
                                                .rounded(px(8.0))
                                                .bg(rgb(BG_CANVAS()))
                                                .border_1()
                                                .border_dashed()
                                                .border_color(rgb(BORDER_SUBTLE()))
                                                .child(div().text_xs().font_weight(FontWeight::MEDIUM).text_color(rgb(INK_SECONDARY())).child(if self.shared_files.is_empty() {
                                                    "No shared files yet"
                                                } else {
                                                    "No matching files"
                                                }))
                                                .child(div().text_xs().text_color(rgb(INK_SUBTLE())).text_center().child(if self.shared_files.is_empty() { "Use + to share a file with the room." } else { "Try another filename or file type." })),
                                        )
                                    })
                                    .children(filtered_files.into_iter().enumerate().map(|(f_idx, file)| {
                                        let is_pinned = file.is_pinned;
                                        let icon = file.icon.clone();
                                        let fname = file.filename.clone();
                                        let file_ext = std::path::Path::new(&fname)
                                            .extension()
                                            .and_then(|e| e.to_str())
                                            .map(|e| e.to_ascii_uppercase())
                                            .unwrap_or_else(|| file.file_type.clone());
                                        let mut meta_parts: Vec<String> = Vec::new();
                                        if !file_ext.trim().is_empty() {
                                            meta_parts.push(file_ext);
                                        }
                                        let sender_tr = file.sender_name.trim();
                                        let size_tr = file.size_or_info.trim();
                                        if !size_tr.is_empty() {
                                            meta_parts.push(size_tr.to_string());
                                        }
                                        if !sender_tr.is_empty() && !size_tr.contains(sender_tr) {
                                            meta_parts.push(sender_tr.to_string());
                                        }
                                        let subtitle = meta_parts.join(" · ");
                                        let thumb_path = crate::attachments::resolve_existing_local_path(&file.local_path);
                                        let has_img_thumb = file.file_type == "IMAGE" && thumb_path.exists();
                                        let file_open = file.clone();
                                        let file_preview = file.clone();
                                        let file_dl = file.clone();
                                        let id_pin = file.id.clone();
                                        let id_rm = file.id.clone();
                                        let tooltip_name = format!("{} (click to preview)", fname);
                                        let f_grp: SharedString = format!("sc-row-{}", f_idx).into();

                                        div()
                                            .id(("shared-file", f_idx))
                                            .tooltip(simple_tooltip(tooltip_name))
                                            .group(f_grp.clone())
                                            .flex()
                                            .items_center()
                                            .justify_between()
                                            .gap_1p5()
                                            .px_2()
                                            .py_1p5()
                                            .rounded(px(6.0))
                                            .bg(rgb(BG_SIDEBAR_RIGHT()))
                                            .border_b_1()
                                            .border_color(if is_pinned { rgb(STATUS_WARN_BORDER()) } else { rgb(BORDER_HAIRLINE()) })
                                            .hover(|s| s.bg(rgb(BG_ROW_HOVER())))
                                            .cursor_pointer()
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.open_file_viewer_shared(&file_open, cx);
                                            }))
                                            .child(
                                                div()
                                                    .flex()
                                                    .items_center()
                                                    .gap_2()
                                                    .flex_1()
                                                    .min_w(px(0.0))
                                                    .overflow_hidden()
                                                    .child(if has_img_thumb {
                                                        gpui::img(thumb_path)
                                                            .size(px(26.0))
                                                            .flex_shrink_0()
                                                            .rounded_md()
                                                            .into_any_element()
                                                    } else {
                                                        div()
                                                            .flex()
                                                            .items_center()
                                                            .justify_center()
                                                            .size(px(26.0))
                                                            .flex_shrink_0()
                                                            .rounded_md()
                                                            .bg(rgb(BG_SUBTLE()))
                                                            .text_xs()
                                                            .child(icon)
                                                            .into_any_element()
                                                    })
                                                    .child(
                                                        div()
                                                            .flex()
                                                            .flex_col()
                                                            .flex_1()
                                                            .min_w(px(0.0))
                                                            .overflow_hidden()
                                                            .child(
                                                                div()
                                                                    .flex()
                                                                    .items_center()
                                                                    .gap_1()
                                                                    .min_w(px(0.0))
                                                                    .overflow_hidden()
                                                                    .child(
                                                                        div()
                                                                            .flex_1()
                                                                            .min_w(px(0.0))
                                                                            .text_xs()
                                                                            .font_weight(FontWeight::MEDIUM)
                                                                            .text_color(rgb(INK_PRIMARY()))
                                                                            .truncate()
                                                                            .child(fname),
                                                                    )
                                                                    .when(is_pinned, |p_badge| {
                                                                        p_badge.child(compact_badge("Pin", STATUS_WARN_BG(), STATUS_WARN_INK(), None))
                                                                    }),
                                                            )
                                                            .child(
                                                                div()
                                                                    .text_xs()
                                                                    .text_color(rgb(INK_MUTED()))
                                                                    .truncate()
                                                                    .child(subtitle),
                                                            ),
                                                    ),
                                            )
                                            .child(
                                                div()
                                                    .flex()
                                                    .opacity(0.0)
                                                    .group_hover(f_grp, |s| s.opacity(1.0))
                                                    .items_center()
                                                    .gap_0p5()
                                                    .flex_shrink_0()
                                                    .child(
                                                        div()
                                                            .id(("sc-prev-btn", f_idx))
                                                            .tooltip(simple_tooltip("Preview"))
                                                            .cursor_pointer()
                                                            .px_1()
                                                            .py_0p5()
                                                            .rounded_md()
                                                            .hover(|s| s.bg(rgb(BG_SUBTLE())))
                                                            .text_xs()
                                                            .text_color(rgb(INK_MUTED()))
                                                            .child("👁")
                                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                                cx.stop_propagation();
                                                                this.open_file_viewer_shared(&file_preview, cx);
                                                            })),
                                                    )
                                                    .child(
                                                        div()
                                                            .id(("sc-pin-btn", f_idx))
                                                            .tooltip(simple_tooltip(if is_pinned { "Unpin" } else { "Pin" }))
                                                            .cursor_pointer()
                                                            .px_1()
                                                            .py_0p5()
                                                            .rounded_md()
                                                            .hover(|s| s.bg(rgb(BG_SUBTLE())))
                                                            .text_xs()
                                                            .text_color(if is_pinned { rgb(STATUS_WARN_INK()) } else { rgb(INK_MUTED()) })
                                                            .child("★")
                                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                                cx.stop_propagation();
                                                                this.toggle_shared_file_pin(&id_pin, cx);
                                                            })),
                                                    )
                                                    .child(
                                                        div()
                                                            .id(("sc-dl-btn", f_idx))
                                                            .tooltip(simple_tooltip("Save copy"))
                                                            .cursor_pointer()
                                                            .px_1()
                                                            .py_0p5()
                                                            .rounded_md()
                                                            .hover(|s| s.bg(rgb(BG_SUBTLE())))
                                                            .text_xs()
                                                            .text_color(rgb(INK_MUTED()))
                                                            .child("⬇")
                                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                                cx.stop_propagation();
                                                                this.download_shared_file(&file_dl, cx);
                                                            })),
                                                    )
                                                    .child(
                                                        div()
                                                            .id(("sc-rm-btn", f_idx))
                                                            .tooltip(simple_tooltip("Remove from context"))
                                                            .cursor_pointer()
                                                            .px_1()
                                                            .py_0p5()
                                                            .rounded_md()
                                                            .hover(|s| s.bg(rgb(STATUS_DANGER_BG())).text_color(rgb(STATUS_DANGER_INK())))
                                                            .text_xs()
                                                            .text_color(rgb(INK_MUTED()))
                                                            .child("✕")
                                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                                cx.stop_propagation();
                                                                this.remove_shared_file(&id_rm, cx);
                                                            })),
                                                    ),
                                            )
                                    })),
                            ),
                    ),
            ))
            .child(div().id("context-sharing-info").px_3().py_2().text_xs()
                .text_color(rgb(INK_MUTED())).child("ⓘ Shared with selected providers")
                .tooltip(simple_tooltip("Selected messages and attachments are sent to the providers you choose. Other rooms are not automatically included.")))
    }
}
