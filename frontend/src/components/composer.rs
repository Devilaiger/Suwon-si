use gpui::{prelude::*, *};
use std::path::PathBuf;
use std::time::Duration;

use crate::components::composer_editor::simple_tooltip;
use crate::state::GlobalChatApp;
use crate::theme::*;
use crate::types::*;

pub(crate) fn bounds_drifted(a: Bounds<Pixels>, b: Bounds<Pixels>) -> bool {
    (f32::from(a.origin.x) - f32::from(b.origin.x)).abs() > 0.5
        || (f32::from(a.origin.y) - f32::from(b.origin.y)).abs() > 0.5
        || (f32::from(a.size.width) - f32::from(b.size.width)).abs() > 0.5
        || (f32::from(a.size.height) - f32::from(b.size.height)).abs() > 0.5
}

pub(crate) fn bounds_tracker(
    app: WeakEntity<GlobalChatApp>,
    update: impl Fn(&mut GlobalChatApp, Bounds<Pixels>) -> bool + 'static,
) -> AnyElement {
    gpui::canvas(
        move |bounds, window, cx| {
            let mut needs_refresh = false;
            let _ = app.update(cx, |this, _cx| {
                needs_refresh = update(this, bounds);
            });
            if needs_refresh {
                let app_next = app.clone();
                window.on_next_frame(move |_, cx| {
                    let _ = app_next.update(cx, |_, cx| cx.notify());
                });
            }
        },
        |_, _, _, _| {},
    )
    .absolute()
    .inset_0()
    .size_full()
    .into_any_element()
}

/// Builds the room-aware composer placeholder text.
pub fn composer_placeholder_for_room(room: &str) -> String {
    let trimmed = room.trim();
    if let Some(dm) = trimmed.strip_prefix("DM: ") {
        format!("Ask {}, or @ an agent", dm.trim())
    } else if trimmed.is_empty() {
        "Ask Assist, or @ an agent".into()
    } else {
        format!("Message {}, or @ an agent", trimmed)
    }
}

/// Formats the compact status-dot badge and descriptive caption for the composer tray.
pub fn summarize_composer_tray_status(
    is_connected: bool,
    status_text: &str,
    typing_user: Option<&str>,
    active_generation_count: usize,
    ai_names: &[&str],
    active_room: &str,
) -> (String, String) {
    if let Some(typing) = typing_user {
        let n = active_generation_count.max(1);
        return (format!("{} working", n), typing.to_string());
    }
    if active_generation_count > 0 {
        let detail = if active_generation_count == 1 {
            "Generating response…".to_string()
        } else {
            format!("{} agents working…", active_generation_count)
        };
        return (format!("{} working", active_generation_count), detail);
    }
    if !is_connected {
        let trimmed = status_text.trim();
        let detail = if trimmed.is_empty() {
            "Connecting to local backend…".to_string()
        } else {
            trimmed.to_string()
        };
        return ("Connecting".into(), detail);
    }
    if ai_names.is_empty() {
        return (
            "0 connected".into(),
            format!("Add an AI teammate or @mention in #{}", active_room),
        );
    }
    let detail = match ai_names.len() {
        1 => format!("Room can route to {}", ai_names[0]),
        2 => format!("Room can route to {}, {}", ai_names[0], ai_names[1]),
        n => format!("Room can route to {}, {} and {} more", ai_names[0], ai_names[1], n - 2),
    };
    (format!("{} connected", ai_names.len()), detail)
}

fn tray_tile_palette(p: &UiParticipant) -> (String, u32, u32) {
    let is_ai = p.principal_type != "HUMAN" && p.principal_type != "SYSTEM";
    if !is_ai {
        let ch = p.display_name.chars().next().unwrap_or('U').to_uppercase().to_string();
        return (ch, ACCENT_SOFT_BG(), ACCENT_INK());
    }
    let name_low = p.display_name.to_lowercase();
    let model_low = p.provider_model.to_lowercase();
    let icon = if name_low.contains("grok") || model_low.contains("grok") {
        "✕"
    } else if name_low.contains("claude") || name_low.contains("atlas") {
        "*"
    } else if name_low.contains("gemini") || name_low.contains("orbit") {
        "✦"
    } else if name_low.contains("gpt") || name_low.contains("nova") {
        "⬡"
    } else if name_low.contains("deepseek") || name_low.contains("perplexity") || name_low.contains("qwen") || name_low.contains("kimi") {
        "🌐"
    } else {
        "⚡"
    };
    let (tile_bg, tile_fg, _, _) =
        crate::components::messages::agent_identity_palette(&p.display_name, &p.provider_model);
    (icon.into(), tile_bg, tile_fg)
}

/// Maps normalized perimeter phase `t_norm` in `[0.0, 1.0)` along a rounded rectangle
/// (`w x h`, corner `radius`) to `((x, y), (inward_nx, inward_ny))`, starting at `(r, 0.0)`.
pub fn composer_perimeter_point_and_inward_normal(
    w: f32,
    h: f32,
    radius: f32,
    t_norm: f32,
) -> ((f32, f32), (f32, f32)) {
    let r = radius.min(w * 0.45).min(h * 0.45).max(1.0);
    let top_len = (w - 2.0 * r).max(0.0);
    let side_len = (h - 2.0 * r).max(0.0);
    let arc_len = std::f32::consts::FRAC_PI_2 * r;
    let total = 2.0 * top_len + 2.0 * side_len + 4.0 * arc_len;
    if total <= 0.0 {
        return ((0.0, 0.0), (0.0, 0.0));
    }
    let mut s = t_norm.rem_euclid(1.0) * total;

    if s <= top_len {
        return ((r + s, 0.0), (0.0, 1.0));
    }
    s -= top_len;

    if s <= arc_len {
        let theta = -std::f32::consts::FRAC_PI_2 + (s / arc_len) * std::f32::consts::FRAC_PI_2;
        let (c, sn) = (theta.cos(), theta.sin());
        return (((w - r) + r * c, r + r * sn), (-c, -sn));
    }
    s -= arc_len;

    if s <= side_len {
        return ((w, r + s), (-1.0, 0.0));
    }
    s -= side_len;

    if s <= arc_len {
        let theta = (s / arc_len) * std::f32::consts::FRAC_PI_2;
        let (c, sn) = (theta.cos(), theta.sin());
        return (((w - r) + r * c, (h - r) + r * sn), (-c, -sn));
    }
    s -= arc_len;

    if s <= top_len {
        return ((w - r - s, h), (0.0, -1.0));
    }
    s -= top_len;

    if s <= arc_len {
        let theta = std::f32::consts::FRAC_PI_2 + (s / arc_len) * std::f32::consts::FRAC_PI_2;
        let (c, sn) = (theta.cos(), theta.sin());
        return ((r + r * c, (h - r) + r * sn), (-c, -sn));
    }
    s -= arc_len;

    if s <= side_len {
        return ((0.0, h - r - s), (1.0, 0.0));
    }
    s -= side_len;

    let theta = std::f32::consts::PI + (s / arc_len).clamp(0.0, 1.0) * std::f32::consts::FRAC_PI_2;
    let (c, sn) = (theta.cos(), theta.sin());
    ((r + r * c, r + r * sn), (-c, -sn))
}

