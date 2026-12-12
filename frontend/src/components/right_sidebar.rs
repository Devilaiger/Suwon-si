use gpui::{prelude::*, *};
use crate::components::composer_editor::simple_tooltip;
use crate::state::GlobalChatApp;
use crate::theme::*;
use crate::types::*;

impl GlobalChatApp {
    pub fn render_right_chrome_slot(
        &mut self,
        is_maximized: bool,
        show_captions: bool,
        compact: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let _ = compact;
        let panel_w = self.right_width;
        div()
            .flex()
            .flex_row()
            .w(px(panel_w))
            .min_w(px(RIGHT_MIN))
            .flex_shrink_0()
            .h(px(HEADER_HEIGHT))
            .bg(rgba(SIDEBAR_RIGHT_GLASS()))
            .border_l_1()
            .border_b_1()
            .border_color(rgba(SIDEBAR_GLASS_RIM()))
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.0))
                    .h(px(HEADER_HEIGHT - TOP_RESIZE_EDGE_PX))
                    .mt(px(TOP_RESIZE_EDGE_PX))
                    .pl_4()
                    .pr_2p5()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_1p5()
                    .child(
                        div()
                            .flex_1()
                            .h_full()
                            .flex()
                            .items_center()
                            .window_control_area(WindowControlArea::Drag)
                            .text_size(px(13.0))
                            .font_weight(FontWeight::SEMIBOLD)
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
                            .size(px(28.0))
                            .flex_shrink_0()
                            .rounded_full()
                            .hover(|s| s.bg(rgba(SIDEBAR_SURFACE_HOVER())).text_color(rgb(INK_PRIMARY())))
                            .child(crate::icons::control_icon("chevron_right").size(px(14.0)).text_color(rgb(INK_MUTED())))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.toggle_right_sidebar(cx);
                            })),
                    )
                    .when(show_captions && !cfg!(target_os = "macos"), |hdr| {
                        hdr.child(div().w(px(1.0)).h(px(14.0)).bg(rgba(SIDEBAR_GLASS_RIM())).mx_0p5())
                            .child(render_windows_caption_controls(is_maximized))
                    }),
            )
    }

    pub fn render_right_sidebar(&mut self, compact: bool, cx: &mut Context<Self>) -> impl IntoElement {
        self.render_right_sidebar_view(compact, false, cx)
    }

    pub fn render_right_sidebar_view(
        &mut self,
        compact: bool,
        is_drawer: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let _ = compact;
        let room_meta = self.active_room_metadata();
        let humans: Vec<_> = self
            .participants
            .iter()
            .filter(|p| p.principal_type == "HUMAN")
            .cloned()
            .collect();
        let mut ais: Vec<(usize, UiParticipant)> = self
            .participants
            .iter()
            .filter(|p| p.principal_type != "HUMAN" && p.principal_type != "SYSTEM")
            .cloned()
            .enumerate()
            .collect();
        ais.sort_by_key(|(orig_idx, p)| {
            (
                room_meta.agent_configs.get(&p.id).map(|c| c.priority).unwrap_or(100),
                *orig_idx,
            )
        });

        let panel_w = self.right_width;
        let cur_rid = self
            .room_ids
            .get(&self.active_room)
            .cloned()
            .unwrap_or_else(|| "room-global-control".into());
        let now_ms = crate::persistence::now_ms();

        // Prepare Shared Context filtered/sorted list
        let sc_q = self.shared_context_search.clone();
        let sc_focused = self.active_input_field == ActiveInputField::SharedContextSearch;
        let sc_filter = self.shared_context_filter.clone();
        let sort_mode = self.shared_context_sort_mode;
        let q_low = sc_q.trim().to_lowercase();
        let total_shared_bytes: u64 = self.shared_files.iter().map(|f| f.byte_size).sum();
        let excluded_ids = &room_meta.excluded_context_file_ids;
        let active_context_count = self
            .shared_files
            .iter()
            .filter(|f| !excluded_ids.iter().any(|ex| ex == &f.id))
            .count();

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
            b.is_pinned.cmp(&a.is_pinned).then_with(|| match sort_mode {
                SharedContextSort::Newest => b.created_at_ms.cmp(&a.created_at_ms),
                SharedContextSort::Oldest => a.created_at_ms.cmp(&b.created_at_ms),
                SharedContextSort::Name => a.filename.to_lowercase().cmp(&b.filename.to_lowercase()),
                SharedContextSort::FileType => a.file_type.cmp(&b.file_type).then_with(|| a.filename.to_lowercase().cmp(&b.filename.to_lowercase())),
            })
        });

        let ais_for_mgr: Vec<UiParticipant> = ais.iter().map(|(_, p)| p.clone()).collect();
        let local_ctx_max: Option<u32> = self
            .connected_local_models
            .iter()
            .map(|m| m.capabilities.context_length)
            .max();
        let est_ctx_tokens: usize = (self
            .shared_files
            .iter()
            .filter(|f| !excluded_ids.iter().any(|ex| ex == &f.id))
            .map(|f| (f.byte_size.min(48_000) / 4) as usize)
            .sum::<usize>())
            + self.messages.iter().rev().take(8).map(|m| m.text.len() / 4).sum::<usize>();

        div()
            .id(if is_drawer { "right-sidebar-drawer-panel" } else { "right-sidebar-panel" })
            .flex()
            .flex_col()
            .when(is_drawer, |d| d.w_full())
            .when(!is_drawer, |d| d.w(px(panel_w)).min_w(px(RIGHT_MIN)))
            .flex_shrink_0()
            .h_full()
            .overflow_hidden()
            .bg(rgba(SIDEBAR_RIGHT_GLASS()))
            .border_l_1()
            .border_color(rgba(SIDEBAR_GLASS_RIM()))
            .shadow(sidebar_edge_shadow(false))
            .when(is_drawer, |panel| {
                panel.child(
                    div()
                        .h(px(40.0))
                        .px_3p5()
                        .flex_shrink_0()
                        .border_b_1()
                        .border_color(rgba(SIDEBAR_SEPARATOR()))
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .text_size(px(13.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(INK_PRIMARY()))
                                .child("In this room"),
                        )
                        .child(
                            div()
                                .id("btn-close-right-drawer")
                                .tooltip(simple_tooltip("Close room drawer"))
                                .cursor_pointer()
                                .size(px(28.0))
                                .rounded_full()
                                .flex()
                                .items_center()
                                .justify_center()
                                .hover(|s| s.bg(rgba(SIDEBAR_SURFACE_HOVER())).text_color(rgb(INK_PRIMARY())))
                                .child(crate::icons::control_icon("close").size(px(13.0)).text_color(rgb(INK_MUTED())))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.right_overlay_open = false;
                                    cx.notify();
                                })),
                        ),
                )
            })
            .child(self.room_panel_tabs(cx))
            .when(self.room_panel == RoomPanel::Thread, |panel| panel.child(self.render_thread_panel(cx)))
            .when(self.room_panel != RoomPanel::Roster && self.room_panel != RoomPanel::Thread, |panel| panel.child(self.room_activity()))
            .when(self.room_panel == RoomPanel::Roster, |panel| panel.child(
                div()
                    .flex_1()
                    .min_h(px(0.0))
                    .flex()
                    .flex_col()
                    .gap_2p5()
                    .px_3p5()
                    .py_2()
                    .overflow_hidden()
                    // COLLAPSIBLE SECTION 1: PEOPLE & COLLABORATION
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
                                    .child(
                                        div()
                                            .id("hdr-collapse-people")
                                            .cursor_pointer()
                                            .flex()
                                            .items_center()
                                            .gap_1p5()
                                            .child(crate::icons::control_icon(if self.people_collapsed { "chevron_right" } else { "chevron_down" }).size(px(11.0)).text_color(rgb(INK_SUBTLE())))
                                            .child(section_label("PEOPLE"))
                                            .child(div().text_xs().text_color(rgb(INK_SUBTLE())).child(format!("{}", humans.len())))
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.people_collapsed = !this.people_collapsed;
                                                if !this.people_collapsed {
                                                    this.section_anim_gens[3] = this.section_anim_gens[3].wrapping_add(1);
                                                }
                                                this.persist_ui_prefs();
                                                cx.notify();
                                            })),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap_1()
                                            .child(
                                                div()
                                                    .id("btn-people-perms")
                                                    .tooltip(simple_tooltip("Manage member roles & permissions"))
                                                    .cursor_pointer()
                                                    .size(px(24.0))
                                                    .rounded_lg()
                                                    .flex()
                                                    .items_center()
                                                    .justify_center()
                                                    .bg(rgba(SIDEBAR_SURFACE_SOFT()))
                                                    .border_1()
                                                    .border_color(rgba(SIDEBAR_GLASS_RIM()))
                                                    .hover(|s| s.bg(rgba(SIDEBAR_SURFACE_HOVER())).border_color(rgb(BORDER_SUBTLE())))
                                                    .child(crate::icons::control_icon("shield").size(px(11.5)).text_color(rgb(INK_MUTED())))
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.active_modal = ActiveModal::RoomPermissions;
                                                        cx.notify();
                                                    })),
                                            )
                                            .child(
                                                div()
                                                    .id("btn-invite-right")
                                                    .cursor_pointer()
                                                    .flex()
                                                    .items_center()
                                                    .gap_1()
                                                    .h(px(24.0))
                                                    .px_2p5()
                                                    .rounded_full()
                                                    .bg(rgba(SIDEBAR_SURFACE_SOFT()))
                                                    .border_1()
                                                    .border_color(rgba(SIDEBAR_GLASS_RIM()))
                                                    .hover(|s| s.bg(rgba(SIDEBAR_SURFACE_HOVER())).border_color(rgb(BORDER_SUBTLE())))
                                                    .child(crate::icons::control_icon("plus").size(px(11.0)).text_color(rgb(INK_SECONDARY())))
                                                    .child(
                                                        div()
                                                            .text_size(px(11.0))
                                                            .font_weight(FontWeight::MEDIUM)
                                                            .text_color(rgb(INK_PRIMARY()))
                                                            .child("Invite"),
                                                    )
                                                    .on_click(cx.listener(|this, _, window, cx| {
                                                        this.active_modal = ActiveModal::Invite;
                                                        this.invite_step = InviteStep::HumanTeammate;
                                                        window.focus(&this.focus_handle);
                                                        cx.notify();
                                                    })),
                                            ),
                                    ),
                            )
                            .when(!self.people_collapsed, |sec| {
                                let p_gen = self.section_anim_gens[3];
                                sec.child(with_section_reveal(
                                    div().flex().flex_col().gap_0p5(),
                                    "sec-reveal-people",
                                    p_gen,
                                    self.reduced_motion,
                                    |list| {
                                        list.children(humans.iter().enumerate().map(|(idx, p)| {
                                            let is_you = crate::persistence::is_self_participant(p) || idx == 0;
                                            let role = self.member_role_for(&p.id, is_you);
                                            let initial = p.display_name.chars().next().unwrap_or('U').to_uppercase().to_string();
                                            let avatar_bg = if is_you { rgb(ACCENT_SOFT_BG()) } else { rgb(BG_SUBTLE()) };
                                            let avatar_fg = if is_you { rgb(ACCENT_INK()) } else { rgb(INK_SECONDARY()) };
                                            let avatar_border = if is_you { rgb(ACCENT_SOFT_BORDER()) } else { rgb(BORDER_DEFAULT()) };
                                            let is_online = is_you || p.is_online;
                                            let pid_menu = p.id.clone();
                                            let row_grp: SharedString = format!("person-grp-{}", idx).into();

                                            div()
                                                .id(("person-row", idx))
                                                .group(row_grp.clone())
                                                .flex()
                                                .items_center()
                                                .justify_between()
                                                .gap_2()
                                                .px_2()
                                                .py_1p5()
                                                .rounded_lg()
                                                .hover(|s| s.bg(rgba(SIDEBAR_SURFACE_HOVER())))
                                                .cursor_pointer()
                                        .child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .gap_2p5()
                                                .flex_1()
                                                .min_w(px(0.0))
                                                .overflow_hidden()
                                                .child(
                                                    div()
                                                        .relative()
                                                        .flex()
                                                        .items_center()
                                                        .justify_center()
                                                        .size(px(28.0))
                                                        .flex_shrink_0()
                                                        .rounded_full()
                                                        .bg(avatar_bg)
                                                        .border_1()
                                                        .border_color(avatar_border)
                                                        .text_xs()
                                                        .font_weight(FontWeight::BOLD)
                                                        .text_color(avatar_fg)
                                                        .child(initial)
                                                        .child(
                                                            div()
                                                                .absolute()
                                                                .right(px(-1.0))
                                                                .bottom(px(-1.0))
                                                                .size(px(8.0))
                                                                .rounded_full()
                                                                .border_1()
                                                                .border_color(rgb(BG_SIDEBAR_RIGHT()))
                                                                .bg(rgb(if is_online { STATUS_READY_DOT } else { INK_SUBTLE() })),
                                                        ),
                                                )
                                                .child(
                                                    div()
                                                        .flex()
                                                        .flex_col()
                                                        .flex_1()
                                                        .min_w(px(0.0))
                                                        .child(
                                                            div()
                                                                .flex()
                                                                .items_center()
                                                                .gap_1()
                                                                .child(
                                                                    div()
                                                                        .text_xs()
                                                                        .font_weight(FontWeight::SEMIBOLD)
                                                                        .text_color(rgb(INK_PRIMARY()))
                                                                        .truncate()
                                                                        .child(p.display_name.clone()),
                                                                )
                                                                .when(is_you, |r| {
                                                                    r.child(div().text_size(px(10.0)).text_color(rgb(INK_SUBTLE())).child("(You)"))
                                                                }),
                                                        )
                                                        .child(
                                                            div()
                                                                .text_size(px(11.0))
                                                                .text_color(rgb(INK_MUTED()))
                                                                .truncate()
                                                                .child(p.role_title.clone()),
                                                        ),
                                                ),
                                        )
                                        .child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .gap_1()
                                                .flex_shrink_0()
                                                .child(compact_badge(
                                                    role.label(),
                                                    if role == MemberRole::Owner { ACCENT_SOFT_BG() } else { BG_SUBTLE() },
                                                    if role == MemberRole::Owner { ACCENT_INK() } else { INK_SECONDARY() },
                                                    Some(if role == MemberRole::Owner { ACCENT_SOFT_BORDER() } else { BORDER_HAIRLINE() }),
                                                ))
                                                .child(
                                                    div()
                                                        .id(("btn-person-menu", idx))
                                                        .tooltip(simple_tooltip("Role & member actions"))
                                                        .cursor_pointer()
                                                        .opacity(0.45)
                                                        .group_hover(row_grp, |s| s.opacity(1.0))
                                                        .size(px(22.0))
                                                        .rounded_md()
                                                        .flex()
                                                        .items_center()
                                                        .justify_center()
                                                        .hover(|s| s.bg(rgb(BG_HOVER())))
                                                        .child(crate::icons::control_icon("more").size(px(12.0)).text_color(rgb(INK_MUTED())))
                                                        .on_click(cx.listener(move |this, ev: &ClickEvent, window, cx| {
                                                            cx.stop_propagation();
                                                            let should_open = this.should_reopen_after_click(
                                                                ev,
                                                                this.person_menu_participant_id.as_deref() == Some(pid_menu.as_str()),
                                                                |s| s.person_menu_participant_id.as_deref() == Some(pid_menu.as_str()),
                                                            );
                                                            this.dismiss_all_floating_overlays();
                                                            if should_open {
                                                                this.overlay_anchor = ev.position();
                                                                this.person_menu_participant_id = Some(pid_menu.clone());
                                                            }
                                                            window.focus(&this.focus_handle);
                                                            cx.notify();
                                                        })),
                                                ),
                                        )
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
                                        })
                                    },
                                ))
                            }),
                    )
                    // COLLAPSIBLE SECTION 2: AGENT ROSTER
                    .child(
                        div()
                            .pt_2()
                            .border_t_1()
                            .border_color(rgba(SIDEBAR_SEPARATOR()))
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
                                            .id("hdr-collapse-roster")
                                            .cursor_pointer()
                                            .flex()
                                            .items_center()
                                            .gap_1p5()
                                            .child(crate::icons::control_icon(if self.roster_collapsed { "chevron_right" } else { "chevron_down" }).size(px(11.0)).text_color(rgb(INK_SUBTLE())))
                                            .child(section_label("AGENT ROSTER"))
                                            .child(div().text_xs().text_color(rgb(INK_SUBTLE())).child(format!("{}", ais.len())))
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.roster_collapsed = !this.roster_collapsed;
                                                if !this.roster_collapsed {
                                                    this.section_anim_gens[4] = this.section_anim_gens[4].wrapping_add(1);
                                                }
                                                this.persist_ui_prefs();
                                                cx.notify();
                                            })),
                                    ),
                            )
                            .when(!self.roster_collapsed, |sec| {
                                let roster_max_h = if self.shared_context_collapsed { 380.0 } else { 228.0 };
                                let r_gen = self.section_anim_gens[4];
                                sec.child(with_section_reveal(
                                    div()
                                        .id("ai-teammates-scroll")
                                        .max_h(px(roster_max_h))
                                        .overflow_y_scroll()
                                        .flex()
                                        .flex_col()
                                        .gap_1p5(),
                                    "sec-reveal-roster",
                                    r_gen,
                                    self.reduced_motion,
                                    |roster_el| {
                                        roster_el
                                        .when(ais.is_empty(), |box_el| {
                                            box_el.child(
                                                div()
                                                    .p_2p5()
                                                    .rounded(px(8.0))
                                                    .bg(rgba(SIDEBAR_SURFACE_SOFT()))
                                                    .border_1()
                                                    .border_dashed()
                                                    .border_color(rgba(SIDEBAR_GLASS_RIM()))
                                                    .flex()
                                                    .items_center()
                                                    .justify_between()
                                                    .child(div().text_xs().text_color(rgb(INK_SUBTLE())).child("No AI teammates yet."))
                                                    .child(
                                                        div()
                                                            .id("btn-empty-add-ai")
                                                            .cursor_pointer()
                                                            .px_2()
                                                            .py_0p5()
                                                            .rounded_full()
                                                            .bg(rgb(ACCENT_SOFT_BG()))
                                                            .text_size(px(11.0))
                                                            .font_weight(FontWeight::SEMIBOLD)
                                                            .text_color(rgb(ACCENT_INK()))
                                                            .child("+ Add Agent")
                                                            .on_click(cx.listener(|this, _, window, cx| {
                                                                this.active_modal = ActiveModal::Invite;
                                                                this.invite_step = InviteStep::AiTeammate;
                                                                window.focus(&this.focus_handle);
                                                                cx.notify();
                                                            })),
                                                    ),
                                            )
                                        })
                                        .children(ais.iter().enumerate().map(|(idx, (_, p))| {
                                            let agent_cfg = room_meta.agent_configs.get(&p.id).cloned().unwrap_or_default();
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
                                            let is_streaming_now = self.messages.iter().any(|m| {
                                                m.sender == p.display_name
                                                    && matches!(m.activity_state.as_deref(), Some("Thinking" | "Generating" | "Streaming" | "Uploading"))
                                            });

                                            let (state_text, dot_hex, text_hex, pill_bg, can_retry) = if !agent_cfg.enabled {
                                                ("Paused".to_string(), 0x6b7280, INK_MUTED(), BG_SUBTLE(), false)
                                            } else if let Some(ref lp) = local_prof {
                                                let active_n = self.local_active_slots.get(&lp.id).copied().unwrap_or(0);
                                                let queued_n = self.local_queued_slots.get(&lp.id).copied().unwrap_or(0);
                                                if queued_n > 0 {
                                                    (format!("Queued ({})", queued_n), STATUS_WARN_DOT_COLOR(), STATUS_WARN_INK(), STATUS_WARN_BG(), false)
                                                } else if active_n > 0 || is_streaming_now {
                                                    ("Running".to_string(), STATUS_WARN_DOT_COLOR(), STATUS_WARN_INK(), STATUS_WARN_BG(), false)
                                                } else if lp.status == "Error" {
                                                    ("Error".to_string(), STATUS_DANGER_DOT_COLOR(), STATUS_DANGER_INK(), STATUS_DANGER_BG(), true)
                                                } else if lp.status == "Interrupted" {
                                                    ("Busy".to_string(), STATUS_WARN_DOT_COLOR(), STATUS_WARN_INK(), STATUS_WARN_BG(), false)
                                                } else {
                                                    ("Ready".to_string(), STATUS_READY_DOT_COLOR(), STATUS_READY_INK(), STATUS_READY_BG(), false)
                                                }
                                            } else if is_gpu {
                                                ("Ready".to_string(), STATUS_READY_DOT_COLOR(), STATUS_READY_INK(), STATUS_READY_BG(), false)
                                            } else if prov_opt.is_some() {
                                                if is_streaming_now {
                                                    ("Running".to_string(), STATUS_WARN_DOT_COLOR(), STATUS_WARN_INK(), STATUS_WARN_BG(), false)
                                                } else {
                                                    let (label, needs_reauth) = derive_teammate_display_status(auth_state, browser_state, bridge_state, availability);
                                                    let compact_label = if label == "Restoring browser" { "Restoring" } else { label };
                                                    if auth_state == ProviderAuthState::Authenticated {
                                                        if bridge_state == JsBridgeState::Ready && browser_state == BrowserLifecycleState::Running {
                                                            (compact_label.to_string(), STATUS_READY_DOT_COLOR(), STATUS_READY_INK(), STATUS_READY_BG(), false)
                                                        } else if bridge_state == JsBridgeState::Disconnected || availability == ExecutionAvailability::Reconnecting {
                                                            ("Restoring".to_string(), STATUS_WARN_DOT_COLOR(), STATUS_WARN_INK(), STATUS_WARN_BG(), true)
                                                        } else {
                                                            (compact_label.to_string(), STATUS_READY_DOT_COLOR(), STATUS_READY_INK(), STATUS_READY_BG(), false)
                                                        }
                                                    } else if matches!(
                                                        auth_state,
                                                        ProviderAuthState::Authenticating | ProviderAuthState::VerificationPending | ProviderAuthState::VerifyingSession
                                                    ) {
                                                        ("Restoring".to_string(), STATUS_WARN_DOT_COLOR(), STATUS_WARN_INK(), STATUS_WARN_BG(), false)
                                                    } else if needs_reauth {
                                                        ("Auth Required".to_string(), STATUS_DANGER_DOT_COLOR(), STATUS_DANGER_INK(), STATUS_DANGER_BG(), false)
                                                    } else {
                                                        ("Offline".to_string(), 0x9ca3af, INK_MUTED(), BG_SUBTLE(), true)
                                                    }
                                                }
                                            } else if is_mcp {
                                                ("External".to_string(), ACCENT_PRIMARY(), ACCENT_INK(), ACCENT_SOFT_BG(), false)
                                            } else {
                                                ("Ready".to_string(), STATUS_READY_DOT_COLOR(), STATUS_READY_INK(), STATUS_READY_BG(), false)
                                            };

                                            let (id_bg, id_fg, id_bd, _) = crate::components::messages::agent_identity_palette(&p.display_name, &p.provider_model);
                                            let name_low = p.display_name.to_lowercase();
                                            let (type_tag, icon_text, icon_bg, icon_fg, icon_border) = if let Some(ref lp) = local_prof {
                                                let spec_badge = lp.preset.spec().badge;
                                                let concise = if p.display_name.eq_ignore_ascii_case(spec_badge) { "Local" } else { spec_badge };
                                                let glyph = if name_low.contains("ornith") { "✦" } else { "◇" };
                                                (concise, glyph, id_bg, id_fg, id_bd)
                                            } else if is_mcp {
                                                ("MCP", "⌘", STATUS_INFO_BG(), STATUS_INFO_INK(), STATUS_INFO_BORDER())
                                            } else if is_gpu {
                                                ("GPU", "◇", STATUS_WARN_BG(), STATUS_WARN_INK(), STATUS_WARN_BORDER())
                                            } else if is_atlas {
                                                ("API", "*", id_bg, id_fg, id_bd)
                                            } else if is_orbit {
                                                ("API", "✦", id_bg, id_fg, id_bd)
                                            } else if prov_opt.is_some() {
                                                let glyph = if name_low.contains("grok") { "✕" } else { "○" };
                                                ("Web", glyph, id_bg, id_fg, id_bd)
                                            } else {
                                                ("AI", "⌘", id_bg, id_fg, id_bd)
                                            };

                                            let card_grp: SharedString = format!("ai-card-grp-{}", idx).into();
                                            let details_open = self.expanded_ai_details.contains(&p.id);
                                            let pid_details = p.id.clone();
                                            let pid_menu = p.id.clone();
                                            let pid_at = p.id.clone();
                                            let pid_retry_btn = p.id.clone();
                                            let pid_cfg_link = p.id.clone();
                                            let pid_up_btn = p.id.clone();
                                            let pid_dn_btn = p.id.clone();
                                            let pid_mem_tog = p.id.clone();
                                            let pid_ctx_tog = p.id.clone();
                                            let menu_is_open = self.ai_card_menu_participant_id.as_deref() == Some(p.id.as_str());
                                            let is_targeted = agent_cfg.enabled && (self.everyone_selected || self.selected_recipient_ids.contains(&p.id));
                                            let needs_primary_cta = (prov_opt.is_some() && auth_state != ProviderAuthState::Authenticated) || can_retry;
                                            let is_running_now = state_text == "Running" || state_text.starts_with("Queued");

                                            let secondary_cap = if !agent_cfg.assigned_task.trim().is_empty() {
                                                format!("Task: {}", agent_cfg.assigned_task.trim())
                                            } else if let Some(ref lp) = local_prof {
                                                let ctx_k = lp.capabilities.context_length / 1024;
                                                if ctx_k > 0 {
                                                    format!("{} · {}k{}", lp.model_id, ctx_k, if lp.capabilities.vision { " · Vision" } else { "" })
                                                } else {
                                                    lp.model_id.clone()
                                                }
                                            } else if !p.role_title.trim().is_empty() {
                                                p.role_title.clone()
                                            } else {
                                                p.provider_model.clone()
                                            };

                                            let pill_border = if !agent_cfg.enabled {
                                                BORDER_HAIRLINE()
                                            } else if is_running_now {
                                                STATUS_WARN_BORDER()
                                            } else if dot_hex == STATUS_READY_DOT_COLOR() {
                                                STATUS_READY_BORDER()
                                            } else if dot_hex == STATUS_WARN_DOT_COLOR() {
                                                STATUS_WARN_BORDER()
                                            } else if dot_hex == STATUS_DANGER_DOT_COLOR() {
                                                STATUS_DANGER_BORDER()
                                            } else {
                                                BORDER_HAIRLINE()
                                            };

                                            div()
                                                .id(("ai-row", idx))
                                                .group(card_grp.clone())
                                                .flex()
                                                .flex_col()
                                                .gap_2()
                                                .px_3()
                                                .py_2p5()
                                                .rounded_xl()
                                                .when(!agent_cfg.enabled, |c| c.opacity(0.6))
                                                .bg(if is_targeted { rgb(ACCENT_SOFT_BG()) } else { rgba(SIDEBAR_SURFACE_SOFT()) })
                                                .border_1()
                                                .border_color(if menu_is_open || is_targeted {
                                                    rgb(ACCENT_SOFT_BORDER())
                                                } else if is_running_now {
                                                    rgb(STATUS_INFO_BORDER())
                                                } else {
                                                    rgba(SIDEBAR_GLASS_RIM())
                                                })
                                                .hover(|s| {
                                                    s.border_color(rgb(if is_targeted { ACCENT_PRIMARY() } else { BORDER_SUBTLE() }))
                                                        .bg(if is_targeted { rgb(ACCENT_SOFT_BG()) } else { rgba(SIDEBAR_SURFACE_HOVER()) })
                                                })
                                                // Row 1: Avatar + Name + Source Tag + Default + Status Pill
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
                                                                .gap_2()
                                                                .flex_1()
                                                                .min_w(px(0.0))
                                                                .overflow_hidden()
                                                                .child(
                                                                    div()
                                                                        .relative()
                                                                        .flex()
                                                                        .items_center()
                                                                        .justify_center()
                                                                        .size(px(24.0))
                                                                        .flex_shrink_0()
                                                                        .rounded_lg()
                                                                        .bg(rgb(icon_bg))
                                                                        .border_1()
                                                                        .border_color(rgb(icon_border))
                                                                        .text_size(px(11.5))
                                                                        .font_weight(FontWeight::BOLD)
                                                                        .text_color(rgb(icon_fg))
                                                                        .child(icon_text)
                                                                        .when(is_running_now, |av| {
                                                                            av.child(
                                                                                div()
                                                                                    .absolute()
                                                                                    .right(px(-2.0))
                                                                                    .top(px(-2.0))
                                                                                    .size(px(7.0))
                                                                                    .rounded_full()
                                                                                    .bg(rgb(0x3b82f6))
                                                                                    .border_1()
                                                                                    .border_color(rgb(BG_CARD_SUBTLE())),
                                                                            )
                                                                        }),
                                                                )
                                                                .child(
                                                                    div()
                                                                        .text_size(px(12.5))
                                                                        .font_weight(FontWeight::SEMIBOLD)
                                                                        .text_color(rgb(INK_PRIMARY()))
                                                                        .truncate()
                                                                        .child(p.display_name.clone()),
                                                                )
                                                                .child(
                                                                    div()
                                                                        .px_1p5()
                                                                        .py_0p5()
                                                                        .rounded_md()
                                                                        .bg(rgb(BG_CANVAS()))
                                                                        .border_1()
                                                                        .border_color(rgb(BORDER_HAIRLINE()))
                                                                        .text_size(px(9.5))
                                                                        .font_weight(FontWeight::MEDIUM)
                                                                        .text_color(rgb(INK_MUTED()))
                                                                        .flex_shrink_0()
                                                                        .child(type_tag),
                                                                )
                                                                .when(agent_cfg.is_default, |r| {
                                                                    r.child(
                                                                        div()
                                                                            .px_1p5()
                                                                            .py_0p5()
                                                                            .rounded_md()
                                                                            .bg(rgb(ACCENT_SOFT_BG()))
                                                                            .border_1()
                                                                            .border_color(rgb(ACCENT_SOFT_BORDER()))
                                                                            .text_size(px(9.5))
                                                                            .font_weight(FontWeight::SEMIBOLD)
                                                                            .text_color(rgb(ACCENT_INK()))
                                                                            .flex_shrink_0()
                                                                            .child("Default"),
                                                                    )
                                                                }),
                                                        )
                                                        .child(
                                                            div()
                                                                .flex()
                                                                .items_center()
                                                                .gap_1()
                                                                .h(px(20.0))
                                                                .px_2()
                                                                .rounded_md()
                                                                .bg(rgb(pill_bg))
                                                                .border_1()
                                                                .border_color(rgb(pill_border))
                                                                .flex_shrink_0()
                                                                .child(div().size(px(5.0)).rounded_full().bg(rgb(dot_hex)))
                                                                .child(
                                                                    div()
                                                                        .text_size(px(10.0))
                                                                        .font_weight(FontWeight::SEMIBOLD)
                                                                        .text_color(rgb(text_hex))
                                                                        .whitespace_nowrap()
                                                                        .child(state_text.clone()),
                                                                ),
                                                        ),
                                                )
                                                // Row 2: Model / Task + Clean Actions
                                                .child({
                                                    let mut secondary_row = div()
                                                        .flex()
                                                        .items_center()
                                                        .justify_between()
                                                        .gap_1p5()
                                                        .min_w(px(0.0))
                                                        .child(
                                                            div()
                                                                .flex_1()
                                                                .min_w(px(0.0))
                                                                .text_size(px(11.0))
                                                                .text_color(if !agent_cfg.assigned_task.trim().is_empty() { rgb(ACCENT_INK()) } else { rgb(INK_MUTED()) })
                                                                .truncate()
                                                                .child(secondary_cap),
                                                        );

                                                    let mut actions = div()
                                                        .flex()
                                                        .items_center()
                                                        .gap_1()
                                                        .flex_shrink_0();
                                                    if !needs_primary_cta && !details_open && !menu_is_open && !is_targeted {
                                                        actions = actions.opacity(0.75).group_hover(card_grp.clone(), |s| s.opacity(1.0));
                                                    }

                                                    actions = actions.child(
                                                        div()
                                                            .id(("btn-mention-ai", idx))
                                                            .tooltip(simple_tooltip("Target with @ in composer"))
                                                            .cursor_pointer()
                                                            .flex()
                                                            .items_center()
                                                            .justify_center()
                                                            .size(px(22.0))
                                                            .rounded_md()
                                                            .bg(if is_targeted { rgb(ACCENT_SOFT_BG()) } else { rgb(BG_SUBTLE()) })
                                                            .border_1()
                                                            .border_color(if is_targeted { rgb(ACCENT_SOFT_BORDER()) } else { rgb(BORDER_HAIRLINE()) })
                                                            .hover(|s| s.bg(rgb(BG_HOVER())).border_color(rgb(BORDER_SUBTLE())))
                                                            .text_size(px(11.0))
                                                            .font_weight(FontWeight::SEMIBOLD)
                                                            .text_color(if is_targeted { rgb(ACCENT_INK()) } else { rgb(INK_SECONDARY()) })
                                                            .child("@")
                                                            .on_click(cx.listener(move |this, _, window, cx| {
                                                                this.add_or_select_recipient(&pid_at, false, cx);
                                                                this.active_input_field = ActiveInputField::ChatMessage;
                                                                let fh = this.composer_editor.read(cx).focus_handle.clone();
                                                                window.focus(&fh);
                                                                cx.notify();
                                                            })),
                                                    );

                                                    if can_retry {
                                                        actions = actions.child(
                                                            div()
                                                                .id(("btn-retry-ai", idx))
                                                                .tooltip(simple_tooltip("Retry connection"))
                                                                .cursor_pointer()
                                                                .px_2p5()
                                                                .h(px(22.0))
                                                                .flex()
                                                                .items_center()
                                                                .rounded_full()
                                                                .bg(rgb(STATUS_WARN_BG()))
                                                                .border_1()
                                                                .border_color(rgb(STATUS_WARN_BORDER()))
                                                                .hover(|s| s.opacity(0.9))
                                                                .text_size(px(11.0))
                                                                .font_weight(FontWeight::SEMIBOLD)
                                                                .text_color(rgb(STATUS_WARN_INK()))
                                                                .child("Retry")
                                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                                    this.retry_agent_connection(&pid_retry_btn, cx);
                                                                })),
                                                        );
                                                    } else if let Some(prov) = prov_opt {
                                                        let prov_str = prov.as_str().to_string();
                                                        let prov_url = prov.default_url().to_string();
                                                        let p_disp = p.display_name.clone();
                                                        let p_id_clone = p.id.clone();
                                                        let is_currently_visible = web_info
                                                            .as_ref()
                                                            .map(|s| s.visibility.is_visible())
                                                            .unwrap_or(false);

                                                        let (action_label, action_bg, action_fg, action_border, action_hover_bg) = match auth_state {
                                                            ProviderAuthState::Authenticated => {
                                                                if is_web_on && bridge_state == JsBridgeState::Ready {
                                                                    if is_currently_visible {
                                                                        ("Hide", STATUS_INFO_BG(), STATUS_INFO_INK(), STATUS_INFO_BORDER(), BG_HOVER())
                                                                    } else {
                                                                        ("Inspect", ACCENT_SOFT_BG(), ACCENT_INK(), ACCENT_SOFT_BORDER(), BG_HOVER())
                                                                    }
                                                                } else if is_web_on {
                                                                    ("Restore", STATUS_WARN_BG(), STATUS_WARN_INK(), STATUS_WARN_BORDER(), BG_HOVER())
                                                                } else {
                                                                    ("Inspect", ACCENT_SOFT_BG(), ACCENT_INK(), ACCENT_SOFT_BORDER(), BG_HOVER())
                                                                }
                                                            }
                                                            ProviderAuthState::Authenticating
                                                            | ProviderAuthState::VerificationPending
                                                            | ProviderAuthState::VerifyingSession => {
                                                                ("Verifying", STATUS_WARN_BG(), STATUS_WARN_INK(), STATUS_WARN_BORDER(), BG_HOVER())
                                                            }
                                                            ProviderAuthState::SessionExpired
                                                            | ProviderAuthState::LoginRequired
                                                            | ProviderAuthState::AuthenticationFailed
                                                            | ProviderAuthState::Invalid => {
                                                                ("Reconnect", STATUS_WARN_BG(), STATUS_WARN_INK(), STATUS_WARN_BORDER(), BG_HOVER())
                                                            }
                                                            ProviderAuthState::Disconnected | ProviderAuthState::LoginCancelled => {
                                                                ("Login", BG_SUBTLE(), INK_PRIMARY(), BORDER_SUBTLE(), BG_HOVER())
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
                                                                .px_2p5()
                                                                .h(px(22.0))
                                                                .flex()
                                                                .items_center()
                                                                .rounded_full()
                                                                .bg(rgb(action_bg))
                                                                .border_1()
                                                                .border_color(rgb(action_border))
                                                                .hover(move |s| s.bg(rgb(action_hover_bg)).border_color(rgb(BORDER_DEFAULT())))
                                                                .text_size(px(11.0))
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
                                                                .px_2p5()
                                                                .h(px(22.0))
                                                                .flex()
                                                                .items_center()
                                                                .rounded_full()
                                                                .bg(rgb(BG_SUBTLE()))
                                                                .border_1()
                                                                .border_color(rgb(BORDER_HAIRLINE()))
                                                                .hover(|s| s.bg(rgb(BG_HOVER())).border_color(rgb(BORDER_SUBTLE())).text_color(rgb(INK_PRIMARY())))
                                                                .text_size(px(11.0))
                                                                .font_weight(FontWeight::MEDIUM)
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
                                                                .tooltip(simple_tooltip("Inspect details, instructions & priority"))
                                                                .cursor_pointer()
                                                                .flex()
                                                                .items_center()
                                                                .justify_center()
                                                                .size(px(22.0))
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
                                                                .tooltip(simple_tooltip("Agent menu (Model, Instructions, Priority, Auth, Remove)"))
                                                                .cursor_pointer()
                                                                .flex()
                                                                .items_center()
                                                                .justify_center()
                                                                .size(px(22.0))
                                                                .rounded_md()
                                                                .hover(|s| s.bg(rgb(BG_SUBTLE())).text_color(rgb(INK_PRIMARY())))
                                                                .child(crate::icons::control_icon("more").size(px(13.0)).text_color(rgb(INK_MUTED())))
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
                                                // Progressive Disclosure Expandable Details Drawer
                                                .when(details_open, |card| {
                                                    let mut info_box = div()
                                                        .flex()
                                                        .flex_col()
                                                        .gap_1p5()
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
                                                    if !agent_cfg.custom_instructions.trim().is_empty() {
                                                        info_box = info_box.child(
                                                            div()
                                                                .text_size(px(11.0))
                                                                .text_color(rgb(INK_MUTED()))
                                                                .truncate()
                                                                .child(format!("Prompt: {}", agent_cfg.custom_instructions.trim())),
                                                        );
                                                    }
                                                    if let Some(ref lp) = local_prof {
                                                        info_box = info_box
                                                            .child(
                                                                div()
                                                                    .text_size(px(11.0))
                                                                    .text_color(rgb(INK_MUTED()))
                                                                    .truncate()
                                                                    .child(format!("Endpoint: {}", lp.endpoint_url)),
                                                            )
                                                            .child(
                                                                div()
                                                                    .text_size(px(11.0))
                                                                    .text_color(rgb(INK_MUTED()))
                                                                    .child(format!(
                                                                        "Context: {} · Vision: {}",
                                                                        lp.capabilities.context_length,
                                                                        if lp.capabilities.vision { "Yes" } else { "Text only" }
                                                                    )),
                                                            );
                                                    } else if let Some(ref wi) = web_info {
                                                        info_box = info_box
                                                            .child(
                                                                div()
                                                                    .text_size(px(11.0))
                                                                    .text_color(rgb(INK_MUTED()))
                                                                    .child(format!(
                                                                        "{} ({}) · Browser: {:?} · CDP: {:?}",
                                                                        wi.operating_mode.as_str(),
                                                                        if wi.headless { "headless" } else { "visible" },
                                                                        wi.browser_state,
                                                                        wi.bridge_state
                                                                    )),
                                                            );
                                                    }
                                                    // Quick inline control row (Mem, Ctx, Priority, Edit Config)
                                                    info_box = info_box.child(
                                                        div()
                                                            .flex()
                                                            .flex_wrap()
                                                            .items_center()
                                                            .gap_1()
                                                            .pt_0p5()
                                                            .child(
                                                                div()
                                                                    .id(("ai-det-mem", idx))
                                                                    .cursor_pointer()
                                                                    .px_1p5()
                                                                    .py_0p5()
                                                                    .rounded_md()
                                                                    .bg(if agent_cfg.memory_enabled { rgb(ACCENT_SOFT_BG()) } else { rgb(BG_SUBTLE()) })
                                                                    .text_size(px(10.0))
                                                                    .text_color(if agent_cfg.memory_enabled { rgb(ACCENT_INK()) } else { rgb(INK_MUTED()) })
                                                                    .child(if agent_cfg.memory_enabled { "Mem: On" } else { "Mem: Off" })
                                                                    .on_click(cx.listener(move |this, _, _, cx| {
                                                                        this.toggle_agent_memory(&pid_mem_tog, cx);
                                                                    })),
                                                            )
                                                            .child(
                                                                div()
                                                                    .id(("ai-det-ctx", idx))
                                                                    .cursor_pointer()
                                                                    .px_1p5()
                                                                    .py_0p5()
                                                                    .rounded_md()
                                                                    .bg(if agent_cfg.shared_context_access { rgb(ACCENT_SOFT_BG()) } else { rgb(BG_SUBTLE()) })
                                                                    .text_size(px(10.0))
                                                                    .text_color(if agent_cfg.shared_context_access { rgb(ACCENT_INK()) } else { rgb(INK_MUTED()) })
                                                                    .child(if agent_cfg.shared_context_access { "Ctx: On" } else { "Ctx: Off" })
                                                                    .on_click(cx.listener(move |this, _, _, cx| {
                                                                        this.toggle_agent_context_access(&pid_ctx_tog, cx);
                                                                    })),
                                                            )
                                                            .child(
                                                                div()
                                                                    .id(("ai-det-up", idx))
                                                                    .tooltip(simple_tooltip("Increase execution priority"))
                                                                    .cursor_pointer()
                                                                    .px_1p5()
                                                                    .py_0p5()
                                                                    .rounded_md()
                                                                    .bg(rgb(BG_SUBTLE()))
                                                                    .text_size(px(10.0))
                                                                    .text_color(rgb(INK_SECONDARY()))
                                                                    .child("↑")
                                                                    .on_click(cx.listener(move |this, _, _, cx| {
                                                                        this.move_agent_priority(&pid_up_btn, true, cx);
                                                                    })),
                                                            )
                                                            .child(
                                                                div()
                                                                    .id(("ai-det-dn", idx))
                                                                    .tooltip(simple_tooltip("Decrease execution priority"))
                                                                    .cursor_pointer()
                                                                    .px_1p5()
                                                                    .py_0p5()
                                                                    .rounded_md()
                                                                    .bg(rgb(BG_SUBTLE()))
                                                                    .text_size(px(10.0))
                                                                    .text_color(rgb(INK_SECONDARY()))
                                                                    .child("↓")
                                                                    .on_click(cx.listener(move |this, _, _, cx| {
                                                                        this.move_agent_priority(&pid_dn_btn, false, cx);
                                                                    })),
                                                            )
                                                            .child(
                                                                div()
                                                                    .id(("ai-det-cfg", idx))
                                                                    .cursor_pointer()
                                                                    .px_1p5()
                                                                    .py_0p5()
                                                                    .rounded_md()
                                                                    .bg(rgb(BG_CANVAS()))
                                                                    .border_1()
                                                                    .border_color(rgb(BORDER_HAIRLINE()))
                                                                    .text_size(px(10.0))
                                                                    .text_color(rgb(INK_PRIMARY()))
                                                                    .child("Configure...")
                                                                    .on_click(cx.listener(move |this, _, _, cx| {
                                                                        this.open_agent_config_modal(&pid_cfg_link, cx);
                                                                    })),
                                                            ),
                                                    );
                                                    card.child(info_box)
                                                })
                                        }))
                                    },
                                ))
                            }),
                    )
                    // COLLAPSIBLE SECTION 3: SHARED CONTEXT + DRAG & DROP + CONTEXT MANAGER
                    .child(
                        div()
                            .id("shared-context-drop-zone")
                            .drag_over::<ExternalPaths>(|s, _, _, _| s.bg(rgb(ACCENT_SOFT_BG())).border_color(rgb(ACCENT_PRIMARY())))
                            .on_drop(cx.listener(|this, paths: &ExternalPaths, _, cx| {
                                this.ingest_shared_context_paths(paths.paths().to_vec(), cx);
                            }))
                            .when(!self.shared_context_collapsed, |el| el.flex_1().min_h(px(130.0)))
                            .pt_2()
                            .border_t_1()
                            .border_color(rgba(SIDEBAR_SEPARATOR()))
                            .flex()
                            .flex_col()
                            .gap_1p5()
                            .overflow_hidden()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .gap_1p5()
                                    .flex_shrink_0()
                                    .child(
                                        div()
                                            .id("hdr-collapse-sc")
                                            .cursor_pointer()
                                            .flex_1()
                                            .min_w(px(0.0))
                                            .overflow_hidden()
                                            .flex()
                                            .items_center()
                                            .gap_1p5()
                                            .child(
                                                crate::icons::control_icon(if self.shared_context_collapsed { "chevron_right" } else { "chevron_down" })
                                                    .size(px(11.0))
                                                    .flex_shrink_0()
                                                    .text_color(rgb(INK_SUBTLE())),
                                            )
                                            .child(div().flex_shrink_0().child(section_label("SHARED CONTEXT")))
                                            .when(!self.shared_files.is_empty(), |hdr| {
                                                hdr.child(
                                                    div()
                                                        .flex_1()
                                                        .min_w(px(0.0))
                                                        .text_xs()
                                                        .text_color(rgb(INK_SUBTLE()))
                                                        .truncate()
                                                        .child(format!(
                                                            "{} · {}",
                                                            self.shared_files.len(),
                                                            crate::attachments::format_bytes(total_shared_bytes)
                                                        )),
                                                )
                                            })
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.shared_context_collapsed = !this.shared_context_collapsed;
                                                if !this.shared_context_collapsed {
                                                    this.section_anim_gens[5] = this.section_anim_gens[5].wrapping_add(1);
                                                }
                                                this.persist_ui_prefs();
                                                cx.notify();
                                            })),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap_1()
                                            .flex_shrink_0()
                                            .child(
                                                div()
                                                    .id("btn-context-manager")
                                                    .tooltip(simple_tooltip("Context Manager: control shared memory, active files & per-agent access"))
                                                    .cursor_pointer()
                                                    .size(px(22.0))
                                                    .rounded_full()
                                                    .flex()
                                                    .items_center()
                                                    .justify_center()
                                                    .bg(if self.context_manager_open { rgb(ACCENT_SOFT_BG()) } else { rgba(SIDEBAR_SURFACE_SOFT()) })
                                                    .border_1()
                                                    .border_color(if self.context_manager_open { rgb(ACCENT_SOFT_BORDER()) } else { rgba(SIDEBAR_GLASS_RIM()) })
                                                    .hover(|s| s.bg(rgba(SIDEBAR_SURFACE_HOVER())))
                                                    .child(crate::icons::control_icon("settings").size(px(11.0)).text_color(if self.context_manager_open { rgb(ACCENT_INK()) } else { rgb(INK_MUTED()) }))
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.shared_context_collapsed = false;
                                                        this.context_manager_open = !this.context_manager_open;
                                                        if this.context_manager_open {
                                                            this.section_anim_gens[6] = this.section_anim_gens[6].wrapping_add(1);
                                                        }
                                                        cx.notify();
                                                    })),
                                            )
                                            .child(
                                                div()
                                                    .id("sc-sort-menu-btn")
                                                    .tooltip(simple_tooltip("Sort Shared Context"))
                                                    .cursor_pointer()
                                                    .h(px(22.0))
                                                    .px_2()
                                                    .flex()
                                                    .items_center()
                                                    .justify_center()
                                                    .whitespace_nowrap()
                                                    .rounded_full()
                                                    .bg(rgba(SIDEBAR_SURFACE_SOFT()))
                                                    .border_1()
                                                    .border_color(rgba(SIDEBAR_GLASS_RIM()))
                                                    .hover(|s| s.bg(rgba(SIDEBAR_SURFACE_HOVER())))
                                                    .text_size(px(11.0))
                                                    .text_color(rgb(INK_MUTED()))
                                                    .child(format!("{} ▾", sort_mode.label()))
                                                    .on_click(cx.listener(|this, ev: &ClickEvent, window, cx| {
                                                        let should_open = this.should_reopen_after_click(ev, this.sc_sort_menu_open, |s| s.sc_sort_menu_open);
                                                        this.dismiss_all_floating_overlays();
                                                        if should_open {
                                                            this.overlay_anchor = ev.position();
                                                            this.sc_sort_menu_open = true;
                                                        }
                                                        window.focus(&this.focus_handle);
                                                        cx.notify();
                                                    })),
                                            )
                                            .child(
                                                div()
                                                    .id("btn-add-context")
                                                    .tooltip(simple_tooltip("Upload files or folders to Shared Context"))
                                                    .cursor_pointer()
                                                    .flex()
                                                    .items_center()
                                                    .justify_center()
                                                    .size(px(22.0))
                                                    .rounded_full()
                                                    .bg(rgba(SIDEBAR_SURFACE_SOFT()))
                                                    .border_1()
                                                    .border_color(rgba(SIDEBAR_GLASS_RIM()))
                                                    .hover(|s| s.bg(rgba(SIDEBAR_SURFACE_HOVER())).text_color(rgb(INK_PRIMARY())))
                                                    .child(crate::icons::control_icon("plus").size(px(12.0)).text_color(rgb(INK_SECONDARY())))
                                                    .on_click(cx.listener(|this, ev: &ClickEvent, window, cx| {
                                                        let should_open = this.should_reopen_after_click(ev, this.sc_upload_menu_open, |s| s.sc_upload_menu_open);
                                                        this.dismiss_all_floating_overlays();
                                                        if should_open {
                                                            this.overlay_anchor = ev.position();
                                                            this.sc_upload_menu_open = true;
                                                        }
                                                        window.focus(&this.focus_handle);
                                                        cx.notify();
                                                    })),
                                            ),
                                    ),
                            )
                            // Expandable Context Manager Panel (Section 7 - hidden until toggled)
                            .when(self.context_manager_open && !self.shared_context_collapsed, |sc| {
                                let mem_on = room_meta.shared_memory_enabled;
                                let cm_gen = self.section_anim_gens[6];
                                sc.child(with_section_reveal(
                                    div()
                                        .id("context-manager-panel")
                                        .p_2p5()
                                        .rounded_xl()
                                        .bg(rgba(SIDEBAR_SURFACE_SOFT()))
                                        .border_1()
                                        .border_color(rgb(ACCENT_SOFT_BORDER()))
                                        .flex()
                                        .flex_col()
                                        .gap_2()
                                        .flex_shrink_0(),
                                    "sec-reveal-ctx-mgr",
                                    cm_gen,
                                    self.reduced_motion,
                                    |cm_box| {
                                        cm_box
                                        .child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .justify_between()
                                                .child(div().text_xs().font_weight(FontWeight::BOLD).text_color(rgb(INK_PRIMARY())).child("Context Manager"))
                                                .child(
                                                    div()
                                                        .id("btn-cm-shared-mem")
                                                        .cursor_pointer()
                                                        .px_2()
                                                        .py_0p5()
                                                        .rounded_full()
                                                        .bg(if mem_on { rgb(STATUS_READY_BG()) } else { rgb(BG_SUBTLE()) })
                                                        .text_size(px(10.5))
                                                        .font_weight(FontWeight::SEMIBOLD)
                                                        .text_color(if mem_on { rgb(STATUS_READY_INK()) } else { rgb(INK_MUTED()) })
                                                        .child(if mem_on { "Shared Memory: On" } else { "Shared Memory: Off" })
                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                            this.toggle_room_shared_memory(cx);
                                                        })),
                                                ),
                                        )
                                        .child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .justify_between()
                                                .text_size(px(11.0))
                                                .text_color(rgb(INK_MUTED()))
                                                .child(if let Some(max_t) = local_ctx_max {
                                                    format!("{}/{} files · ~{}k/{}k tokens", active_context_count, self.shared_files.len(), est_ctx_tokens / 1000, max_t / 1024)
                                                } else {
                                                    format!("{}/{} files active in context", active_context_count, self.shared_files.len())
                                                })
                                                .when(!excluded_ids.is_empty(), |r| {
                                                    r.child(
                                                        div()
                                                            .id("btn-cm-include-all")
                                                            .cursor_pointer()
                                                            .text_size(px(10.5))
                                                            .font_weight(FontWeight::MEDIUM)
                                                            .text_color(rgb(ACCENT_INK()))
                                                            .child("Include all")
                                                            .on_click(cx.listener(|this, _, _, cx| {
                                                                let mut m = this.active_room_metadata();
                                                                m.excluded_context_file_ids.clear();
                                                                this.save_active_room_metadata(m);
                                                                this.set_toast("All Shared Context files included");
                                                                cx.notify();
                                                            })),
                                                    )
                                                }),
                                        )
                                        .when(!ais_for_mgr.is_empty(), |box_el| {
                                            box_el.child(
                                                div()
                                                    .flex()
                                                    .flex_wrap()
                                                    .items_center()
                                                    .gap_1()
                                                    .children(ais_for_mgr.iter().enumerate().map(|(ai_i, ai)| {
                                                        let can_read = room_meta
                                                            .agent_configs
                                                            .get(&ai.id)
                                                            .map(|c| c.shared_context_access)
                                                            .unwrap_or(true);
                                                        let pid_acl = ai.id.clone();
                                                        div()
                                                            .id(("cm-agent-chip", ai_i))
                                                            .tooltip(simple_tooltip("Toggle Shared Context access for this agent"))
                                                            .cursor_pointer()
                                                            .px_2()
                                                            .py_0p5()
                                                            .rounded_full()
                                                            .bg(if can_read { rgb(ACCENT_SOFT_BG()) } else { rgb(BG_SUBTLE()) })
                                                            .border_1()
                                                            .border_color(if can_read { rgb(ACCENT_SOFT_BORDER()) } else { rgb(BORDER_HAIRLINE()) })
                                                            .text_size(px(10.5))
                                                            .text_color(if can_read { rgb(ACCENT_INK()) } else { rgb(INK_MUTED()) })
                                                            .child(format!("{} {}", if can_read { "✓" } else { "✕" }, ai.display_name))
                                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                                this.toggle_agent_context_access(&pid_acl, cx);
                                                            }))
                                                    })),
                                            )
                                        })
                                    },
                                ))
                            })
                            .when(!self.shared_context_collapsed, |sc| {
                                let sc_gen = self.section_anim_gens[5];
                                let body = div()
                                    .flex_1()
                                    .min_h(px(0.0))
                                    .flex()
                                    .flex_col()
                                    .gap_1p5()
                                    .overflow_hidden()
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
                                                    .flex()
                                                    .items_center()
                                                    .gap_2()
                                                    .px_2p5()
                                                    .h(px(30.0))
                                                    .rounded_lg()
                                                    .bg(rgba(SIDEBAR_SURFACE_SOFT()))
                                                    .border_1()
                                                    .border_color(if sc_focused { rgb(ACCENT_PRIMARY()) } else { rgba(SIDEBAR_GLASS_RIM()) })
                                                    .hover(|s| s.border_color(if sc_focused { rgb(ACCENT_PRIMARY()) } else { rgb(BORDER_SUBTLE()) }))
                                                    .child(crate::icons::control_icon("search").size(px(12.5)).text_color(if sc_focused { rgb(ACCENT_INK()) } else { rgb(INK_MUTED()) }))
                                                    .child(
                                                        div()
                                                            .flex_1()
                                                            .min_w(px(0.0))
                                                            .overflow_hidden()
                                                            .text_xs()
                                                            .text_color(if sc_q.is_empty() { rgb(INK_SUBTLE()) } else { rgb(INK_PRIMARY()) })
                                                            .truncate()
                                                            .child(if sc_q.is_empty() {
                                                                "Filter shared files...".into()
                                                            } else if sc_focused {
                                                                format!("{}|", sc_q)
                                                            } else {
                                                                sc_q.clone()
                                                            }),
                                                    )
                                                    .when(!sc_q.is_empty(), |box_el| {
                                                        box_el.child(
                                                            div()
                                                                .id("btn-clear-sc-search")
                                                                .cursor_pointer()
                                                                .size(px(16.0))
                                                                .rounded_full()
                                                                .flex()
                                                                .items_center()
                                                                .justify_center()
                                                                .hover(|s| s.bg(rgb(BG_SUBTLE())))
                                                                .child(crate::icons::control_icon("close").size(px(10.0)).text_color(rgb(INK_MUTED())))
                                                                .on_click(cx.listener(|this, _, _, cx| {
                                                                    cx.stop_propagation();
                                                                    this.shared_context_search.clear();
                                                                    cx.notify();
                                                                })),
                                                        )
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
                                                            .h(px(22.0))
                                                            .px_2p5()
                                                            .flex()
                                                            .items_center()
                                                            .rounded_full()
                                                            .bg(if active { rgb(ACCENT_SOFT_BG()) } else { rgba(SIDEBAR_SURFACE_SOFT()) })
                                                            .border_1()
                                                            .border_color(if active { rgb(ACCENT_SOFT_BORDER()) } else { rgba(SIDEBAR_GLASS_RIM()) })
                                                            .hover(|s| s.bg(if active { rgb(ACCENT_SOFT_BG()) } else { rgba(SIDEBAR_SURFACE_HOVER()) }).border_color(rgb(if active { ACCENT_PRIMARY() } else { BORDER_SUBTLE() })))
                                                            .text_size(px(11.0))
                                                            .font_weight(if active { FontWeight::SEMIBOLD } else { FontWeight::MEDIUM })
                                                            .text_color(if active { rgb(ACCENT_INK()) } else { rgb(INK_SECONDARY()) })
                                                            .child(lbl)
                                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                                this.shared_context_filter = f_key.to_string();
                                                                cx.notify();
                                                            }))
                                                    })),
                                            ),
                                    )
                                    // Batch selection bar (progressive disclosure)
                                    .when(!self.selected_shared_file_ids.is_empty(), |sc_box| {
                                        let sel_n = self.selected_shared_file_ids.len();
                                        sc_box.child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .justify_between()
                                                .px_2()
                                                .py_1()
                                                .rounded_lg()
                                                .bg(rgb(ACCENT_SOFT_BG()))
                                                .border_1()
                                                .border_color(rgb(ACCENT_SOFT_BORDER()))
                                                .flex_shrink_0()
                                                .child(div().text_size(px(11.0)).font_weight(FontWeight::SEMIBOLD).text_color(rgb(ACCENT_INK())).child(format!("{} selected", sel_n)))
                                                .child(
                                                    div()
                                                        .flex()
                                                        .items_center()
                                                        .gap_1()
                                                        .child(
                                                            div()
                                                                .id("sc-batch-inc")
                                                                .cursor_pointer()
                                                                .px_1p5()
                                                                .py_0p5()
                                                                .rounded_md()
                                                                .bg(rgb(BG_CANVAS()))
                                                                .text_size(px(10.5))
                                                                .text_color(rgb(INK_PRIMARY()))
                                                                .child("Include")
                                                                .on_click(cx.listener(|this, _, _, cx| this.batch_context_action("include", cx))),
                                                        )
                                                        .child(
                                                            div()
                                                                .id("sc-batch-exc")
                                                                .cursor_pointer()
                                                                .px_1p5()
                                                                .py_0p5()
                                                                .rounded_md()
                                                                .bg(rgb(BG_CANVAS()))
                                                                .text_size(px(10.5))
                                                                .text_color(rgb(INK_SECONDARY()))
                                                                .child("Exclude")
                                                                .on_click(cx.listener(|this, _, _, cx| this.batch_context_action("exclude", cx))),
                                                        )
                                                        .child(
                                                            div()
                                                                .id("sc-batch-rm")
                                                                .cursor_pointer()
                                                                .px_1p5()
                                                                .py_0p5()
                                                                .rounded_md()
                                                                .bg(rgb(STATUS_DANGER_BG()))
                                                                .text_size(px(10.5))
                                                                .text_color(rgb(STATUS_DANGER_INK()))
                                                                .child("Remove")
                                                                .on_click(cx.listener(|this, _, _, cx| this.batch_context_action("remove", cx))),
                                                        )
                                                        .child(
                                                            div()
                                                                .id("sc-batch-clear")
                                                                .cursor_pointer()
                                                                .px_1()
                                                                .text_size(px(11.0))
                                                                .text_color(rgb(INK_MUTED()))
                                                                .child("✕")
                                                                .on_click(cx.listener(|this, _, _, cx| {
                                                                    this.selected_shared_file_ids.clear();
                                                                    cx.notify();
                                                                })),
                                                        ),
                                                ),
                                        )
                                    })
                                    // Bounded File Scroll Container
                                    .child(
                                        div()
                                            .id("shared-context-scroll")
                                            .flex_1()
                                            .min_h(px(0.0))
                                            .overflow_y_scroll()
                                            .flex()
                                            .flex_col()
                                            .gap_1()
                                            .when(self.context_upload_in_flight, |list| {
                                                list.children((0..2usize).map(|si| {
                                                    div()
                                                        .id(("sc-skeleton", si))
                                                        .flex()
                                                        .items_center()
                                                        .gap_2()
                                                        .px_2()
                                                        .py_1p5()
                                                        .rounded(px(8.0))
                                                        .bg(rgb(BG_CANVAS()))
                                                        .child(div().size(px(28.0)).rounded_md().bg(rgb(BG_SUBTLE())))
                                                        .child(
                                                            div()
                                                                .flex_1()
                                                                .flex()
                                                                .flex_col()
                                                                .gap_1()
                                                                .child(div().h(px(10.0)).w(px(130.0)).rounded_sm().bg(rgb(BG_SUBTLE())))
                                                                .child(div().h(px(8.0)).w(px(80.0)).rounded_sm().bg(rgb(BG_SUBTLE()))),
                                                        )
                                                }))
                                            })
                                            .when(filtered_files.is_empty() && !self.context_upload_in_flight, |files_box| {
                                                files_box.child(
                                                    div()
                                                        .flex()
                                                        .flex_col()
                                                        .items_center()
                                                        .justify_center()
                                                        .py_4()
                                                        .px_2()
                                                        .gap_1p5()
                                                        .rounded(px(8.0))
                                                        .bg(rgb(BG_CANVAS()))
                                                        .border_1()
                                                        .border_dashed()
                                                        .border_color(rgb(BORDER_SUBTLE()))
                                                        .child(div().text_xs().font_weight(FontWeight::MEDIUM).text_color(rgb(INK_SECONDARY())).child(if self.shared_files.is_empty() {
                                                            "Drop files or folders here"
                                                        } else {
                                                            "No matching files"
                                                        }))
                                                        .child(div().text_xs().text_color(rgb(INK_SUBTLE())).text_center().child(if self.shared_files.is_empty() {
                                                            "Or use + to upload files or folders to context."
                                                        } else {
                                                            "Try another filename or category."
                                                        })),
                                                )
                                            })
                                            .children(filtered_files.into_iter().enumerate().map(|(f_idx, file)| {
                                                let is_pinned = file.is_pinned;
                                                let is_excluded = excluded_ids.iter().any(|x| x == &file.id);
                                                let is_scoped = room_meta.file_allowed_agents.get(&file.id).map(|l| !l.is_empty()).unwrap_or(false);
                                                let is_selected = self.selected_shared_file_ids.contains(&file.id);
                                                let has_any_selected = !self.selected_shared_file_ids.is_empty();
                                                let icon = file.icon.clone();
                                                let fname = file.filename.clone();
                                                let file_ext = std::path::Path::new(&fname)
                                                    .extension()
                                                    .and_then(|e| e.to_str())
                                                    .map(|e| e.to_ascii_uppercase())
                                                    .filter(|e| !e.is_empty())
                                                    .unwrap_or_else(|| file.file_type.clone());
                                                let size_txt = if file.byte_size > 0 {
                                                    crate::attachments::format_bytes(file.byte_size)
                                                } else {
                                                    file.size_or_info.trim().to_string()
                                                };
                                                let age_txt = crate::time::compact_relative_age(file.created_at_ms, now_ms);
                                                let mut meta_parts: Vec<String> = Vec::new();
                                                if !file_ext.trim().is_empty() {
                                                    meta_parts.push(file_ext);
                                                }
                                                if !size_txt.is_empty() {
                                                    meta_parts.push(size_txt);
                                                }
                                                if let Some(age) = age_txt {
                                                    meta_parts.push(age);
                                                }
                                                let subtitle = meta_parts.join(" · ");
                                                let thumb_path = crate::attachments::resolve_existing_local_path(&file.local_path);
                                                let local_ok = thumb_path.exists();
                                                let has_img_thumb = file.file_type == "IMAGE" && local_ok;
                                                let file_open = file.clone();
                                                let file_dl = file.clone();
                                                let id_sel = file.id.clone();
                                                let id_pin = file.id.clone();
                                                let id_ctx = file.id.clone();
                                                let id_more = file.id.clone();
                                                let tooltip_name = format!(
                                                    "{} · {} (click to preview)",
                                                    fname,
                                                    if is_excluded { "Excluded from AI context" } else { "Included in AI context" }
                                                );
                                                let f_grp: SharedString = format!("sc-row-{}", f_idx).into();

                                                div()
                                                    .id(("shared-file", f_idx))
                                                    .tooltip(simple_tooltip(tooltip_name))
                                                    .group(f_grp.clone())
                                                    .relative()
                                                    .flex()
                                                    .items_center()
                                                    .gap_2()
                                                    .px_2()
                                                    .py_2()
                                                    .rounded_lg()
                                                    .when(is_excluded, |r| r.opacity(0.62))
                                                    .bg(if is_selected { rgb(ACCENT_SOFT_BG()) } else { rgba(0x00000000) })
                                                    .border_b_1()
                                                    .border_color(if is_pinned { rgb(STATUS_WARN_BORDER()) } else { rgba(SIDEBAR_SEPARATOR()) })
                                                    .hover(|s| s.bg(if is_selected { rgb(ACCENT_SOFT_BG()) } else { rgba(SIDEBAR_SURFACE_HOVER()) }))
                                                    .cursor_pointer()
                                                    .on_click(cx.listener(move |this, _, _, cx| {
                                                        this.open_file_viewer_shared(&file_open, cx);
                                                    }))
                                                    // Subtle multi-select checkbox
                                                    .child(
                                                        div()
                                                            .id(("sc-chk", f_idx))
                                                            .cursor_pointer()
                                                            .opacity(if is_selected || has_any_selected { 1.0 } else { 0.0 })
                                                            .group_hover(f_grp.clone(), |s| s.opacity(1.0))
                                                            .size(px(14.0))
                                                            .rounded(px(4.0))
                                                            .flex()
                                                            .items_center()
                                                            .justify_center()
                                                            .flex_shrink_0()
                                                            .bg(if is_selected { rgb(ACCENT_PRIMARY()) } else { rgb(BG_CANVAS()) })
                                                            .border_1()
                                                            .border_color(if is_selected { rgb(ACCENT_PRIMARY()) } else { rgb(BORDER_SUBTLE()) })
                                                            .when(is_selected, |c| {
                                                                c.child(crate::icons::control_icon("check").size(px(9.0)).text_color(rgb(ACCENT_ON_PRIMARY())))
                                                            })
                                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                                cx.stop_propagation();
                                                                if !this.selected_shared_file_ids.remove(&id_sel) {
                                                                    this.selected_shared_file_ids.insert(id_sel.clone());
                                                                }
                                                                cx.notify();
                                                            })),
                                                    )
                                                    // Thumb / Icon
                                                    .child(if has_img_thumb {
                                                        gpui::img(thumb_path)
                                                            .size(px(30.0))
                                                            .flex_shrink_0()
                                                            .rounded_lg()
                                                            .into_any_element()
                                                    } else {
                                                        div()
                                                            .flex()
                                                            .items_center()
                                                            .justify_center()
                                                            .size(px(30.0))
                                                            .flex_shrink_0()
                                                            .rounded_lg()
                                                            .bg(rgb(BG_SUBTLE()))
                                                            .border_1()
                                                            .border_color(rgb(BORDER_HAIRLINE()))
                                                            .text_xs()
                                                            .child(icon)
                                                            .into_any_element()
                                                    })
                                                    // Two-line file label + clean metadata subtitle (matches PEOPLE layout to avoid 0px collapse)
                                                    .child(
                                                        div()
                                                            .flex()
                                                            .flex_col()
                                                            .gap_0p5()
                                                            .flex_1()
                                                            .min_w(px(0.0))
                                                            .child(
                                                                div()
                                                                    .flex()
                                                                    .items_center()
                                                                    .gap_1()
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
                                                                        p_badge.child(
                                                                            crate::icons::control_icon("pin")
                                                                                .size(px(11.0))
                                                                                .text_color(rgb(STATUS_WARN_INK())),
                                                                        )
                                                                    })
                                                                    .when(is_excluded, |e_badge| {
                                                                        e_badge.child(
                                                                            div()
                                                                                .px_1()
                                                                                .rounded_sm()
                                                                                .bg(rgb(BG_SUBTLE()))
                                                                                .text_size(px(9.5))
                                                                                .text_color(rgb(INK_SUBTLE()))
                                                                                .flex_shrink_0()
                                                                                .child("Off"),
                                                                        )
                                                                    })
                                                                    .when(is_scoped, |s_badge| {
                                                                        s_badge.child(
                                                                            div()
                                                                                .px_1()
                                                                                .rounded_sm()
                                                                                .bg(rgb(ACCENT_SOFT_BG()))
                                                                                .text_size(px(9.5))
                                                                                .text_color(rgb(ACCENT_INK()))
                                                                                .flex_shrink_0()
                                                                                .child("ACL"),
                                                                        )
                                                                    })
                                                                    .when(!local_ok, |m_badge| {
                                                                        m_badge.child(div().size(px(6.0)).rounded_full().bg(rgb(0xf59e0b)).flex_shrink_0())
                                                                    }),
                                                            )
                                                            .child(
                                                                div()
                                                                    .text_size(px(11.0))
                                                                    .text_color(rgb(INK_MUTED()))
                                                                    .truncate()
                                                                    .child(subtitle),
                                                            ),
                                                    )
                                                    // Floating hover action pill
                                                    .child(
                                                        div()
                                                            .absolute()
                                                            .right_1p5()
                                                            .flex()
                                                            .opacity(0.0)
                                                            .group_hover(f_grp, |s| s.opacity(1.0))
                                                            .items_center()
                                                            .gap_0p5()
                                                            .px_1()
                                                            .py_0p5()
                                                            .rounded_lg()
                                                            .bg(rgb(BG_ELEVATED()))
                                                            .border_1()
                                                            .border_color(rgb(BORDER_HAIRLINE()))
                                                            .shadow_sm()
                                                            .child(
                                                                div()
                                                                    .id(("sc-pin-btn", f_idx))
                                                                    .tooltip(simple_tooltip(if is_pinned { "Unpin" } else { "Pin" }))
                                                                    .cursor_pointer()
                                                                    .size(px(20.0))
                                                                    .flex()
                                                                    .items_center()
                                                                    .justify_center()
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
                                                                    .id(("sc-ctx-btn", f_idx))
                                                                    .tooltip(simple_tooltip(if is_excluded { "Include in AI context" } else { "Exclude from AI context" }))
                                                                    .cursor_pointer()
                                                                    .size(px(20.0))
                                                                    .flex()
                                                                    .items_center()
                                                                    .justify_center()
                                                                    .rounded_md()
                                                                    .hover(|s| s.bg(rgb(BG_SUBTLE())))
                                                                    .child(crate::icons::control_icon("eye").size(px(11.0)).text_color(if is_excluded { rgb(INK_SUBTLE()) } else { rgb(ACCENT_INK()) }))
                                                                    .on_click(cx.listener(move |this, _, _, cx| {
                                                                        cx.stop_propagation();
                                                                        this.toggle_shared_file_context_inclusion(&id_ctx, cx);
                                                                    })),
                                                            )
                                                            .child(
                                                                div()
                                                                    .id(("sc-dl-btn", f_idx))
                                                                    .tooltip(simple_tooltip("Save copy"))
                                                                    .cursor_pointer()
                                                                    .size(px(20.0))
                                                                    .flex()
                                                                    .items_center()
                                                                    .justify_center()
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
                                                                    .tooltip(simple_tooltip("Rename, agent access, or remove"))
                                                                    .cursor_pointer()
                                                                    .size(px(20.0))
                                                                    .flex()
                                                                    .items_center()
                                                                    .justify_center()
                                                                    .rounded_md()
                                                                    .hover(|s| s.bg(rgb(BG_SUBTLE())))
                                                                    .child(crate::icons::control_icon("more").size(px(11.0)).text_color(rgb(INK_MUTED())))
                                                                    .on_click(cx.listener(move |this, ev: &ClickEvent, window, cx| {
                                                                        cx.stop_propagation();
                                                                        let should_open = this.should_reopen_after_click(
                                                                            ev,
                                                                            this.shared_file_menu_id.as_deref() == Some(id_more.as_str()),
                                                                            |s| s.shared_file_menu_id.as_deref() == Some(id_more.as_str()),
                                                                        );
                                                                        this.dismiss_all_floating_overlays();
                                                                        if should_open {
                                                                            this.overlay_anchor = ev.position();
                                                                            this.shared_file_menu_id = Some(id_more.clone());
                                                                        }
                                                                        window.focus(&this.focus_handle);
                                                                        cx.notify();
                                                                    })),
                                                            ),
                                                    )
                                            })),
                                    );
                                sc.child(if self.reduced_motion {
                                    body.into_any_element()
                                } else {
                                    body.with_animation(
                                        ("sec-reveal-shared-ctx", sc_gen),
                                        Animation::new(std::time::Duration::from_millis(SECTION_EXPAND_MS))
                                            .with_easing(sidebar_smooth_ease),
                                        |node, d| node.mt(px((1.0 - d) * -4.0)).opacity(0.25 + 0.75 * d),
                                    )
                                    .into_any_element()
                                })
                            }),
                    ),
            ))
            // BOTTOM STATUS STRIP + EXPORT
            .child({
                let total_shared = self.shared_files.len();
                let mem_label = if room_meta.shared_memory_enabled { "Memory On" } else { "Memory Off" };
                let footer_text = if total_shared == 0 {
                    format!("{} · Isolated room scope", mem_label)
                } else {
                    format!("{}/{} active · {} · {}", active_context_count, total_shared, crate::attachments::format_bytes(total_shared_bytes), mem_label)
                };
                div()
                    .id("context-sharing-info")
                    .tooltip(simple_tooltip("Context Manager controls which files and memory are shared with active agents in this room."))
                    .px_3p5()
                    .py_2()
                    .border_t_1()
                    .border_color(rgba(SIDEBAR_SEPARATOR()))
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.0))
                            .text_size(px(11.0))
                            .text_color(rgb(INK_MUTED()))
                            .truncate()
                            .child(footer_text),
                    )
                    .child(
                        div()
                            .id("btn-right-export-md")
                            .tooltip(simple_tooltip("Copy conversation as Markdown"))
                            .cursor_pointer()
                            .flex()
                            .items_center()
                            .gap_1p5()
                            .h(px(24.0))
                            .px_2p5()
                            .rounded_full()
                            .bg(rgba(SIDEBAR_SURFACE_SOFT()))
                            .border_1()
                            .border_color(rgba(SIDEBAR_GLASS_RIM()))
                            .hover(|s| s.bg(rgba(SIDEBAR_SURFACE_HOVER())).border_color(rgb(BORDER_SUBTLE())).text_color(rgb(INK_PRIMARY())))
                            .text_size(px(11.0))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(rgb(INK_SECONDARY()))
                            .child(crate::icons::control_icon("copy").size(px(11.0)).text_color(rgb(INK_MUTED())))
                            .child("Export")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.export_room_markdown(cx);
                            })),
                    )
            })
    }
}
