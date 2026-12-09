use std::path::PathBuf;
use gpui::{prelude::*, *};
use crate::state::GlobalChatApp;
use crate::time::format_local_ms;
use crate::types::*;

impl GlobalChatApp {
    pub fn render_room_management_modals(&mut self, vp_w: f32, vp_h: f32, cx: &mut Context<Self>) -> impl IntoElement {
        match self.active_modal {
            ActiveModal::CreateRoom => self.render_create_or_edit_room_modal(true, false, vp_w, vp_h, cx).into_any_element(),
            ActiveModal::EditRoomName => self.render_create_or_edit_room_modal(false, true, vp_w, vp_h, cx).into_any_element(),
            ActiveModal::EditRoomDescription => self.render_create_or_edit_room_modal(false, false, vp_w, vp_h, cx).into_any_element(),
            ActiveModal::ManageRoomMembers => self.render_manage_room_members_modal(false, vp_w, vp_h, cx).into_any_element(),
            ActiveModal::ManageAiTeammates => self.render_manage_room_members_modal(true, vp_w, vp_h, cx).into_any_element(),
            ActiveModal::ConfirmDisbandRoom => self.render_confirm_disband_modal(vp_w, vp_h, cx).into_any_element(),
            ActiveModal::Inbox => self.render_inbox_modal(vp_w, vp_h, cx).into_any_element(),
            ActiveModal::ContextInspector => self.render_context_inspector_modal(vp_w, vp_h, cx).into_any_element(),
            _ => div().id("room-modal-none").into_any_element(),
        }
    }

