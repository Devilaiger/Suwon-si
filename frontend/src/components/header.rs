use gpui::{prelude::*, *};
use crate::components::composer::{bounds_drifted, bounds_tracker};
use crate::components::composer_editor::simple_tooltip;
use crate::state::GlobalChatApp;
use crate::theme::*;
use crate::types::*;

impl GlobalChatApp {
    pub fn render_window_chrome_bar(
        &mut self,
        window: &Window,
        compact: bool,
        vp_w: f32,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let cur_room = self.active_room.clone();
        let meta = self.room_metadata.get(&cur_room).cloned().unwrap_or_default();
        let avatar_path = meta
            .avatar_path
            .clone()
            .filter(|p| std::path::PathBuf::from(p).exists());
        let desc = if cur_room.starts_with("DM: ") {
            "Direct conversation".to_string()
        } else if !meta.description.trim().is_empty() {
            meta.description.clone()
        } else {
            String::new()
        };

        let human_count = self
            .participants
            .iter()
            .filter(|p| p.principal_type == "HUMAN")
            .count();
        let ai_count = self
            .participants
            .iter()
            .filter(|p| p.principal_type != "HUMAN" && p.principal_type != "SYSTEM")
            .count();
        let show_full_stats = vp_w == 0.0 || vp_w >= 880.0;
        let show_desc = vp_w == 0.0 || vp_w >= 860.0;
        let participants_label = if show_full_stats {
            format!(
                "{} {} · {} AI",
                human_count,
                if human_count == 1 { "person" } else { "people" },
                ai_count
            )
        } else {
            format!("{} · {} AI", human_count, ai_count)
        };
        let search_active = self.search_active;
        let is_maximized = window.is_maximized();
        let right_open = self.visible_right;

        div()
            .id("window-chrome-bar")
            .flex()
            .flex_row()
            .w_full()
            .h(px(HEADER_HEIGHT))
            .flex_shrink_0()
            .bg(rgb(BG_CANVAS()))
            .when(self.visible_left, |bar| {
                bar.child(self.render_left_chrome_slot(compact, cx))
            })
            // Center Header Chrome
            .child(
                div()
                    .flex_1()
                    .min_w(px(260.0))
                    .h(px(HEADER_HEIGHT))
                    .flex()
                    .flex_col()
                    .bg(rgb(BG_CANVAS()))
                    .border_b_1()
                    .border_color(rgb(BORDER_HAIRLINE()))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .h(px(HEADER_HEIGHT - TOP_RESIZE_EDGE_PX))
                            .mt(px(TOP_RESIZE_EDGE_PX))
                            .pl_4()
                            .pr_2()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .flex_1()
                                    .min_w(px(0.0))
                                    .h_full()
                                    .overflow_hidden()
                                    .when(!self.visible_left, |bar| {
                                        bar.child(
                                            div()
                                                .id("btn-header-hamburger-expand").focusable().tab_stop(true).focus(|s| s.bg(rgb(BG_ACTIVE_ROW())))
                                                .tooltip(simple_tooltip("Show navigation sidebar"))
                                                .flex()
                                                .items_center()
                                                .justify_center()
                                                .size(px(28.0))
                                                .flex_shrink_0()
                                                .rounded_lg()
                                                .bg(rgb(BG_SUBTLE()))
                                                .hover(|s| s.bg(rgb(BG_HOVER())))
                                                .cursor_pointer()
                                                .text_xs()
                                                .font_weight(FontWeight::BOLD)
                                                .text_color(rgb(INK_PRIMARY()))
                                                .child("☰")
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.left_sidebar_open = true;
                                                    this.persist_ui_prefs();
                                                    cx.notify();
                                                })),
                                        )
                                    })
                                    .child(
                                        div()
                                            .window_control_area(WindowControlArea::Drag)
                                            .flex()
                                            .flex_col()
                                            .justify_center()
                                            .flex_1()
                                            .h_full()
                                            .min_w(px(0.0))
                                            .overflow_hidden()
                                            .child(
                                                div()
                                                    .flex()
                                                    .items_center()
                                                    .gap_1p5()
                                                    .min_w(px(0.0))
                                                    .overflow_hidden()
                                                    .when_some(avatar_path, |hdr, path| {
                                                        hdr.child(
                                                            gpui::img(std::path::PathBuf::from(path))
                                                                .size(px(18.0))
                                                                .rounded_md()
                                                                .flex_shrink_0(),
                                                        )
                                                    })
                                                    .child(
                                                        div()
                                                            .text_sm()
                                                            .font_weight(FontWeight::MEDIUM)
                                                            .text_color(rgb(INK_SUBTLE()))
                                                            .flex_shrink_0()
                                                            .child(if cur_room.starts_with("DM: ") { "@" } else { "#" }),
                                                    )
                                                    .child(
                                                        div()
                                                            .text_sm()
                                                            .font_weight(FontWeight::BOLD)
                                                            .text_color(rgb(INK_PRIMARY()))
                                                            .truncate()
                                                            .child(cur_room.strip_prefix("DM: ").unwrap_or(&cur_room).to_string()),
                                                    )
                                                    .when(meta.is_muted, |hdr| {
                                                        hdr.child(compact_badge("Muted", BG_SUBTLE(), INK_MUTED(), None))
                                                    }),
                                            )
                                            .when(show_desc && !desc.is_empty(), |hdr| {
                                                hdr.child(
                                                    div()
                                                        .text_xs()
                                                        .text_color(rgb(INK_MUTED()))
                                                        .truncate()
                                                        .child(desc),
                                                )
                                            }),
                                    ),
                            )
                            // Right Controls + Participant Summary Pill (+ Native Caption Buttons if right sidebar hidden)
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_1p5()
                                    .flex_shrink_0()
                                    .child(
                                        div()
                                            .id("btn-header-participants").focusable().tab_stop(true).focus(|s| s.bg(rgb(BG_ACTIVE_ROW())))
                                            .tooltip(simple_tooltip("View room participants & AI summary"))
                                            .relative()
                                            .cursor_pointer()
                                            .flex()
                                            .items_center()
                                            .gap_1p5()
                                            .px_2p5()
                                            .py_1()
                                            .rounded_full()
                                            .bg(if self.header_participants_open { rgb(BG_ACTIVE_ROW()) } else { rgb(BG_SUBTLE()) })
                                            .border_1()
                                            .border_color(if self.header_participants_open { rgb(ACCENT_SOFT_BORDER()) } else { rgb(BORDER_HAIRLINE()) })
                                            .hover(|s| s.bg(rgb(BG_HOVER())))
                                            .child(bounds_tracker(cx.entity().downgrade(), |this, b| {
                                                let changed = bounds_drifted(this.header_participants_bounds, b);
                                                this.header_participants_bounds = b;
                                                changed && this.header_participants_open
                                            }))
                                            .child(div().size(px(6.0)).rounded_full().bg(rgb(STATUS_READY_DOT)))
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .font_weight(FontWeight::MEDIUM)
                                                    .text_color(rgb(INK_SECONDARY()))
                                                    .child(participants_label),
                                            )
                                            .on_click(cx.listener(|this, ev: &ClickEvent, window, cx| {
                                                let next = this.should_reopen_after_click(
                                                    ev,
                                                    this.header_participants_open,
                                                    |s| s.header_participants_open,
                                                );
                                                this.dismiss_all_floating_overlays();
                                                if next {
                                                    this.overlay_anchor = ev.position();
                                                    this.header_participants_open = true;
                                                }
                                                window.focus(&this.focus_handle);
                                                cx.notify();
                                            })),
                                    )
                                    .child(
                                        div().id("btn-stop-all").focusable().tab_stop(true).focus(|s| s.bg(rgb(BG_ACTIVE_ROW()))).tooltip(simple_tooltip("Stop all agents and tools"))
                                            .px_2().h(px(28.0)).flex().items_center().rounded(px(6.0))
                                            .text_xs().text_color(rgb(INK_SECONDARY())).cursor_pointer()
                                            .hover(|s| s.bg(rgb(STATUS_DANGER_BG())).text_color(rgb(STATUS_DANGER_INK())))
                                            .child("Stop all")
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                if let Some(tx) = &this.cmd_tx {
                                                    match tx.try_send(BackendCommand::EmergencyStop) {
                                                        Ok(()) => {
                                                            this.cancel_active_ui_generations();
                                                            this.set_toast("Stopping agents and tools…");
                                                        },
                                                        Err(_) => this.set_toast("Unable to send stop request; close the application to stop its runtimes."),
                                                    }
                                                }
                                                cx.notify();
                                            })),
                                    )
                                    .child(
                                        div()
                                            .id("btn-center-search").focusable().tab_stop(true).focus(|s| s.bg(rgb(BG_ACTIVE_ROW())))
                                            .tooltip(simple_tooltip(&format!("Search messages in room ({})", platform_search_shortcut())))
                                            .cursor_pointer()
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .size(px(28.0))
                                            .rounded_lg()
                                            .bg(if search_active { rgb(BG_ACTIVE_ROW()) } else { rgb(BG_CANVAS()) })
                                            .hover(|s| s.bg(rgb(BG_SUBTLE())).text_color(rgb(INK_PRIMARY())))
                                            .text_sm()
                                            .text_color(if search_active { rgb(ACCENT_INK()) } else { rgb(INK_MUTED()) })
                                            .child("⌕")
                                            .on_click(cx.listener(|this, _, window, cx| {
                                                this.search_active = !this.search_active;
                                                if this.search_active {
                                                    this.active_input_field = ActiveInputField::SearchWorkspace;
                                                    this.search_editor.update(cx, |ed, cx| ed.set_text(this.search_query.clone(), cx));
                                                    window.focus(&this.search_editor.read(cx).focus_handle);
                                                } else {
                                                    this.search_query.clear();
                                                    this.active_input_field = ActiveInputField::ChatMessage;
                                                    let fh = this.composer_editor.read(cx).focus_handle.clone();
                                                    window.focus(&fh);
                                                }
                                                cx.notify();
                                            })),
                                    )
                                    .child(
                                        div()
                                            .id("btn-center-toggle-sidebar").focusable().tab_stop(true).focus(|s| s.bg(rgb(BG_ACTIVE_ROW())))
                                            .tooltip(simple_tooltip(if right_open {
                                                "Hide room panel"
                                            } else {
                                                "Show room panel"
                                            }))
                                            .cursor_pointer()
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .size(px(28.0))
                                            .rounded_lg()
                                            .bg(if right_open { rgb(BG_SUBTLE()) } else { rgb(BG_CANVAS()) })
                                            .hover(|s| s.bg(rgb(BG_HOVER())).text_color(rgb(INK_PRIMARY())))
                                            .text_xs()
                                            .text_color(if right_open { rgb(INK_PRIMARY()) } else { rgb(INK_MUTED()) })
                                            .child("◫")
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.right_sidebar_open = !this.right_sidebar_open;
                                                this.persist_ui_prefs();
                                                cx.notify();
                                            })),
                                    )
                                    .child(
                                        div()
                                            .id("btn-center-more").focusable().tab_stop(true).focus(|s| s.bg(rgb(BG_ACTIVE_ROW())))
                                            .tooltip(simple_tooltip("Room actions & settings"))
                                            .cursor_pointer()
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .size(px(28.0))
                                            .rounded_lg()
                                            .hover(|s| s.bg(rgb(BG_SUBTLE())).text_color(rgb(INK_PRIMARY())))
                                            .text_xs()
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(rgb(INK_MUTED()))
                                            .child("•••")
                                            .on_click(cx.listener(|this, ev: &ClickEvent, window, cx| {
                                                let r = this.active_room.clone();
                                                let should_open = this.should_reopen_after_click(
                                                    ev,
                                                    this.room_context_menu.as_deref() == Some(r.as_str()),
                                                    |s| s.room_context_menu.as_deref() == Some(r.as_str()),
                                                );
                                                this.dismiss_all_floating_overlays();
                                                if should_open {
                                                    this.overlay_anchor = ev.position();
                                                    this.room_context_menu = Some(r);
                                                }
                                                window.focus(&this.focus_handle);
                                                cx.notify();
                                            })),
                                    )
                                    .when(!right_open && !cfg!(target_os = "macos"), |row| {
                                        row.child(div().w(px(1.0)).h(px(16.0)).bg(rgb(BORDER_HAIRLINE())).mx_0p5())
                                            .child(render_windows_caption_controls(is_maximized))
                                    }),
                            ),
                    ),
            )
            .when(right_open, |bar| {
                bar.child(self.render_right_chrome_slot(is_maximized, compact, cx))
            })
    }

    pub fn render_inline_search_bar(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let cur_room = self.active_room.clone();
        let search_active = self.search_active;
        let search_q = self.search_query.clone();
        let search_focused = self.active_input_field == ActiveInputField::SearchWorkspace;
        let match_count = if search_active && !search_q.trim().is_empty() {
            let ql = search_q.trim().to_lowercase();
            self.messages
                .iter()
                .filter(|m| crate::components::messages::message_matches(m, &ql))
                .count()
        } else {
            0
        };

        div()
            .w_full()
            // Collapsible Inline Conversation Search Strip
            .when(search_active, |hdr| {
                hdr.child(
                    div()
                        .id("header-inline-search-bar")
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .px_5()
                        .py_2()
                        .bg(rgb(BG_SIDEBAR_RIGHT()))
                        .border_b_1()
                        .border_color(rgb(BORDER_HAIRLINE()))
                        .child(
                            div()
                                .id("input-workspace-search")
                                .cursor_text()
                                .flex_1()
                                .min_w(px(0.0))
                                .flex()
                                .items_center()
                                .gap_2()
                                .px_3()
                                .py_1p5()
                                .rounded_lg()
                                .bg(rgb(BG_CANVAS()))
                                .border_1()
                                .border_color(if search_focused { rgb(ACCENT_PRIMARY()) } else { rgb(BORDER_SUBTLE()) })
                                .child(crate::icons::control_icon("search"))
                                .child(div().flex_1().min_w(px(0.)).child(self.search_editor.clone())),
                        )
                        .when(!search_q.trim().is_empty(), |row| {
                            row.child(
                                div()
                                    .text_xs()
                                    .text_color(rgb(INK_MUTED()))
                                    .child(format!("{} {}", match_count, if match_count == 1 { "match" } else { "matches" })),
                            )
                        })
                        .when(match_count > 0, |row| row.children([(-1, "↑"), (1, "↓")].into_iter().map(|(step, label)| {
                            div().id(if step < 0 { "search-prev" } else { "search-next" }).px_2().py_1().rounded_md().cursor_pointer()
                                .tooltip(simple_tooltip(if step < 0 { "Previous result" } else { "Next result" }))
                                .hover(|s| s.bg(rgb(BG_HOVER()))).child(label)
                                .on_click(cx.listener(move |this, _, _, cx| this.navigate_search_result(step, cx)))
                        })))
                        .child(
                            div()
                                .id("btn-close-inline-search").focusable().tab_stop(true).focus(|s| s.bg(rgb(BG_ACTIVE_ROW())))
                                .cursor_pointer()
                                .px_2()
                                .py_1()
                                .rounded_md()
                                .hover(|s| s.bg(rgb(BG_SUBTLE())))
                                .text_xs()
                                .text_color(rgb(INK_MUTED()))
                                .child("✕")
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.search_active = false;
                                    this.search_query.clear();
                                    this.active_input_field = ActiveInputField::ChatMessage;
                                    let fh = this.composer_editor.read(cx).focus_handle.clone();
                                    window.focus(&fh);
                                    cx.notify();
                                })),
                        ),
                )
            })
    }
}