/// Samples a clockwise point `(x, y)` on a rounded rectangle perimeter `[0, w] x [0, h]`,
/// starting at `(r, 0.0)` and wrapping smoothly for `t_norm` across `[0.0, 1.0]`.
pub fn composer_perimeter_point(w: f32, h: f32, radius: f32, t_norm: f32) -> (f32, f32) {
    composer_perimeter_point_and_inward_normal(w, h, radius, t_norm).0
}

#[inline]
fn rgb_f32(hex: u32) -> (f32, f32, f32) {
    (
        ((hex >> 16) & 0xff) as f32 / 255.0,
        ((hex >> 8) & 0xff) as f32 / 255.0,
        (hex & 0xff) as f32 / 255.0,
    )
}

#[inline]
fn lerp_rgb(a: (f32, f32, f32), b: (f32, f32, f32), t: f32) -> (f32, f32, f32) {
    let k = t.clamp(0.0, 1.0);
    (a.0 + (b.0 - a.0) * k, a.1 + (b.1 - a.1) * k, a.2 + (b.2 - a.2) * k)
}

fn paint_composer_iridescent_rim(
    bounds: Bounds<Pixels>,
    dark: bool,
    focused: bool,
    phase: f32,
    window: &mut Window,
) {
    let bw = f32::from(bounds.size.width);
    let bh = f32::from(bounds.size.height);
    if bw < 80.0 || bh < 40.0 {
        return;
    }

    const BEAM_FRAC: f32 = 0.34;
    let base_alpha = if dark {
        if focused { 0.96 } else { 0.84 }
    } else if focused {
        0.84
    } else {
        0.64
    };

    let (tail_c, mid_c, head_c) = if dark {
        match current_theme_palette() {
            ThemePalette::MidnightViolet => ((0.35, 0.68, 1.0), rgb_f32(ACCENT_PRIMARY()), rgb_f32(ACCENT_INK())),
            ThemePalette::GraphiteTeal => ((0.32, 0.78, 0.98), rgb_f32(ACCENT_PRIMARY()), rgb_f32(ACCENT_INK())),
            ThemePalette::ArcticBlue => ((0.40, 0.84, 1.0), rgb_f32(ACCENT_PRIMARY()), rgb_f32(ACCENT_INK())),
            ThemePalette::ObsidianAmber => ((0.96, 0.62, 0.24), rgb_f32(ACCENT_PRIMARY()), rgb_f32(ACCENT_INK())),
        }
    } else {
        (rgb_f32(ACCENT_PRIMARY()), rgb_f32(ACCENT_PRIMARY_HOVER()), (0.45, 0.40, 0.96))
    };

    let paint_ribbon = |inset: f32, thickness: f32, alpha_scale: f32, seg_count: usize, window: &mut Window| {
        let ox = bounds.left();
        let oy = bounds.top();
        let steps_per_seg: usize = 2;

        for i in 0..seg_count {
            let u0 = i as f32 / seg_count as f32;
            let u1 = (i + 1) as f32 / seg_count as f32;
            let um = 0.5 * (u0 + u1);

            let fade = (um * std::f32::consts::PI).sin().max(0.0).powf(1.25);
            let a = fade * base_alpha * alpha_scale;
            if a <= 0.005 {
                continue;
            }

            let (cr, cg, cb) = if um < 0.5 {
                lerp_rgb(tail_c, mid_c, um * 2.0)
            } else {
                lerp_rgb(mid_c, head_c, (um - 0.5) * 2.0)
            };

            let mut out_pts = Vec::with_capacity(steps_per_seg + 1);
            let mut in_pts = Vec::with_capacity(steps_per_seg + 1);
            for s in 0..=steps_per_seg {
                let frac = s as f32 / steps_per_seg as f32;
                let u = u0 + (u1 - u0) * frac;
                let t = phase - BEAM_FRAC * (1.0 - u);
                let ((px0, py0), (nx, ny)) = composer_perimeter_point_and_inward_normal(bw, bh, 17.0, t);
                out_pts.push(point(ox + px(px0 + nx * inset), oy + px(py0 + ny * inset)));
                in_pts.push(point(
                    ox + px(px0 + nx * (inset + thickness)),
                    oy + px(py0 + ny * (inset + thickness)),
                ));
            }

            let mut builder = PathBuilder::fill();
            builder.move_to(out_pts[0]);
            for pt in out_pts.iter().skip(1) {
                builder.line_to(*pt);
            }
            for pt in in_pts.iter().rev() {
                builder.line_to(*pt);
            }
            builder.close();
            if let Ok(path) = builder.build() {
                window.paint_path(path, Rgba { r: cr, g: cg, b: cb, a });
            }
        }
    };

    paint_ribbon(0.5, 4.0, 0.25, 36, window);
    paint_ribbon(0.5, 1.7, 1.0, 44, window);
}

