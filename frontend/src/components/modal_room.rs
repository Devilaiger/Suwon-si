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
            ActiveModal::PromptLibrary => self.render_prompt_library_modal(vp_w, vp_h, cx).into_any_element(),
            ActiveModal::Documents => self.render_documents_modal(vp_w, vp_h, cx).into_any_element(),
            ActiveModal::History => self.render_history_modal(vp_w, vp_h, cx).into_any_element(),
            ActiveModal::AgentConfig => self.render_agent_config_modal(vp_w, vp_h, cx).into_any_element(),
            ActiveModal::RoomPermissions => self.render_room_permissions_modal(vp_w, vp_h, cx).into_any_element(),
            ActiveModal::RenameSharedFile => self.render_rename_shared_file_modal(vp_w, vp_h, cx).into_any_element(),
            ActiveModal::ConfirmAction => self.render_confirm_action_modal(vp_w, vp_h, cx).into_any_element(),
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
                                    .text_color(rgb(crate::theme::ACCENT_ON_PRIMARY()))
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

    fn render_prompt_library_modal(&mut self, vp_w: f32, vp_h: f32, cx: &mut Context<Self>) -> AnyElement {
        let query = self.prompt_lib_search.trim().to_lowercase();
        let active_cat = self.prompt_lib_category.clone();
        let all_templates = self.all_prompt_templates();
        let filtered: Vec<_> = all_templates
            .into_iter()
            .filter(|t| active_cat == "All" || t.category.eq_ignore_ascii_case(&active_cat))
            .filter(|t| {
                query.is_empty()
                    || t.title.to_lowercase().contains(&query)
                    || t.prompt.to_lowercase().contains(&query)
                    || t.category.to_lowercase().contains(&query)
            })
            .collect();
        let search_focused = self.active_input_field == ActiveInputField::PromptLibrarySearch;
        let title_focused = self.active_input_field == ActiveInputField::PromptTitleInput;
        let body_focused = self.active_input_field == ActiveInputField::PromptBodyInput;
        let composer_has_draft = !self.composer_editor.read(cx).text().trim().is_empty();

        div()
            .id("prompt-library-backdrop")
            .absolute()
            .inset_0()
            .bg(rgba(crate::theme::BG_BACKDROP))
            .flex()
            .items_center()
            .justify_center()
            .on_mouse_down(MouseButton::Left, cx.listener(|this, _, window, cx| {
                this.active_modal = ActiveModal::None;
                this.active_input_field = ActiveInputField::ChatMessage;
                let fh = this.composer_editor.read(cx).focus_handle.clone();
                window.focus(&fh);
                cx.notify();
            }))
            .child(
                div()
                    .id("prompt-library-card")
                    .occlude()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .flex()
                    .flex_col()
                    .w(px(crate::theme::modal_width(vp_w, 680.0)))
                    .max_h(px(crate::theme::modal_max_height(vp_h, 660.0)))
                    .p_6()
                    .rounded_2xl()
                    .bg(rgb(crate::theme::BG_ELEVATED()))
                    .border_1()
                    .border_color(rgb(crate::theme::BORDER_SUBTLE()))
                    .shadow_xl()
                    .gap_3p5()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2p5()
                                    .child(crate::icons::control_icon("book").size(px(18.0)).text_color(rgb(crate::theme::ACCENT_INK())))
                                    .child(
                                        div()
                                            .flex()
                                            .flex_col()
                                            .child(div().text_lg().font_weight(gpui::FontWeight::BOLD).text_color(rgb(crate::theme::INK_PRIMARY())).child("Prompt Library"))
                                            .child(div().text_xs().text_color(rgb(crate::theme::INK_MUTED())).child("Reusable multi-agent templates and saved prompts")),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .when(composer_has_draft && !self.prompt_lib_new_open, |row| {
                                        row.child(
                                            div()
                                                .id("btn-prompt-lib-save-draft")
                                                .cursor_pointer()
                                                .px_2p5()
                                                .py_1()
                                                .rounded_lg()
                                                .bg(rgb(crate::theme::ACCENT_SOFT_BG()))
                                                .border_1()
                                                .border_color(rgb(crate::theme::ACCENT_SOFT_BORDER()))
                                                .text_xs()
                                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                                .text_color(rgb(crate::theme::ACCENT_INK()))
                                                .child("Save draft")
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.open_prompt_library(true, cx);
                                                })),
                                        )
                                    })
                                    .child(
                                        div()
                                            .id("btn-prompt-lib-new")
                                            .cursor_pointer()
                                            .px_3()
                                            .py_1()
                                            .rounded_lg()
                                            .bg(rgb(if self.prompt_lib_new_open { crate::theme::BG_SUBTLE() } else { crate::theme::ACCENT_PRIMARY() }))
                                            .hover(|s| s.opacity(0.92))
                                            .text_xs()
                                            .font_weight(gpui::FontWeight::SEMIBOLD)
                                            .text_color(rgb(if self.prompt_lib_new_open { crate::theme::INK_PRIMARY() } else { crate::theme::ACCENT_ON_PRIMARY() }))
                                            .child(if self.prompt_lib_new_open { "Cancel new" } else { "+ New prompt" })
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.prompt_lib_new_open = !this.prompt_lib_new_open;
                                                this.active_input_field = if this.prompt_lib_new_open {
                                                    ActiveInputField::PromptTitleInput
                                                } else {
                                                    ActiveInputField::PromptLibrarySearch
                                                };
                                                cx.notify();
                                            })),
                                    )
                                    .child(
                                        div()
                                            .id("btn-close-prompt-library")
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
                                            .on_click(cx.listener(|this, _, window, cx| {
                                                this.active_modal = ActiveModal::None;
                                                this.active_input_field = ActiveInputField::ChatMessage;
                                                let fh = this.composer_editor.read(cx).focus_handle.clone();
                                                window.focus(&fh);
                                                cx.notify();
                                            })),
                                    ),
                            ),
                    )
                    // Inline create-template form
                    .when(self.prompt_lib_new_open, |card| {
                        card.child(
                            div()
                                .id("prompt-lib-create-panel")
                                .p_3p5()
                                .rounded_xl()
                                .bg(rgb(crate::theme::BG_CARD_SUBTLE()))
                                .border_1()
                                .border_color(rgb(crate::theme::BORDER_SUBTLE()))
                                .flex()
                                .flex_col()
                                .gap_2p5()
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .gap_2()
                                        .child(
                                            div()
                                                .id("input-prompt-lib-title")
                                                .cursor_text()
                                                .flex_1()
                                                .px_3()
                                                .py_1p5()
                                                .rounded_lg()
                                                .bg(rgb(crate::theme::BG_CANVAS()))
                                                .border_1()
                                                .border_color(rgb(if title_focused { crate::theme::ACCENT_PRIMARY() } else { crate::theme::BORDER_SUBTLE() }))
                                                .text_xs()
                                                .text_color(rgb(if self.prompt_lib_new_title.is_empty() { crate::theme::INK_MUTED() } else { crate::theme::INK_PRIMARY() }))
                                                .child(if self.prompt_lib_new_title.is_empty() {
                                                    "Template title (e.g. Security audit)...".to_string()
                                                } else {
                                                    self.prompt_lib_new_title.clone()
                                                })
                                                .on_mouse_down(MouseButton::Left, cx.listener(|this, _, window, cx| {
                                                    this.active_input_field = ActiveInputField::PromptTitleInput;
                                                    window.focus(&this.focus_handle);
                                                    cx.notify();
                                                })),
                                        )
                                        .child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .gap_1()
                                                .children(["Custom", "Summary", "Code", "Design", "Research"].into_iter().map(|cat| {
                                                    let active = self.prompt_lib_new_category == cat;
                                                    div()
                                                        .id(SharedString::from(format!("plib-new-cat-{cat}")))
                                                        .cursor_pointer()
                                                        .px_2()
                                                        .py_1()
                                                        .rounded_md()
                                                        .bg(rgb(if active { crate::theme::ACCENT_SOFT_BG() } else { crate::theme::BG_SUBTLE() }))
                                                        .text_size(px(11.0))
                                                        .font_weight(if active { gpui::FontWeight::SEMIBOLD } else { gpui::FontWeight::MEDIUM })
                                                        .text_color(rgb(if active { crate::theme::ACCENT_INK() } else { crate::theme::INK_SECONDARY() }))
                                                        .child(cat)
                                                        .on_click(cx.listener(move |this, _, _, cx| {
                                                            this.prompt_lib_new_category = cat.into();
                                                            cx.notify();
                                                        }))
                                                })),
                                        ),
                                )
                                .child(
                                    div()
                                        .id("input-prompt-lib-body")
                                        .cursor_text()
                                        .min_h(px(64.0))
                                        .px_3()
                                        .py_2()
                                        .rounded_lg()
                                        .bg(rgb(crate::theme::BG_CANVAS()))
                                        .border_1()
                                        .border_color(rgb(if body_focused { crate::theme::ACCENT_PRIMARY() } else { crate::theme::BORDER_SUBTLE() }))
                                        .text_xs()
                                        .text_color(rgb(if self.prompt_lib_new_body.is_empty() { crate::theme::INK_MUTED() } else { crate::theme::INK_PRIMARY() }))
                                        .child(if self.prompt_lib_new_body.is_empty() {
                                            "Click here and type the reusable prompt text...".to_string()
                                        } else {
                                            self.prompt_lib_new_body.clone()
                                        })
                                        .on_mouse_down(MouseButton::Left, cx.listener(|this, _, window, cx| {
                                            this.active_input_field = ActiveInputField::PromptBodyInput;
                                            window.focus(&this.focus_handle);
                                            cx.notify();
                                        })),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .justify_end()
                                        .gap_2()
                                        .child(
                                            div()
                                                .id("btn-prompt-lib-save-confirm")
                                                .cursor_pointer()
                                                .px_3()
                                                .py_1p5()
                                                .rounded_lg()
                                                .bg(rgb(crate::theme::ACCENT_PRIMARY()))
                                                .hover(|s| s.bg(rgb(crate::theme::ACCENT_PRIMARY_HOVER())))
                                                .text_xs()
                                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                                .text_color(rgb(crate::theme::ACCENT_ON_PRIMARY()))
                                                .child("Save template")
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.save_custom_prompt_template(cx);
                                                })),
                                        ),
                                ),
                        )
                    })
                    // Search + Category filter row
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .child(
                                div()
                                    .id("input-prompt-lib-search")
                                    .cursor_text()
                                    .flex_1()
                                    .min_w(px(180.0))
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .px_3()
                                    .py_1p5()
                                    .rounded_lg()
                                    .bg(rgb(crate::theme::BG_CANVAS()))
                                    .border_1()
                                    .border_color(rgb(if search_focused { crate::theme::ACCENT_PRIMARY() } else { crate::theme::BORDER_SUBTLE() }))
                                    .child(crate::icons::control_icon("search").size(px(13.0)))
                                    .child(
                                        div()
                                            .flex_1()
                                            .text_xs()
                                            .text_color(rgb(if self.prompt_lib_search.is_empty() { crate::theme::INK_MUTED() } else { crate::theme::INK_PRIMARY() }))
                                            .child(if self.prompt_lib_search.is_empty() {
                                                "Filter templates...".to_string()
                                            } else {
                                                self.prompt_lib_search.clone()
                                            }),
                                    )
                                    .on_mouse_down(MouseButton::Left, cx.listener(|this, _, window, cx| {
                                        this.active_input_field = ActiveInputField::PromptLibrarySearch;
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
                                    .children(["All", "Summary", "Code", "Design", "Research", "Custom"].into_iter().map(|cat| {
                                        let active = active_cat == cat;
                                        div()
                                            .id(SharedString::from(format!("plib-cat-{cat}")))
                                            .cursor_pointer()
                                            .px_2p5()
                                            .py_1()
                                            .rounded_full()
                                            .border_1()
                                            .border_color(rgb(if active { crate::theme::ACCENT_SOFT_BORDER() } else { crate::theme::BORDER_HAIRLINE() }))
                                            .bg(rgb(if active { crate::theme::ACCENT_SOFT_BG() } else { crate::theme::BG_SUBTLE() }))
                                            .hover(|s| s.bg(rgb(crate::theme::BG_HOVER())))
                                            .text_xs()
                                            .font_weight(if active { gpui::FontWeight::SEMIBOLD } else { gpui::FontWeight::MEDIUM })
                                            .text_color(rgb(if active { crate::theme::ACCENT_INK() } else { crate::theme::INK_SECONDARY() }))
                                            .child(cat)
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.prompt_lib_category = cat.into();
                                                cx.notify();
                                            }))
                                    })),
                            ),
                    )
                    // Template list
                    .child(
                        div()
                            .id("prompt-lib-scroll")
                            .flex_1()
                            .min_h(px(180.0))
                            .max_h(px(400.0))
                            .overflow_y_scroll()
                            .flex()
                            .flex_col()
                            .gap_2()
                            .when(filtered.is_empty(), |list| {
                                list.child(
                                    div()
                                        .p_6()
                                        .rounded_xl()
                                        .bg(rgb(crate::theme::BG_CARD_SUBTLE()))
                                        .flex()
                                        .flex_col()
                                        .items_center()
                                        .gap_1()
                                        .child(div().text_sm().font_weight(gpui::FontWeight::SEMIBOLD).text_color(rgb(crate::theme::INK_BODY())).child("No matching templates"))
                                        .child(div().text_xs().text_color(rgb(crate::theme::INK_MUTED())).child("Try another category or save your own prompt template.")),
                                )
                            })
                            .children(filtered.into_iter().enumerate().map(|(idx, tmpl)| {
                                let prompt_text = tmpl.prompt.clone();
                                let tmpl_id = tmpl.id.clone();
                                let is_builtin = tmpl.is_builtin;
                                div()
                                    .id(("prompt-lib-item", idx))
                                    .p_3()
                                    .rounded_xl()
                                    .bg(rgb(crate::theme::BG_CARD_SUBTLE()))
                                    .border_1()
                                    .border_color(rgb(crate::theme::BORDER_HAIRLINE()))
                                    .hover(|s| s.border_color(rgb(crate::theme::BORDER_SUBTLE())))
                                    .flex()
                                    .items_start()
                                    .justify_between()
                                    .gap_3()
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w(px(0.0))
                                            .flex()
                                            .flex_col()
                                            .gap_1()
                                            .child(
                                                div()
                                                    .flex()
                                                    .items_center()
                                                    .gap_2()
                                                    .child(div().text_sm().font_weight(gpui::FontWeight::SEMIBOLD).text_color(rgb(crate::theme::INK_PRIMARY())).child(tmpl.title))
                                                    .child(crate::theme::compact_badge(&tmpl.category, crate::theme::BG_SUBTLE(), crate::theme::INK_MUTED(), None))
                                                    .when(!is_builtin, |row| {
                                                        row.child(crate::theme::compact_badge("Saved", crate::theme::ACCENT_SOFT_BG(), crate::theme::ACCENT_INK(), None))
                                                    }),
                                            )
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .line_height(rems(1.4))
                                                    .text_color(rgb(crate::theme::INK_SECONDARY()))
                                                    .child(tmpl.prompt),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap_1p5()
                                            .flex_shrink_0()
                                            .when(!is_builtin, |row| {
                                                row.child(
                                                    div()
                                                        .id(("btn-del-prompt", idx))
                                                        .cursor_pointer()
                                                        .size(px(28.0))
                                                        .rounded_lg()
                                                        .bg(rgb(crate::theme::BG_SUBTLE()))
                                                        .hover(|s| s.bg(rgb(crate::theme::STATUS_DANGER_BG())))
                                                        .flex()
                                                        .items_center()
                                                        .justify_center()
                                                        .child(crate::icons::control_icon("trash").size(px(13.0)).text_color(rgb(crate::theme::INK_MUTED())))
                                                        .on_click(cx.listener(move |this, _, _, cx| {
                                                            this.delete_custom_prompt_template(&tmpl_id, cx);
                                                        })),
                                                )
                                            })
                                            .child(
                                                div()
                                                    .id(("btn-use-prompt", idx))
                                                    .cursor_pointer()
                                                    .px_3()
                                                    .py_1p5()
                                                    .rounded_lg()
                                                    .bg(rgb(crate::theme::ACCENT_PRIMARY()))
                                                    .hover(|s| s.bg(rgb(crate::theme::ACCENT_PRIMARY_HOVER())))
                                                    .text_xs()
                                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                                    .text_color(rgb(crate::theme::ACCENT_ON_PRIMARY()))
                                                    .child("Use")
                                                    .on_click(cx.listener(move |this, _, window, cx| {
                                                        this.active_modal = ActiveModal::None;
                                                        this.apply_starter_prompt(&prompt_text, cx);
                                                        let fh = this.composer_editor.read(cx).focus_handle.clone();
                                                        window.focus(&fh);
                                                    })),
                                            ),
                                    )
                            })),
                    ),
            )
            .into_any_element()
    }

    fn render_documents_modal(&mut self, vp_w: f32, vp_h: f32, cx: &mut Context<Self>) -> AnyElement {
        let query = self.docs_modal_search.trim().to_lowercase();
        let active_filter = self.docs_modal_filter.clone();
        let search_focused = self.active_input_field == ActiveInputField::DocumentsModalSearch;

        let mut entries: Vec<(String, UiSharedFile)> = Vec::new();
        for (room, files) in &self.room_shared_context {
            for f in files {
                entries.push((room.clone(), f.clone()));
            }
        }
        for f in &self.shared_files {
            if !entries.iter().any(|(r, ef)| r == &self.active_room && ef.id == f.id) {
                entries.push((self.active_room.clone(), f.clone()));
            }
        }

        let filtered: Vec<(String, UiSharedFile)> = entries
            .into_iter()
            .filter(|(room, f)| {
                let ft = f.file_type.to_uppercase();
                let cat_ok = match active_filter.as_str() {
                    "Images" => ft == "IMAGE" || ft == "PNG" || ft == "JPG" || ft == "JPEG" || ft == "WEBP",
                    "Code" => ft == "CODE" || ft == "RUST" || ft == "PY" || ft == "JS" || ft == "TS" || ft == "JSON",
                    "Docs" => ft == "PDF" || ft == "DOCX" || ft == "MD" || ft == "TXT" || ft == "CSV" || ft == "XLSX",
                    _ => true,
                };
                let q_ok = query.is_empty()
                    || f.filename.to_lowercase().contains(&query)
                    || room.to_lowercase().contains(&query)
                    || ft.to_lowercase().contains(&query);
                cat_ok && q_ok
            })
            .collect();

        div()
            .id("documents-modal-backdrop")
            .absolute()
            .inset_0()
            .bg(rgba(crate::theme::BG_BACKDROP))
            .flex()
            .items_center()
            .justify_center()
            .on_mouse_down(MouseButton::Left, cx.listener(|this, _, window, cx| {
                this.active_modal = ActiveModal::None;
                this.active_input_field = ActiveInputField::ChatMessage;
                let fh = this.composer_editor.read(cx).focus_handle.clone();
                window.focus(&fh);
                cx.notify();
            }))
            .child(
                div()
                    .id("documents-modal-card")
                    .occlude()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .flex()
                    .flex_col()
                    .w(px(crate::theme::modal_width(vp_w, 660.0)))
                    .max_h(px(crate::theme::modal_max_height(vp_h, 640.0)))
                    .p_6()
                    .rounded_2xl()
                    .bg(rgb(crate::theme::BG_ELEVATED()))
                    .border_1()
                    .border_color(rgb(crate::theme::BORDER_SUBTLE()))
                    .shadow_xl()
                    .gap_3p5()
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
                                    .child(crate::icons::control_icon("file").size(px(18.0)).text_color(rgb(crate::theme::ACCENT_INK())))
                                    .child(
                                        div()
                                            .flex()
                                            .flex_col()
                                            .child(div().text_lg().font_weight(gpui::FontWeight::BOLD).text_color(rgb(crate::theme::INK_PRIMARY())).child("Workspace Documents"))
                                            .child(div().text_xs().text_color(rgb(crate::theme::INK_MUTED())).child("Shared files and artifacts across all spaces")),
                                    ),
                            )
                            .child(
                                div()
                                    .id("btn-close-documents")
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
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.active_modal = ActiveModal::None;
                                        this.active_input_field = ActiveInputField::ChatMessage;
                                        let fh = this.composer_editor.read(cx).focus_handle.clone();
                                        window.focus(&fh);
                                        cx.notify();
                                    })),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .child(
                                div()
                                    .id("input-documents-search")
                                    .cursor_text()
                                    .flex_1()
                                    .min_w(px(180.0))
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .px_3()
                                    .py_1p5()
                                    .rounded_lg()
                                    .bg(rgb(crate::theme::BG_CANVAS()))
                                    .border_1()
                                    .border_color(rgb(if search_focused { crate::theme::ACCENT_PRIMARY() } else { crate::theme::BORDER_SUBTLE() }))
                                    .child(crate::icons::control_icon("search").size(px(13.0)))
                                    .child(
                                        div()
                                            .flex_1()
                                            .text_xs()
                                            .text_color(rgb(if self.docs_modal_search.is_empty() { crate::theme::INK_MUTED() } else { crate::theme::INK_PRIMARY() }))
                                            .child(if self.docs_modal_search.is_empty() {
                                                "Search files or rooms...".to_string()
                                            } else {
                                                self.docs_modal_search.clone()
                                            }),
                                    )
                                    .on_mouse_down(MouseButton::Left, cx.listener(|this, _, window, cx| {
                                        this.active_input_field = ActiveInputField::DocumentsModalSearch;
                                        window.focus(&this.focus_handle);
                                        cx.notify();
                                    })),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_1()
                                    .children(["All", "Docs", "Code", "Images"].into_iter().map(|cat| {
                                        let active = active_filter == cat;
                                        div()
                                            .id(SharedString::from(format!("docs-cat-{cat}")))
                                            .cursor_pointer()
                                            .px_2p5()
                                            .py_1()
                                            .rounded_full()
                                            .border_1()
                                            .border_color(rgb(if active { crate::theme::ACCENT_SOFT_BORDER() } else { crate::theme::BORDER_HAIRLINE() }))
                                            .bg(rgb(if active { crate::theme::ACCENT_SOFT_BG() } else { crate::theme::BG_SUBTLE() }))
                                            .hover(|s| s.bg(rgb(crate::theme::BG_HOVER())))
                                            .text_xs()
                                            .font_weight(if active { gpui::FontWeight::SEMIBOLD } else { gpui::FontWeight::MEDIUM })
                                            .text_color(rgb(if active { crate::theme::ACCENT_INK() } else { crate::theme::INK_SECONDARY() }))
                                            .child(cat)
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.docs_modal_filter = cat.into();
                                                cx.notify();
                                            }))
                                    })),
                            ),
                    )
                    .child(
                        div()
                            .id("documents-modal-scroll")
                            .flex_1()
                            .min_h(px(180.0))
                            .max_h(px(420.0))
                            .overflow_y_scroll()
                            .flex()
                            .flex_col()
                            .gap_2()
                            .when(filtered.is_empty(), |list| {
                                list.child(
                                    div()
                                        .p_6()
                                        .rounded_xl()
                                        .bg(rgb(crate::theme::BG_CARD_SUBTLE()))
                                        .flex()
                                        .flex_col()
                                        .items_center()
                                        .gap_1()
                                        .child(div().text_sm().font_weight(gpui::FontWeight::SEMIBOLD).text_color(rgb(crate::theme::INK_BODY())).child("No shared documents found"))
                                        .child(div().text_xs().text_color(rgb(crate::theme::INK_MUTED())).child("Attach or share files inside any room to browse them here.")),
                                )
                            })
                            .children(filtered.into_iter().enumerate().map(|(idx, (room_name, file))| {
                                let room_jump = room_name.clone();
                                let file_preview = file.clone();
                                let ft = file.file_type.clone();
                                div()
                                    .id(("doc-modal-row", idx))
                                    .p_3()
                                    .rounded_xl()
                                    .bg(rgb(crate::theme::BG_CARD_SUBTLE()))
                                    .border_1()
                                    .border_color(rgb(crate::theme::BORDER_HAIRLINE()))
                                    .hover(|s| s.border_color(rgb(crate::theme::BORDER_SUBTLE())))
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .gap_3()
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w(px(0.0))
                                            .flex()
                                            .items_center()
                                            .gap_2p5()
                                            .child(
                                                div()
                                                    .size(px(32.0))
                                                    .rounded_lg()
                                                    .bg(rgb(crate::theme::BG_SUBTLE()))
                                                    .border_1()
                                                    .border_color(rgb(crate::theme::BORDER_HAIRLINE()))
                                                    .flex()
                                                    .items_center()
                                                    .justify_center()
                                                    .child(crate::icons::control_icon("file").size(px(14.0))),
                                            )
                                            .child(
                                                div()
                                                    .flex_1()
                                                    .min_w(px(0.0))
                                                    .flex()
                                                    .flex_col()
                                                    .gap_0p5()
                                                    .child(
                                                        div()
                                                            .flex()
                                                            .items_center()
                                                            .gap_2()
                                                            .child(div().text_xs().font_weight(gpui::FontWeight::SEMIBOLD).text_color(rgb(crate::theme::INK_PRIMARY())).truncate().child(file.filename))
                                                            .child(crate::theme::compact_badge(&ft, crate::theme::BG_SUBTLE(), crate::theme::INK_MUTED(), None)),
                                                    )
                                                    .child(
                                                        div()
                                                            .text_xs()
                                                            .text_color(rgb(crate::theme::INK_MUTED()))
                                                            .truncate()
                                                            .child(format!("#{} · {}", room_name, file.size_or_info)),
                                                    ),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap_1p5()
                                            .flex_shrink_0()
                                            .child(
                                                div()
                                                    .id(("btn-doc-open-room", idx))
                                                    .cursor_pointer()
                                                    .px_2p5()
                                                    .py_1()
                                                    .rounded_lg()
                                                    .bg(rgb(crate::theme::BG_SUBTLE()))
                                                    .hover(|s| s.bg(rgb(crate::theme::BG_HOVER())))
                                                    .text_xs()
                                                    .text_color(rgb(crate::theme::INK_SECONDARY()))
                                                    .child("Go to room")
                                                    .on_click(cx.listener(move |this, _, _, cx| {
                                                        this.active_modal = ActiveModal::None;
                                                        this.switch_room(&room_jump, cx);
                                                    })),
                                            )
                                            .child(
                                                div()
                                                    .id(("btn-doc-preview", idx))
                                                    .cursor_pointer()
                                                    .px_3()
                                                    .py_1()
                                                    .rounded_lg()
                                                    .bg(rgb(crate::theme::ACCENT_PRIMARY()))
                                                    .hover(|s| s.bg(rgb(crate::theme::ACCENT_PRIMARY_HOVER())))
                                                    .text_xs()
                                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                                    .text_color(rgb(crate::theme::ACCENT_ON_PRIMARY()))
                                                    .child("Preview")
                                                    .on_click(cx.listener(move |this, _, _, cx| {
                                                        this.open_file_viewer_shared(&file_preview, cx);
                                                    })),
                                            ),
                                    )
                            })),
                    ),
            )
            .into_any_element()
    }

    fn render_history_modal(&mut self, vp_w: f32, vp_h: f32, cx: &mut Context<Self>) -> AnyElement {
        let query = self.history_modal_search.trim().to_lowercase();
        let search_focused = self.active_input_field == ActiveInputField::HistoryModalSearch;
        let now_ms = crate::persistence::now_ms();

        #[derive(Clone)]
        struct HistRow {
            room_name: String,
            msg_count: usize,
            latest_ts_ms: i64,
            age_label: String,
            bucket: &'static str,
            preview_sender: String,
            preview_text: String,
            match_msg_id: Option<String>,
        }

        let mut rows: Vec<HistRow> = Vec::new();
        let mut seen_rooms = std::collections::HashSet::new();
        let mut collect_room = |room_name: &str, msgs: &[UiMessage]| {
            if msgs.is_empty() || !seen_rooms.insert(room_name.to_string()) {
                return;
            }
            let matched = if query.is_empty() {
                msgs.last()
            } else {
                msgs.iter().rev().find(|m| {
                    room_name.to_lowercase().contains(&query)
                        || m.text.to_lowercase().contains(&query)
                        || m.sender.to_lowercase().contains(&query)
                })
            };
            let Some(msg) = matched else { return; };
            let ts = msg.created_at_ms;
            let diff_secs = if ts > 0 && now_ms > ts { (now_ms - ts) / 1000 } else { i64::MAX };
            let bucket = if diff_secs < 86_400 {
                "Today"
            } else if diff_secs < 172_800 {
                "Yesterday"
            } else if diff_secs < 604_800 {
                "7 Days Ago"
            } else {
                "Earlier"
            };
            let age_label = crate::time::compact_relative_age(ts, now_ms).unwrap_or_else(|| msg.timestamp.clone());
            let preview_text: String = msg.text.trim().chars().take(120).collect();
            rows.push(HistRow {
                room_name: room_name.to_string(),
                msg_count: msgs.len(),
                latest_ts_ms: ts,
                age_label,
                bucket,
                preview_sender: msg.sender.clone(),
                preview_text,
                match_msg_id: if query.is_empty() { None } else { Some(msg.id.clone()) },
            });
        };

        collect_room(&self.active_room, &self.messages);
        for (room_name, msgs) in &self.channel_history {
            collect_room(room_name, msgs);
        }
        rows.sort_by(|a, b| b.latest_ts_ms.cmp(&a.latest_ts_ms));

        div()
            .id("history-modal-backdrop")
            .absolute()
            .inset_0()
            .bg(rgba(crate::theme::BG_BACKDROP))
            .flex()
            .items_center()
            .justify_center()
            .on_mouse_down(MouseButton::Left, cx.listener(|this, _, window, cx| {
                this.active_modal = ActiveModal::None;
                this.active_input_field = ActiveInputField::ChatMessage;
                let fh = this.composer_editor.read(cx).focus_handle.clone();
                window.focus(&fh);
                cx.notify();
            }))
            .child(
                div()
                    .id("history-modal-card")
                    .occlude()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .flex()
                    .flex_col()
                    .w(px(crate::theme::modal_width(vp_w, 660.0)))
                    .max_h(px(crate::theme::modal_max_height(vp_h, 640.0)))
                    .p_6()
                    .rounded_2xl()
                    .bg(rgb(crate::theme::BG_ELEVATED()))
                    .border_1()
                    .border_color(rgb(crate::theme::BORDER_SUBTLE()))
                    .shadow_xl()
                    .gap_3p5()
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
                                    .child(crate::icons::control_icon("history").size(px(18.0)).text_color(rgb(crate::theme::ACCENT_INK())))
                                    .child(
                                        div()
                                            .flex()
                                            .flex_col()
                                            .child(div().text_lg().font_weight(gpui::FontWeight::BOLD).text_color(rgb(crate::theme::INK_PRIMARY())).child("Conversation History"))
                                            .child(div().text_xs().text_color(rgb(crate::theme::INK_MUTED())).child("Time-grouped threads and messages across spaces & DMs")),
                                    ),
                            )
                            .child(
                                div()
                                    .id("btn-close-history")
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
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.active_modal = ActiveModal::None;
                                        this.active_input_field = ActiveInputField::ChatMessage;
                                        let fh = this.composer_editor.read(cx).focus_handle.clone();
                                        window.focus(&fh);
                                        cx.notify();
                                    })),
                            ),
                    )
                    .child(
                        div()
                            .id("input-history-search")
                            .cursor_text()
                            .flex()
                            .items_center()
                            .gap_2()
                            .px_3()
                            .py_1p5()
                            .rounded_lg()
                            .bg(rgb(crate::theme::BG_CANVAS()))
                            .border_1()
                            .border_color(rgb(if search_focused { crate::theme::ACCENT_PRIMARY() } else { crate::theme::BORDER_SUBTLE() }))
                            .child(crate::icons::control_icon("search").size(px(13.0)))
                            .child(
                                div()
                                    .flex_1()
                                    .text_xs()
                                    .text_color(rgb(if self.history_modal_search.is_empty() { crate::theme::INK_MUTED() } else { crate::theme::INK_PRIMARY() }))
                                    .child(if self.history_modal_search.is_empty() {
                                        "Filter history by room, participant, or message...".to_string()
                                    } else {
                                        self.history_modal_search.clone()
                                    }),
                            )
                            .on_mouse_down(MouseButton::Left, cx.listener(|this, _, window, cx| {
                                this.active_input_field = ActiveInputField::HistoryModalSearch;
                                window.focus(&this.focus_handle);
                                cx.notify();
                            })),
                    )
                    .child(
                        div()
                            .id("history-modal-scroll")
                            .flex_1()
                            .min_h(px(180.0))
                            .max_h(px(420.0))
                            .overflow_y_scroll()
                            .flex()
                            .flex_col()
                            .gap_2()
                            .when(rows.is_empty(), |list| {
                                list.child(
                                    div()
                                        .p_6()
                                        .rounded_xl()
                                        .bg(rgb(crate::theme::BG_CARD_SUBTLE()))
                                        .flex()
                                        .flex_col()
                                        .items_center()
                                        .gap_1()
                                        .child(div().text_sm().font_weight(gpui::FontWeight::SEMIBOLD).text_color(rgb(crate::theme::INK_BODY())).child("No matching conversation history"))
                                        .child(div().text_xs().text_color(rgb(crate::theme::INK_MUTED())).child("Messages from your active spaces and DMs will appear here.")),
                                )
                            })
                            .children(rows.into_iter().enumerate().map(|(idx, row)| {
                                let room_jump = row.room_name.clone();
                                let msg_jump = row.match_msg_id.clone();
                                let is_dm = row.room_name.starts_with("DM: ");
                                let display_room = row.room_name.strip_prefix("DM: ").unwrap_or(&row.room_name).to_string();
                                div()
                                    .id(("hist-modal-row", idx))
                                    .cursor_pointer()
                                    .p_3()
                                    .rounded_xl()
                                    .bg(rgb(crate::theme::BG_CARD_SUBTLE()))
                                    .border_1()
                                    .border_color(rgb(crate::theme::BORDER_HAIRLINE()))
                                    .hover(|s| s.bg(rgb(crate::theme::BG_HOVER())).border_color(rgb(crate::theme::BORDER_SUBTLE())))
                                    .flex()
                                    .flex_col()
                                    .gap_1()
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .justify_between()
                                            .gap_2()
                                            .child(
                                                div()
                                                    .flex()
                                                    .items_center()
                                                    .gap_1p5()
                                                    .child(div().text_xs().font_weight(gpui::FontWeight::BOLD).text_color(rgb(crate::theme::INK_PRIMARY())).child(format!("{}{}", if is_dm { "@ " } else { "# " }, display_room)))
                                                    .child(crate::theme::compact_badge(row.bucket, crate::theme::BG_SUBTLE(), crate::theme::INK_MUTED(), None))
                                                    .child(div().text_size(px(10.0)).text_color(rgb(crate::theme::INK_SUBTLE())).child(format!("{} msgs", row.msg_count))),
                                            )
                                            .child(div().text_size(px(11.0)).text_color(rgb(crate::theme::INK_MUTED())).child(row.age_label)),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(rgb(crate::theme::INK_SECONDARY()))
                                            .truncate()
                                            .child(format!("{}: {}", row.preview_sender, if row.preview_text.is_empty() { "(attachment)" } else { &row.preview_text })),
                                    )
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.active_modal = ActiveModal::None;
                                        this.active_input_field = ActiveInputField::ChatMessage;
                                        this.switch_room(&room_jump, cx);
                                        if let Some(mid) = &msg_jump {
                                            this.pending_scroll_message = Some(mid.clone());
                                            this.highlighted_message_id = Some(mid.clone());
                                        }
                                        let fh = this.composer_editor.read(cx).focus_handle.clone();
                                        window.focus(&fh);
                                        cx.notify();
                                    }))
                            })),
                    ),
            )
            .into_any_element()
    }

    fn render_agent_config_modal(&mut self, vp_w: f32, vp_h: f32, cx: &mut Context<Self>) -> AnyElement {
        let Some(pid) = self.agent_config_target_id.clone() else {
            return div().id("agent-cfg-empty").into_any_element();
        };
        let Some(agent) = self.participants.iter().find(|p| p.id == pid).cloned() else {
            return div().id("agent-cfg-missing").into_any_element();
        };
        let cfg = self.agent_config_for(&pid);
        let model_focused = self.active_input_field == ActiveInputField::AgentConfigModel;
        let inst_focused = self.active_input_field == ActiveInputField::AgentConfigInstructions;
        let task_focused = self.active_input_field == ActiveInputField::AgentConfigTask;
        let local_choices: Vec<String> = self
            .ai_local_discovered_models
            .iter()
            .map(|m| m.id.clone())
            .take(6)
            .collect();
        let pid_mem = pid.clone();
        let pid_ctx = pid.clone();
        let pid_en = pid.clone();
        let pid_def = pid.clone();

        div()
            .id("agent-cfg-backdrop")
            .absolute()
            .inset_0()
            .bg(rgba(crate::theme::BG_BACKDROP))
            .flex()
            .items_center()
            .justify_center()
            .on_mouse_down(MouseButton::Left, cx.listener(|this, _, window, cx| {
                this.active_modal = ActiveModal::None;
                this.active_input_field = ActiveInputField::ChatMessage;
                let fh = this.composer_editor.read(cx).focus_handle.clone();
                window.focus(&fh);
                cx.notify();
            }))
            .child(
                div()
                    .id("agent-cfg-card")
                    .occlude()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .flex()
                    .flex_col()
                    .w(px(crate::theme::modal_width(vp_w, 540.0)))
                    .max_h(px(crate::theme::modal_max_height(vp_h, 640.0)))
                    .overflow_y_scroll()
                    .p_6()
                    .rounded_2xl()
                    .bg(rgb(crate::theme::BG_ELEVATED()))
                    .border_1()
                    .border_color(rgb(crate::theme::BORDER_SUBTLE()))
                    .shadow_xl()
                    .gap_3p5()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap_0p5()
                                    .child(div().text_base().font_weight(gpui::FontWeight::BOLD).text_color(rgb(crate::theme::INK_PRIMARY())).child(format!("Configure {}", agent.display_name)))
                                    .child(div().text_xs().text_color(rgb(crate::theme::INK_MUTED())).child(format!("{} · Priority #{}", agent.handle, cfg.priority))),
                            )
                            .child(
                                div()
                                    .id("btn-close-agent-cfg")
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
                                        this.active_input_field = ActiveInputField::ChatMessage;
                                        cx.notify();
                                    })),
                            ),
                    )
                    // Quick toggles: Enabled, Default, Memory, Shared Context
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap_1p5()
                            .child(
                                div()
                                    .id("cfg-toggle-enabled")
                                    .cursor_pointer()
                                    .px_2p5()
                                    .py_1()
                                    .rounded_lg()
                                    .bg(if cfg.enabled { rgb(crate::theme::STATUS_READY_BG()) } else { rgb(crate::theme::BG_SUBTLE()) })
                                    .text_xs()
                                    .font_weight(gpui::FontWeight::MEDIUM)
                                    .text_color(if cfg.enabled { rgb(crate::theme::STATUS_READY_INK()) } else { rgb(crate::theme::INK_MUTED()) })
                                    .child(if cfg.enabled { "Status: Enabled" } else { "Status: Paused" })
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.toggle_agent_enabled(&pid_en, cx);
                                    })),
                            )
                            .child(
                                div()
                                    .id("cfg-toggle-default")
                                    .cursor_pointer()
                                    .px_2p5()
                                    .py_1()
                                    .rounded_lg()
                                    .bg(if cfg.is_default { rgb(crate::theme::ACCENT_SOFT_BG()) } else { rgb(crate::theme::BG_SUBTLE()) })
                                    .text_xs()
                                    .font_weight(gpui::FontWeight::MEDIUM)
                                    .text_color(if cfg.is_default { rgb(crate::theme::ACCENT_INK()) } else { rgb(crate::theme::INK_SECONDARY()) })
                                    .child(if cfg.is_default { "★ Default Agent" } else { "Set Default" })
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.set_default_agent(&pid_def, cx);
                                    })),
                            )
                            .child(
                                div()
                                    .id("cfg-toggle-mem")
                                    .cursor_pointer()
                                    .px_2p5()
                                    .py_1()
                                    .rounded_lg()
                                    .bg(if cfg.memory_enabled { rgb(crate::theme::ACCENT_SOFT_BG()) } else { rgb(crate::theme::BG_SUBTLE()) })
                                    .text_xs()
                                    .text_color(if cfg.memory_enabled { rgb(crate::theme::ACCENT_INK()) } else { rgb(crate::theme::INK_MUTED()) })
                                    .child(if cfg.memory_enabled { "Memory: On" } else { "Memory: Off" })
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.toggle_agent_memory(&pid_mem, cx);
                                    })),
                            )
                            .child(
                                div()
                                    .id("cfg-toggle-ctx")
                                    .cursor_pointer()
                                    .px_2p5()
                                    .py_1()
                                    .rounded_lg()
                                    .bg(if cfg.shared_context_access { rgb(crate::theme::ACCENT_SOFT_BG()) } else { rgb(crate::theme::BG_SUBTLE()) })
                                    .text_xs()
                                    .text_color(if cfg.shared_context_access { rgb(crate::theme::ACCENT_INK()) } else { rgb(crate::theme::INK_MUTED()) })
                                    .child(if cfg.shared_context_access { "Shared Context: On" } else { "Shared Context: Off" })
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.toggle_agent_context_access(&pid_ctx, cx);
                                    })),
                            ),
                    )
                    // Model field + optional discovered chips
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(div().text_xs().font_weight(gpui::FontWeight::SEMIBOLD).text_color(rgb(crate::theme::INK_BODY())).child("Selected Model / Runtime"))
                            .child(
                                div()
                                    .id("input-agent-cfg-model")
                                    .cursor_text()
                                    .px_3()
                                    .py_2()
                                    .rounded_xl()
                                    .bg(rgb(crate::theme::BG_CANVAS()))
                                    .border_1()
                                    .border_color(if model_focused { rgb(crate::theme::ACCENT_PRIMARY()) } else { rgb(crate::theme::BORDER_HAIRLINE()) })
                                    .text_xs()
                                    .text_color(rgb(crate::theme::INK_PRIMARY()))
                                    .child(if self.agent_config_model_draft.is_empty() {
                                        "Enter model identifier...".into()
                                    } else if model_focused {
                                        format!("{}|", self.agent_config_model_draft)
                                    } else {
                                        self.agent_config_model_draft.clone()
                                    })
                                    .on_mouse_down(MouseButton::Left, cx.listener(|this, _, window, cx| {
                                        this.active_input_field = ActiveInputField::AgentConfigModel;
                                        window.focus(&this.focus_handle);
                                        cx.notify();
                                    })),
                            )
                            .when(!local_choices.is_empty(), |col| {
                                let pid_sw = pid.clone();
                                col.child(
                                    div()
                                        .flex()
                                        .flex_wrap()
                                        .gap_1()
                                        .children(local_choices.into_iter().enumerate().map(|(mi, mid)| {
                                            let p_click = pid_sw.clone();
                                            let m_click = mid.clone();
                                            let active = self.agent_config_model_draft == mid;
                                            div()
                                                .id(("cfg-model-chip", mi))
                                                .cursor_pointer()
                                                .px_2()
                                                .py_0p5()
                                                .rounded_full()
                                                .bg(if active { rgb(crate::theme::ACCENT_SOFT_BG()) } else { rgb(crate::theme::BG_SUBTLE()) })
                                                .text_size(px(11.0))
                                                .text_color(if active { rgb(crate::theme::ACCENT_INK()) } else { rgb(crate::theme::INK_SECONDARY()) })
                                                .child(mid)
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.switch_agent_local_model(&p_click, &m_click, cx);
                                                }))
                                        })),
                                )
                            }),
                    )
                    // Assigned Task
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(div().text_xs().font_weight(gpui::FontWeight::SEMIBOLD).text_color(rgb(crate::theme::INK_BODY())).child("Assigned Room Task (Optional)"))
                            .child(
                                div()
                                    .id("input-agent-cfg-task")
                                    .cursor_text()
                                    .px_3()
                                    .py_2()
                                    .rounded_xl()
                                    .bg(rgb(crate::theme::BG_CANVAS()))
                                    .border_1()
                                    .border_color(if task_focused { rgb(crate::theme::ACCENT_PRIMARY()) } else { rgb(crate::theme::BORDER_HAIRLINE()) })
                                    .text_xs()
                                    .text_color(if self.agent_config_task.is_empty() { rgb(crate::theme::INK_SUBTLE()) } else { rgb(crate::theme::INK_PRIMARY()) })
                                    .child(if self.agent_config_task.is_empty() {
                                        "e.g. Audit authentication diffs and surface edge cases".into()
                                    } else if task_focused {
                                        format!("{}|", self.agent_config_task)
                                    } else {
                                        self.agent_config_task.clone()
                                    })
                                    .on_mouse_down(MouseButton::Left, cx.listener(|this, _, window, cx| {
                                        this.active_input_field = ActiveInputField::AgentConfigTask;
                                        window.focus(&this.focus_handle);
                                        cx.notify();
                                    })),
                            ),
                    )
                    // Custom Instructions
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(div().text_xs().font_weight(gpui::FontWeight::SEMIBOLD).text_color(rgb(crate::theme::INK_BODY())).child("Agent Instructions"))
                            .child(
                                div()
                                    .id("input-agent-cfg-inst")
                                    .cursor_text()
                                    .min_h(px(72.0))
                                    .px_3()
                                    .py_2()
                                    .rounded_xl()
                                    .bg(rgb(crate::theme::BG_CANVAS()))
                                    .border_1()
                                    .border_color(if inst_focused { rgb(crate::theme::ACCENT_PRIMARY()) } else { rgb(crate::theme::BORDER_HAIRLINE()) })
                                    .text_xs()
                                    .text_color(if self.agent_config_instructions.is_empty() { rgb(crate::theme::INK_SUBTLE()) } else { rgb(crate::theme::INK_PRIMARY()) })
                                    .child(if self.agent_config_instructions.is_empty() {
                                        "Specific persona, tone, constraints, or output format for this agent in this room...".into()
                                    } else if inst_focused {
                                        format!("{}|", self.agent_config_instructions)
                                    } else {
                                        self.agent_config_instructions.clone()
                                    })
                                    .on_mouse_down(MouseButton::Left, cx.listener(|this, _, window, cx| {
                                        this.active_input_field = ActiveInputField::AgentConfigInstructions;
                                        window.focus(&this.focus_handle);
                                        cx.notify();
                                    })),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_end()
                            .gap_2()
                            .pt_1()
                            .child(
                                div()
                                    .id("btn-cancel-agent-cfg")
                                    .cursor_pointer()
                                    .px_4()
                                    .py_1p5()
                                    .rounded_xl()
                                    .bg(rgb(crate::theme::BG_SUBTLE()))
                                    .text_xs()
                                    .text_color(rgb(crate::theme::INK_BODY()))
                                    .child("Cancel")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.active_modal = ActiveModal::None;
                                        this.active_input_field = ActiveInputField::ChatMessage;
                                        cx.notify();
                                    })),
                            )
                            .child(
                                div()
                                    .id("btn-save-agent-cfg")
                                    .cursor_pointer()
                                    .px_4()
                                    .py_1p5()
                                    .rounded_xl()
                                    .bg(rgb(crate::theme::ACCENT_PRIMARY()))
                                    .hover(|s| s.bg(rgb(crate::theme::ACCENT_PRIMARY_HOVER())))
                                    .text_xs()
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_color(rgb(crate::theme::ACCENT_ON_PRIMARY()))
                                    .child("Save Config")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.save_agent_config(cx);
                                    })),
                            ),
                    ),
            )
            .into_any_element()
    }

    fn render_room_permissions_modal(&mut self, vp_w: f32, vp_h: f32, cx: &mut Context<Self>) -> AnyElement {
        let humans: Vec<UiParticipant> = self
            .participants
            .iter()
            .filter(|p| p.principal_type == "HUMAN")
            .cloned()
            .collect();

        div()
            .id("room-perms-backdrop")
            .absolute()
            .inset_0()
            .bg(rgba(crate::theme::BG_BACKDROP))
            .flex()
            .items_center()
            .justify_center()
            .on_mouse_down(MouseButton::Left, cx.listener(|this, _, _, cx| {
                this.active_modal = ActiveModal::None;
                cx.notify();
            }))
            .child(
                div()
                    .id("room-perms-card")
                    .occlude()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .flex()
                    .flex_col()
                    .w(px(crate::theme::modal_width(vp_w, 560.0)))
                    .max_h(px(crate::theme::modal_max_height(vp_h, 620.0)))
                    .overflow_y_scroll()
                    .p_6()
                    .rounded_2xl()
                    .bg(rgb(crate::theme::BG_ELEVATED()))
                    .border_1()
                    .border_color(rgb(crate::theme::BORDER_SUBTLE()))
                    .shadow_xl()
                    .gap_3p5()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .child(div().text_base().font_weight(gpui::FontWeight::BOLD).text_color(rgb(crate::theme::INK_PRIMARY())).child(format!("Roles & Permissions — #{}", self.active_room)))
                                    .child(div().text_xs().text_color(rgb(crate::theme::INK_MUTED())).child("Local role labels and preferences. Room access is controlled by membership.")),
                            )
                            .child(
                                div()
                                    .id("btn-close-room-perms")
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
                    .children(humans.into_iter().enumerate().map(|(idx, p)| {
                        let is_self = crate::persistence::is_self_participant(&p) || idx == 0;
                        let role = self.member_role_for(&p.id, is_self);
                        let perms = self.member_permissions_for(&p.id, is_self);
                        let pid = p.id.clone();
                        div()
                            .id(("perm-member-row", idx))
                            .p_3()
                            .rounded_xl()
                            .bg(rgb(crate::theme::BG_CANVAS()))
                            .border_1()
                            .border_color(rgb(crate::theme::BORDER_HAIRLINE()))
                            .flex()
                            .flex_col()
                            .gap_2()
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
                                            .child(div().text_xs().font_weight(gpui::FontWeight::BOLD).text_color(rgb(crate::theme::INK_PRIMARY())).child(p.display_name.clone()))
                                            .child(div().text_xs().text_color(rgb(crate::theme::INK_MUTED())).child(p.handle.clone())),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap_1()
                                            .children(MemberRole::ALL.into_iter().enumerate().map(|(ri, r)| {
                                                let active = role == r;
                                                let pid_r = pid.clone();
                                                div()
                                                    .id((SharedString::from(format!("perm-role-{idx}-{ri}")), ri))
                                                    .cursor_pointer()
                                                    .px_2()
                                                    .py_0p5()
                                                    .rounded_full()
                                                    .bg(if active { rgb(crate::theme::ACCENT_SOFT_BG()) } else { rgb(crate::theme::BG_SUBTLE()) })
                                                    .text_size(px(10.5))
                                                    .font_weight(if active { gpui::FontWeight::SEMIBOLD } else { gpui::FontWeight::MEDIUM })
                                                    .text_color(if active { rgb(crate::theme::ACCENT_INK()) } else { rgb(crate::theme::INK_SECONDARY()) })
                                                    .child(r.label())
                                                    .on_click(cx.listener(move |this, _, _, cx| {
                                                        this.set_member_role(&pid_r, r, cx);
                                                    }))
                                            })),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_wrap()
                                    .items_center()
                                    .gap_1p5()
                                    .children([
                                        ("invite", "Can Invite", perms.can_invite),
                                        ("context", "Can Upload Context", perms.can_upload_context),
                                        ("agents", "Can Configure Agents", perms.can_configure_agents),
                                    ].into_iter().enumerate().map(|(pi, (pkey, lbl, on))| {
                                        let pid_p = pid.clone();
                                        div()
                                            .id((SharedString::from(format!("perm-flag-{idx}-{pi}")), pi))
                                            .cursor_pointer()
                                            .px_2()
                                            .py_0p5()
                                            .rounded_md()
                                            .bg(if on { rgb(crate::theme::STATUS_READY_BG()) } else { rgb(crate::theme::BG_SUBTLE()) })
                                            .text_size(px(11.0))
                                            .text_color(if on { rgb(crate::theme::STATUS_READY_INK()) } else { rgb(crate::theme::INK_MUTED()) })
                                            .child(format!("{} {}", if on { "✓" } else { "○" }, lbl))
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.toggle_member_permission(&pid_p, pkey, cx);
                                            }))
                                    })),
                            )
                    })),
            )
            .into_any_element()
    }

    fn render_rename_shared_file_modal(&mut self, vp_w: f32, vp_h: f32, cx: &mut Context<Self>) -> AnyElement {
        let focused = self.active_input_field == ActiveInputField::RenameSharedFileInput;
        div()
            .id("rename-file-backdrop")
            .absolute()
            .inset_0()
            .bg(rgba(crate::theme::BG_BACKDROP))
            .flex()
            .items_center()
            .justify_center()
            .on_mouse_down(MouseButton::Left, cx.listener(|this, _, window, cx| {
                this.active_modal = ActiveModal::None;
                this.active_input_field = ActiveInputField::ChatMessage;
                let fh = this.composer_editor.read(cx).focus_handle.clone();
                window.focus(&fh);
                cx.notify();
            }))
            .child(
                div()
                    .id("rename-file-card")
                    .occlude()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .flex()
                    .flex_col()
                    .w(px(crate::theme::modal_width(vp_w, 420.0)))
                    .max_h(px(crate::theme::modal_max_height(vp_h, 300.0)))
                    .p_5()
                    .rounded_2xl()
                    .bg(rgb(crate::theme::BG_ELEVATED()))
                    .border_1()
                    .border_color(rgb(crate::theme::BORDER_SUBTLE()))
                    .shadow_xl()
                    .gap_3()
                    .child(div().text_sm().font_weight(gpui::FontWeight::BOLD).text_color(rgb(crate::theme::INK_PRIMARY())).child("Rename Shared Context File"))
                    .child(
                        div()
                            .id("input-rename-shared-file")
                            .cursor_text()
                            .px_3()
                            .py_2()
                            .rounded_xl()
                            .bg(rgb(crate::theme::BG_CANVAS()))
                            .border_1()
                            .border_color(if focused { rgb(crate::theme::ACCENT_PRIMARY()) } else { rgb(crate::theme::BORDER_HAIRLINE()) })
                            .text_xs()
                            .text_color(rgb(crate::theme::INK_PRIMARY()))
                            .child(if focused { format!("{}|", self.rename_file_draft) } else { self.rename_file_draft.clone() })
                            .on_mouse_down(MouseButton::Left, cx.listener(|this, _, window, cx| {
                                this.active_input_field = ActiveInputField::RenameSharedFileInput;
                                window.focus(&this.focus_handle);
                                cx.notify();
                            })),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_end()
                            .gap_2()
                            .child(
                                div()
                                    .id("btn-cancel-rename-file")
                                    .cursor_pointer()
                                    .px_3()
                                    .py_1p5()
                                    .rounded_lg()
                                    .bg(rgb(crate::theme::BG_SUBTLE()))
                                    .text_xs()
                                    .text_color(rgb(crate::theme::INK_BODY()))
                                    .child("Cancel")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.active_modal = ActiveModal::None;
                                        this.active_input_field = ActiveInputField::ChatMessage;
                                        cx.notify();
                                    })),
                            )
                            .child(
                                div()
                                    .id("btn-confirm-rename-file")
                                    .cursor_pointer()
                                    .px_3()
                                    .py_1p5()
                                    .rounded_lg()
                                    .bg(rgb(crate::theme::ACCENT_PRIMARY()))
                                    .text_xs()
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_color(rgb(crate::theme::ACCENT_ON_PRIMARY()))
                                    .child("Save Name")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.confirm_rename_shared_file(cx);
                                    })),
                            ),
                    ),
            )
            .into_any_element()
    }

    fn render_confirm_action_modal(&mut self, vp_w: f32, vp_h: f32, cx: &mut Context<Self>) -> AnyElement {
        let Some(action) = self.pending_destructive_action.clone() else {
            return div().id("confirm-act-empty").into_any_element();
        };
        let (title, body, btn_label) = match &action {
            PendingDestructiveAction::RemoveMember { participant } => (
                format!("Remove {}?", participant.display_name),
                format!("Remove {} from #{}? Their shared chat history remains visible.", participant.display_name, self.active_room),
                "Remove Member".to_string(),
            ),
            PendingDestructiveAction::RemoveAgent { participant } => (
                format!("Remove {}?", participant.display_name),
                format!("Remove AI agent {} from #{}? You can re-add it anytime.", participant.display_name, self.active_room),
                "Remove Agent".to_string(),
            ),
            PendingDestructiveAction::RemoveSharedFiles { summary, .. } => (
                "Remove Shared Context?".to_string(),
                summary.clone(),
                "Remove File(s)".to_string(),
            ),
        };

        div()
            .id("confirm-action-backdrop")
            .absolute()
            .inset_0()
            .bg(rgba(crate::theme::BG_BACKDROP))
            .flex()
            .items_center()
            .justify_center()
            .on_mouse_down(MouseButton::Left, cx.listener(|this, _, _, cx| {
                this.pending_destructive_action = None;
                this.active_modal = ActiveModal::None;
                cx.notify();
            }))
            .child(
                div()
                    .id("confirm-action-card")
                    .occlude()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .flex()
                    .flex_col()
                    .w(px(crate::theme::modal_width(vp_w, 420.0)))
                    .max_h(px(crate::theme::modal_max_height(vp_h, 300.0)))
                    .p_5()
                    .rounded_2xl()
                    .bg(rgb(crate::theme::BG_ELEVATED()))
                    .border_1()
                    .border_color(rgb(crate::theme::STATUS_DANGER_BORDER()))
                    .shadow_xl()
                    .gap_3p5()
                    .child(div().text_base().font_weight(gpui::FontWeight::BOLD).text_color(rgb(crate::theme::STATUS_DANGER_INK())).child(title))
                    .child(div().text_xs().line_height(rems(1.45)).text_color(rgb(crate::theme::INK_SECONDARY())).child(body))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_end()
                            .gap_2()
                            .child(
                                div()
                                    .id("btn-cancel-confirm-action")
                                    .cursor_pointer()
                                    .px_3p5()
                                    .py_1p5()
                                    .rounded_xl()
                                    .bg(rgb(crate::theme::BG_SUBTLE()))
                                    .text_xs()
                                    .text_color(rgb(crate::theme::INK_BODY()))
                                    .child("Cancel")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.pending_destructive_action = None;
                                        this.active_modal = ActiveModal::None;
                                        cx.notify();
                                    })),
                            )
                            .child(
                                div()
                                    .id("btn-exec-confirm-action")
                                    .cursor_pointer()
                                    .px_3p5()
                                    .py_1p5()
                                    .rounded_xl()
                                    .bg(rgb(0xdc2626))
                                    .hover(|s| s.opacity(0.92))
                                    .text_xs()
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_color(rgb(0xffffff))
                                    .child(btn_label)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.confirm_destructive_action(cx);
                                    })),
                            ),
                    ),
            )
            .into_any_element()
    }
}