impl GlobalChatApp {
    pub fn render_panel_resizer(&self, left: bool, cx: &mut Context<Self>) -> impl IntoElement {
        div().id(if left { "resize-navigation" } else { "resize-context" })
            .w(px(6.)).h_full().flex_shrink_0().cursor_col_resize()
            .bg(rgb(BORDER_HAIRLINE())).hover(|s| s.bg(rgb(ACCENT_SOFT_BORDER())))
            .tooltip(simple_tooltip("Drag to resize sidebar"))
            .on_mouse_down(MouseButton::Left, cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                this.dismiss_all_floating_overlays();
                this.resizing_panel = Some((left, event.position.x.into(), if left { this.left_width } else { this.right_width }));
                cx.stop_propagation(); cx.notify();
            }))
    }
    pub fn render_appearance_settings(&self, cx: &mut Context<Self>) -> impl IntoElement {
        div().flex().flex_col().gap_2().child(section_label("Appearance"))
            .child(div().flex().flex_wrap().gap_2().children([
                (Appearance::Light, "Light"),
                (Appearance::Dark, "Dark"),
                (Appearance::Midnight, "Midnight"),
                (Appearance::HighContrast, "High Contrast"),
                (Appearance::System, "System"),
            ].into_iter().map(|(mode, label)| {
                div().id(SharedString::from(format!("appearance-{label}")))
                    .px_3().py_2().rounded_md().cursor_pointer().focusable().tab_stop(true).border_1()
                    .border_color(rgb(if self.appearance == mode { ACCENT_SOFT_BORDER() } else { BORDER_SUBTLE() }))
                    .bg(rgb(if self.appearance == mode { BG_ACTIVE_ROW() } else { BG_SUBTLE() }))
                    .text_color(rgb(INK_PRIMARY())).child(label)
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.appearance = mode; apply_appearance(mode, window.appearance());
                        this.persist_ui_prefs(); window.refresh(); cx.notify();
                    }))
            })))
            .child(section_label("Message density"))
            .child(div().flex().gap_2().children(["Compact", "Comfortable", "Spacious"].into_iter().enumerate().map(|(i, label)| {
                div().id(("density", i)).px_3().py_2().rounded_md().cursor_pointer()
                    .bg(rgb(if self.density == i as u32 { BG_ACTIVE_ROW() } else { BG_SUBTLE() }))
                    .text_color(rgb(INK_PRIMARY())).child(label)
                    .on_click(cx.listener(move |this, _, _, cx| { this.density = i as u32; this.persist_ui_prefs(); cx.notify(); }))
            })))
    }
}

impl GlobalChatApp {
    pub fn navigate_search_result(&mut self, step: isize, cx: &mut Context<Self>) {
        let ids: Vec<String> = self.messages.iter().filter(|m| crate::components::messages::message_matches(m, &self.search_query)).map(|m| m.id.clone()).collect();
        if !ids.is_empty() {
            self.search_index = (self.search_index as isize + step).rem_euclid(ids.len() as isize) as usize;
            self.pending_scroll_message = Some(ids[self.search_index].clone());
            self.highlighted_message_id = Some(ids[self.search_index].clone());
            self.follow_latest = false; cx.notify();
        }
    }
}