impl GlobalChatApp {
    pub fn render_composer(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let is_chat_focused = self.active_input_field == ActiveInputField::ChatMessage;
        let typing_indicator = self.typing_user.clone();
        let editor_has_text = !self.composer_editor.read(cx).buf.text.trim().is_empty();
        let pending_sched_count = self
            .scheduled_messages
            .iter()
            .filter(|s| s.status == "PENDING" || s.status == "SENDING")
            .count();
        let can_send = editor_has_text || !self.pending_attachments.is_empty();
        let has_selected_recipients = self.everyone_selected
            || self.recipient_mode == RecipientMode::AllRoomAi
            || !self.selected_recipient_ids.is_empty();
        let room_ais: Vec<UiParticipant> = self
            .participants
            .iter()
            .filter(|p| p.principal_type != "HUMAN" && p.principal_type != "SYSTEM")
            .cloned()
            .collect();
        let everyone = self.everyone_selected || self.recipient_mode == RecipientMode::AllRoomAi;
        let external_client = room_ais.iter()
            .filter(|agent| crate::persistence::is_external_mcp_participant(agent)
                && (everyone || self.selected_recipient_ids.contains(&agent.id)))
            .find_map(|agent| {
                let name = agent.display_name.to_ascii_lowercase();
                if name.starts_with("codex") { Some(0) }
                else if name.starts_with("antigravity") { Some(1) }
                else if name.starts_with("claude code") { Some(2) }
                else if name.starts_with("vs code / copilot") { Some(4) }
                else { None }
            });
        let tray_participants: Vec<UiParticipant> = if !room_ais.is_empty() {
            room_ais.iter().take(4).cloned().collect()
        } else {
            self.participants.iter().take(4).cloned().collect()
        };
        let ai_name_refs: Vec<&str> = room_ais.iter().map(|p| p.display_name.as_str()).collect();
        let (mut tray_badge, tray_detail) = summarize_composer_tray_status(
            self.is_connected,
            &self.status_text,
            typing_indicator.as_deref(),
            self.active_generation_ids.len(),
            &ai_name_refs,
            &self.active_room,
        );
        let is_working = typing_indicator.is_some() || !self.active_generation_ids.is_empty();
        let is_connecting = !self.is_connected && !is_working;
        let external_count = room_ais.iter()
            .filter(|participant| crate::persistence::is_external_mcp_participant(participant))
            .count();
        if self.is_connected && !is_working && external_count > 0 {
            let count = room_ais.len();
            tray_badge = format!("{count} {}", if count == 1 { "agent" } else { "agents" });
        }
        let has_connected_ais = self.is_connected && room_ais.len() > external_count;
        let dark_mode = is_dark();
        let footer_color = COMPOSER_FOOTER_INK();

        div()
            .w_full()
            .min_w(px(0.0))
            .flex()
            .flex_col()
            .items_center()
            .px_4()
            .pt_1()
            .pb_2p5()
            .flex_shrink_0()
            .bg(rgb(BG_CANVAS()))
            .child(
                div()
                    .w_full()
                    .max_w(px(CONVERSATION_MAX_WIDTH))
                    .min_w(px(0.0))
                    .flex()
                    .flex_col()
                    .gap_2()
                    // Optional Edit Banner
                    .when_some(self.editing_message_id.clone(), |box_elem, _| {
                        box_elem.child(
                            div()
                                .id("composer-edit-banner")
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap_2()
                                .px_3()
                                .py_1p5()
                                .rounded_lg()
                                .bg(rgb(ACCENT_SOFT_BG()))
                                .border_1()
                                .border_color(rgb(ACCENT_SOFT_BORDER()))
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap_2()
                                        .child(crate::icons::control_icon("edit").size(px(13.0)).text_color(rgb(ACCENT_INK())))
                                        .child(
                                            div()
                                                .text_xs()
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(rgb(ACCENT_INK()))
                                                .child("Editing message · Enter to save, Esc to cancel"),
                                        ),
                                )
                                .child(
                                    div()
                                        .id("btn-cancel-edit-banner").focusable().tab_stop(true).focus(|s| s.bg(rgb(BG_ACTIVE_ROW())))
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .size(px(20.0))
                                        .flex_shrink_0()
                                        .rounded_full()
                                        .hover(|s| s.bg(rgb(BG_ACTIVE_ROW())))
                                        .cursor_pointer()
                                        .text_xs()
                                        .text_color(rgb(INK_MUTED()))
                                        .child("×")
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.cancel_edit_message(cx);
                                        })),
                                ),
                        )
                    })
                    // Optional Reply Banner
                    .when_some(self.replying_to.clone(), |box_elem, (reply_sender, reply_text)| {
                        box_elem.child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap_2()
                                .px_3()
                                .py_1p5()
                                .rounded_lg()
                                .bg(rgb(ACCENT_SOFT_BG()))
                                .border_1()
                                .border_color(rgb(ACCENT_SOFT_BORDER()))
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap_2()
                                        .flex_1()
                                        .min_w(px(0.0))
                                        .overflow_hidden()
                                        .child(div().text_xs().font_weight(FontWeight::BOLD).text_color(rgb(ACCENT_INK())).child("↩"))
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
                                                        .text_color(rgb(ACCENT_INK()))
                                                        .child(format!("Replying to {}", reply_sender)),
                                                )
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .text_color(rgb(INK_SECONDARY()))
                                                        .truncate()
                                                        .child(reply_text),
                                                ),
                                        ),
                                )
                                .child(
                                    div()
                                        .id("btn-cancel-reply-banner").focusable().tab_stop(true).focus(|s| s.bg(rgb(BG_ACTIVE_ROW())))
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .size(px(20.0))
                                        .flex_shrink_0()
                                        .rounded_full()
                                        .hover(|s| s.bg(rgb(BG_ACTIVE_ROW())))
                                        .cursor_pointer()
                                        .text_xs()
                                        .text_color(rgb(INK_MUTED()))
                                        .child("✕")
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.replying_to = None; this.replying_to_id = None;
                                            cx.notify();
                                        })),
                                ),
                        )
                    })
                    // Layered Glass Outer Shell + Inset Raised Prompt Card + Integrated Status Tray
                    .child(
                        div()
                            .id("composer-outer-tray")
                            .w_full()
                            .min_w(px(0.0))
                            .rounded(px(20.0))
                            .bg(rgba(COMPOSER_TRAY_GLASS()))
                            .border_1()
                            .border_color(rgba(COMPOSER_TRAY_RIM()))
                            .pt(px(3.0))
                            .px(px(3.0))
                            .pb_0()
                            .overflow_hidden()
                            .flex()
                            .flex_col()
                            .shadow_md()
                            .child(
                                div()
                                    .id("capsule-input-box")
                                    .drag_over::<ExternalPaths>(|s, _, _, _| s.bg(rgb(ACCENT_SOFT_BG())).border_color(rgb(ACCENT_PRIMARY())))
                                    .on_drop(cx.listener(|this, paths: &ExternalPaths, _, cx| this.attach_validated_paths(paths.paths(), cx)))
                                    .relative()
                                    .w_full()
                                    .min_w(px(0.0))
                                    .overflow_hidden()
                                    .flex()
                                    .flex_col()
                                    .gap_3()
                                    .px_4()
                                    .pt_3()
                                    .pb_3()
                                    .rounded(px(17.0))
                                    .bg(rgba(COMPOSER_CARD_GLASS()))
                                    .border_1()
                                    .border_color(rgba(COMPOSER_CARD_RIM()))
                                    .cursor_text()
                                    .child(bounds_tracker(cx.entity().downgrade(), |this, b| {
                                        let changed = bounds_drifted(this.composer_box_bounds, b);
                                        this.composer_box_bounds = b;
                                        changed && (this.tag_menu_open || this.audience_menu_open || this.emoji_picker_open || this.composer_add_menu_open)
                                    }))
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.active_input_field = ActiveInputField::ChatMessage;
                                        let fh = this.composer_editor.read(cx).focus_handle.clone();
                                        window.focus(&fh);
                                        cx.notify();
                                    }))
                            // Recipient Chips Row (Above Editor)
                            .when(has_selected_recipients, |box_elem| {
                                let is_all_ai = self.everyone_selected || self.recipient_mode == RecipientMode::AllRoomAi;
                                let chips: Vec<UiParticipant> = if is_all_ai {
                                    Vec::new()
                                } else {
                                    self.selected_recipient_ids
                                        .iter()
                                        .filter_map(|pid| self.participants.iter().find(|p| &p.id == pid).cloned())
                                        .collect()
                                };
                                let room_ai_count = self
                                    .participants
                                    .iter()
                                    .filter(|p| p.principal_type != "HUMAN" && p.principal_type != "SYSTEM")
                                    .count();
                                box_elem.child(
                                    div()
                                        .id("recipient-chips-bar")
                                        .flex()
                                        .flex_wrap()
                                        .items_center()
                                        .gap_1p5()
                                        .pb_1p5()
                                        .border_b_1()
                                        .border_color(rgb(BORDER_HAIRLINE()))
                                        .child(div().text_xs().font_weight(FontWeight::MEDIUM).text_color(rgb(INK_MUTED())).child("To"))
                                        .when(is_all_ai, |row| {
                                            row.child(
                                                div()
                                                    .id("chip-recipient-everyone")
                                                    .flex()
                                                    .items_center()
                                                    .gap_1p5()
                                                    .px_2()
                                                    .py_0p5()
                                                    .rounded_full()
                                                    .bg(rgb(ACCENT_SOFT_BG()))
                                                    .border_1()
                                                    .border_color(rgb(ACCENT_SOFT_BORDER()))
                                                    .child(
                                                        div()
                                                            .text_xs()
                                                            .font_weight(FontWeight::SEMIBOLD)
                                                            .text_color(rgb(ACCENT_INK()))
                                                            .child(format!("@everyone ({} AI)", room_ai_count)),
                                                    )
                                                    .child(
                                                        div()
                                                            .id("btn-rm-everyone-chip").focusable().tab_stop(true).focus(|s| s.bg(rgb(BG_ACTIVE_ROW())))
                                                            .cursor_pointer()
                                                            .text_xs()
                                                            .font_weight(FontWeight::BOLD)
                                                            .text_color(rgb(ACCENT_INK()))
                                                            .hover(|s| s.text_color(rgb(STATUS_DANGER_INK())))
                                                            .child("×")
                                                            .on_click(cx.listener(|this, _, window, cx| {
                                                                this.remove_recipient_chip(None, cx);
                                                                let fh = this.composer_editor.read(cx).focus_handle.clone();
                                                                window.focus(&fh);
                                                            })),
                                                    ),
                                            )
                                        })
                                        .children(chips.into_iter().enumerate().map(|(c_idx, p)| {
                                            let pid = p.id.clone();
                                            let is_ai = p.principal_type != "HUMAN";
                                            let badge_char = if is_ai {
                                                "✦".to_string()
                                            } else {
                                                p.display_name.chars().next().unwrap_or('?').to_uppercase().to_string()
                                            };
                                            div()
                                                .id(("chip-recipient", c_idx))
                                                .flex()
                                                .items_center()
                                                .gap_1p5()
                                                .pl_1()
                                                .pr_2()
                                                .py_0p5()
                                                .rounded_full()
                                                .bg(if is_ai { rgb(ACCENT_SOFT_BG()) } else { rgb(BG_SUBTLE()) })
                                                .border_1()
                                                .border_color(if is_ai { rgb(ACCENT_SOFT_BORDER()) } else { rgb(BORDER_SUBTLE()) })
                                                .child(
                                                    div()
                                                        .flex()
                                                        .items_center()
                                                        .justify_center()
                                                        .size(px(16.0))
                                                        .rounded_full()
                                                        .bg(rgb(BG_CANVAS()))
                                                        .text_xs()
                                                        .font_weight(FontWeight::BOLD)
                                                        .text_color(if is_ai { rgb(ACCENT_INK()) } else { rgb(INK_SECONDARY()) })
                                                        .child(badge_char),
                                                )
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .font_weight(FontWeight::MEDIUM)
                                                        .text_color(rgb(INK_PRIMARY()))
                                                        .child(p.display_name),
                                                )
                                                .child(
                                                    div()
                                                        .id(("btn-rm-chip", c_idx))
                                                        .cursor_pointer()
                                                        .text_xs()
                                                        .font_weight(FontWeight::BOLD)
                                                        .text_color(rgb(INK_MUTED()))
                                                        .hover(|s| s.text_color(rgb(STATUS_DANGER_INK())))
                                                        .child("×")
                                                        .on_click(cx.listener(move |this, _, window, cx| {
                                                            this.remove_recipient_chip(Some(&pid), cx);
                                                            let fh = this.composer_editor.read(cx).focus_handle.clone();
                                                            window.focus(&fh);
                                                        })),
                                                )
                                        }))
                                        .child(
                                            div()
                                                .id("btn-clear-all-recipients").focusable().tab_stop(true).focus(|s| s.bg(rgb(BG_ACTIVE_ROW())))
                                                .cursor_pointer()
                                                .px_1p5()
                                                .py_0p5()
                                                .rounded_md()
                                                .hover(|s| s.bg(rgb(BG_SUBTLE())))
                                                .text_xs()
                                                .text_color(rgb(INK_MUTED()))
                                                .child("Clear")
                                                .on_click(cx.listener(|this, _, window, cx| {
                                                    this.clear_all_recipients(cx);
                                                    let fh = this.composer_editor.read(cx).focus_handle.clone();
                                                    window.focus(&fh);
                                                })),
                                        ),
                                )
                            })
                            .when_some(external_client, |box_elem, client| box_elem.child(
                                div().flex().flex_wrap().items_center().gap_2().text_xs().text_color(rgb(INK_MUTED()))
                                    .child("External agent tags wait for an automatic worker or a client to check its inbox.")
                                    .child(div().id("composer-external-agent-setup").cursor_pointer()
                                        .text_color(rgb(ACCENT_INK())).child("Set up replies")
                                        .on_click(cx.listener(move |app, _, _, cx| {
                                            app.active_modal = ActiveModal::Invite;
                                            app.invite_step = InviteStep::AiTeammate;
                                            app.ai_subtab = AiSubTab::ProviderAccount;
                                            app.mcp_client_index = client;
                                            cx.notify();
                                        }))),
                            ))
                            // Attachment Preview Row (Above Editor)
                            .when(!self.pending_attachments.is_empty(), |box_elem| {
                                let atts = self.pending_attachments.clone();
                                let compat = self.evaluate_composer_compatibility();
                                box_elem.child(
                                    div()
                                        .id("staged-attachments-preview")
                                        .flex()
                                        .flex_col()
                                        .gap_1p5()
                                        .pb_1p5()
                                        .border_b_1()
                                        .border_color(rgb(BORDER_HAIRLINE()))
                                        .child(
                                            div()
                                                .flex()
                                                .flex_wrap()
                                                .items_center()
                                                .gap_2()
                                                .children(atts.into_iter().enumerate().map(|(a_idx, att)| {
                                                    let att_id = att.id.clone();
                                                    let size_str = crate::attachments::format_bytes(att.byte_size);
                                                    let local_path = PathBuf::from(&att.local_path);
                                                    let kind_label = crate::attachments::classify_media_kind(&att.ext.to_ascii_lowercase(), att.is_image);
                                                    div()
                                                        .id(("att-preview-card", a_idx))
                                                        .flex()
                                                        .items_center()
                                                        .gap_2()
                                                        .px_2()
                                                        .py_1()
                                                        .rounded_lg()
                                                        .bg(rgb(BG_CARD_SUBTLE()))
                                                        .border_1()
                                                        .border_color(rgb(BORDER_SUBTLE()))
                                                        .child(if att.is_image {
                                                            gpui::img(local_path).size(px(32.0)).rounded_lg().into_any_element()
                                                        } else {
                                                            div()
                                                                .flex()
                                                                .items_center()
                                                                .justify_center()
                                                                .w(px(34.0))
                                                                .h(px(30.0))
                                                                .rounded_md()
                                                                .bg(rgb(BG_SUBTLE()))
                                                                .border_1()
                                                                .border_color(rgb(BORDER_DEFAULT()))
                                                                .text_xs()
                                                                .font_weight(FontWeight::BOLD)
                                                                .text_color(rgb(INK_SECONDARY()))
                                                                .child(kind_label)
                                                                .into_any_element()
                                                        })
                                                        .child(
                                                            div()
                                                                .flex()
                                                                .flex_col()
                                                                .max_w(px(160.0))
                                                                .overflow_hidden()
                                                                .child(
                                                                    div()
                                                                        .text_xs()
                                                                        .font_weight(FontWeight::MEDIUM)
                                                                        .text_color(rgb(INK_PRIMARY()))
                                                                        .truncate()
                                                                        .child(att.filename),
                                                                )
                                                                .child(div().text_xs().text_color(rgb(INK_MUTED())).child(size_str)),
                                                        )
                                                        .child(
                                                            div()
                                                                .id(("btn-rm-att", a_idx))
                                                                .cursor_pointer()
                                                                .px_1()
                                                                .text_xs()
                                                                .font_weight(FontWeight::BOLD)
                                                                .text_color(rgb(INK_MUTED()))
                                                                .hover(|s| s.text_color(rgb(STATUS_DANGER_INK())))
                                                                .child("×")
                                                                .on_click(cx.listener(move |this, _, window, cx| {
                                                                    this.remove_pending_attachment(&att_id, cx);
                                                                    let fh = this.composer_editor.read(cx).focus_handle.clone();
                                                                    window.focus(&fh);
                                                                })),
                                                        )
                                                })),
                                        )
                                        .when(!compat.entries.is_empty(), |wrap| {
                                            wrap.child(
                                                div()
                                                    .flex()
                                                    .flex_wrap()
                                                    .items_center()
                                                    .gap_1p5()
                                                    .children(compat.entries.into_iter().enumerate().map(|(c_idx, entry)| {
                                                        let (bg_c, bd_c, fg_c) = match entry.route {
                                                            crate::capabilities::DeliveryRoutePlan::NativeBrowserUpload
                                                            | crate::capabilities::DeliveryRoutePlan::MultimodalVisionImage => {
                                                                (rgb(ACCENT_SOFT_BG()), rgb(ACCENT_SOFT_BORDER()), rgb(ACCENT_INK()))
                                                            }
                                                            crate::capabilities::DeliveryRoutePlan::PreprocessedTextExtraction => {
                                                                (rgb(STATUS_INFO_BG()), rgb(STATUS_INFO_BORDER()), rgb(STATUS_INFO_INK()))
                                                            }
                                                            crate::capabilities::DeliveryRoutePlan::BlockedIncompatible => {
                                                                (rgb(STATUS_DANGER_BG()), rgb(STATUS_DANGER_BORDER()), rgb(STATUS_DANGER_INK()))
                                                            }
                                                        };
                                                        let rid_ov = entry.recipient_id.clone();
                                                        let can_ov = entry.can_override_vision;
                                                        div()
                                                            .id(("compat-pill", c_idx))
                                                            .tooltip(simple_tooltip(entry.explanation))
                                                            .flex()
                                                            .items_center()
                                                            .gap_1()
                                                            .px_2()
                                                            .py_0p5()
                                                            .rounded_full()
                                                            .bg(bg_c)
                                                            .border_1()
                                                            .border_color(bd_c)
                                                            .text_xs()
                                                            .text_color(fg_c)
                                                            .child(entry.badge_text)
                                                            .when(can_ov, |b| {
                                                                b.child(
                                                                    div()
                                                                        .id(("btn-ov-vision", c_idx))
                                                                        .cursor_pointer()
                                                                        .underline()
                                                                        .font_weight(FontWeight::BOLD)
                                                                        .child("Enable Vision")
                                                                        .on_click(cx.listener(move |this, _, _, cx| {
                                                                            this.toggle_vision_override_for_participant(&rid_ov, cx);
                                                                        })),
                                                                )
                                                            })
                                                    })),
                                            )
                                        }),
                                )
                            })
                                    // Multiline Editor
                                    .child(div().w_full().py_0p5().child(self.composer_editor.clone()))
                                    // Minimal Control Row: [+] [Cube Room/Auto v] ... [Mic] [Send Circle]
                                    .child(
                                        div()
                                            .w_full()
                                            .min_w(px(0.0))
                                            .overflow_hidden()
                                            .flex()
                                            .items_center()
                                            .justify_between()
                                            .gap_2()
                                            .child(
                                                div()
                                                    .flex_1()
                                                    .min_w(px(0.0))
                                                    .overflow_hidden()
                                                    .flex()
                                                    .items_center()
                                                    .gap_2()
                                                    .child(
                                                        div()
                                                            .id("btn-composer-add").focusable().tab_stop(true).focus(|s| s.bg(rgb(BG_ACTIVE_ROW())))
                                                            .tooltip(simple_tooltip("Attach, mention (@), emoji, or schedule"))
                                                            .cursor_pointer()
                                                            .flex()
                                                            .items_center()
                                                            .justify_center()
                                                            .size(px(32.0))
                                                            .flex_shrink_0()
                                                            .rounded_full()
                                                            .bg(if self.composer_add_menu_open { rgba((ACCENT_SOFT_BG() << 8) | 0xcc) } else { rgba(COMPOSER_CIRCLE_GLASS()) })
                                                            .border_1()
                                                            .border_color(if self.composer_add_menu_open { rgb(ACCENT_SOFT_BORDER()) } else { rgba(COMPOSER_CIRCLE_RIM()) })
                                                            .hover(|s| s.bg(rgba(COMPOSER_CIRCLE_GLASS_HOVER())))
                                                            .child(bounds_tracker(cx.entity().downgrade(), |this, b| {
                                                                let changed = bounds_drifted(this.add_btn_bounds, b);
                                                                this.add_btn_bounds = b;
                                                                changed && (this.composer_add_menu_open || this.tag_menu_open || this.emoji_picker_open)
                                                            }))
                                                            .child(crate::icons::control_icon("plus").size(px(15.0)).text_color(if self.composer_add_menu_open { rgb(ACCENT_INK()) } else { rgb(INK_PRIMARY()) }))
                                                            .on_click(cx.listener(|this, ev: &ClickEvent, window, cx| {
                                                                let next = this.should_reopen_after_click(
                                                                    ev,
                                                                    this.composer_add_menu_open,
                                                                    |s| s.composer_add_menu_open,
                                                                );
                                                                this.dismiss_all_floating_overlays();
                                                                if next {
                                                                    this.overlay_anchor = ev.position();
                                                                    this.composer_add_menu_open = true;
                                                                }
                                                                this.composer_editor.update(cx, |ed, _| ed.set_mention_popup_open(false));
                                                                this.active_input_field = ActiveInputField::ChatMessage;
                                                                let fh = this.composer_editor.read(cx).focus_handle.clone();
                                                                window.focus(&fh);
                                                                cx.notify();
                                                            })),
                                                    )
                                                    .child(
                                                        div()
                                                            .id("btn-audience-pill").focusable().tab_stop(true).focus(|s| s.bg(rgb(BG_ACTIVE_ROW())))
                                                            .tooltip(simple_tooltip("Select recipients or @everyone"))
                                                            .flex()
                                                            .items_center()
                                                            .gap_1p5()
                                                            .min_w(px(0.0))
                                                            .max_w(px(176.0))
                                                            .px_2()
                                                            .h(px(30.0))
                                                            .rounded_full()
                                                            .bg(if has_selected_recipients { rgb(ACCENT_SOFT_BG()) } else { rgba(0x00000000) })
                                                            .border_1()
                                                            .border_color(if has_selected_recipients { rgb(ACCENT_SOFT_BORDER()) } else { rgba(0x00000000) })
                                                            .hover(|s| s.bg(rgba(COMPOSER_CIRCLE_GLASS())))
                                                            .cursor_pointer()
                                                            .child(bounds_tracker(cx.entity().downgrade(), |this, b| {
                                                                let changed = bounds_drifted(this.audience_btn_bounds, b);
                                                                this.audience_btn_bounds = b;
                                                                changed && this.audience_menu_open
                                                            }))
                                                            .child(crate::icons::control_icon("cube").size(px(15.0)).text_color(if has_selected_recipients { rgb(ACCENT_INK()) } else { rgb(INK_SECONDARY()) }))
                                                            .child(
                                                                div()
                                                                    .min_w(px(0.0))
                                                                    .text_sm()
                                                                    .font_weight(FontWeight::MEDIUM)
                                                                    .text_color(if has_selected_recipients { rgb(ACCENT_INK()) } else { rgb(INK_PRIMARY()) })
                                                                    .truncate()
                                                                    .child(self.audience_mode.clone()),
                                                            )
                                                            .child(crate::icons::control_icon("chevron_down").size(px(12.0)).text_color(rgb(INK_MUTED())))
                                                            .on_click(cx.listener(|this, ev: &ClickEvent, window, cx| {
                                                                let next = this.should_reopen_after_click(
                                                                    ev,
                                                                    this.audience_menu_open,
                                                                    |s| s.audience_menu_open,
                                                                );
                                                                this.dismiss_all_floating_overlays();
                                                                if next {
                                                                    this.overlay_anchor = ev.position();
                                                                    this.audience_menu_open = true;
                                                                }
                                                                this.composer_editor.update(cx, |ed, _| ed.set_mention_popup_open(false));
                                                                let fh = this.composer_editor.read(cx).focus_handle.clone();
                                                                window.focus(&fh);
                                                                cx.notify();
                                                            })),
                                                    ),
                                            )
                                            .child(
                                                div()
                                                    .flex()
                                                    .flex_shrink_0()
                                                    .items_center()
                                                    .gap_1p5()
                                                    .child(
                                                        div()
                                                            .id("btn-voice-input").focusable().tab_stop(true).focus(|s| s.bg(rgb(BG_ACTIVE_ROW())))
                                                            .tooltip(simple_tooltip("Voice dictation (Win+H in composer)"))
                                                            .cursor_pointer()
                                                            .flex()
                                                            .items_center()
                                                            .justify_center()
                                                            .size(px(32.0))
                                                            .flex_shrink_0()
                                                            .rounded_full()
                                                            .hover(|s| s.bg(rgba(COMPOSER_CIRCLE_GLASS())).text_color(rgb(INK_PRIMARY())))
                                                            .text_color(rgb(INK_MUTED()))
                                                            .child(crate::icons::control_icon("voice").size(px(16.0)))
                                                            .on_click(cx.listener(|this, _, window, cx| {
                                                                this.dismiss_all_floating_overlays();
                                                                this.active_input_field = ActiveInputField::ChatMessage;
                                                                let fh = this.composer_editor.read(cx).focus_handle.clone();
                                                                window.focus(&fh);
                                                                this.set_toast("Voice dictation ready — press Win+H with cursor in composer");
                                                                cx.notify();
                                                            })),
                                                    )
                                                    .child(
                                                        div()
                                                            .id("btn-send-capsule").focusable().tab_stop(true).focus(|s| s.bg(rgb(BG_ACTIVE_ROW())))
                                                            .tooltip(simple_tooltip(if self.editing_message_id.is_some() { "Save edit (Enter)" } else if can_send { "Send message (Enter)" } else { "Type a message or attach a file" }))
                                                            .flex()
                                                            .items_center()
                                                            .justify_center()
                                                            .size(px(32.0))
                                                            .flex_shrink_0()
                                                            .rounded_full()
                                                            .border_1()
                                                            .border_color(if can_send { rgb(ACCENT_PRIMARY_HOVER()) } else { rgba(COMPOSER_CIRCLE_RIM()) })
                                                            .bg(if can_send { rgb(ACCENT_PRIMARY()) } else { rgba(COMPOSER_CIRCLE_GLASS()) })
                                                            .hover(|s| if can_send { s.bg(rgb(ACCENT_PRIMARY_HOVER())) } else { s.bg(rgba(COMPOSER_CIRCLE_GLASS_HOVER())) })
                                                            .cursor(CursorStyle::PointingHand)
                                                            .child(crate::icons::control_icon("send").size(px(14.0)).text_color(rgb(if can_send { ACCENT_ON_PRIMARY() } else { INK_SECONDARY() })))
                                                            .on_click(cx.listener(|this, _, window, cx| {
                                                                this.dismiss_all_floating_overlays();
                                                                this.active_input_field = ActiveInputField::ChatMessage;
                                                                let fh = this.composer_editor.read(cx).focus_handle.clone();
                                                                window.focus(&fh);
                                                                let has_content = !this.composer_editor.read(cx).buf.text.trim().is_empty()
                                                                    || !this.pending_attachments.is_empty();
                                                                if has_content {
                                                                    this.submit_composer_message(cx);
                                                                } else {
                                                                    this.set_toast("Type a message or click + to attach a file");
                                                                    cx.notify();
                                                                }
                                                            })),
                                                    ),
                                            ),
                                    )
                                    // Revolving iridescent blue-to-violet border beam around the glass prompt card
                                    .child({
                                        let rim_canvas = move |phase: f32| {
                                            gpui::canvas(
                                                |_, _, _| {},
                                                move |bounds, _, window, _| {
                                                    paint_composer_iridescent_rim(bounds, dark_mode, is_chat_focused, phase, window);
                                                },
                                            )
                                            .size_full()
                                        };
                                        if self.reduced_motion {
                                            div()
                                                .absolute()
                                                .inset_0()
                                                .size_full()
                                                .child(rim_canvas(0.10))
                                                .into_any_element()
                                        } else {
                                            div()
                                                .absolute()
                                                .inset_0()
                                                .size_full()
                                                .with_animation(
                                                    "composer-rim-orbit-anim",
                                                    Animation::new(Duration::from_millis(3600)).repeat(),
                                                    move |el, delta| el.child(rim_canvas(delta)),
                                                )
                                                .into_any_element()
                                        }
                                    }),
                            )
                            // Lower Integrated Status, Green-Dot Count Pill & Manage Row
                            .child(
                                div()
                                    .id("composer-status-tray")
                                    .w_full()
                                    .min_w(px(0.0))
                                    .px_3()
                                    .py_2p5()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .gap_2p5()
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w(px(0.0))
                                            .overflow_hidden()
                                            .flex()
                                            .items_center()
                                            .gap_2()
                                            .when(!tray_participants.is_empty(), |row| {
                                                row.child(
                                                    div()
                                                        .id("btn-tray-participants")
                                                        .tooltip(simple_tooltip("View room participants & AI teammates"))
                                                        .cursor_pointer()
                                                        .px_1()
                                                        .py_0p5()
                                                        .rounded_md()
                                                        .hover(|s| s.bg(rgba(COMPOSER_CIRCLE_GLASS())))
                                                        .flex()
                                                        .items_center()
                                                        .flex_shrink_0()
                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                            this.dismiss_all_floating_overlays();
                                                            this.right_sidebar_open = true;
                                                            this.room_panel = RoomPanel::Roster;
                                                            this.persist_ui_prefs();
                                                            cx.notify();
                                                        }))
                                                        .children(tray_participants.iter().enumerate().map(|(idx, p)| {
                                                            let (glyph, tile_bg, tile_fg) = tray_tile_palette(p);
                                                            div()
                                                                .size(px(19.0))
                                                                .when(idx > 0, |d| d.ml(px(-4.0)))
                                                                .rounded(px(5.5))
                                                                .bg(rgb(tile_bg))
                                                                .border_1()
                                                                .border_color(rgb(COMPOSER_TRAY_BG()))
                                                                .flex()
                                                                .items_center()
                                                                .justify_center()
                                                                .text_xs()
                                                                .font_weight(FontWeight::BOLD)
                                                                .text_color(rgb(tile_fg))
                                                                .child(glyph)
                                                        })),
                                                )
                                            })
                                            .child({
                                                let (pill_bg, pill_border, dot_color, text_color) = if is_working || has_connected_ais {
                                                    (
                                                        (STATUS_READY_BG() << 8) | 0xff,
                                                        (STATUS_READY_BORDER() << 8) | 0xff,
                                                        STATUS_READY_DOT_COLOR(),
                                                        STATUS_READY_INK(),
                                                    )
                                                } else if is_connecting {
                                                    (
                                                        (STATUS_WARN_BG() << 8) | 0xff,
                                                        (STATUS_WARN_BORDER() << 8) | 0xff,
                                                        STATUS_WARN_DOT_COLOR(),
                                                        STATUS_WARN_INK(),
                                                    )
                                                } else {
                                                    (COMPOSER_CIRCLE_GLASS(), COMPOSER_CIRCLE_RIM(), INK_MUTED(), INK_SECONDARY())
                                                };
                                                let base_dot = div().size(px(6.0)).rounded_full().bg(rgb(dot_color));
                                                let dot_el: AnyElement = if is_working && !self.reduced_motion {
                                                    base_dot
                                                        .with_animation(
                                                            "tray-working-pulse",
                                                            Animation::new(Duration::from_millis(THINKING_PULSE_MS))
                                                                .repeat()
                                                                .with_easing(pulsating_between(0.45, 1.0)),
                                                            |el, op| el.opacity(op),
                                                        )
                                                        .into_any_element()
                                                } else {
                                                    base_dot.into_any_element()
                                                };
                                                div()
                                                    .id("btn-tray-status-pill")
                                                    .tooltip(simple_tooltip("Inspect room models & runtime status"))
                                                    .cursor_pointer()
                                                    .flex()
                                                    .items_center()
                                                    .gap_1p5()
                                                    .h(px(22.0))
                                                    .px_2p5()
                                                    .rounded_full()
                                                    .flex_shrink_0()
                                                    .bg(rgba(pill_bg))
                                                    .border_1()
                                                    .border_color(rgba(pill_border))
                                                    .hover(|s| s.opacity(0.9))
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.dismiss_all_floating_overlays();
                                                        this.right_sidebar_open = true;
                                                        this.room_panel = RoomPanel::Models;
                                                        this.persist_ui_prefs();
                                                        cx.notify();
                                                    }))
                                                    .child(dot_el)
                                                    .child(
                                                        div()
                                                            .text_xs()
                                                            .font_weight(FontWeight::MEDIUM)
                                                            .text_color(rgb(text_color))
                                                            .child(tray_badge),
                                                    )
                                            })
                                            .child(
                                                div()
                                                    .min_w(px(0.0))
                                                    .text_xs()
                                                    .text_color(rgb(INK_MUTED()))
                                                    .truncate()
                                                    .child(tray_detail),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap_1p5()
                                            .flex_shrink_0()
                                            .when(pending_sched_count > 0, |row| {
                                                row.child(
                                                    div()
                                                        .id("btn-view-scheduled-queue").focusable().tab_stop(true).focus(|s| s.bg(rgb(BG_ACTIVE_ROW())))
                                                        .tooltip(simple_tooltip("View scheduled messages"))
                                                        .cursor_pointer()
                                                        .flex_shrink_0()
                                                        .px_2()
                                                        .py_0p5()
                                                        .rounded_full()
                                                        .bg(rgb(ACCENT_SOFT_BG()))
                                                        .border_1()
                                                        .border_color(rgb(ACCENT_SOFT_BORDER()))
                                                        .hover(|s| s.bg(rgb(BG_ACTIVE_ROW())))
                                                        .text_xs()
                                                        .font_weight(FontWeight::MEDIUM)
                                                        .text_color(rgb(ACCENT_INK()))
                                                        .child(format!("⏱ {}", pending_sched_count))
                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                            this.dismiss_all_floating_overlays();
                                                            this.open_schedule_modal(true, cx);
                                                        })),
                                                )
                                            })
                                            .child(
                                                div()
                                                    .id("btn-composer-manage").focusable().tab_stop(true).focus(|s| s.bg(rgb(BG_ACTIVE_ROW())))
                                                    .tooltip(simple_tooltip("Manage room AI teammates & members"))
                                                    .cursor_pointer()
                                                    .px_2()
                                                    .py_1()
                                                    .rounded_md()
                                                    .hover(|s| s.bg(rgba(COMPOSER_CIRCLE_GLASS_HOVER())))
                                                    .text_xs()
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .text_color(rgb(INK_PRIMARY()))
                                                    .child("Manage")
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.dismiss_all_floating_overlays();
                                                        this.room_modal_target = Some(this.active_room.clone());
                                                        this.room_manage_tab_ais = true;
                                                        this.active_modal = ActiveModal::ManageAiTeammates;
                                                        cx.notify();
                                                    })),
                                            ),
                                    ),
                            ),
                    )
                    // Centered Quiet Footer Hint
                    .child(
                        div()
                            .w_full()
                            .flex()
                            .items_center()
                            .justify_center()
                            .pt_0p5()
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(rgba(footer_color))
                                    .text_center()
                                    .child("Enter to send · Shift + Enter for a new line · AI can make mistakes."),
                            ),
                    ),
            )
    }
}