    fn render_create_or_edit_room_modal(
        &mut self,
        is_create: bool,
        edit_name_mode: bool,
        vp_w: f32,
        vp_h: f32,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let title_str = if is_create {
            "Create New Room"
        } else if edit_name_mode {
            "Rename Room"
        } else {
            "Edit Room Description"
        };
        let avatar_opt = self.room_form_avatar.clone();
        let name_val = self.room_form_name.clone();
        let desc_val = self.room_form_desc.clone();
        let can_submit = if is_create || edit_name_mode {
            !name_val.trim().is_empty() && name_val.trim().chars().count() <= 60 && !self.room_create_in_flight
        } else {
            true
        };
        let err_banner = self.room_create_error.clone();
        let active_field = self.active_input_field;
        let target_room = self.room_modal_target.clone();
        let first_char = name_val
            .trim()
            .chars()
            .next()
            .map(|c| c.to_uppercase().to_string())
            .unwrap_or_else(|| "#".into());

        div()
            .id("room-modal-backdrop")
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .bg(gpui::rgba(crate::theme::BG_BACKDROP))
            .on_mouse_down(MouseButton::Left, cx.listener(|this, _, window, cx| {
                this.active_modal = ActiveModal::None;
                this.active_input_field = ActiveInputField::ChatMessage;
                this.room_create_error = None;
                this.room_create_in_flight = false;
                let fh = this.composer_editor.read(cx).focus_handle.clone();
                window.focus(&fh);
                cx.notify();
            }))
            .child(
                div()
                    .id("room-modal-card")
                    .occlude()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .flex()
                    .flex_col()
                    .w(px(crate::theme::modal_width(vp_w, 500.0)))
                    .max_h(px(crate::theme::modal_max_height(vp_h, 660.0)))
                    .overflow_y_scroll()
                    .p_6()
                    .rounded_2xl()
                    .bg(rgb(crate::theme::BG_ELEVATED()))
                    .border_1()
                    .border_color(rgb(crate::theme::BORDER_SUBTLE()))
                    .shadow_xl()
                    .gap_4()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(div().text_lg().font_weight(gpui::FontWeight::BOLD).text_color(rgb(crate::theme::INK_PRIMARY())).child(title_str))
                            .child(
                                div()
                                    .id("btn-close-room-modal")
                                    .cursor_pointer()
                                    .size(px(26.0))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .rounded_full()
                                    .hover(|s| s.bg(rgb(crate::theme::BG_SUBTLE())))
                                    .text_xs()
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_color(rgb(crate::theme::INK_MUTED()))
                                    .child("✕")
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.active_modal = ActiveModal::None;
                                        this.active_input_field = ActiveInputField::ChatMessage;
                                        this.room_create_error = None;
                                        this.room_create_in_flight = false;
                                        let fh = this.composer_editor.read(cx).focus_handle.clone();
                                        window.focus(&fh);
                                        cx.notify();
                                    })),
                            ),
                    )
                    .when(is_create, |card| {
                        card.child(
                            div()
                                .flex()
                                .items_center()
                                .gap_4()
                                .p_3()
                                .rounded_xl()
                                .bg(rgb(crate::theme::BG_CARD_SUBTLE()))
                                .border_1()
                                .border_color(rgb(crate::theme::BORDER_SUBTLE()))
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .size(px(56.0))
                                        .rounded_xl()
                                        .overflow_hidden()
                                        .bg(rgb(crate::theme::BG_ACTIVE_ROW()))
                                        .border_1()
                                        .border_color(rgb(0xc7d7cc))
                                        .child(match &avatar_opt {
                                            Some(p) if PathBuf::from(p).exists() => gpui::img(PathBuf::from(p))
                                                .size(px(56.0))
                                                .rounded_xl()
                                                .into_any_element(),
                                            _ => div()
                                                .text_lg()
                                                .font_weight(gpui::FontWeight::BOLD)
                                                .text_color(rgb(crate::theme::ACCENT_PRIMARY()))
                                                .child(first_char.clone())
                                                .into_any_element(),
                                        }),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .gap_1p5()
                                        .child(div().text_xs().font_weight(gpui::FontWeight::SEMIBOLD).text_color(rgb(crate::theme::INK_PRIMARY())).child("Room Picture (Optional)"))
                                        .child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .gap_2()
                                                .child(
                                                    div()
                                                        .id("btn-pick-room-avatar")
                                                        .cursor_pointer()
                                                        .px_2p5()
                                                        .py_1()
                                                        .rounded_lg()
                                                        .bg(rgb(crate::theme::BG_ELEVATED()))
                                                        .border_1()
                                                        .border_color(rgb(crate::theme::BORDER_DEFAULT()))
                                                        .hover(|s| s.bg(rgb(crate::theme::BG_SUBTLE())))
                                                        .text_xs()
                                                        .font_weight(gpui::FontWeight::MEDIUM)
                                                        .text_color(rgb(crate::theme::INK_PRIMARY()))
                                                        .child(if avatar_opt.is_some() { "Change Picture" } else { "Choose Picture" })
                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                            this.pick_room_picture_native(None, cx);
                                                        })),
                                                )
                                                .when(avatar_opt.is_some(), |row| {
                                                    row.child(
                                                        div()
                                                            .id("btn-rm-room-avatar")
                                                            .cursor_pointer()
                                                            .px_2p5()
                                                            .py_1()
                                                            .rounded_lg()
                                                            .bg(rgb(crate::theme::STATUS_DANGER_BG()))
                                                            .border_1()
                                                            .border_color(rgb(crate::theme::STATUS_DANGER_BORDER()))
                                                            .hover(|s| s.bg(rgb(crate::theme::STATUS_DANGER_BG())))
                                                            .text_xs()
                                                            .text_color(rgb(crate::theme::STATUS_DANGER_INK()))
                                                            .child("Remove")
                                                            .on_click(cx.listener(|this, _, _, cx| {
                                                                this.room_form_avatar = None;
                                                                cx.notify();
                                                            })),
                                                    )
                                                }),
                                        ),
                                ),
                        )
                    })
                    .when(is_create || edit_name_mode, |card| {
                        let focused = active_field == ActiveInputField::ModalRoomName;
                        card.child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_1()
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .child(div().text_xs().font_weight(gpui::FontWeight::SEMIBOLD).text_color(rgb(crate::theme::INK_BODY())).child("Room Name *"))
                                        .child(div().text_xs().text_color(if name_val.trim().chars().count() > 60 { rgb(crate::theme::STATUS_DANGER_INK()) } else { rgb(crate::theme::INK_SUBTLE()) }).child(format!("{}/60", name_val.trim().chars().count()))),
                                )
                                .child(
                                    div()
                                        .id("input-room-name")
                                        .cursor_text()
                                        .px_3()
                                        .py_2()
                                        .rounded_xl()
                                        .bg(rgb(crate::theme::BG_CARD_SUBTLE()))
                                        .border_1()
                                        .border_color(if focused { rgb(crate::theme::ACCENT_PRIMARY()) } else { rgb(crate::theme::BORDER_DEFAULT()) })
                                        .text_sm()
                                        .text_color(if name_val.is_empty() { rgb(crate::theme::INK_SUBTLE()) } else { rgb(crate::theme::INK_PRIMARY()) })
                                        .child(if name_val.is_empty() {
                                            "e.g. Engineering War Room".to_string()
                                        } else if focused {
                                            format!("{}|", name_val)
                                        } else {
                                            name_val.clone()
                                        })
                                        .on_click(cx.listener(|this, _, window, cx| {
                                            this.active_input_field = ActiveInputField::ModalRoomName;
                                            window.focus(&this.focus_handle);
                                            cx.notify();
                                        })),
                                ),
                        )
                    })
                    .when(is_create || !edit_name_mode, |card| {
                        let focused = active_field == ActiveInputField::ModalRoomDescription;
                        card.child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_1()
                                .child(div().text_xs().font_weight(gpui::FontWeight::SEMIBOLD).text_color(rgb(crate::theme::INK_BODY())).child("Description (Optional)"))
                                .child(
                                    div()
                                        .id("input-room-desc")
                                        .cursor_text()
                                        .px_3()
                                        .py_2()
                                        .rounded_xl()
                                        .bg(rgb(crate::theme::BG_CARD_SUBTLE()))
                                        .border_1()
                                        .border_color(if focused { rgb(crate::theme::ACCENT_PRIMARY()) } else { rgb(crate::theme::BORDER_DEFAULT()) })
                                        .text_sm()
                                        .text_color(if desc_val.is_empty() { rgb(crate::theme::INK_SUBTLE()) } else { rgb(crate::theme::INK_PRIMARY()) })
                                        .child(if desc_val.is_empty() {
                                            "What is this room focused on?".to_string()
                                        } else if focused {
                                            format!("{}|", desc_val)
                                        } else {
                                            desc_val.clone()
                                        })
                                        .on_click(cx.listener(|this, _, window, cx| {
                                            this.active_input_field = ActiveInputField::ModalRoomDescription;
                                            window.focus(&this.focus_handle);
                                            cx.notify();
                                        })),
                                ),
                        )
                    })
                    .when(!is_create && !edit_name_mode, |card| {
                        let tr = target_room.clone().unwrap_or_default();
                        card.child(div().text_xs().text_color(rgb(crate::theme::INK_MUTED())).child(format!("Editing metadata for room #{}", tr)))
                    })
                    .when_some(err_banner, |card, err| {
                        card.child(
                            div()
                                .id("room-modal-inline-error")
                                .px_3()
                                .py_2()
                                .rounded_xl()
                                .bg(rgb(crate::theme::STATUS_DANGER_BG()))
                                .border_1()
                                .border_color(rgb(crate::theme::STATUS_DANGER_BORDER()))
                                .text_xs()
                                .text_color(rgb(crate::theme::STATUS_DANGER_INK()))
                                .child(err),
                        )
                    })
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_end()
                            .gap_2()
                            .pt_1()
                            .child(
                                div()
                                    .id("btn-cancel-room-modal")
                                    .cursor_pointer()
                                    .px_4()
                                    .py_2()
                                    .rounded_xl()
                                    .bg(rgb(crate::theme::BG_SUBTLE()))
                                    .hover(|s| s.bg(rgb(crate::theme::BORDER_SUBTLE())))
                                    .text_xs()
                                    .font_weight(gpui::FontWeight::MEDIUM)
                                    .text_color(rgb(crate::theme::INK_BODY()))
                                    .child("Cancel")
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.active_modal = ActiveModal::None;
                                        this.active_input_field = ActiveInputField::ChatMessage;
                                        this.room_create_error = None;
                                        this.room_create_in_flight = false;
                                        let fh = this.composer_editor.read(cx).focus_handle.clone();
                                        window.focus(&fh);
                                        cx.notify();
                                    })),
                            )
                            .child(
                                div()
                                    .id("btn-confirm-room-modal")
                                    .cursor_pointer()
                                    .px_4()
                                    .py_2()
                                    .rounded_xl()
                                    .bg(if can_submit { rgb(crate::theme::ACCENT_PRIMARY()) } else { rgb(crate::theme::INK_SUBTLE()) })
                                    .hover(|s| s.bg(if can_submit { rgb(crate::theme::ACCENT_PRIMARY_HOVER()) } else { rgb(crate::theme::INK_SUBTLE()) }))
                                    .text_xs()
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_color(rgb(0xffffff))
                                    .child(if self.room_create_in_flight {
                                        "Creating..."
                                    } else if is_create {
                                        "Create Room"
                                    } else {
                                        "Save Changes"
                                    })
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        if is_create {
                                            this.confirm_create_room(cx);
                                        } else {
                                            this.confirm_edit_room_details(edit_name_mode, cx);
                                        }
                                        if this.active_modal == ActiveModal::None {
                                            let fh = this.composer_editor.read(cx).focus_handle.clone();
                                            window.focus(&fh);
                                        }
                                    })),
                            ),
                    ),
            )
    }

    fn render_manage_room_members_modal(&mut self, ai_only: bool, vp_w: f32, vp_h: f32, cx: &mut Context<Self>) -> impl IntoElement {
        let room_title = self.room_modal_target.clone().unwrap_or_else(|| self.active_room.clone());
        let is_owner = self.is_room_owner(&room_title);
        let members: Vec<UiParticipant> = self
            .participants
            .iter()
            .filter(|p| {
                if ai_only {
                    p.principal_type != "HUMAN" && p.principal_type != "SYSTEM"
                } else {
                    true
                }
            })
            .cloned()
            .collect();
        let connected_locals = self.connected_local_models.clone();

        div()
            .id("manage-room-backdrop")
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .bg(gpui::rgba(crate::theme::BG_BACKDROP))
            .on_mouse_down(MouseButton::Left, cx.listener(|this, _, window, cx| {
                this.active_modal = ActiveModal::None;
                let fh = this.composer_editor.read(cx).focus_handle.clone();
                window.focus(&fh);
                cx.notify();
            }))
            .child(
                div()
                    .id("manage-room-card")
                    .occlude()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .flex()
                    .flex_col()
                    .w(px(crate::theme::modal_width(vp_w, 540.0)))
                    .max_h(px(crate::theme::modal_max_height(vp_h, 620.0)))
                    .overflow_y_scroll()
                    .p_6()
                    .rounded_2xl()
                    .bg(rgb(crate::theme::BG_ELEVATED()))
                    .border_1()
                    .border_color(rgb(crate::theme::BORDER_SUBTLE()))
                    .shadow_xl()
                    .gap_4()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_lg()
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_color(rgb(crate::theme::INK_PRIMARY()))
                                    .child(if ai_only {
                                        format!("AI Teammates in #{}", room_title)
                                    } else {
                                        format!("Manage #{}", room_title)
                                    }),
                            )
                            .child(
                                div()
                                    .id("btn-close-manage-room")
                                    .cursor_pointer()
                                    .size(px(26.0))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .rounded_full()
                                    .hover(|s| s.bg(rgb(crate::theme::BG_SUBTLE())))
                                    .text_xs()
                                    .text_color(rgb(crate::theme::INK_MUTED()))
                                    .child("✕")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.active_modal = ActiveModal::None;
                                        cx.notify();
                                    })),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .id("btn-manage-add-human")
                                    .cursor_pointer()
                                    .px_3()
                                    .py_1p5()
                                    .rounded_lg()
                                    .bg(rgb(crate::theme::ACCENT_SOFT_BG()))
                                    .border_1()
                                    .border_color(rgb(crate::theme::STATUS_READY_BORDER()))
                                    .text_xs()
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_color(rgb(crate::theme::ACCENT_INK()))
                                    .child("+ Invite Human")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.active_modal = ActiveModal::Invite;
                                        this.invite_step = InviteStep::HumanTeammate;
                                        cx.notify();
                                    })),
                            )
                            .child(
                                div()
                                    .id("btn-manage-add-ai")
                                    .cursor_pointer()
                                    .px_3()
                                    .py_1p5()
                                    .rounded_lg()
                                    .bg(rgb(crate::theme::ACCENT_SOFT_BG()))
                                    .border_1()
                                    .border_color(rgb(crate::theme::STATUS_READY_BORDER()))
                                    .text_xs()
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_color(rgb(crate::theme::ACCENT_INK()))
                                    .child("+ Add AI Teammate")
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.active_modal = ActiveModal::Invite;
                                        this.invite_step = InviteStep::AiTeammate;
                                        this.ai_subtab = AiSubTab::LocalEndpoint;
                                        window.focus(&this.focus_handle);
                                        cx.notify();
                                    })),
                            )
                            .child(
                                div()
                                    .id("btn-manage-toggle-ais")
                                    .cursor_pointer()
                                    .px_3()
                                    .py_1p5()
                                    .rounded_lg()
                                    .bg(rgb(crate::theme::BG_SUBTLE()))
                                    .text_xs()
                                    .font_weight(gpui::FontWeight::MEDIUM)
                                    .text_color(rgb(crate::theme::INK_BODY()))
                                    .child(if ai_only { "Show All Members" } else { "Filter AIs Only" })
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.active_modal = if ai_only {
                                            ActiveModal::ManageRoomMembers
                                        } else {
                                            ActiveModal::ManageAiTeammates
                                        };
                                        cx.notify();
                                    })),
                            ),
                    )
                    .when(ai_only && !connected_locals.is_empty(), |card| {
                        let mut strip = div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap_1p5()
                            .p_2()
                            .rounded_xl()
                            .bg(rgb(crate::theme::BG_CALLOUT()))
                            .border_1()
                            .border_color(rgb(crate::theme::BORDER_SUBTLE()))
                            .child(div().text_xs().font_weight(gpui::FontWeight::SEMIBOLD).text_color(rgb(crate::theme::INK_SECONDARY())).child("Quick-add local model:"));
                        for (l_idx, prof) in connected_locals.iter().enumerate() {
                            let pid = prof.id.clone();
                            let in_room = members.iter().any(|m| m.id == pid || m.handle.eq_ignore_ascii_case(&prof.handle));
                            strip = strip.child(
                                div()
                                    .id(("manage-quick-local", l_idx))
                                    .cursor_pointer()
                                    .px_2()
                                    .py_0p5()
                                    .rounded_md()
                                    .bg(if in_room { rgb(crate::theme::ACCENT_SOFT_BG()) } else { rgb(crate::theme::BG_ELEVATED()) })
                                    .border_1()
                                    .border_color(if in_room { rgb(crate::theme::STATUS_READY_BORDER()) } else { rgb(crate::theme::BORDER_STRONG()) })
                                    .text_xs()
                                    .text_color(if in_room { rgb(crate::theme::ACCENT_INK()) } else { rgb(crate::theme::INK_PRIMARY()) })
                                    .child(if in_room { format!("✓ {}", prof.display_name) } else { format!("+ {}", prof.display_name) })
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.add_local_profile_to_room(&pid, cx);
                                    })),
                            );
                        }
                        card.child(strip)
                    })
                    .child(
                        div()
                            .id("manage-members-scroll")
                            .flex_1()
                            .min_h(px(120.0))
                            .max_h(px(360.0))
                            .overflow_y_scroll()
                            .flex()
                            .flex_col()
                            .gap_2()
                            .children(members.into_iter().enumerate().map(|(idx, p)| {
                                let is_self = crate::persistence::is_self_participant(&p);
                                let is_ai = p.principal_type != "HUMAN";
                                let p_rem = p.clone();
                                div()
                                    .id(("manage-member-row", idx))
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .p_2p5()
                                    .rounded_xl()
                                    .bg(rgb(crate::theme::BG_CARD_SUBTLE()))
                                    .border_1()
                                    .border_color(rgb(crate::theme::BORDER_SUBTLE()))
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap_2p5()
                                            .child(div().text_sm().child(if is_ai { "✦" } else { "👤" }))
                                            .child(
                                                div()
                                                    .flex()
                                                    .flex_col()
                                                    .child(div().text_xs().font_weight(gpui::FontWeight::BOLD).text_color(rgb(crate::theme::INK_PRIMARY())).child(p.display_name.clone()))
                                                    .child(div().text_xs().text_color(rgb(crate::theme::INK_MUTED())).child(format!("{} • {}", p.handle, p.role_title))),
                                            ),
                                    )
                                    .child(if is_self {
                                        div().px_2().py_0p5().rounded_md().bg(rgb(crate::theme::STATUS_READY_BG())).text_xs().font_weight(gpui::FontWeight::BOLD).text_color(rgb(crate::theme::STATUS_READY_INK())).child("Owner").into_any_element()
                                    } else if is_owner {
                                        div()
                                            .id(("btn-remove-member", idx))
                                            .cursor_pointer()
                                            .px_2p5()
                                            .py_1()
                                            .rounded_lg()
                                            .bg(rgb(crate::theme::STATUS_DANGER_BG()))
                                            .border_1()
                                            .border_color(rgb(crate::theme::STATUS_DANGER_BORDER()))
                                            .hover(|s| s.bg(rgb(crate::theme::STATUS_DANGER_BG())))
                                            .text_xs()
                                            .text_color(rgb(crate::theme::STATUS_DANGER_INK()))
                                            .child("Remove")
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                let note = UiMessage {
                                                    id: format!("sys-rm-{}", crate::time::uuid_simple()),
                                                    sender: "System".into(),
                                                    sender_type: "SYSTEM".into(),
                                                    badge: "SYSTEM".into(),
                                                    role_subtitle: "Membership".into(),
                                                    text: format!("Removed {} from #{}.", p_rem.display_name, this.active_room),
                                                    timestamp: crate::time::current_timestamp(),
                                                    ..Default::default()
                                                };
                                                this.remove_and_persist_participant(&p_rem, Some(note));
                                                cx.notify();
                                            }))
                                            .into_any_element()
                                    } else {
                                        div().into_any_element()
                                    })
                            })),
                    ),
            )
    }

    fn render_confirm_disband_modal(&mut self, vp_w: f32, vp_h: f32, cx: &mut Context<Self>) -> impl IntoElement {
        let target = self.room_modal_target.clone().unwrap_or_else(|| self.active_room.clone());
        div()
            .id("disband-modal-backdrop")
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .bg(gpui::rgba(crate::theme::BG_BACKDROP))
            .on_mouse_down(MouseButton::Left, cx.listener(|this, _, window, cx| {
                this.active_modal = ActiveModal::None;
                let fh = this.composer_editor.read(cx).focus_handle.clone();
                window.focus(&fh);
                cx.notify();
            }))
            .child(
                div()
                    .id("disband-modal-card")
                    .occlude()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .flex()
                    .flex_col()
                    .w(px(crate::theme::modal_width(vp_w, 440.0)))
                    .max_h(px(crate::theme::modal_max_height(vp_h, 480.0)))
                    .p_6()
                    .rounded_2xl()
                    .bg(rgb(crate::theme::BG_ELEVATED()))
                    .border_1()
                    .border_color(rgb(crate::theme::STATUS_DANGER_BORDER()))
                    .shadow_xl()
                    .gap_4()
                    .child(div().text_lg().font_weight(gpui::FontWeight::BOLD).text_color(rgb(crate::theme::STATUS_DANGER_INK())).child(format!("Disband #{}?", target)))
                    .child(div().text_sm().text_color(rgb(crate::theme::INK_SECONDARY())).child("Disbanding removes this group room from active channels and archives its conversation state. This action cannot be undone from the sidebar."))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_end()
                            .gap_2()
                            .child(
                                div()
                                    .id("btn-cancel-disband")
                                    .cursor_pointer()
                                    .px_4()
                                    .py_2()
                                    .rounded_xl()
                                    .bg(rgb(crate::theme::BG_SUBTLE()))
                                    .hover(|s| s.bg(rgb(crate::theme::BORDER_SUBTLE())))
                                    .text_xs()
                                    .font_weight(gpui::FontWeight::MEDIUM)
                                    .text_color(rgb(crate::theme::INK_BODY()))
                                    .child("Cancel")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.active_modal = ActiveModal::None;
                                        cx.notify();
                                    })),
                            )
                            .child(
                                div()
                                    .id("btn-confirm-disband")
                                    .cursor_pointer()
                                    .px_4()
                                    .py_2()
                                    .rounded_xl()
                                    .bg(rgb(0xdc2626))
                                    .hover(|s| s.bg(rgb(crate::theme::STATUS_DANGER_INK())))
                                    .text_xs()
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_color(rgb(0xffffff))
                                    .child("Disband Room")
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.leave_or_disband_room(&target, true, cx);
                                    })),
                            ),
                    ),
            )
    }

    fn render_inbox_modal(&mut self, vp_w: f32, vp_h: f32, cx: &mut Context<Self>) -> impl IntoElement {
        let unread_cnt = self.inbox_unread_count();
        let filter_unread = self.inbox_filter_unread;
        let items: Vec<InboxItem> = self
            .inbox_items
            .iter()
            .filter(|n| !n.is_dismissed && (!filter_unread || !n.is_read))
            .cloned()
            .collect();

        div()
            .id("inbox-modal-backdrop")
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .bg(gpui::rgba(crate::theme::BG_BACKDROP))
            .on_mouse_down(MouseButton::Left, cx.listener(|this, _, window, cx| {
                this.active_modal = ActiveModal::None;
                let fh = this.composer_editor.read(cx).focus_handle.clone();
                window.focus(&fh);
                cx.notify();
            }))
            .child(
                div()
                    .id("inbox-modal-card")
                    .occlude()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .flex()
                    .flex_col()
                    .w(px(crate::theme::modal_width(vp_w, 640.0)))
                    .max_h(px(crate::theme::modal_max_height(vp_h, 660.0)))
                    .overflow_y_scroll()
                    .p_6()
                    .rounded_2xl()
                    .bg(rgb(crate::theme::BG_ELEVATED()))
                    .border_1()
                    .border_color(rgb(crate::theme::BORDER_SUBTLE()))
                    .shadow_xl()
                    .gap_4()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2p5()
                                    .child(div().text_lg().child("📥"))
                                    .child(div().text_lg().font_weight(gpui::FontWeight::BOLD).text_color(rgb(crate::theme::INK_PRIMARY())).child("Inbox"))
                                    .when(unread_cnt > 0, |h| {
                                        h.child(
                                            div()
                                                .px_2()
                                                .py_0p5()
                                                .rounded_full()
                                                .bg(rgb(crate::theme::ACCENT_SOFT_BG()))
                                                .text_xs()
                                                .font_weight(gpui::FontWeight::BOLD)
                                                .text_color(rgb(crate::theme::ACCENT_INK()))
                                                .child(format!("{} unread", unread_cnt)),
                                        )
                                    }),
                            )
                            .child(
                                div()
                                    .id("btn-close-inbox")
                                    .cursor_pointer()
                                    .size(px(28.0))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .rounded_full()
                                    .hover(|s| s.bg(rgb(crate::theme::BG_SUBTLE())))
                                    .text_xs()
                                    .text_color(rgb(crate::theme::INK_MUTED()))
                                    .child("✕")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.active_modal = ActiveModal::None;
                                        cx.notify();
                                    })),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(
                                        div()
                                            .id("btn-inbox-filter-all")
                                            .cursor_pointer()
                                            .px_3()
                                            .py_1()
                                            .rounded_lg()
                                            .bg(if !filter_unread { rgb(crate::theme::ACCENT_PRIMARY()) } else { rgb(crate::theme::BG_SUBTLE()) })
                                            .text_xs()
                                            .font_weight(gpui::FontWeight::SEMIBOLD)
                                            .text_color(if !filter_unread { rgb(crate::theme::BG_CANVAS()) } else { rgb(crate::theme::INK_SECONDARY()) })
                                            .child("All")
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.inbox_filter_unread = false;
                                                cx.notify();
                                            })),
                                    )
                                    .child(
                                        div()
                                            .id("btn-inbox-filter-unread")
                                            .cursor_pointer()
                                            .px_3()
                                            .py_1()
                                            .rounded_lg()
                                            .bg(if filter_unread { rgb(crate::theme::ACCENT_PRIMARY()) } else { rgb(crate::theme::BG_SUBTLE()) })
                                            .text_xs()
                                            .font_weight(gpui::FontWeight::SEMIBOLD)
                                            .text_color(if filter_unread { rgb(crate::theme::BG_CANVAS()) } else { rgb(crate::theme::INK_SECONDARY()) })
                                            .child("Unread")
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.inbox_filter_unread = true;
                                                cx.notify();
                                            })),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(
                                        div()
                                            .id("btn-inbox-mark-all-read")
                                            .cursor_pointer()
                                            .px_2p5()
                                            .py_1()
                                            .rounded_lg()
                                            .bg(rgb(crate::theme::BG_CARD_SUBTLE()))
                                            .border_1()
                                            .border_color(rgb(crate::theme::BORDER_SUBTLE()))
                                            .hover(|s| s.bg(rgb(crate::theme::BG_SUBTLE())))
                                            .text_xs()
                                            .text_color(rgb(crate::theme::INK_BODY()))
                                            .child("Mark all read")
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.mark_all_inbox_read(cx);
                                            })),
                                    )
                                    .child(
                                        div()
                                            .id("btn-inbox-clear-read")
                                            .cursor_pointer()
                                            .px_2p5()
                                            .py_1()
                                            .rounded_lg()
                                            .bg(rgb(crate::theme::BG_CARD_SUBTLE()))
                                            .border_1()
                                            .border_color(rgb(crate::theme::BORDER_SUBTLE()))
                                            .hover(|s| s.bg(rgb(crate::theme::BG_SUBTLE())))
                                            .text_xs()
                                            .text_color(rgb(crate::theme::INK_MUTED()))
                                            .child("Clear read")
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.clear_read_inbox_items(cx);
                                            })),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .id("inbox-items-scroll")
                            .flex_1()
                            .min_h(px(180.0))
                            .max_h(px(460.0))
                            .overflow_y_scroll()
                            .flex()
                            .flex_col()
                            .gap_2()
                            .when(items.is_empty(), |box_el| {
                                box_el.child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .items_center()
                                        .justify_center()
                                        .py_12()
                                        .gap_1p5()
                                        .rounded_xl()
                                        .bg(rgb(crate::theme::BG_CARD_SUBTLE()))
                                        .child(div().text_xl().child("📭"))
                                        .child(div().text_sm().font_weight(gpui::FontWeight::BOLD).text_color(rgb(crate::theme::INK_BODY())).child(if filter_unread { "No unread notifications" } else { "Inbox is clear" }))
                                        .child(div().text_xs().text_color(rgb(crate::theme::INK_SUBTLE())).child("Mentions, DMs, AI updates, and invites will appear here.")),
                                )
                            })
                            .children(items.into_iter().enumerate().map(|(idx, item)| {
                                let id_nav = item.id.clone();
                                let id_toggle = item.id.clone();
                                let id_dismiss = item.id.clone();
                                let (cat_bg, cat_fg) = match item.category.as_str() {
                                    "DM" => (rgb(crate::theme::STATUS_INFO_BG()), rgb(crate::theme::STATUS_INFO_INK())),
                                    "MENTION" => (rgb(crate::theme::STATUS_WARN_BG()), rgb(crate::theme::STATUS_WARN_INK())),
                                    "INVITE" => (rgb(crate::theme::ACCENT_SOFT_BG()), rgb(crate::theme::ACCENT_INK())),
                                    _ => (rgb(crate::theme::STATUS_READY_BG()), rgb(crate::theme::STATUS_READY_INK())),
                                };
                                div()
                                    .id(("inbox-row", idx))
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .gap_3()
                                    .p_3()
                                    .rounded_xl()
                                    .cursor_pointer()
                                    .bg(if item.is_read { rgb(crate::theme::BG_ELEVATED()) } else { rgb(crate::theme::ACCENT_SOFT_BG()) })
                                    .border_1()
                                    .border_color(if item.is_read { rgb(crate::theme::BORDER_SUBTLE()) } else { rgb(crate::theme::STATUS_READY_BORDER()) })
                                    .hover(|s| s.bg(rgb(crate::theme::BG_CARD_SUBTLE())))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.navigate_to_inbox_item(&id_nav, cx);
                                    }))
                                    .child(
                                        div()
                                            .flex_1()
                                            .flex()
                                            .flex_col()
                                            .gap_1()
                                            .child(
                                                div()
                                                    .flex()
                                                    .items_center()
                                                    .gap_2()
                                                    .when(!item.is_read, |r| r.child(div().size(px(7.0)).rounded_full().bg(rgb(0x16a34a))))
                                                    .child(div().px_1p5().py_0p5().rounded_md().bg(cat_bg).text_xs().font_weight(gpui::FontWeight::BOLD).text_color(cat_fg).child(item.category.clone()))
                                                    .child(div().text_xs().font_weight(gpui::FontWeight::BOLD).text_color(rgb(crate::theme::INK_PRIMARY())).child(item.title.clone()))
                                                    .child(div().text_xs().text_color(rgb(crate::theme::INK_SUBTLE())).child(format_local_ms(item.created_at_ms))),
                                            )
                                            .child(div().text_xs().text_color(rgb(crate::theme::INK_SECONDARY())).child(item.preview.clone())),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap_1()
                                            .child(
                                                div()
                                                    .id(("btn-inbox-read-toggle", idx))
                                                    .cursor_pointer()
                                                    .px_2()
                                                    .py_1()
                                                    .rounded_md()
                                                    .hover(|s| s.bg(rgb(crate::theme::BORDER_SUBTLE())))
                                                    .text_xs()
                                                    .text_color(rgb(crate::theme::INK_SECONDARY()))
                                                    .child(if item.is_read { "Unread" } else { "Read" })
                                                    .on_click(cx.listener(move |this, _, _, cx| {
                                                        cx.stop_propagation();
                                                        this.toggle_inbox_item_read(&id_toggle, cx);
                                                    })),
                                            )
                                            .child(
                                                div()
                                                    .id(("btn-inbox-dismiss", idx))
                                                    .cursor_pointer()
                                                    .px_2()
                                                    .py_1()
                                                    .rounded_md()
                                                    .hover(|s| s.bg(rgb(crate::theme::STATUS_DANGER_BG())))
                                                    .text_xs()
                                                    .text_color(rgb(crate::theme::INK_SUBTLE()))
                                                    .hover(|s| s.text_color(rgb(crate::theme::STATUS_DANGER_INK())))
                                                    .child("✕")
                                                    .on_click(cx.listener(move |this, _, _, cx| {
                                                        cx.stop_propagation();
                                                        this.dismiss_inbox_item(&id_dismiss, cx);
                                                    })),
                                            ),
                                    )
                            })),
                    ),
            )
    }

    fn render_context_inspector_modal(&mut self, vp_w: f32, vp_h: f32, cx: &mut Context<Self>) -> impl IntoElement {
        let Some((rid, pid, disp)) = self.context_inspector_target.clone() else {
            return div().id("ctx-insp-empty").into_any_element();
        };
        let key = crate::conversation_memory::WebConversationRecord::make_key(&rid, &pid);
        let local_snap = self.local_memory_snapshots.get(&key).cloned();
        let web_rec = self.web_conversation_sessions.get(&key).cloned();

        div()
            .id("modal-backdrop-ctx-inspector")
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .bg(gpui::rgba(crate::theme::BG_BACKDROP))
            .on_mouse_down(MouseButton::Left, cx.listener(|this, _, window, cx| {
                this.active_modal = ActiveModal::None;
                let fh = this.composer_editor.read(cx).focus_handle.clone();
                window.focus(&fh);
                cx.notify();
            }))
            .child(
                div()
                    .id("modal-card-ctx-inspector")
                    .occlude()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .flex()
                    .flex_col()
                    .w(px(crate::theme::modal_width(vp_w, 620.0)))
                    .max_h(px(crate::theme::modal_max_height(vp_h, 680.0)))
                    .overflow_y_scroll()
                    .p_5()
                    .rounded_2xl()
                    .bg(rgb(crate::theme::BG_ELEVATED()))
                    .border_1()
                    .border_color(rgb(crate::theme::BORDER_SUBTLE()))
                    .shadow_xl()
                    .gap_3()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .child(div().text_sm().font_weight(gpui::FontWeight::BOLD).text_color(rgb(crate::theme::INK_PRIMARY())).child(format!("Context & Memory — {}", disp)))
                                    .child(div().text_xs().text_color(rgb(crate::theme::INK_MUTED())).child(format!("Isolated Room Scope: #{} ({})", self.active_room, rid))),
                            )
                            .child(
                                div()
                                    .id("btn-close-ctx-inspector")
                                    .cursor_pointer()
                                    .px_2()
                                    .py_1()
                                    .rounded_md()
                                    .hover(|s| s.bg(rgb(crate::theme::BG_SUBTLE())))
                                    .text_xs()
                                    .text_color(rgb(crate::theme::INK_MUTED()))
                                    .child("✕")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.active_modal = ActiveModal::None;
                                        cx.notify();
                                    })),
                            ),
                    )
                    .when_some(web_rec.clone(), |panel, wr| {
                        panel.child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_1p5()
                                .p_3()
                                .rounded_xl()
                                .bg(rgb(crate::theme::BG_CALLOUT()))
                                .border_1()
                                .border_color(rgb(crate::theme::BORDER_SUBTLE()))
                                .child(div().text_xs().font_weight(gpui::FontWeight::BOLD).text_color(rgb(crate::theme::INK_PRIMARY())).child("Isolated Web Conversation Session"))
                                .child(div().text_xs().text_color(rgb(crate::theme::INK_BODY())).child(format!("Provider: {} • Epoch #{} • Turns: {}", wr.provider, wr.active_epoch, wr.turn_count)))
                                .child(div().text_xs().text_color(rgb(crate::theme::INK_BODY())).child(format!("Estimated Tokens: {} / {} rollover limit", wr.estimated_tokens, wr.rollover_threshold_tokens)))
                                .child(div().text_xs().text_color(rgb(crate::theme::INK_SECONDARY())).child(format!("Provider Thread URL: {}", if wr.provider_thread_url.is_empty() { "(pending first turn)".into() } else { wr.provider_thread_url.clone() })))
                                .child(div().text_xs().text_color(rgb(crate::theme::INK_SECONDARY())).child(format!("Dedicated Tab Target ID: {}", if wr.cdp_target_id.is_empty() { "(assigned on demand)".into() } else { wr.cdp_target_id.clone() })))
                                .when(!wr.last_summary_text.is_empty(), |b| {
                                    b.child(div().text_xs().text_color(rgb(crate::theme::INK_BODY())).p_2().rounded_md().bg(rgb(crate::theme::BG_ELEVATED())).border_1().border_color(rgb(crate::theme::BORDER_SUBTLE())).child(wr.last_summary_text))
                                }),
                        )
                    })
                    .when_some(local_snap.clone(), |panel, snap| {
                        panel.child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_1p5()
                                .p_3()
                                .rounded_xl()
                                .bg(rgb(crate::theme::ACCENT_SOFT_BG()))
                                .border_1()
                                .border_color(rgb(crate::theme::STATUS_READY_BORDER()))
                                .child(div().text_xs().font_weight(gpui::FontWeight::BOLD).text_color(rgb(crate::theme::STATUS_READY_INK())).child(format!("4-Exchange Rolling Memory + Persistent Markdown (v{})", snap.metadata.version)))
                                .child(div().text_xs().text_color(rgb(crate::theme::ACCENT_INK())).child(format!("Retained verbatim exchanges: {} | Total seen: {} | Last compacted seq: #{}", snap.metadata.retained_recent_exchanges, snap.metadata.total_exchanges_seen, snap.metadata.last_summarized_seq)))
                                .child(div().text_xs().text_color(rgb(crate::theme::INK_SECONDARY())).child(format!("Markdown file: {}", snap.summary_path)))
                                .child(
                                    div()
                                        .id("ctx-summary-scroll")
                                        .max_h(px(280.0))
                                        .overflow_y_scroll()
                                        .p_2()
                                        .rounded_lg()
                                        .bg(rgb(crate::theme::BG_ELEVATED()))
                                        .border_1()
                                        .border_color(rgb(crate::theme::ACCENT_SOFT_BG()))
                                        .text_xs()
                                        .text_color(rgb(crate::theme::INK_BODY()))
                                        .child(snap.summary_md),
                                ),
                        )
                    })
                    .when(local_snap.is_none() && web_rec.is_none(), |panel| {
                        panel.child(
                            div()
                                .p_4()
                                .rounded_xl()
                                .bg(rgb(crate::theme::BG_CARD_SUBTLE()))
                                .text_xs()
                                .text_color(rgb(crate::theme::INK_MUTED()))
                                .child("No exchanges have triggered persistent compaction or thread creation for this room+agent yet. Recent turns (latest 4 exchanges) remain in active room memory automatically."),
                        )
                    }),
            )
            .into_any_element()
    }
}

