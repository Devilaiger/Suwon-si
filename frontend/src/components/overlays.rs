use gpui::{prelude::*, *};
use crate::overlay_layout::{compute_point_menu_placement, compute_popup_placement};
use crate::state::GlobalChatApp;
use crate::theme::*;
use crate::types::*;

impl GlobalChatApp {
    /// Renders all dropdowns, context menus, mention autocompletes, reaction palettes,
    /// anchored workspace/participant/AI popovers, and toast banners in a single deferred overlay layer.
    pub fn render_floating_overlays(&mut self, window: &Window, cx: &mut Context<Self>) -> impl IntoElement {
        let chat = self.workspace_mode == WorkspaceMode::ChatRoom;
        let has_room_menu = chat && self.room_context_menu.is_some();
        let has_msg_menu = chat && self.active_msg_menu.is_some();
        let has_react_picker = chat && self.reaction_picker_msg_id.is_some();
        let has_composer_menu = chat && (self.tag_menu_open
            || self.audience_menu_open
            || self.emoji_picker_open
            || self.composer_add_menu_open);
        let has_chrome_popover = self.workspace_menu_open || self.palette_menu_open
            || (chat && (self.header_participants_open
                || self.ai_card_menu_participant_id.is_some()
                || self.room_quick_menu_open
                || self.person_menu_participant_id.is_some()
                || self.sc_sort_menu_open
                || self.sc_upload_menu_open
                || self.shared_file_menu_id.is_some()));
        let has_banner = (chat && self.room_created_banner.is_some()) || self.toast_message.is_some();

        if !has_room_menu && !has_msg_menu && !has_react_picker && !has_composer_menu && !has_chrome_popover && !has_banner {
            return div().id("floating-overlays-empty").into_any_element();
        }

        let vp = window.viewport_size();
        let reduced = self.reduced_motion;
        let composer_fallback = Bounds {
            origin: point(
                if self.left_sidebar_open { px(290.0) } else { px(32.0) },
                (vp.height - px(140.0)).max(px(120.0)),
            ),
            size: Size {
                width: px(320.0),
                height: px(40.0),
            },
        };

        let valid_bounds = |b: Bounds<Pixels>| f32::from(b.size.width) > 2.0 && f32::from(b.size.height) > 2.0;

        let mut overlay_root = div()
            .id("floating-overlay-layer")
            .absolute()
            .inset_0();

        if has_room_menu || has_msg_menu || has_react_picker || has_composer_menu || has_chrome_popover {
            overlay_root = overlay_root.child(
                div()
                    .id("floating-overlay-dismiss-backdrop")
                    .absolute()
                    .inset_0()
                    .on_mouse_down(MouseButton::Left, cx.listener(|this, ev: &MouseDownEvent, _, cx| {
                        this.dismiss_floating_overlays_on_mouse_down(ev.position);
                        this.composer_editor.update(cx, |ed, _| ed.set_mention_popup_open(false));
                        cx.notify();
                    }))
                    .on_mouse_down(MouseButton::Right, cx.listener(|this, _, _, cx| {
                        this.dismiss_all_floating_overlays();
                        this.composer_editor.update(cx, |ed, _| ed.set_mention_popup_open(false));
                        cx.notify();
                    }))
                    .on_scroll_wheel(cx.listener(|this, _, _, cx| {
                        this.dismiss_all_floating_overlays();
                        this.composer_editor.update(cx, |ed, _| ed.set_mention_popup_open(false));
                        cx.notify();
                    })),
            );
        }

        // 1. Room Right-Click Context Menu (Authorized & Applicable Actions)
        if let Some(room_title) = self.room_context_menu.clone().filter(|_| chat) {
            let meta = self.room_metadata.get(&room_title).cloned().unwrap_or_default();
            let is_owner = self.is_room_owner(&room_title);
            let is_default_room = self.room_ids.get(&room_title).map(String::as_str) == Some("room-global-control");
            let placement = if let Some(rb) = self.room_row_bounds.get(&room_title).copied().filter(|b| valid_bounds(*b)) {
                compute_point_menu_placement(point(rb.left() + px(12.0), rb.bottom()), 224.0, 340.0, vp, false, 8.0)
            } else {
                compute_point_menu_placement(self.overlay_anchor, 224.0, 340.0, vp, false, 8.0)
            };

            let r1 = room_title.clone();
            let r2 = room_title.clone();
            let r3 = room_title.clone();
            let r4 = room_title.clone();
            let r5 = room_title.clone();
            let r6 = room_title.clone();
            let r7 = room_title.clone();
            let r8 = room_title.clone();
            let r9 = room_title.clone();
            let r10 = room_title.clone();
            let r11 = room_title.clone();

            overlay_root = overlay_root.child(
                anchored()
                    .position(placement.position)
                    .anchor(placement.anchor)
                    .snap_to_window_with_margin(px(8.0))
                    .child(with_subtle_popup_entrance(
                        div()
                            .id("deferred-room-context-menu")
                            .occlude()
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
                            .w(placement.max_width)
                            .max_h(placement.max_height)
                            .overflow_y_scroll()
                            .on_scroll_wheel(|_, _, cx| cx.stop_propagation())
                            .bg(rgb(BG_CANVAS()))
                            .rounded_xl()
                            .border_1()
                            .border_color(rgb(BORDER_SUBTLE()))
                            .shadow_xl()
                            .p_1p5()
                            .flex()
                            .flex_col()
                            .gap_0p5()
                            .child(div().px_2().py_1().text_xs().font_weight(gpui::FontWeight::BOLD).text_color(rgb(INK_MUTED())).child(format!("#{}", room_title)))
                            .child(menu_row("rcm-open", "Open Room", true, false, cx.listener(move |this, _, _, cx| {
                                this.room_context_menu = None;
                                this.switch_room(&r1, cx);
                            })))
                            .when(room_title == self.active_room, |menu| {
                                menu.child(menu_row("rcm-stop-all", "Stop all agents and tools", self.cmd_tx.is_some(), true,
                                    cx.listener(|this, _, _, cx| {
                                        this.room_context_menu = None;
                                        let sent = this.cmd_tx.as_ref().is_some_and(|tx| {
                                            tx.try_send(BackendCommand::EmergencyStop).is_ok()
                                        });
                                        if sent {
                                            this.cancel_active_ui_generations();
                                            this.set_toast("Stopping agents and tools…");
                                        } else {
                                            this.set_toast("Unable to send the stop request.");
                                        }
                                        cx.notify();
                                    })))
                            })
                            .when(is_owner, |m| {
                                m.child(menu_row("rcm-rename", "Rename Room", true, false, cx.listener(move |this, _, window, cx| {
                                    this.open_edit_room_modal(&r2, true, cx);
                                    window.focus(&this.focus_handle);
                                })))
                                .child(menu_row("rcm-pic", "Change Room Picture", true, false, cx.listener(move |this, _, _, cx| {
                                    this.room_context_menu = None;
                                    this.pick_room_picture_native(Some(r3.clone()), cx);
                                })))
                                .child(menu_row("rcm-desc", "Edit Description", true, false, cx.listener(move |this, _, window, cx| {
                                    this.open_edit_room_modal(&r4, false, cx);
                                    window.focus(&this.focus_handle);
                                })))
                            })
                            .child(div().my_0p5().h(px(1.0)).bg(rgb(crate::theme::BG_SUBTLE())))
                            .when(is_owner, |m| {
                                m.child(menu_row("rcm-parts", "Manage Participants", true, false, cx.listener(move |this, _, window, cx| {
                                    this.open_manage_room_modal(&r5, false, cx);
                                    window.focus(&this.focus_handle);
                                })))
                                .child(menu_row("rcm-ais", "Manage AI Teammates", true, false, cx.listener(move |this, _, window, cx| {
                                    this.open_manage_ai_teammates_modal(&r6, cx);
                                    window.focus(&this.focus_handle);
                                })))
                            })
                            .child(menu_row("rcm-invite", "Invite Members", true, false, cx.listener(move |this, _, window, cx| {
                                this.room_context_menu = None;
                                this.switch_room(&r7, cx);
                                this.active_modal = ActiveModal::Invite;
                                this.invite_step = InviteStep::ChooseType;
                                window.focus(&this.focus_handle);
                                cx.notify();
                            })))
                            .child(div().my_0p5().h(px(1.0)).bg(rgb(crate::theme::BG_SUBTLE())))
                            .child(menu_row("rcm-mute", if meta.is_muted { "Unmute Notifications" } else { "Mute Notifications" }, true, false, cx.listener(move |this, _, _, cx| {
                                this.toggle_room_mute(&r8, cx);
                            })))
                            .child(menu_row("rcm-pin", if meta.is_pinned { "Unpin Room" } else { "Pin Room" }, true, false, cx.listener(move |this, _, _, cx| {
                                this.toggle_room_pin(&r9, cx);
                            })))
                            .when(!is_default_room, |m| {
                                let r_arch = r10.clone();
                                let is_arch = self.archived_rooms.contains(&r_arch);
                                m.child(menu_row("rcm-archive", if is_arch { "Unarchive Space" } else { "Archive Space" }, true, false, cx.listener(move |this, _, _, cx| {
                                    this.toggle_room_archive(&r_arch, cx);
                                })))
                            })
                            .child({
                                let r_lists = room_title.clone();
                                let tag_lists: Vec<ChatListDef> = self
                                    .all_chat_lists()
                                    .into_iter()
                                    .filter(|l| l.id != "archived")
                                    .collect();
                                let assigned = self.room_list_tags.get(&r_lists).cloned().unwrap_or_default();
                                div()
                                    .px_2()
                                    .py_1()
                                    .flex()
                                    .flex_col()
                                    .gap_1()
                                    .child(div().text_size(px(10.0)).font_weight(gpui::FontWeight::BOLD).text_color(rgb(INK_MUTED())).child("LISTS"))
                                    .child(
                                        div()
                                            .flex()
                                            .flex_wrap()
                                            .gap_1()
                                            .children(tag_lists.into_iter().enumerate().map(|(li, lst)| {
                                                let active = (lst.id == "favorites" && meta.is_pinned)
                                                    || assigned.contains(&lst.id);
                                                let r_tag = r_lists.clone();
                                                let lid = lst.id.clone();
                                                div()
                                                    .id(("rcm-list-tag", li))
                                                    .cursor_pointer()
                                                    .flex()
                                                    .items_center()
                                                    .gap_1()
                                                    .px_1p5()
                                                    .py_0p5()
                                                    .rounded_md()
                                                    .border_1()
                                                    .border_color(rgb(if active { ACCENT_SOFT_BORDER() } else { BORDER_HAIRLINE() }))
                                                    .bg(rgb(if active { ACCENT_SOFT_BG() } else { BG_SUBTLE() }))
                                                    .hover(|s| s.bg(rgb(BG_HOVER())))
                                                    .child(div().size(px(7.0)).rounded(px(2.0)).bg(rgb(lst.color_hex)))
                                                    .child(
                                                        div()
                                                            .text_size(px(10.0))
                                                            .font_weight(if active { gpui::FontWeight::SEMIBOLD } else { gpui::FontWeight::MEDIUM })
                                                            .text_color(rgb(if active { ACCENT_INK() } else { INK_SECONDARY() }))
                                                            .child(lst.name),
                                                    )
                                                    .on_click(cx.listener(move |this, _, _, cx| {
                                                        this.toggle_room_list_tag(&r_tag, &lid, cx);
                                                    }))
                                            })),
                                    )
                            })
                            .child(menu_row("rcm-export", "Export Markdown", !self.messages.is_empty(), false, cx.listener(|this, _, _, cx| {
                                this.export_room_markdown(cx);
                            })))
                            .when(!is_default_room, |m| {
                                m.child(div().my_0p5().h(px(1.0)).bg(rgb(BORDER_HAIRLINE())))
                                    .child(menu_row("rcm-leave", "Leave Room", true, true, cx.listener(move |this, _, _, cx| {
                                        this.leave_or_disband_room(&r10, false, cx);
                                    })))
                                    .when(is_owner, |m2| {
                                        m2.child(menu_row("rcm-disband", "Disband Group", true, true, cx.listener(move |this, _, window, cx| {
                                            this.open_disband_room_modal(&r11, cx);
                                            window.focus(&this.focus_handle);
                                        })))
                                    })
                            }),
                        "anim-room-ctx",
                        reduced,
                    )),
            );
        }

        // 2. Message 3-Dot Action Menu
        if let Some(m_idx) = self.active_msg_menu.filter(|_| chat) {
            if let Some(msg) = self.messages.get(m_idx).cloned() {
                let s_rep = msg.sender.clone();
                let t_rep = msg.text.clone();
                let t_copy = msg.text.clone();
                let mid_react = msg.id.clone();
                let mid_thread = msg.id.clone();
                let mid_edit = msg.id.clone();
                let mid_regen = msg.id.clone();
                let is_self_human = crate::components::messages::is_self_chat_sender(&self.participants, &msg);
                let is_in_flight = matches!(
                    msg.activity_state.as_deref(),
                    Some(
                        "Thinking"
                            | "Searching"
                            | "Processing"
                            | "Generating"
                            | "Queued"
                            | "CheckingCapabilities"
                            | "PreparingAttachment"
                            | "Uploading"
                            | "AttachmentAccepted"
                    )
                );
                let can_regenerate = msg.sender_type != "HUMAN"
                    && msg.sender_type != "SYSTEM"
                    && !is_in_flight
                    && msg.retry_meta.is_some();
                let placement = compute_point_menu_placement(self.overlay_anchor, 178.0, 210.0, vp, false, 8.0);

                overlay_root = overlay_root.child(
                    anchored()
                        .position(placement.position)
                        .anchor(placement.anchor)
                        .snap_to_window_with_margin(px(8.0))
                        .child(with_subtle_popup_entrance(
                            div()
                                .id("deferred-msg-context-menu")
                                .occlude()
                                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                                .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
                                .w(placement.max_width)
                                .bg(rgb(BG_CANVAS()))
                                .rounded_xl()
                                .border_1()
                                .border_color(rgb(BORDER_SUBTLE()))
                                .shadow_xl()
                                .p_1p5()
                                .flex()
                                .flex_col()
                                .gap_0p5()
                                .child(menu_row("mctx-reply", "↩ Reply", true, false, cx.listener(move |this, _, window, cx| {
                                    this.replying_to = Some((s_rep.clone(), t_rep.clone()));
                                    this.replying_to_id = this.active_msg_menu.and_then(|i| this.messages.get(i)).map(|m| m.id.clone());
                                    this.active_msg_menu = None;
                                    this.active_input_field = ActiveInputField::ChatMessage;
                                    let fh = this.composer_editor.read(cx).focus_handle.clone();
                                    window.focus(&fh);
                                    cx.notify();
                                })))
                                .child(menu_row("mctx-thread", "💬 Open Thread", true, false, cx.listener(move |this, _, window, cx| {
                                    this.active_msg_menu = None;
                                    this.open_thread_for_message(&mid_thread, cx);
                                    let fh = this.thread_editor.read(cx).focus_handle.clone();
                                    window.focus(&fh);
                                })))
                                .child(menu_row("mctx-copy", "❐ Copy Text", true, false, cx.listener(move |this, _, _, cx| {
                                    cx.write_to_clipboard(gpui::ClipboardItem::new_string(t_copy.clone()));
                                    this.active_msg_menu = None;
                                    this.set_toast("Copied text to clipboard");
                                    cx.notify();
                                })))
                                .when(is_self_human, |m| {
                                    m.child(menu_row("mctx-edit", "✎ Edit Message", true, false, cx.listener(move |this, _, window, cx| {
                                        this.active_msg_menu = None;
                                        this.begin_edit_message(&mid_edit, cx);
                                        let fh = this.composer_editor.read(cx).focus_handle.clone();
                                        window.focus(&fh);
                                    })))
                                })
                                .when(can_regenerate, |m| {
                                    m.child(menu_row("mctx-regen", "↻ Regenerate", true, false, cx.listener(move |this, _, _, cx| {
                                        this.active_msg_menu = None;
                                        this.retry_or_continue_ai_message(&mid_regen, false, false, false, false, cx);
                                    })))
                                })
                                .child(menu_row("mctx-react", "☺ React 👍", true, false, cx.listener(move |this, _, _, cx| {
                                    this.toggle_message_reaction(&mid_react, "👍", cx);
                                }))),
                            "anim-msg-ctx",
                            reduced,
                        )),
                );
            }
        }

        // 3. Message Floating Reaction Palette
        if let Some(mid_picker) = self.reaction_picker_msg_id.clone().filter(|_| chat) {
            let placement = compute_point_menu_placement(self.overlay_anchor, 320.0, 96.0, vp, true, 8.0);
            overlay_root = overlay_root.child(
                anchored()
                    .position(placement.position)
                    .anchor(placement.anchor)
                    .snap_to_window_with_margin(px(8.0))
                    .child(with_subtle_popup_entrance(
                        div()
                            .id("deferred-react-palette")
                            .occlude()
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
                            .max_w(placement.max_width)
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap_1()
                            .p_1p5()
                            .rounded_xl()
                            .bg(rgb(BG_CANVAS()))
                            .border_1()
                            .border_color(rgb(BORDER_SUBTLE()))
                            .shadow_xl()
                            .children(["👍", "❤️", "🔥", "🚀", "😂", "💡", "🎉", "👀", "✅", "❌"].iter().enumerate().map(|(e_idx, &em)| {
                                let mid = mid_picker.clone();
                                div()
                                    .id(("deferred-react-em", e_idx))
                                    .cursor_pointer()
                                    .px_1p5()
                                    .py_0p5()
                                    .rounded_md()
                                    .hover(|s| s.bg(rgb(BG_SUBTLE())))
                                    .text_sm()
                                    .child(em)
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.toggle_message_reaction(&mid, em, cx);
                                    }))
                            })),
                        "anim-react-pal",
                        reduced,
                    )),
            );
        }

        // 4. Composer @Mention Autocomplete (Caret / Trigger-Anchored & Viewport-Aware)
        if chat && self.tag_menu_open {
            let (at_query, at_trig_bounds, caret_bounds, editor_bounds) = {
                let ed = self.composer_editor.read(cx);
                (
                    ed.buf.active_at_query().map(|(_, q)| q.to_lowercase()),
                    ed.at_trigger_window_bounds,
                    ed.caret_window_bounds,
                    ed.last_bounds,
                )
            };
            let query_str = at_query.unwrap_or_default();
            let show_everyone_opt = query_str.is_empty() || "everyone".contains(&query_str) || "all".contains(&query_str);
            let matching_members = self.filtered_mention_members(&query_str);
            let ai_count = self
                .participants
                .iter()
                .filter(|p| p.principal_type != "HUMAN" && p.principal_type != "SYSTEM")
                .count();

            // Priority anchor chain: @ trigger glyph bounds -> live editor caret -> + actions button -> composer capsule -> viewport fallback
            let trigger_bounds = at_trig_bounds
                .filter(|b| valid_bounds(*b))
                .or_else(|| caret_bounds.filter(|b| valid_bounds(*b)))
                .or_else(|| {
                    if self.tag_menu_opened_from_button && valid_bounds(self.add_btn_bounds) {
                        Some(self.add_btn_bounds)
                    } else if valid_bounds(self.composer_box_bounds) {
                        Some(self.composer_box_bounds)
                    } else {
                        editor_bounds.filter(|b| valid_bounds(*b))
                    }
                })
                .unwrap_or(composer_fallback);

            // If trigger is right at composer box top edge, keep Y aligned with composer box top so popup never covers chips/editor
            let effective_top = if valid_bounds(self.composer_box_bounds) {
                trigger_bounds.top().min(self.composer_box_bounds.top())
            } else {
                trigger_bounds.top()
            };
            let effective_bottom = if valid_bounds(self.composer_box_bounds) {
                trigger_bounds.bottom().max(self.composer_box_bounds.bottom())
            } else {
                trigger_bounds.bottom()
            };
            let anchor_box = Bounds::from_corners(
                point(trigger_bounds.left(), effective_top),
                point(trigger_bounds.right(), effective_bottom),
            );
            let placement = compute_popup_placement(anchor_box, 340.0, 290.0, vp, true, 8.0);

            let total_opts = (if show_everyone_opt { 1 } else { 0 }) + matching_members.len();
            let sel_idx = if total_opts > 0 {
                self.tag_menu_selected_idx.min(total_opts - 1)
            } else {
                0
            };

            overlay_root = overlay_root.child(
                anchored()
                    .position(placement.position)
                    .anchor(placement.anchor)
                    .snap_to_window_with_margin(px(8.0))
                    .child(with_subtle_popup_entrance(
                        div()
                            .id("deferred-tag-menu")
                            .occlude()
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
                            .on_scroll_wheel(|_, _, cx| cx.stop_propagation())
                            .w(placement.max_width)
                            .max_h(placement.max_height)
                            .flex()
                            .flex_col()
                            .gap_1()
                            .p_2()
                            .rounded_xl()
                            .bg(rgb(BG_CANVAS()))
                            .border_1()
                            .border_color(rgb(BORDER_SUBTLE()))
                            .shadow_xl()
                            .child(
                                div()
                                    .px_2()
                                    .pb_1()
                                    .border_b_1()
                                    .border_color(rgb(BORDER_HAIRLINE()))
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_weight(gpui::FontWeight::BOLD)
                                            .text_color(rgb(INK_MUTED()))
                                            .child(format!("MENTION IN ROOM ({})", matching_members.len())),
                                    )
                                    .when(!query_str.is_empty(), |hdr| {
                                        hdr.child(div().text_xs().text_color(rgb(ACCENT_INK())).child(format!("@{}", query_str)))
                                    }),
                            )
                            .child(
                                div()
                                    .id("tag-menu-scroll-list")
                                    .track_scroll(&self.tag_menu_scroll_handle)
                                    .flex_1()
                                    .max_h(px(f32::from(placement.max_height) - 42.0))
                                    .overflow_y_scroll()
                                    .flex()
                                    .flex_col()
                                    .gap_0p5()
                                    .when(show_everyone_opt, |menu| {
                                        let is_hi = sel_idx == 0;
                                        menu.child(
                                            div()
                                                .id("deferred-tag-everyone")
                                                .cursor_pointer()
                                                .flex()
                                                .items_center()
                                                .justify_between()
                                                .px_2()
                                                .py_1p5()
                                                .rounded_lg()
                                                .bg(if is_hi { rgb(crate::theme::ACCENT_SOFT_BG()) } else { rgb(BG_CANVAS()) })
                                                .hover(|s| s.bg(rgb(crate::theme::STATUS_READY_BG())))
                                                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                                                .child(
                                                    div()
                                                        .flex()
                                                        .flex_col()
                                                        .child(
                                                            div()
                                                                .text_xs()
                                                                .font_weight(gpui::FontWeight::BOLD)
                                                                .text_color(rgb(STATUS_READY_INK()))
                                                                .child("@everyone"),
                                                        )
                                                        .child(
                                                            div()
                                                                .text_xs()
                                                                .text_color(rgb(INK_MUTED()))
                                                                .child(if ai_count == 0 {
                                                                    "All AI teammates in room (none added yet)".to_string()
                                                                } else {
                                                                    format!("Select all {} AI teammate(s) in room", ai_count)
                                                                }),
                                                        ),
                                                )
                                                .on_click(cx.listener(|this, _, window, cx| {
                                                    this.select_everyone_in_room(cx);
                                                    this.composer_editor.update(cx, |ed, cx| {
                                                        if let Some((at_idx, _)) = ed.buf.active_at_query() {
                                                            let cur = ed.buf.cursor_offset();
                                                            ed.buf.replace_range(at_idx..cur, "", true);
                                                            cx.notify();
                                                        }
                                                    });
                                                    this.input_text = this.composer_editor.read(cx).text();
                                                    let fh = this.composer_editor.read(cx).focus_handle.clone();
                                                    window.focus(&fh);
                                                })),
                                        )
                                    })
                                    .children(matching_members.iter().cloned().enumerate().map(|(idx, p)| {
                                        let pid = p.id.clone();
                                        let is_ai = p.principal_type != "HUMAN";
                                        let opt_idx = if show_everyone_opt { idx + 1 } else { idx };
                                        let is_hi = opt_idx == sel_idx && total_opts > 0;
                                        let is_selected = self.selected_recipient_ids.contains(&pid);
                                        div()
                                            .id(("deferred-tag-member", idx))
                                            .cursor_pointer()
                                            .flex()
                                            .items_center()
                                            .justify_between()
                                            .px_2()
                                            .py_1p5()
                                            .rounded_lg()
                                            .bg(if is_hi {
                                                rgb(BG_ACTIVE_ROW())
                                            } else if is_selected {
                                                rgb(STATUS_READY_BG())
                                            } else {
                                                rgb(BG_CANVAS())
                                            })
                                            .hover(|s| s.bg(rgb(BG_ROW_HOVER())))
                                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                                            .child(
                                                div()
                                                    .flex()
                                                    .items_center()
                                                    .gap_2()
                                                    .child(
                                                        div()
                                                            .text_xs()
                                                            .font_weight(gpui::FontWeight::BOLD)
                                                            .text_color(if is_ai { rgb(STATUS_READY_INK()) } else { rgb(crate::theme::INK_BODY()) })
                                                            .child(if is_ai { "✦" } else { "●" }),
                                                    )
                                                    .child(div().text_xs().font_weight(gpui::FontWeight::SEMIBOLD).text_color(rgb(crate::theme::INK_PRIMARY())).child(p.display_name))
                                                    .child(div().text_xs().text_color(rgb(crate::theme::INK_SUBTLE())).child(p.handle)),
                                            )
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .text_color(if is_ai { rgb(STATUS_READY_INK()) } else { rgb(crate::theme::INK_MUTED()) })
                                                    .child(if is_selected { "✓" } else if is_ai { "AI" } else { "Human" }),
                                            )
                                            .on_click(cx.listener(move |this, _, window, cx| {
                                                this.add_or_select_recipient(&pid, true, cx);
                                                let fh = this.composer_editor.read(cx).focus_handle.clone();
                                                window.focus(&fh);
                                            }))
                                    }))
                                    .when(matching_members.is_empty(), |menu| {
                                        menu.child(
                                            div()
                                                .px_2p5()
                                                .py_2()
                                                .rounded_lg()
                                                .bg(rgb(BG_CARD_SUBTLE()))
                                                .text_xs()
                                                .text_color(rgb(INK_MUTED()))
                                                .child(if ai_count == 0 {
                                                    "No AI teammates in this room yet — use + Invite to add one."
                                                } else {
                                                    "No room participant matches that filter."
                                                }),
                                        )
                                    }),
                            ),
                        "anim-tag-menu",
                        reduced,
                    )),
            );
        }

        // 5. Audience Selector Dropdown ("Everyone in room" & Room AI Teammates)
        if chat && self.audience_menu_open {
            let room_ais: Vec<UiParticipant> = self
                .participants
                .iter()
                .filter(|p| p.principal_type != "HUMAN" && p.principal_type != "SYSTEM")
                .cloned()
                .collect();
            let trigger_bounds = if valid_bounds(self.audience_btn_bounds) {
                self.audience_btn_bounds
            } else if valid_bounds(self.composer_box_bounds) {
                self.composer_box_bounds
            } else {
                composer_fallback
            };
            let placement = compute_popup_placement(trigger_bounds, 316.0, 320.0, vp, true, 8.0);
            let is_everyone = self.everyone_selected || self.recipient_mode == RecipientMode::AllRoomAi;

            overlay_root = overlay_root.child(
                anchored()
                    .position(placement.position)
                    .anchor(placement.anchor)
                    .snap_to_window_with_margin(px(8.0))
                    .child(with_subtle_popup_entrance(
                        div()
                            .id("deferred-audience-menu")
                            .occlude()
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
                            .on_scroll_wheel(|_, _, cx| cx.stop_propagation())
                            .w(placement.max_width)
                            .max_h(placement.max_height)
                            .overflow_y_scroll()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .p_2()
                            .rounded_xl()
                            .bg(rgb(BG_CANVAS()))
                            .border_1()
                            .border_color(rgb(BORDER_SUBTLE()))
                            .shadow_xl()
                            .child(div().px_2().pb_1().border_b_1().border_color(rgb(BORDER_HAIRLINE())).text_xs().font_weight(gpui::FontWeight::BOLD).text_color(rgb(INK_MUTED())).child("RECIPIENTS & AUDIENCE"))
                            .child(
                                div()
                                    .id("deferred-aud-everyone")
                                    .cursor_pointer()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .px_2()
                                    .py_1p5()
                                    .rounded_lg()
                                    .bg(if is_everyone { rgb(crate::theme::STATUS_READY_BG()) } else { rgb(BG_CANVAS()) })
                                    .hover(|s| s.bg(rgb(crate::theme::ACCENT_SOFT_BG())))
                                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                                    .child(
                                        div()
                                            .flex()
                                            .flex_col()
                                            .child(div().text_xs().font_weight(gpui::FontWeight::SEMIBOLD).text_color(rgb(crate::theme::INK_PRIMARY())).child("🗨 Everyone in room (@everyone)"))
                                            .child(div().text_xs().text_color(rgb(crate::theme::INK_MUTED())).child(format!("Routes to all {} AI teammate(s) in this room", room_ais.len()))),
                                    )
                                    .child(div().text_xs().font_weight(gpui::FontWeight::BOLD).text_color(rgb(STATUS_READY_INK())).child(if is_everyone { "✓" } else { "" }))
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.select_everyone_in_room(cx);
                                        let fh = this.composer_editor.read(cx).focus_handle.clone();
                                        window.focus(&fh);
                                    })),
                            )
                            .child(
                                div()
                                    .id("deferred-aud-none")
                                    .cursor_pointer()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .px_2()
                                    .py_1p5()
                                    .rounded_lg()
                                    .bg(if !is_everyone && self.selected_recipient_ids.is_empty() { rgb(crate::theme::BG_SUBTLE()) } else { rgb(BG_CANVAS()) })
                                    .hover(|s| s.bg(rgb(crate::theme::BG_SUBTLE())))
                                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                                    .child(div().text_xs().text_color(rgb(crate::theme::INK_BODY())).child("💬 Room message (No AI routing)"))
                                    .child(div().text_xs().text_color(rgb(crate::theme::INK_MUTED())).child(if !is_everyone && self.selected_recipient_ids.is_empty() { "✓" } else { "" }))
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.clear_all_recipients(cx);
                                        this.audience_menu_open = false;
                                        let fh = this.composer_editor.read(cx).focus_handle.clone();
                                        window.focus(&fh);
                                        cx.notify();
                                    })),
                            )
                            .child(div().my_0p5().h(px(1.0)).bg(rgb(crate::theme::BG_SUBTLE())))
                            .child(div().px_2().text_xs().font_weight(gpui::FontWeight::BOLD).text_color(rgb(crate::theme::INK_SUBTLE())).child("AI TEAMMATES IN ROOM"))
                            .when(room_ais.is_empty(), |menu| {
                                menu.child(
                                    div()
                                        .px_2()
                                        .py_1p5()
                                        .rounded_lg()
                                        .bg(rgb(crate::theme::BG_CARD_SUBTLE()))
                                        .text_xs()
                                        .text_color(rgb(crate::theme::INK_MUTED()))
                                        .child("No AI teammates in this room yet — use + Invite to add one."),
                                )
                            })
                            .children(room_ais.into_iter().enumerate().map(|(idx, p)| {
                                let pid = p.id.clone();
                                let checked = !is_everyone && self.selected_recipient_ids.contains(&pid);
                                let live = crate::components::sidebar::agent_live_state(&p, &self.messages);
                                let status_dot = live.dot_color();
                                let status_label = live.label();
                                div()
                                    .id(("deferred-aud-m", idx))
                                    .cursor_pointer()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .gap_2()
                                    .px_2()
                                    .py_1p5()
                                    .rounded_lg()
                                    .bg(if checked { rgb(ACCENT_SOFT_BG()) } else { rgb(BG_CANVAS()) })
                                    .hover(|s| s.bg(rgb(crate::theme::BG_SUBTLE())))
                                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap_1p5()
                                            .min_w(px(0.0))
                                            .child(div().size(px(7.0)).rounded_full().flex_shrink_0().bg(rgb(status_dot)))
                                            .child(div().text_xs().font_weight(gpui::FontWeight::MEDIUM).text_color(rgb(crate::theme::INK_PRIMARY())).truncate().child(p.display_name))
                                            .child(div().text_xs().text_color(rgb(crate::theme::INK_SUBTLE())).truncate().child(p.handle)),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap_1p5()
                                            .flex_shrink_0()
                                            .child(
                                                div()
                                                    .text_size(px(10.0))
                                                    .text_color(if matches!(live, crate::components::sidebar::AgentLiveState::Thinking | crate::components::sidebar::AgentLiveState::Responding) { rgb(ACCENT_INK()) } else { rgb(INK_MUTED()) })
                                                    .child(status_label),
                                            )
                                            .when(checked, |el| el.child(div().text_xs().font_weight(gpui::FontWeight::BOLD).text_color(rgb(ACCENT_INK())).child("✓"))),
                                    )
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.toggle_recipient_id(&pid, cx);
                                        let fh = this.composer_editor.read(cx).focus_handle.clone();
                                        window.focus(&fh);
                                    }))
                            })),
                        "anim-aud-menu",
                        reduced,
                    )),
            );
        }

        // 6. Emoji Picker
        if chat && self.emoji_picker_open {
            let trigger_bounds = if valid_bounds(self.add_btn_bounds) {
                self.add_btn_bounds
            } else if valid_bounds(self.composer_box_bounds) {
                self.composer_box_bounds
            } else {
                composer_fallback
            };
            let placement = compute_popup_placement(trigger_bounds, 272.0, 120.0, vp, true, 8.0);
            overlay_root = overlay_root.child(
                anchored()
                    .position(placement.position)
                    .anchor(placement.anchor)
                    .snap_to_window_with_margin(px(8.0))
                    .child(with_subtle_popup_entrance(
                        div()
                            .id("deferred-emoji-menu")
                            .occlude()
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
                            .w(placement.max_width)
                            .flex()
                            .flex_wrap()
                            .gap_1p5()
                            .p_2()
                            .rounded_xl()
                            .bg(rgb(BG_CANVAS()))
                            .border_1()
                            .border_color(rgb(BORDER_SUBTLE()))
                            .shadow_xl()
                            .children(["😀", "🔥", "🚀", "👍", "💡", "✨", "🎉", "❤️", "👀", "⚡"].iter().enumerate().map(|(idx, &em)| {
                                div()
                                    .id(("deferred-em", idx))
                                    .cursor_pointer()
                                    .p_1p5()
                                    .rounded_md()
                                    .hover(|s| s.bg(rgb(BG_SUBTLE())))
                                    .text_base()
                                    .child(em)
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.composer_editor.update(cx, |ed, cx| {
                                            ed.insert_text_and_focus(em, Some(window), cx);
                                        });
                                        this.input_text = this.composer_editor.read(cx).text();
                                        this.emoji_picker_open = false;
                                        cx.notify();
                                    }))
                            })),
                        "anim-emoji-menu",
                        reduced,
                    )),
            );
        }

        // 6b. Composer + Actions Menu (Attach, Mention, Emoji, Schedule)
        if chat && self.composer_add_menu_open {
            let trigger_bounds = if valid_bounds(self.add_btn_bounds) {
                self.add_btn_bounds
            } else if valid_bounds(self.composer_box_bounds) {
                self.composer_box_bounds
            } else {
                composer_fallback
            };
            let placement = compute_popup_placement(trigger_bounds, 248.0, 340.0, vp, true, 8.0);
            let pending_sched_count = self
                .scheduled_messages
                .iter()
                .filter(|s| s.status == "PENDING" || s.status == "SENDING")
                .count();
            let sched_label = if pending_sched_count > 0 {
                format!("Schedule message ({})", pending_sched_count)
            } else {
                "Schedule message".to_string()
            };

            overlay_root = overlay_root.child(
                anchored()
                    .position(placement.position)
                    .anchor(placement.anchor)
                    .snap_to_window_with_margin(px(8.0))
                    .child(with_subtle_popup_entrance(
                        div()
                            .id("deferred-composer-add-menu")
                            .occlude()
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
                            .on_scroll_wheel(|_, _, cx| cx.stop_propagation())
                            .w(placement.max_width)
                            .bg(rgb(BG_CANVAS()))
                            .rounded_xl()
                            .border_1()
                            .border_color(rgb(BORDER_SUBTLE()))
                            .shadow_xl()
                            .p_1p5()
                            .flex()
                            .flex_col()
                            .gap_0p5()
                            .child(div().px_2().py_1().text_xs().font_weight(gpui::FontWeight::BOLD).text_color(rgb(INK_MUTED())).child("ADD TO MESSAGE"))
                            .child(composer_action_row(
                                "btn-attach-clip",
                                if self.attachment_picker_in_flight { "more" } else { "attach" },
                                "Attach file…",
                                cx.listener(|this, _, _, cx| {
                                    this.composer_add_menu_open = false;
                                    this.open_native_attachment_picker(cx);
                                }),
                            ))
                            .child(composer_action_row(
                                "btn-mention-at",
                                "mention",
                                "Mention teammate (@)",
                                cx.listener(|this, ev: &ClickEvent, window, cx| {
                                    this.dismiss_all_floating_overlays();
                                    this.overlay_anchor = ev.position();
                                    this.tag_menu_open = true;
                                    this.tag_menu_opened_from_button = true;
                                    this.tag_menu_selected_idx = 0;
                                    this.composer_editor.update(cx, |ed, _| ed.set_mention_popup_open(true));
                                    this.active_input_field = ActiveInputField::ChatMessage;
                                    let fh = this.composer_editor.read(cx).focus_handle.clone();
                                    window.focus(&fh);
                                    cx.notify();
                                }),
                            ))
                            .child(composer_action_row(
                                "btn-emoji-toggle",
                                "emoji_face",
                                "Insert emoji",
                                cx.listener(|this, ev: &ClickEvent, _, cx| {
                                    this.dismiss_all_floating_overlays();
                                    this.overlay_anchor = ev.position();
                                    this.emoji_picker_open = true;
                                    this.composer_editor.update(cx, |ed, _| ed.set_mention_popup_open(false));
                                    cx.notify();
                                }),
                            ))
                            .child(composer_action_row(
                                "btn-schedule-msg",
                                "clock",
                                &sched_label,
                                cx.listener(|this, _, _, cx| {
                                    this.composer_add_menu_open = false;
                                    this.open_schedule_modal(false, cx);
                                }),
                            ))
                            .child(div().my_1().h(px(1.0)).w_full().bg(rgb(BORDER_HAIRLINE())))
                            .child(div().px_2().py_0p5().text_xs().font_weight(gpui::FontWeight::BOLD).text_color(rgb(INK_MUTED())).child("QUICK PRESETS"))
                            .child(composer_action_row(
                                "btn-preset-compare",
                                "sparkles",
                                "Compare approaches",
                                cx.listener(|this, _, window, cx| {
                                    this.composer_add_menu_open = false;
                                    this.apply_starter_prompt("Compare two practical approaches for this task and highlight tradeoffs.", cx);
                                    let fh = this.composer_editor.read(cx).focus_handle.clone();
                                    window.focus(&fh);
                                }),
                            ))
                            .child(composer_action_row(
                                "btn-preset-review",
                                "sparkles",
                                "Code review & edge cases",
                                cx.listener(|this, _, window, cx| {
                                    this.composer_add_menu_open = false;
                                    this.apply_starter_prompt("Review this code for bugs, security risks, and simpler structure.", cx);
                                    let fh = this.composer_editor.read(cx).focus_handle.clone();
                                    window.focus(&fh);
                                }),
                            ))
                            .child(composer_action_row(
                                "btn-preset-summarize",
                                "sparkles",
                                "Summarize discussion",
                                cx.listener(|this, _, window, cx| {
                                    this.composer_add_menu_open = false;
                                    this.apply_starter_prompt("Summarize our discussion so far and list the concrete next actions.", cx);
                                    let fh = this.composer_editor.read(cx).focus_handle.clone();
                                    window.focus(&fh);
                                }),
                            ))
                            .child(div().my_1().h(px(1.0)).w_full().bg(rgb(BORDER_HAIRLINE())))
                            .child(composer_action_row(
                                "btn-open-prompt-library",
                                "book",
                                "Prompt library...",
                                cx.listener(|this, _, window, cx| {
                                    this.open_prompt_library(false, cx);
                                    window.focus(&this.focus_handle);
                                }),
                            )),
                        "anim-composer-add-menu",
                        reduced,
                    )),
            );
        }

        // 7. Workspace Switcher Popover (Harness / Chat room)
        if self.workspace_menu_open {
            let ws_bounds = if valid_bounds(self.workspace_btn_bounds) {
                self.workspace_btn_bounds
            } else {
                Bounds {
                    origin: point(px(16.0), px(48.0)),
                    size: size(px(210.0), px(40.0)),
                }
            };
            let placement = compute_popup_placement(ws_bounds, 196.0, 100.0, vp, false, 8.0);
            let cur_mode = self.workspace_mode;

            overlay_root = overlay_root.child(
                anchored()
                    .position(placement.position)
                    .anchor(placement.anchor)
                    .snap_to_window_with_margin(px(8.0))
                    .child(with_subtle_popup_entrance(
                        div()
                            .id("deferred-workspace-menu")
                            .occlude()
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .w(placement.max_width)
                            .bg(rgb(BG_CANVAS()))
                            .rounded_xl()
                            .border_1()
                            .border_color(rgb(BORDER_SUBTLE()))
                            .shadow_xl()
                            .p_1p5()
                            .flex()
                            .flex_col()
                            .gap_0p5()
                            .child(workspace_mode_row(
                                "ws-mode-harness",
                                "layers",
                                "Harness",
                                cur_mode == WorkspaceMode::Harness,
                                cx.listener(|this, _, window, cx| {
                                    this.set_workspace_mode(WorkspaceMode::Harness, window, cx);
                                }),
                            ))
                            .child(workspace_mode_row(
                                "ws-mode-chat-room",
                                "thread",
                                "Chat room",
                                cur_mode == WorkspaceMode::ChatRoom,
                                cx.listener(|this, _, window, cx| {
                                    this.set_workspace_mode(WorkspaceMode::ChatRoom, window, cx);
                                }),
                            )),
                        "anim-ws-menu",
                        reduced,
                    )),
            );
        }

        // 8. Header Participant Quick Summary Popover
        if chat && self.header_participants_open {
            let p_bounds = if valid_bounds(self.header_participants_bounds) {
                self.header_participants_bounds
            } else {
                Bounds {
                    origin: self.overlay_anchor,
                    size: size(px(120.0), px(28.0)),
                }
            };
            let placement = compute_popup_placement(p_bounds, 276.0, 300.0, vp, false, 8.0);
            let parts = self.participants.clone();
            overlay_root = overlay_root.child(
                anchored()
                    .position(placement.position)
                    .anchor(placement.anchor)
                    .snap_to_window_with_margin(px(8.0))
                    .child(with_subtle_popup_entrance(
                        div()
                            .id("deferred-header-participants")
                            .occlude()
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .w(placement.max_width)
                            .max_h(placement.max_height)
                            .overflow_y_scroll()
                            .bg(rgb(BG_CANVAS()))
                            .rounded_xl()
                            .border_1()
                            .border_color(rgb(BORDER_SUBTLE()))
                            .shadow_xl()
                            .p_2()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(div().px_1().pb_1().border_b_1().border_color(rgb(BORDER_HAIRLINE())).text_xs().font_weight(FontWeight::BOLD).text_color(rgb(INK_MUTED())).child(format!("IN #{}", self.active_room)))
                            .children(parts.into_iter().enumerate().map(|(pi, p)| {
                                let is_human = p.principal_type == "HUMAN";
                                let is_self = crate::persistence::is_self_participant(&p);
                                let pid_at = p.id.clone();
                                let p_clone = p.clone();
                                div()
                                    .id(("hdr-part-row", pi))
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .gap_2()
                                    .px_2()
                                    .py_1()
                                    .rounded_lg()
                                    .hover(|s| s.bg(rgb(BG_CARD_SUBTLE())))
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap_2()
                                            .flex_1()
                                            .min_w(px(0.0))
                                            .child(div().text_xs().text_color(if is_human { rgb(INK_SECONDARY()) } else { rgb(ACCENT_INK()) }).child(if is_human { "●" } else { "✦" }))
                                            .child(div().text_xs().font_weight(FontWeight::MEDIUM).text_color(rgb(INK_PRIMARY())).truncate().child(p.display_name))
                                            .child(div().text_xs().text_color(rgb(INK_SUBTLE())).truncate().child(p.handle)),
                                    )
                                    .child(if !is_human {
                                        div()
                                            .id(("hdr-part-at", pi))
                                            .cursor_pointer()
                                            .px_1p5()
                                            .py_0p5()
                                            .rounded_md()
                                            .bg(rgb(ACCENT_SOFT_BG()))
                                            .text_xs()
                                            .text_color(rgb(ACCENT_INK()))
                                            .child("@")
                                            .on_click(cx.listener(move |this, _, window, cx| {
                                                this.header_participants_open = false;
                                                this.add_or_select_recipient(&pid_at, false, cx);
                                                let fh = this.composer_editor.read(cx).focus_handle.clone();
                                                window.focus(&fh);
                                                cx.notify();
                                            }))
                                            .into_any_element()
                                    } else if !is_self {
                                        div()
                                            .id(("hdr-part-dm", pi))
                                            .cursor_pointer()
                                            .px_1p5()
                                            .py_0p5()
                                            .rounded_md()
                                            .bg(rgb(BG_SUBTLE()))
                                            .text_xs()
                                            .text_color(rgb(INK_SECONDARY()))
                                            .child("DM")
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.header_participants_open = false;
                                                this.open_or_resume_dm(&p_clone, cx);
                                            }))
                                            .into_any_element()
                                    } else {
                                        div().text_xs().text_color(rgb(INK_SUBTLE())).child("You").into_any_element()
                                    })
                            }))
                            .child(div().my_0p5().h(px(1.0)).bg(rgb(BORDER_HAIRLINE())))
                            .child(menu_row("hdr-part-invite", "+ Invite member or AI...", true, false, cx.listener(|this, _, window, cx| {
                                this.header_participants_open = false;
                                this.active_modal = ActiveModal::Invite;
                                this.invite_step = InviteStep::ChooseType;
                                window.focus(&this.focus_handle);
                                cx.notify();
                            })))
                            .child(menu_row("hdr-part-panel", if self.right_sidebar_open { "Hide side panel" } else { "Show side panel" }, true, false, cx.listener(|this, _, _, cx| {
                                this.header_participants_open = false;
                                this.right_sidebar_open = !this.right_sidebar_open;
                                this.persist_ui_prefs();
                                cx.notify();
                            }))),
                        "anim-hdr-parts",
                        reduced,
                    )),
            );
        }

        // 8b. Quick Theme, Accent & Density Studio Popover
        if self.palette_menu_open {
            let p_bounds = if valid_bounds(self.palette_btn_bounds) {
                self.palette_btn_bounds
            } else {
                Bounds {
                    origin: self.overlay_anchor,
                    size: size(px(28.0), px(28.0)),
                }
            };
            let placement = compute_popup_placement(p_bounds, 288.0, if chat { 420.0 } else { 367.0 }, vp, false, 8.0);
            overlay_root = overlay_root.child(
                anchored()
                    .position(placement.position)
                    .anchor(placement.anchor)
                    .snap_to_window_with_margin(px(8.0))
                    .child(with_subtle_popup_entrance(
                        div()
                            .id("deferred-palette-menu")
                            .occlude()
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .w(placement.max_width)
                            .bg(rgb(BG_ELEVATED()))
                            .rounded_xl()
                            .border_1()
                            .border_color(rgb(BORDER_SUBTLE()))
                            .shadow_xl()
                            .p_2p5()
                            .flex()
                            .flex_col()
                            .gap_2p5()
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap_1p5()
                                    .child(section_label("PALETTE"))
                                    .child(
                                        div()
                                            .flex()
                                            .flex_col()
                                            .gap_1()
                                            .children(ThemePalette::ALL.into_iter().map(|pal| {
                                                let (bg_m, sb, el, acc) = pal.swatches();
                                                let active = self.theme_palette == pal
                                                    && matches!(self.appearance, Appearance::Dark | Appearance::System);
                                                div()
                                                    .id(SharedString::from(format!("pal-studio-{}", pal.label())))
                                                    .cursor_pointer()
                                                    .px_2()
                                                    .py_1p5()
                                                    .rounded_lg()
                                                    .border_1()
                                                    .border_color(rgb(if active { ACCENT_PRIMARY() } else { BORDER_HAIRLINE() }))
                                                    .bg(rgb(if active { BG_ACTIVE_ROW() } else { BG_CARD_SUBTLE() }))
                                                    .hover(|s| s.bg(rgb(BG_HOVER())))
                                                    .flex()
                                                    .items_center()
                                                    .justify_between()
                                                    .gap_2()
                                                    .child(
                                                        div()
                                                            .text_xs()
                                                            .font_weight(if active { FontWeight::SEMIBOLD } else { FontWeight::MEDIUM })
                                                            .text_color(rgb(if active { ACCENT_INK() } else { INK_PRIMARY() }))
                                                            .child(pal.label()),
                                                    )
                                                    .child(
                                                        div()
                                                            .flex()
                                                            .items_center()
                                                            .gap_1()
                                                            .child(div().size(px(8.0)).rounded_full().border_1().border_color(rgb(BORDER_DEFAULT())).bg(rgb(bg_m)))
                                                            .child(div().size(px(8.0)).rounded_full().border_1().border_color(rgb(BORDER_DEFAULT())).bg(rgb(sb)))
                                                            .child(div().size(px(8.0)).rounded_full().border_1().border_color(rgb(BORDER_DEFAULT())).bg(rgb(el)))
                                                            .child(div().size(px(9.0)).rounded_full().bg(rgb(acc))),
                                                    )
                                                    .on_click(cx.listener(move |this, _, window, cx| {
                                                        this.theme_palette = pal;
                                                        this.appearance = Appearance::Dark;
                                                        this.accent = pal.default_accent();
                                                        apply_theme_palette(pal);
                                                        apply_appearance(Appearance::Dark, window.appearance());
                                                        apply_accent(this.accent);
                                                        this.persist_ui_prefs();
                                                        window.refresh();
                                                        cx.notify();
                                                    }))
                                            })),
                                    ),
                            )
                            .child(div().h(px(1.0)).w_full().bg(rgb(BORDER_HAIRLINE())))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap_1p5()
                                    .child(section_label("MODE"))
                                    .child(
                                        div()
                                            .flex()
                                            .flex_wrap()
                                            .gap_1()
                                            .children([
                                                (Appearance::Dark, "Dark"),
                                                (Appearance::Light, "Light"),
                                                (Appearance::Midnight, "Midnight"),
                                                (Appearance::HighContrast, "Contrast"),
                                                (Appearance::System, "System"),
                                            ].into_iter().map(|(mode, label)| {
                                                let active = self.appearance == mode;
                                                div()
                                                    .id(SharedString::from(format!("pal-theme-{label}")))
                                                    .cursor_pointer()
                                                    .px_2()
                                                    .py_1()
                                                    .rounded_md()
                                                    .border_1()
                                                    .border_color(rgb(if active { ACCENT_SOFT_BORDER() } else { BORDER_HAIRLINE() }))
                                                    .bg(rgb(if active { ACCENT_SOFT_BG() } else { BG_SUBTLE() }))
                                                    .hover(|s| s.bg(rgb(BG_HOVER())))
                                                    .text_xs()
                                                    .font_weight(if active { FontWeight::SEMIBOLD } else { FontWeight::MEDIUM })
                                                    .text_color(rgb(if active { ACCENT_INK() } else { INK_SECONDARY() }))
                                                    .child(label)
                                                    .on_click(cx.listener(move |this, _, window, cx| {
                                                        this.appearance = mode;
                                                        apply_appearance(mode, window.appearance());
                                                        this.persist_ui_prefs();
                                                        window.refresh();
                                                        cx.notify();
                                                    }))
                                            })),
                                    ),
                            )
                            .child(div().h(px(1.0)).w_full().bg(rgb(BORDER_HAIRLINE())))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap_1p5()
                                    .child(section_label("ACCENT"))
                                    .child(
                                        div()
                                            .flex()
                                            .flex_wrap()
                                            .gap_1p5()
                                            .children(AccentColor::ALL.into_iter().map(|acc| {
                                                let active = self.accent == acc;
                                                div()
                                                    .id(SharedString::from(format!("pal-accent-{}", acc.label())))
                                                    .cursor_pointer()
                                                    .flex()
                                                    .items_center()
                                                    .gap_1p5()
                                                    .px_2()
                                                    .py_1()
                                                    .rounded_full()
                                                    .border_1()
                                                    .border_color(rgb(if active { ACCENT_SOFT_BORDER() } else { BORDER_HAIRLINE() }))
                                                    .bg(rgb(if active { ACCENT_SOFT_BG() } else { BG_CARD_SUBTLE() }))
                                                    .hover(|s| s.bg(rgb(BG_HOVER())))
                                                    .child(div().size(px(9.0)).rounded_full().bg(rgb(acc.swatch_hex())))
                                                    .child(
                                                        div()
                                                            .text_xs()
                                                            .font_weight(if active { FontWeight::SEMIBOLD } else { FontWeight::MEDIUM })
                                                            .text_color(rgb(if active { ACCENT_INK() } else { INK_SECONDARY() }))
                                                            .child(acc.label()),
                                                    )
                                                    .on_click(cx.listener(move |this, _, window, cx| {
                                                        this.accent = acc;
                                                        apply_accent(acc);
                                                        this.persist_ui_prefs();
                                                        window.refresh();
                                                        cx.notify();
                                                    }))
                                            })),
                                    ),
                            )
                            .child(div().h(px(1.0)).w_full().bg(rgb(BORDER_HAIRLINE())))
                            .when(chat, |menu| menu.child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap_1p5()
                                    .child(section_label("DENSITY"))
                                    .child(
                                        div()
                                            .flex()
                                            .gap_1()
                                            .children(["Compact", "Comfortable", "Spacious"].into_iter().enumerate().map(|(i, label)| {
                                                let active = self.density == i as u32;
                                                div()
                                                    .id(("pal-density", i))
                                                    .flex_1()
                                                    .cursor_pointer()
                                                    .py_1()
                                                    .rounded_md()
                                                    .border_1()
                                                    .border_color(rgb(if active { ACCENT_SOFT_BORDER() } else { BORDER_HAIRLINE() }))
                                                    .bg(rgb(if active { ACCENT_SOFT_BG() } else { BG_SUBTLE() }))
                                                    .hover(|s| s.bg(rgb(BG_HOVER())))
                                                    .flex()
                                                    .justify_center()
                                                    .text_xs()
                                                    .font_weight(if active { FontWeight::SEMIBOLD } else { FontWeight::MEDIUM })
                                                    .text_color(rgb(if active { ACCENT_INK() } else { INK_SECONDARY() }))
                                                    .child(label)
                                                    .on_click(cx.listener(move |this, _, _, cx| {
                                                        this.density = i as u32;
                                                        this.persist_ui_prefs();
                                                        cx.notify();
                                                    }))
                                            })),
                                    ),
                            )),
                        "anim-palette-menu",
                        reduced,
                    )),
            );
        }

        // 9. AI Teammate Card Context Menu
        if let Some(pid_target) = self.ai_card_menu_participant_id.clone().filter(|_| chat) {
            if let Some(p) = self.participants.iter().find(|x| x.id == pid_target).cloned() {
                let placement = compute_point_menu_placement(self.overlay_anchor, 212.0, 220.0, vp, false, 8.0);
                let cur_rid = self
                    .room_ids
                    .get(&self.active_room)
                    .cloned()
                    .unwrap_or_else(|| "room-global-control".into());
                let cur_room_title = self.active_room.clone();
                let pid_mention = p.id.clone();
                let pid_ctx = p.id.clone();
                let pname_ctx = p.display_name.clone();
                let p_handle = p.handle.clone();
                let p_remove = p.clone();
                let prov_opt = crate::webview::ProviderType::from_str_loose(&p.provider_model)
                    .or_else(|| crate::webview::ProviderType::from_str_loose(&p.display_name));

                overlay_root = overlay_root.child(
                    anchored()
                        .position(placement.position)
                        .anchor(placement.anchor)
                        .snap_to_window_with_margin(px(8.0))
                        .child(with_subtle_popup_entrance(
                            div()
                                .id("deferred-ai-card-menu")
                                .occlude()
                                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                                .w(placement.max_width)
                                .bg(rgb(BG_CANVAS()))
                                .rounded_xl()
                                .border_1()
                                .border_color(rgb(BORDER_SUBTLE()))
                                .shadow_xl()
                                .p_1p5()
                                .flex()
                                .flex_col()
                                .gap_0p5()
                                .child(div().px_2().py_1().text_xs().font_weight(FontWeight::BOLD).text_color(rgb(INK_MUTED())).truncate().child(p.display_name.clone()))
                                .child({
                                    let cfg = self.agent_config_for(&p.id);
                                    let pid_en = p.id.clone();
                                    let pid_def = p.id.clone();
                                    let pid_up = p.id.clone();
                                    let pid_dn = p.id.clone();
                                    let pid_cfg = p.id.clone();
                                    let pid_retry = p.id.clone();
                                    let pid_ctx_tog = p.id.clone();
                                    div()
                                        .flex()
                                        .flex_col()
                                        .gap_0p5()
                                        .child(menu_row("aicm-mention", "@ Mention in composer", true, false, cx.listener(move |this, _, window, cx| {
                                            this.ai_card_menu_participant_id = None;
                                            this.add_or_select_recipient(&pid_mention, false, cx);
                                            let fh = this.composer_editor.read(cx).focus_handle.clone();
                                            window.focus(&fh);
                                            cx.notify();
                                        })))
                                        .child(menu_row("aicm-toggle-en", if cfg.enabled { "Pause Agent in Room" } else { "Enable Agent in Room" }, true, false, cx.listener(move |this, _, _, cx| {
                                            this.toggle_agent_enabled(&pid_en, cx);
                                        })))
                                        .child(menu_row("aicm-set-def", if cfg.is_default { "Unset Default Agent" } else { "Set as Default Agent" }, true, false, cx.listener(move |this, _, _, cx| {
                                            this.set_default_agent(&pid_def, cx);
                                        })))
                                        .child(menu_row("aicm-cfg", "Configure Model, Prompt & Task...", true, false, cx.listener(move |this, _, _, cx| {
                                            this.open_agent_config_modal(&pid_cfg, cx);
                                        })))
                                        .child(menu_row("aicm-ctx-acl", if cfg.shared_context_access { "Restrict Shared Context Access" } else { "Allow Shared Context Access" }, true, false, cx.listener(move |this, _, _, cx| {
                                            this.ai_card_menu_participant_id = None;
                                            this.toggle_agent_context_access(&pid_ctx_tog, cx);
                                        })))
                                        .child(menu_row("aicm-prio-up", "Move Up Priority (↑)", true, false, cx.listener(move |this, _, _, cx| {
                                            this.move_agent_priority(&pid_up, true, cx);
                                        })))
                                        .child(menu_row("aicm-prio-dn", "Move Down Priority (↓)", true, false, cx.listener(move |this, _, _, cx| {
                                            this.move_agent_priority(&pid_dn, false, cx);
                                        })))
                                        .child(menu_row("aicm-retry", "Retry Connection", true, false, cx.listener(move |this, _, _, cx| {
                                            this.retry_agent_connection(&pid_retry, cx);
                                        })))
                                })
                                .child(menu_row("aicm-inspector", if prov_opt.is_some() { "Inspect Thread Context" } else { "Inspect Rolling Memory" }, true, false, cx.listener(move |this, _, _, cx| {
                                    this.ai_card_menu_participant_id = None;
                                    this.open_context_inspector(&cur_rid, &pid_ctx, &pname_ctx, cx);
                                })))
                                .child(menu_row("aicm-copy-handle", &format!("Copy {}", p_handle), true, false, cx.listener(move |this, _, _, cx| {
                                    cx.write_to_clipboard(gpui::ClipboardItem::new_string(p_handle.clone()));
                                    this.ai_card_menu_participant_id = None;
                                    this.set_toast(format!("Copied {}", p_handle));
                                    cx.notify();
                                })))
                                .child(menu_row("aicm-configure", "Manage All Teammates...", true, false, cx.listener(move |this, _, _, cx| {
                                    this.ai_card_menu_participant_id = None;
                                    this.open_manage_ai_teammates_modal(&cur_room_title, cx);
                                })))
                                .when_some(prov_opt, |menu, prov| {
                                    let p_show = prov.as_str().to_string();
                                    let p_hide = prov.as_str().to_string();
                                    let p_insp = prov.as_str().to_string();
                                    let p_reauth = prov.as_str().to_string();
                                    let p_term = prov.as_str().to_string();
                                    let p_disc = prov.as_str().to_string();
                                    let pid_restore = p.id.clone();
                                    let pid_insp = p.id.clone();
                                    let url_reauth = prov.default_url().to_string();
                                    let dname = p.display_name.clone();
                                    let dname_t = dname.clone();
                                    let dname_d = dname.clone();
                                    menu
                                        .child(div().my_0p5().h(px(1.0)).bg(rgb(BORDER_HAIRLINE())))
                                        .child(menu_row("aicm-web-hide", "Hide Browser Window", true, false, cx.listener(move |this, _, _, cx| {
                                            this.ai_card_menu_participant_id = None;
                                            this.provider_visibility_prefs.insert(p_hide.clone(), false);
                                            if let Some(tx) = &this.cmd_tx {
                                                let _ = tx.try_send(BackendCommand::SetBrowserWindowVisibility { provider: p_hide.clone(), visible: false });
                                            }
                                            this.set_toast(format!("Hid {} browser window to background.", dname));
                                            cx.notify();
                                        })))
                                        .child(menu_row("aicm-web-show", "Show Browser Window", true, false, cx.listener(move |this, _, _, cx| {
                                            this.ai_card_menu_participant_id = None;
                                            this.provider_visibility_prefs.insert(p_show.clone(), true);
                                            if let Some(tx) = &this.cmd_tx {
                                                let _ = tx.try_send(BackendCommand::RestoreProviderSession {
                                                    provider: p_show.clone(),
                                                    participant_id: Some(pid_restore.clone()),
                                                    visible: Some(true),
                                                });
                                            }
                                            cx.notify();
                                        })))
                                        .child(menu_row("aicm-web-inspect", "Inspect Browser", true, false, cx.listener(move |this, _, _, cx| {
                                            this.ai_card_menu_participant_id = None;
                                            if let Some(tx) = &this.cmd_tx {
                                                let _ = tx.try_send(BackendCommand::InspectBrowserSession {
                                                    provider: p_insp.clone(),
                                                    participant_id: Some(pid_insp.clone()),
                                                });
                                            }
                                            cx.notify();
                                        })))
                                        .child(menu_row("aicm-web-reauth", "Reauthenticate Account...", true, false, cx.listener(move |this, _, _, cx| {
                                            this.ai_card_menu_participant_id = None;
                                            let attempt_id = format!("att-reauth-{}-{}", p_reauth, crate::time::uuid_simple());
                                            this.active_auth_attempts.insert(p_reauth.clone(), attempt_id.clone());
                                            this.provider_auth_states.insert(p_reauth.clone(), ProviderAuthState::Authenticating);
                                            if let Some(tx) = &this.cmd_tx {
                                                let _ = tx.try_send(BackendCommand::CreateBrowserSession {
                                                    provider: p_reauth.clone(),
                                                    initial_url: Some(url_reauth.clone()),
                                                    attempt_id,
                                                });
                                            }
                                            cx.notify();
                                        })))
                                        .child(menu_row("aicm-web-terminate", "Terminate Runtime (Keep Auth)", true, false, cx.listener(move |this, _, _, cx| {
                                            this.ai_card_menu_participant_id = None;
                                            if let Some(tx) = &this.cmd_tx {
                                                let _ = tx.try_send(BackendCommand::TerminateProviderRuntime { provider: p_term.clone() });
                                            }
                                            this.set_toast(format!("Stopped {} runtime (session remains authenticated).", dname_t));
                                            cx.notify();
                                        })))
                                        .child(menu_row("aicm-web-disconnect", "Disconnect Session (Sign Out)", true, true, cx.listener(move |this, _, _, cx| {
                                            this.ai_card_menu_participant_id = None;
                                            this.provider_auth_states.insert(p_disc.clone(), ProviderAuthState::Disconnected);
                                            if let Some(tx) = &this.cmd_tx {
                                                let _ = tx.try_send(BackendCommand::DisconnectProviderSession { provider: p_disc.clone() });
                                            }
                                            this.set_toast(format!("Disconnected {} session.", dname_d));
                                            cx.notify();
                                        })))
                                })
                                .child(div().my_0p5().h(px(1.0)).bg(rgb(BORDER_HAIRLINE())))
                                .child(menu_row("aicm-remove", "Remove from room...", true, true, cx.listener(move |this, _, _, cx| {
                                    this.ai_card_menu_participant_id = None;
                                    this.request_destructive_confirmation(
                                        PendingDestructiveAction::RemoveAgent { participant: p_remove.clone() },
                                        cx,
                                    );
                                }))),
                            "anim-ai-card-menu",
                            reduced,
                        )),
                );
            }
        }

        // 9b. Room Quick Actions Popover
        if chat && self.room_quick_menu_open {
            let placement = compute_point_menu_placement(self.overlay_anchor, 224.0, 260.0, vp, false, 8.0);
            let cur_room = self.active_room.clone();
            overlay_root = overlay_root.child(
                anchored()
                    .position(placement.position)
                    .anchor(placement.anchor)
                    .snap_to_window_with_margin(px(8.0))
                    .child(with_subtle_popup_entrance(
                        div()
                            .id("deferred-room-quick-menu")
                            .occlude()
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .w(placement.max_width)
                            .bg(rgb(BG_CANVAS()))
                            .rounded_xl()
                            .border_1()
                            .border_color(rgb(BORDER_SUBTLE()))
                            .shadow_xl()
                            .p_1p5()
                            .flex()
                            .flex_col()
                            .gap_0p5()
                            .child(div().px_2().py_1().text_xs().font_weight(FontWeight::BOLD).text_color(rgb(INK_MUTED())).child("Quick Actions"))
                            .child(menu_row("rqa-add-ai", "Add AI Agent", true, false, cx.listener(|this, _, window, cx| {
                                this.room_quick_menu_open = false;
                                this.active_modal = ActiveModal::Invite;
                                this.invite_step = InviteStep::AiTeammate;
                                window.focus(&this.focus_handle);
                                cx.notify();
                            })))
                            .child(menu_row("rqa-invite-human", "Invite Member", true, false, cx.listener(|this, _, window, cx| {
                                this.room_quick_menu_open = false;
                                this.active_modal = ActiveModal::Invite;
                                this.invite_step = InviteStep::HumanTeammate;
                                window.focus(&this.focus_handle);
                                cx.notify();
                            })))
                            .child(menu_row("rqa-upload-files", "Upload Context Files...", true, false, cx.listener(|this, _, _, cx| {
                                this.room_quick_menu_open = false;
                                this.add_direct_shared_context_files(cx);
                            })))
                            .child(menu_row("rqa-upload-folder", "Upload Context Folder...", true, false, cx.listener(|this, _, _, cx| {
                                this.room_quick_menu_open = false;
                                this.add_folder_shared_context(cx);
                            })))
                            .child(div().my_0p5().h(px(1.0)).bg(rgb(BORDER_HAIRLINE())))
                            .child(menu_row("rqa-config-room", "Configure Room...", true, false, cx.listener(move |this, _, _, cx| {
                                this.room_quick_menu_open = false;
                                this.open_edit_room_modal(&cur_room, false, cx);
                            })))
                            .child(menu_row("rqa-perms", "Manage Permissions...", true, false, cx.listener(|this, _, _, cx| {
                                this.room_quick_menu_open = false;
                                this.active_modal = ActiveModal::RoomPermissions;
                                cx.notify();
                            })))
                            .child(menu_row("rqa-export-md", "Export Room Markdown", true, false, cx.listener(|this, _, _, cx| {
                                this.room_quick_menu_open = false;
                                this.export_room_markdown(cx);
                            })))
                            .child(menu_row("rqa-export-json", "Export Room JSON", true, false, cx.listener(|this, _, _, cx| {
                                this.export_room_json_bundle(cx);
                            }))),
                        "anim-room-quick-menu",
                        reduced,
                    )),
            );
        }

        // 9c. Person Member Dropdown Menu
        if let Some(pid_person) = self.person_menu_participant_id.clone().filter(|_| chat) {
            if let Some(hp) = self.participants.iter().find(|p| p.id == pid_person).cloned() {
                let placement = compute_point_menu_placement(self.overlay_anchor, 200.0, 260.0, vp, false, 8.0);
                let is_self = crate::persistence::is_self_participant(&hp);
                let cur_role = self.member_role_for(&hp.id, is_self);
                let hp_dm = hp.clone();
                let hp_rm = hp.clone();
                overlay_root = overlay_root.child(
                    anchored()
                        .position(placement.position)
                        .anchor(placement.anchor)
                        .snap_to_window_with_margin(px(8.0))
                        .child(with_subtle_popup_entrance(
                            div()
                                .id("deferred-person-menu")
                                .occlude()
                                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                                .w(placement.max_width)
                                .bg(rgb(BG_CANVAS()))
                                .rounded_xl()
                                .border_1()
                                .border_color(rgb(BORDER_SUBTLE()))
                                .shadow_xl()
                                .p_1p5()
                                .flex()
                                .flex_col()
                                .gap_0p5()
                                .child(div().px_2().py_1().text_xs().font_weight(FontWeight::BOLD).text_color(rgb(INK_MUTED())).truncate().child(hp.display_name.clone()))
                                .when(!is_self, |m| {
                                    m.child(menu_row("pm-dm", "Open Direct Message", true, false, cx.listener(move |this, _, _, cx| {
                                        this.person_menu_participant_id = None;
                                        this.open_or_resume_dm(&hp_dm, cx);
                                    })))
                                })
                                .child(div().px_2().pt_1().text_size(px(10.0)).text_color(rgb(INK_SUBTLE())).child("Assign Role"))
                                .children(MemberRole::ALL.into_iter().enumerate().map(|(ri, role)| {
                                    let pid_r = hp.id.clone();
                                    let lbl = if cur_role == role {
                                        format!("✓ {}", role.label())
                                    } else {
                                        format!("  {}", role.label())
                                    };
                                    let id_str: &'static str = match ri {
                                        0 => "pm-role-0",
                                        1 => "pm-role-1",
                                        2 => "pm-role-2",
                                        _ => "pm-role-3",
                                    };
                                    menu_row(id_str, &lbl, true, false, cx.listener(move |this, _, _, cx| {
                                        this.set_member_role(&pid_r, role, cx);
                                    }))
                                }))
                                .child(div().my_0p5().h(px(1.0)).bg(rgb(BORDER_HAIRLINE())))
                                .child(menu_row("pm-perms", "Manage Permissions...", true, false, cx.listener(|this, _, _, cx| {
                                    this.person_menu_participant_id = None;
                                    this.active_modal = ActiveModal::RoomPermissions;
                                    cx.notify();
                                })))
                                .when(!is_self, |m| {
                                    m.child(menu_row("pm-remove", "Remove Member...", true, true, cx.listener(move |this, _, _, cx| {
                                        this.person_menu_participant_id = None;
                                        this.request_destructive_confirmation(
                                            PendingDestructiveAction::RemoveMember { participant: hp_rm.clone() },
                                            cx,
                                        );
                                    })))
                                }),
                            "anim-person-menu",
                            reduced,
                        )),
                );
            }
        }

        // 9d. Shared Context Sort Popover
        if chat && self.sc_sort_menu_open {
            let placement = compute_point_menu_placement(self.overlay_anchor, 160.0, 160.0, vp, false, 8.0);
            overlay_root = overlay_root.child(
                anchored()
                    .position(placement.position)
                    .anchor(placement.anchor)
                    .snap_to_window_with_margin(px(8.0))
                    .child(with_subtle_popup_entrance(
                        div()
                            .id("deferred-sc-sort-menu")
                            .occlude()
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .w(placement.max_width)
                            .bg(rgb(BG_CANVAS()))
                            .rounded_xl()
                            .border_1()
                            .border_color(rgb(BORDER_SUBTLE()))
                            .shadow_xl()
                            .p_1p5()
                            .flex()
                            .flex_col()
                            .gap_0p5()
                            .children(SharedContextSort::ALL.into_iter().enumerate().map(|(si, s)| {
                                let active = self.shared_context_sort_mode == s;
                                let lbl = if active { format!("✓ {}", s.label()) } else { format!("  {}", s.label()) };
                                let id_str: &'static str = match si {
                                    0 => "sc-sort-0",
                                    1 => "sc-sort-1",
                                    2 => "sc-sort-2",
                                    _ => "sc-sort-3",
                                };
                                menu_row(id_str, &lbl, true, false, cx.listener(move |this, _, _, cx| {
                                    this.shared_context_sort_mode = s;
                                    this.shared_context_sort_desc = s == SharedContextSort::Newest;
                                    this.sc_sort_menu_open = false;
                                    this.persist_ui_prefs();
                                    cx.notify();
                                }))
                            })),
                        "anim-sc-sort",
                        reduced,
                    )),
            );
        }

        // 9e. Shared Context Upload Popover (Files vs Folder)
        if chat && self.sc_upload_menu_open {
            let placement = compute_point_menu_placement(self.overlay_anchor, 176.0, 110.0, vp, false, 8.0);
            overlay_root = overlay_root.child(
                anchored()
                    .position(placement.position)
                    .anchor(placement.anchor)
                    .snap_to_window_with_margin(px(8.0))
                    .child(with_subtle_popup_entrance(
                        div()
                            .id("deferred-sc-upload-menu")
                            .occlude()
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .w(placement.max_width)
                            .bg(rgb(BG_CANVAS()))
                            .rounded_xl()
                            .border_1()
                            .border_color(rgb(BORDER_SUBTLE()))
                            .shadow_xl()
                            .p_1p5()
                            .flex()
                            .flex_col()
                            .gap_0p5()
                            .child(menu_row("sc-up-files", "Upload Files...", true, false, cx.listener(|this, _, _, cx| {
                                this.sc_upload_menu_open = false;
                                this.add_direct_shared_context_files(cx);
                            })))
                            .child(menu_row("sc-up-folder", "Upload Folder...", true, false, cx.listener(|this, _, _, cx| {
                                this.add_folder_shared_context(cx);
                            }))),
                        "anim-sc-upload",
                        reduced,
                    )),
            );
        }

        // 9f. Shared Context File Action & Agent Access Popover
        if let Some(fid) = self.shared_file_menu_id.clone().filter(|_| chat) {
            if let Some(file) = self.shared_files.iter().find(|f| f.id == fid).cloned() {
                let placement = compute_point_menu_placement(self.overlay_anchor, 220.0, 320.0, vp, false, 8.0);
                let meta = self.active_room_metadata();
                let is_excluded = meta.excluded_context_file_ids.iter().any(|x| x == &fid);
                let room_ais: Vec<UiParticipant> = self
                    .participants
                    .iter()
                    .filter(|p| p.principal_type != "HUMAN" && p.principal_type != "SYSTEM")
                    .cloned()
                    .collect();
                let f_open = file.clone();
                let f_dl = file.clone();
                let fid_pin = fid.clone();
                let fid_ctx = fid.clone();
                let fid_ren = fid.clone();
                let fid_rm = fid.clone();
                let fname_rm = file.filename.clone();

                overlay_root = overlay_root.child(
                    anchored()
                        .position(placement.position)
                        .anchor(placement.anchor)
                        .snap_to_window_with_margin(px(8.0))
                        .child(with_subtle_popup_entrance(
                            div()
                                .id("deferred-sc-file-menu")
                                .occlude()
                                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                                .w(placement.max_width)
                                .max_h(placement.max_height)
                                .overflow_y_scroll()
                                .bg(rgb(BG_CANVAS()))
                                .rounded_xl()
                                .border_1()
                                .border_color(rgb(BORDER_SUBTLE()))
                                .shadow_xl()
                                .p_1p5()
                                .flex()
                                .flex_col()
                                .gap_0p5()
                                .child(div().px_2().py_1().text_xs().font_weight(FontWeight::BOLD).text_color(rgb(INK_MUTED())).truncate().child(file.filename.clone()))
                                .child(menu_row("scf-preview", "Preview File", true, false, cx.listener(move |this, _, _, cx| {
                                    this.shared_file_menu_id = None;
                                    this.open_file_viewer_shared(&f_open, cx);
                                })))
                                .child(menu_row("scf-rename", "Rename File...", true, false, cx.listener(move |this, _, _, cx| {
                                    this.open_rename_shared_file(&fid_ren, cx);
                                })))
                                .child(menu_row("scf-ctx", if is_excluded { "Include in AI Context" } else { "Exclude from AI Context" }, true, false, cx.listener(move |this, _, _, cx| {
                                    this.toggle_shared_file_context_inclusion(&fid_ctx, cx);
                                })))
                                .child(menu_row("scf-pin", if file.is_pinned { "Unpin File" } else { "Pin File" }, true, false, cx.listener(move |this, _, _, cx| {
                                    this.shared_file_menu_id = None;
                                    this.toggle_shared_file_pin(&fid_pin, cx);
                                })))
                                .child(menu_row("scf-dl", "Save Copy...", true, false, cx.listener(move |this, _, _, cx| {
                                    this.shared_file_menu_id = None;
                                    this.download_shared_file(&f_dl, cx);
                                })))
                                .when(!room_ais.is_empty(), |menu| {
                                    menu.child(div().my_0p5().h(px(1.0)).bg(rgb(BORDER_HAIRLINE())))
                                        .child(div().px_2().py_0p5().text_size(px(10.0)).text_color(rgb(INK_SUBTLE())).child("Include in desktop agent prompts"))
                                        .children(room_ais.into_iter().enumerate().map(|(ai_i, ai)| {
                                            let allowed = meta.allows_context_file_for_agent(&fid, &ai.id);
                                            let fid_acl = fid.clone();
                                            let aid_acl = ai.id.clone();
                                            div()
                                                .id(("scf-acl-row", ai_i))
                                                .cursor_pointer()
                                                .px_2p5()
                                                .py_1()
                                                .rounded_lg()
                                                .hover(|s| s.bg(rgb(BG_SUBTLE())))
                                                .flex()
                                                .items_center()
                                                .justify_between()
                                                .text_xs()
                                                .text_color(if allowed { rgb(INK_PRIMARY()) } else { rgb(INK_MUTED()) })
                                                .child(ai.display_name)
                                                .child(if allowed { "✓" } else { "○" })
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.toggle_file_agent_acl(&fid_acl, &aid_acl, cx);
                                                }))
                                        }))
                                })
                                .child(div().my_0p5().h(px(1.0)).bg(rgb(BORDER_HAIRLINE())))
                                .child(menu_row("scf-rm", "Remove File...", true, true, cx.listener(move |this, _, _, cx| {
                                    this.shared_file_menu_id = None;
                                    this.request_destructive_confirmation(
                                        PendingDestructiveAction::RemoveSharedFiles {
                                            file_ids: vec![fid_rm.clone()],
                                            summary: format!("Remove '{}' from #{} Shared Context?", fname_rm, this.active_room),
                                        },
                                        cx,
                                    );
                                }))),
                            "anim-sc-file-menu",
                            reduced,
                        )),
                );
            }
        }

        // 10. Animated Room-Created Checkmark Confirmation & Global Toast Feedback
        if let Some((created_room_name, _)) = self.room_created_banner.clone().filter(|_| chat) {
            overlay_root = overlay_root.child(
                anchored()
                    .position(point((vp.width * 0.5 - px(150.0)).max(px(16.0)), px(HEADER_HEIGHT + 8.0)))
                    .anchor(Corner::TopLeft)
                    .snap_to_window_with_margin(px(8.0))
                    .child(
                        div()
                            .id("room-created-success-banner")
                            .occlude()
                            .flex()
                            .items_center()
                            .gap_2p5()
                            .px_4()
                            .py_2p5()
                            .rounded_full()
                            .bg(rgb(0x142b1c))
                            .border_1()
                            .border_color(rgb(0x34d399))
                            .shadow_xl()
                            .child(
                                div()
                                    .size(px(22.0))
                                    .rounded_full()
                                    .bg(rgb(0x10b981))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .text_xs()
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_color(rgb(0xffffff))
                                    .child("✓")
                                    .with_animation(
                                        "room-created-check-pulse",
                                        Animation::new(std::time::Duration::from_millis(450))
                                            .with_easing(|t| 1.0 - (1.0 - t).powi(5)),
                                        |el, delta| {
                                            let s = 20.0 + (2.0 * delta);
                                            el.size(px(s))
                                        },
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_weight(gpui::FontWeight::BOLD)
                                            .text_color(rgb(0xffffff))
                                            .child("Room created successfully"),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(rgb(0xa7f3d0))
                                            .child(format!("Now in #{}", created_room_name)),
                                    ),
                            )
                            .with_animation(
                                "room-created-slide-in",
                                Animation::new(std::time::Duration::from_millis(320))
                                    .with_easing(|t| 1.0 - (1.0 - t).powi(5)),
                                |el, delta| el.mt(px((1.0 - delta) * 10.0)),
                            ),
                    ),
            );
        } else if let Some(toast) = self.toast_message.clone() {
            let is_err = toast.to_lowercase().contains("fail")
                || toast.to_lowercase().contains("error")
                || toast.to_lowercase().contains("cannot");
            overlay_root = overlay_root.child(
                anchored()
                    .position(point((vp.width * 0.5 - px(180.0)).max(px(16.0)), px(HEADER_HEIGHT + 8.0)))
                    .anchor(Corner::TopLeft)
                    .snap_to_window_with_margin(px(8.0))
                    .child(
                        div()
                            .id("global-toast-banner")
                            .occlude()
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .max_w(px(420.0))
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap_3()
                            .px_3p5()
                            .py_2()
                            .rounded_xl()
                            .bg(rgb(crate::theme::BG_TOAST(is_err)))
                            .border_1()
                            .border_color(rgb(crate::theme::BORDER_TOAST(is_err)))
                            .shadow_xl()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .min_w(px(0.0))
                                    .child(div().size(px(7.0)).rounded_full().flex_shrink_0().bg(rgb(if is_err { 0xf87171 } else { STATUS_READY_DOT })))
                                    .child(div().text_xs().text_color(rgb(crate::theme::INK_TOAST(is_err))).child(toast)),
                            )
                            .child(
                                div()
                                    .id("btn-dismiss-toast")
                                    .cursor_pointer()
                                    .text_xs()
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_color(rgb(crate::theme::INK_TOAST(is_err)))
                                    .hover(|s| s.opacity(0.75))
                                    .child("✕")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.toast_message = None;
                                        this.toast_set_at = None;
                                        cx.notify();
                                    })),
                            ),
                    ),
            );
        }

        deferred(overlay_root).with_priority(20).into_any_element()
    }
}

fn menu_row(
    id: &'static str,
    label: &str,
    enabled: bool,
    destructive: bool,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> AnyElement {
    let fg = if !enabled {
        rgb(INK_MUTED())
    } else if destructive {
        rgb(STATUS_DANGER_INK())
    } else {
        rgb(INK_SECONDARY())
    };
    let d = div()
        .id(id)
        .px_2p5()
        .py_1p5()
        .rounded_lg()
        .text_xs()
        .font_weight(if destructive && enabled { gpui::FontWeight::SEMIBOLD } else { gpui::FontWeight::MEDIUM })
        .text_color(fg)
        .child(label.to_string());
    if enabled {
        d.cursor_pointer()
            .hover(move |s| s.bg(if destructive { rgb(STATUS_DANGER_BG()) } else { rgb(BG_SUBTLE()) }))
            .on_click(on_click)
            .into_any_element()
    } else {
        d.into_any_element()
    }
}

fn workspace_mode_row(
    id: &'static str,
    icon: &'static str,
    label: &str,
    active: bool,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> AnyElement {
    div()
        .id(id)
        .cursor_pointer()
        .flex()
        .items_center()
        .justify_between()
        .gap_2()
        .px_2p5()
        .py_1p5()
        .rounded_lg()
        .bg(if active { rgba((BG_ACTIVE_ROW() << 8) | 0xff) } else { rgba(0x00000000) })
        .hover(move |s| s.bg(rgb(if active { BG_ACTIVE_ROW() } else { BG_ROW_HOVER() })))
        .child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .child(
                    crate::icons::control_icon(icon)
                        .size(px(14.0))
                        .text_color(rgb(if active { ACCENT_INK() } else { INK_MUTED() })),
                )
                .child(
                    div()
                        .text_xs()
                        .font_weight(if active { gpui::FontWeight::SEMIBOLD } else { gpui::FontWeight::MEDIUM })
                        .text_color(rgb(if active { INK_PRIMARY() } else { INK_SECONDARY() }))
                        .child(label.to_string()),
                ),
        )
        .when(active, |row| {
            row.child(
                crate::icons::control_icon("check")
                    .size(px(13.0))
                    .text_color(rgb(ACCENT_INK())),
            )
        })
        .on_click(on_click)
        .into_any_element()
}

fn composer_action_row(
    id: &'static str,
    icon: &'static str,
    label: &str,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> AnyElement {
    div()
        .id(id)
        .cursor_pointer()
        .flex()
        .items_center()
        .gap_2()
        .px_2p5()
        .py_1p5()
        .rounded_lg()
        .hover(|s| s.bg(rgb(BG_SUBTLE())))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(crate::icons::control_icon(icon).size(px(14.0)).text_color(rgb(INK_MUTED())))
        .child(
            div()
                .text_xs()
                .font_weight(gpui::FontWeight::MEDIUM)
                .text_color(rgb(INK_PRIMARY()))
                .child(label.to_string()),
        )
        .on_click(on_click)
        .into_any_element()
}

