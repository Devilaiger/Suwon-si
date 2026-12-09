use gpui::{prelude::*, *};
use crate::components::composer::{bounds_drifted, bounds_tracker};
use crate::components::composer_editor::simple_tooltip;
use crate::state::GlobalChatApp;
use crate::theme::*;
use crate::types::*;

/// Extracts a single uppercase initial monogram for a DM contact name.
pub fn dm_avatar_letter(dm_name: &str) -> String {
    dm_name
        .trim()
        .chars()
        .next()
        .map(|c| c.to_uppercase().to_string())
        .unwrap_or_else(|| "?".into())
}

impl GlobalChatApp {
    pub fn render_left_chrome_slot(&mut self, compact: bool, cx: &mut Context<Self>) -> impl IntoElement {
        let sidebar_w = self.left_width;
        let ws_name = self.current_workspace.clone();

        div()
            .flex()
            .flex_row()
            .w(px(sidebar_w))
            .min_w(px(LEFT_MIN))
            .flex_shrink_0()
            .h(px(HEADER_HEIGHT))
            .bg(rgb(BG_SIDEBAR_LEFT()))
            .border_r_1()
            .border_color(rgb(BORDER_HAIRLINE()))
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.0))
                    .h(px(HEADER_HEIGHT - TOP_RESIZE_EDGE_PX))
                    .mt(px(TOP_RESIZE_EDGE_PX))
                    .px_3()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_1p5()
                    .when(cfg!(target_os = "macos"), |row| {
                        row.child(
                            div()
                                .flex()
                                .items_center()
                                .gap_1p5()
                                .mr_1()
                                .child(
                                    div()
                                        .id("btn-traffic-close").focusable().tab_stop(true).focus(|s| s.bg(rgb(BG_ACTIVE_ROW())))
                                        .size(px(11.0))
                                        .rounded_full()
                                        .bg(rgb(0xff5f56))
                                        .border_1()
                                        .border_color(rgb(0xe0443e))
                                        .hover(|s| s.bg(rgb(0xe0443e)))
                                        .cursor_pointer()
                                        .on_click(cx.listener(|_, _, _, cx| {
                                            cx.quit();
                                        })),
                                )
                                .child(
                                    div()
                                        .id("btn-traffic-minimize").focusable().tab_stop(true).focus(|s| s.bg(rgb(BG_ACTIVE_ROW())))
                                        .size(px(11.0))
                                        .rounded_full()
                                        .bg(rgb(0xffbd2e))
                                        .border_1()
                                        .border_color(rgb(0xdea123))
                                        .hover(|s| s.bg(rgb(0xdea123)))
                                        .cursor_pointer()
                                        .on_click(cx.listener(|_, _, window, _| {
                                            window.minimize_window();
                                        })),
                                )
                                .child(
                                    div()
                                        .id("btn-traffic-zoom").focusable().tab_stop(true).focus(|s| s.bg(rgb(BG_ACTIVE_ROW())))
                                        .size(px(11.0))
                                        .rounded_full()
                                        .bg(rgb(0x27c93f))
                                        .border_1()
                                        .border_color(rgb(0x1aab29))
                                        .hover(|s| s.bg(rgb(0x1aab29)))
                                        .cursor_pointer()
                                        .on_click(cx.listener(|_, _, window, _| {
                                            window.zoom_window();
                                        })),
                                ),
                        )
                    })
                    .child(
                        div()
                            .id("btn-brand-header").focusable().tab_stop(true).focus(|s| s.bg(rgb(BG_ACTIVE_ROW())))
                            .cursor_pointer()
                            .flex()
                            .items_center()
                            .min_w(px(0.0))
                            .px_1p5()
                            .py_1()
                            .rounded_lg()
                            .bg(if self.workspace_menu_open { rgb(BG_HOVER()) } else { rgb(BG_SIDEBAR_LEFT()) })
                            .hover(|s| s.bg(rgb(BG_HOVER())))
                            .child(bounds_tracker(cx.entity().downgrade(), |this, b| {
                                let changed = bounds_drifted(this.workspace_btn_bounds, b);
                                this.workspace_btn_bounds = b;
                                changed && this.workspace_menu_open
                            }))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .min_w(px(0.0))
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap_1p5()
                                            .child(
                                                div()
                                                    .size(px(18.0))
                                                    .flex_shrink_0()
                                                    .rounded_md()
                                                    .bg(rgb(ACCENT_PRIMARY()))
                                                    .flex()
                                                    .items_center()
                                                    .justify_center()
                                                    .text_xs()
                                                    .font_weight(FontWeight::BOLD)
                                                    .text_color(rgb(0xffffff))
                                                    .child("C"),
                                            )
                                            .child(
                                                div()
                                                    .text_sm()
                                                    .font_weight(FontWeight::BOLD)
                                                    .text_color(rgb(INK_PRIMARY()))
                                                    .truncate()
                                                    .child(ws_name),
                                            )
                                            .child(div().text_xs().text_color(rgb(INK_MUTED())).child("▾")),
                                    )
                                    .when(!compact, |hdr| {
                                        hdr.child(
                                            div()
                                                .text_xs()
                                                .text_color(rgb(INK_MUTED()))
                                                .truncate()
                                                .child("Humans + AI workspace"),
                                        )
                                    }),
                            )
                            .on_click(cx.listener(|this, ev: &ClickEvent, window, cx| {
                                let next = this.should_reopen_after_click(
                                    ev,
                                    this.workspace_menu_open,
                                    |s| s.workspace_menu_open,
                                );
                                this.dismiss_all_floating_overlays();
                                if next {
                                    this.overlay_anchor = ev.position();
                                    this.workspace_menu_open = true;
                                }
                                window.focus(&this.focus_handle);
                                cx.notify();
                            })),
                    )
                    .child(
                        div()
                            .flex_1()
                            .h_full()
                            .window_control_area(WindowControlArea::Drag),
                    )
                    .child(
                        div()
                            .id("btn-left-sidebar-collapse").focusable().tab_stop(true).focus(|s| s.bg(rgb(BG_ACTIVE_ROW())))
                            .tooltip(simple_tooltip("Collapse navigation sidebar"))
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
                            .child("◀")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.left_sidebar_open = false;
                                this.persist_ui_prefs();
                                cx.notify();
                            })),
                    ),
            )
    }

    pub fn render_left_sidebar(&mut self, compact: bool, cx: &mut Context<Self>) -> impl IntoElement {
        let cur_room = self.active_room.clone();
        let humans: Vec<_> = self
            .participants
            .iter()
            .filter(|p| p.principal_type == "HUMAN")
            .cloned()
            .collect();
        let sidebar_w = self.left_width;
        let unread_inbox = self.inbox_unread_count();
        let inbox_active = self.active_modal == ActiveModal::Inbox;

        div()
            .flex()
            .flex_col()
            .w(px(sidebar_w))
            .min_w(px(LEFT_MIN))
            .flex_shrink_0()
            .h_full()
            .bg(rgb(BG_SIDEBAR_LEFT()))
            .border_r_1()
            .border_color(rgb(BORDER_HAIRLINE()))
            .justify_between()
            // Scrollable Navigation Area
            .child(
                div()
                    .id("sidebar-nav-scroll")
                    .flex_1()
                    .min_h(px(0.0))
                    .flex()
                    .flex_col()
                    .pt_2()
                    .overflow_y_scroll()
                    .track_scroll(&self.sidebar_scroll_handle)
                    // Primary Action: New conversation
                    .child(
                        div().px_3().pb_2p5().child(
                            div()
                                .id("btn-new-conversation").focusable().tab_stop(true).focus(|s| s.bg(rgb(BG_ACTIVE_ROW())))
                                .flex()
                                .items_center()
                                .justify_center()
                                .gap_1p5()
                                .w_full()
                                .h(px(34.0))
                                .px_3()
                                .rounded_lg()
                                .bg(rgb(ACCENT_PRIMARY()))
                                .hover(|s| s.bg(rgb(ACCENT_PRIMARY_HOVER())))
                                .cursor_pointer()
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(0xffffff))
                                .child(crate::icons::control_icon("plus").text_color(rgb(0xffffff)))
                                .child("New conversation")
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.messages.clear();
                                    this.typing_user = None;
                                    this.active_input_field = ActiveInputField::ChatMessage;
                                    let fh = this.composer_editor.read(cx).focus_handle.clone();
                                    window.focus(&fh);
                                    cx.notify();
                                })),
                        ),
                    )
                    // Primary Navigation (Search & Inbox)
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_0p5()
                            .px_2p5()
                            .child(
                                div()
                                    .id("btn-search-anything").focusable().tab_stop(true).focus(|s| s.bg(rgb(BG_ACTIVE_ROW())))
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .px_2()
                                    .py_1p5()
                                    .rounded_lg()
                                    .bg(if self.search_active { rgb(BG_ACTIVE_ROW()) } else { rgb(BG_SIDEBAR_LEFT()) })
                                    .hover(|s| s.bg(rgb(BG_HOVER())))
                                    .cursor_pointer()
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap_2()
                                            .child(
                                                div()
                                                    .w(px(16.0))
                                                    .text_center()
                                                    .text_sm()
                                                    .text_color(rgb(INK_MUTED()))
                                                    .child(crate::icons::control_icon("search")),
                                            )
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .font_weight(FontWeight::MEDIUM)
                                                    .text_color(rgb(INK_SECONDARY()))
                                                    .child("Search"),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .px_1p5()
                                            .py_0p5()
                                            .rounded_md()
                                            .bg(rgb(BG_SUBTLE()))
                                            .border_1()
                                            .border_color(rgb(BORDER_SUBTLE()))
                                            .text_xs()
                                            .text_color(rgb(INK_MUTED()))
                                            .child(platform_search_shortcut()),
                                    )
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.command_open = true;
                                        this.command_query.clear(); this.command_index = 0;
                                        this.command_editor.update(cx, |ed, cx| ed.clear(cx));
                                        let fh = this.command_editor.read(cx).focus_handle.clone(); window.focus(&fh);
                                        cx.notify();
                                    })),
                            )
                            .child(
                                div()
                                    .id("btn-inbox").focusable().tab_stop(true).focus(|s| s.bg(rgb(BG_ACTIVE_ROW())))
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .px_2()
                                    .py_1p5()
                                    .rounded_lg()
                                    .bg(if inbox_active { rgb(BG_ACTIVE_ROW()) } else { rgb(BG_SIDEBAR_LEFT()) })
                                    .hover(|s| s.bg(rgb(BG_HOVER())))
                                    .cursor_pointer()
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap_2()
                                            .child(
                                                div()
                                                    .w(px(16.0))
                                                    .text_center()
                                                    .text_xs()
                                                    .text_color(rgb(INK_MUTED()))
                                                    .child(crate::icons::control_icon("inbox")),
                                            )
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .font_weight(FontWeight::MEDIUM)
                                                    .text_color(if inbox_active { rgb(INK_PRIMARY()) } else { rgb(INK_SECONDARY()) })
                                                    .child("Inbox"),
                                            ),
                                    )
                                    .when(unread_inbox > 0, |row| {
                                        row.child(compact_badge(
                                            &format!("{}", unread_inbox),
                                            ACCENT_SOFT_BG(),
                                            ACCENT_INK(),
                                            Some(ACCENT_SOFT_BORDER()),
                                        ))
                                    })
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.open_inbox_modal(cx);
                                    })),
                            ),
                    )
                    // YOUR SPACES
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .mt_3p5()
                            .px_2p5()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .px_2()
                                    .mb_1()
                                    .child(div().id("toggle-spaces").cursor_pointer().focusable().tab_stop(true).focus(|s| s.bg(rgb(BG_ACTIVE_ROW()))).child(section_label(if self.spaces_collapsed { "▸ YOUR SPACES" } else { "▾ YOUR SPACES" })).on_click(cx.listener(|this, _, _, cx| { this.spaces_collapsed = !this.spaces_collapsed; this.persist_ui_prefs(); cx.notify(); })))
                                    .child(
                                        div()
                                            .id("btn-add-space").focusable().tab_stop(true).focus(|s| s.bg(rgb(BG_ACTIVE_ROW())))
                                            .tooltip(simple_tooltip("Create room"))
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
                                            .child(crate::icons::control_icon("plus"))
                                            .on_click(cx.listener(|this, _, window, cx| {
                                                this.open_create_room_modal(cx);
                                                window.focus(&this.focus_handle);
                                            })),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap_0p5()
                                    .children(self.rooms.iter().enumerate().filter(|_| !self.spaces_collapsed).map(|(idx, (room_name, unread_opt))| {
                                        let is_active = cur_room == *room_name;
                                        let r_name = room_name.clone();
                                        let r_ctx = room_name.clone();
                                        let r_ctx_btn = room_name.clone();
                                        let r_bounds = room_name.clone();
                                        let meta = self.room_metadata.get(room_name).cloned().unwrap_or_default();
                                        let avatar_path = meta
                                            .avatar_path
                                            .clone()
                                            .filter(|p| std::path::PathBuf::from(p).exists());
                                        let initial = room_name
                                            .chars()
                                            .next()
                                            .map(|c| c.to_uppercase().to_string())
                                            .unwrap_or_else(|| "#".into());
                                        let unread_n = unread_opt.unwrap_or(0);
                                        let grp: SharedString = format!("space-row-{}", idx).into();

                                        div()
                                            .id(("room-item", idx)).focusable().tab_stop(true).focus(|s| s.bg(rgb(BG_ACTIVE_ROW())))
                                            .group(grp.clone())
                                            .flex()
                                            .items_center()
                                            .justify_between()
                                            .gap_1p5()
                                            .px_2()
                                            .py_1p5()
                                            .rounded_lg()
                                            .border_1()
                                            .border_color(if is_active { rgb(ACCENT_SOFT_BORDER()) } else { rgb(BG_SIDEBAR_LEFT()) })
                                            .cursor_pointer()
                                            .bg(if is_active { rgb(BG_ACTIVE_ROW()) } else { rgb(BG_SIDEBAR_LEFT()) })
                                            .hover(|s| s.bg(rgb(if is_active { BG_ACTIVE_ROW() } else { BG_HOVER() })))
                                            .child(bounds_tracker(cx.entity().downgrade(), move |this, b| {
                                                let prev = this.room_row_bounds.get(&r_bounds).copied().unwrap_or_default();
                                                let changed = bounds_drifted(prev, b);
                                                this.room_row_bounds.insert(r_bounds.clone(), b);
                                                changed && this.room_context_menu.as_deref() == Some(r_bounds.as_str())
                                            }))
                                            .child(
                                                div()
                                                    .flex()
                                                    .items_center()
                                                    .gap_2()
                                                    .flex_1()
                                                    .min_w(px(0.0))
                                                    .overflow_hidden()
                                                    .child(match avatar_path {
                                                        Some(p) => gpui::img(std::path::PathBuf::from(p))
                                                            .size(px(18.0))
                                                            .rounded_md()
                                                            .flex_shrink_0()
                                                            .into_any_element(),
                                                        None => {
                                                            if meta.avatar_path.is_some() {
                                                                div()
                                                                    .size(px(18.0))
                                                                    .rounded_md()
                                                                    .bg(rgb(ACCENT_SOFT_BG()))
                                                                    .flex()
                                                                    .items_center()
                                                                    .justify_center()
                                                                    .flex_shrink_0()
                                                                    .text_xs()
                                                                    .font_weight(FontWeight::BOLD)
                                                                    .text_color(rgb(ACCENT_INK()))
                                                                    .child(initial)
                                                                    .into_any_element()
                                                            } else {
                                                                div()
                                                                    .w(px(16.0))
                                                                    .text_center()
                                                                    .flex_shrink_0()
                                                                    .text_xs()
                                                                    .font_weight(FontWeight::MEDIUM)
                                                                    .text_color(if is_active { rgb(ACCENT_INK()) } else { rgb(INK_SUBTLE()) })
                                                                    .child("#")
                                                                    .into_any_element()
                                                            }
                                                        }
                                                    })
                                                    .child(
                                                        div()
                                                            .flex_1()
                                                            .text_xs()
                                                            .font_weight(if is_active { FontWeight::SEMIBOLD } else { FontWeight::MEDIUM })
                                                            .text_color(if is_active { rgb(INK_PRIMARY()) } else { rgb(INK_SECONDARY()) })
                                                            .truncate()
                                                            .child(r_name.clone()),
                                                    ),
                                            )
                                            .child(
                                                div()
                                                    .flex()
                                                    .items_center()
                                                    .gap_1()
                                                    .flex_shrink_0()
                                                    .when(meta.is_pinned, |row| {
                                                        row.child(div().text_xs().text_color(rgb(INK_SUBTLE())).child("•"))
                                                    })
                                                    .when(meta.is_muted, |row| {
                                                        row.child(div().text_xs().text_color(rgb(INK_SUBTLE())).child("🔇"))
                                                    })
                                                    .when(unread_n > 0 && !is_active, |row| {
                                                        row.child(compact_badge(
                                                            &format!("{}", unread_n),
                                                            ACCENT_SOFT_BG(),
                                                            ACCENT_INK(),
                                                            None,
                                                        ))
                                                    })
                                                    .child(
                                                        div()
                                                            .id(("room-more-btn", idx))
                                                            .opacity(0.0)
                                                            .group_hover(grp, |s| s.opacity(1.0))
                                                            .px_1()
                                                            .rounded_md()
                                                            .hover(|s| s.bg(rgb(BG_CANVAS())))
                                                            .text_xs()
                                                            .text_color(rgb(INK_MUTED()))
                                                            .child(crate::icons::control_icon("more"))
                                                            .on_click(cx.listener(move |this, ev: &ClickEvent, _, cx| {
                                                                cx.stop_propagation();
                                                                let should_open = this.should_reopen_after_click(
                                                                    ev,
                                                                    this.room_context_menu.as_deref() == Some(r_ctx_btn.as_str()),
                                                                    |s| s.room_context_menu.as_deref() == Some(r_ctx_btn.as_str()),
                                                                );
                                                                this.dismiss_all_floating_overlays();
                                                                if should_open {
                                                                    this.overlay_anchor = ev.position();
                                                                    this.room_context_menu = Some(r_ctx_btn.clone());
                                                                }
                                                                cx.notify();
                                                            })),
                                                    )
                                                    .when(is_active, |row| {
                                                        row.child(div().size(px(6.0)).rounded_full().bg(rgb(ACCENT_INK())))
                                                    }),
                                            )
                                            .on_click(cx.listener({
                                                let r = r_name.clone();
                                                move |this, _, _, cx| {
                                                    this.room_context_menu = None;
                                                    this.switch_room(&r, cx);
                                                }
                                            }))
                                            .on_mouse_down(MouseButton::Right, cx.listener(move |this, ev: &MouseDownEvent, _, cx| {
                                                cx.stop_propagation();
                                                this.dismiss_all_floating_overlays();
                                                this.overlay_anchor = ev.position;
                                                this.room_context_menu = Some(r_ctx.clone());
                                                cx.notify();
                                            }))
                                    })),
                            ),
                    )
                    // DIRECT MESSAGES
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .mt_3p5()
                            .px_2p5()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .px_2()
                                    .mb_1()
                                    .child(div().id("toggle-dms").cursor_pointer().focusable().tab_stop(true).focus(|s| s.bg(rgb(BG_ACTIVE_ROW()))).child(section_label(if self.dms_collapsed { "▸ DIRECT MESSAGES" } else { "▾ DIRECT MESSAGES" })).on_click(cx.listener(|this, _, _, cx| { this.dms_collapsed = !this.dms_collapsed; this.persist_ui_prefs(); cx.notify(); })))
                                    .child(
                                        div()
                                            .id("btn-add-dm").focusable().tab_stop(true).focus(|s| s.bg(rgb(BG_ACTIVE_ROW())))
                                            .tooltip(simple_tooltip("Start direct message"))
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
                                            .child(crate::icons::control_icon("plus"))
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.active_modal = ActiveModal::DirectMessagePicker;
                                                cx.notify();
                                            })),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap_0p5()
                                    .when(!self.dms_collapsed && self.direct_messages.is_empty(), |dm_box| {
                                        dm_box.child(
                                            div()
                                                .px_2()
                                                .py_1()
                                                .text_xs()
                                                .text_color(rgb(INK_SUBTLE()))
                                                .child("No direct messages"),
                                        )
                                    })
                                    .children(self.direct_messages.iter().enumerate().filter(|_| !self.dms_collapsed).map(|(idx, (dm_name, is_online))| {
                                        let dm_title = format!("DM: {}", dm_name);
                                        let is_active = cur_room == dm_title;
                                        let d_name = dm_name.clone();
                                        let is_mira = dm_name == "Mira Chen";
                                        let is_ai_dm = self.participants.iter().any(|p| {
                                            p.display_name.eq_ignore_ascii_case(dm_name)
                                                && p.principal_type != "HUMAN"
                                        });
                                        let avatar_bg = if is_mira {
                                            rgb(STATUS_WARN_BG())
                                        } else if is_ai_dm {
                                            rgb(ACCENT_SOFT_BG())
                                        } else {
                                            rgb(crate::theme::BG_SUBTLE())
                                        };
                                        let avatar_fg = if is_mira {
                                            rgb(STATUS_WARN_INK())
                                        } else if is_ai_dm {
                                            rgb(ACCENT_INK())
                                        } else {
                                            rgb(INK_SECONDARY())
                                        };
                                        let avatar_border = if is_mira {
                                            rgb(STATUS_WARN_BORDER())
                                        } else if is_ai_dm {
                                            rgb(ACCENT_SOFT_BORDER())
                                        } else {
                                            rgb(crate::theme::BORDER_DEFAULT())
                                        };
                                        let letter = dm_avatar_letter(dm_name);

                                        div()
                                            .id(("dm-item", idx)).focusable().tab_stop(true).focus(|s| s.bg(rgb(BG_ACTIVE_ROW())))
                                            .flex()
                                            .items_center()
                                            .justify_between()
                                            .gap_2()
                                            .px_2()
                                            .py_1p5()
                                            .rounded_lg()
                                            .border_1()
                                            .border_color(if is_active { rgb(ACCENT_SOFT_BORDER()) } else { rgb(BG_SIDEBAR_LEFT()) })
                                            .cursor_pointer()
                                            .bg(if is_active { rgb(BG_ACTIVE_ROW()) } else { rgb(BG_SIDEBAR_LEFT()) })
                                            .hover(|s| s.bg(rgb(if is_active { BG_ACTIVE_ROW() } else { BG_HOVER() })))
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
                                                            .size(px(20.0))
                                                            .flex_shrink_0()
                                                            .rounded_full()
                                                            .bg(avatar_bg)
                                                            .border_1()
                                                            .border_color(avatar_border)
                                                            .text_xs()
                                                            .font_weight(FontWeight::BOLD)
                                                            .text_color(avatar_fg)
                                                            .child(letter),
                                                    )
                                                    .child(
                                                        div()
                                                            .flex_1()
                                                            .text_xs()
                                                            .font_weight(if is_active { FontWeight::SEMIBOLD } else { FontWeight::MEDIUM })
                                                            .text_color(if is_active { rgb(INK_PRIMARY()) } else { rgb(INK_SECONDARY()) })
                                                            .truncate()
                                                            .child(d_name),
                                                    ),
                                            )
                                            .child(
                                                if *is_online {
                                                    div().size(px(6.0)).rounded_full().flex_shrink_0().bg(rgb(STATUS_READY_DOT))
                                                } else {
                                                    div().size(px(6.0)).rounded_full().flex_shrink_0().bg(rgb(BORDER_DEFAULT()))
                                                },
                                            )
                                            .on_click(cx.listener({
                                                let dm_target = dm_title.clone();
                                                move |this, _, _, cx| {
                                                    this.switch_room(&dm_target, cx);
                                                }
                                            }))
                                    })),
                            ),
                    )
                    // PERSONAL
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .mt_3p5()
                            .px_2p5()
                            .pb_3()
                            .child(div().px_2().mb_1().child(section_label("PERSONAL")))
                            .child(
                                div()
                                    .id("btn-saved-messages").focusable().tab_stop(true).focus(|s| s.bg(rgb(BG_ACTIVE_ROW())))
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .px_2()
                                    .py_1p5()
                                    .rounded_lg()
                                    .hover(|s| s.bg(rgb(BG_HOVER())))
                                    .cursor_pointer()
                                    .child(
                                        div()
                                            .w(px(16.0))
                                            .text_center()
                                            .text_xs()
                                            .text_color(rgb(INK_MUTED()))
                                            .child(crate::icons::control_icon("bookmark")),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(rgb(INK_SECONDARY()))
                                            .child("Saved messages"),
                                    )
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.open_inbox_modal(cx);
                                    })),
                            ),
                    ),
            )
            // Bottom Account Strip
            .child(
                div()
                    .px_3()
                    .py_2p5()
                    .border_t_1()
                    .border_color(rgb(BORDER_HAIRLINE()))
                    .child(
                        div()
                            .id("btn-user-profile-alex").focusable().tab_stop(true).focus(|s| s.bg(rgb(BG_ACTIVE_ROW())))
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .px_2()
                            .py_1p5()
                            .rounded_lg()
                            .hover(|s| s.bg(rgb(BG_HOVER())))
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
                                            .size(px(28.0))
                                            .flex_shrink_0()
                                            .rounded_full()
                                            .bg(rgb(ACCENT_SOFT_BG()))
                                            .border_1()
                                            .border_color(rgb(ACCENT_SOFT_BORDER()))
                                            .text_xs()
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(rgb(ACCENT_INK()))
                                            .child(
                                                humans
                                                    .first()
                                                    .and_then(|h| h.display_name.chars().next())
                                                    .map(|c| c.to_uppercase().to_string())
                                                    .unwrap_or_else(|| "O".into()),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .flex_col()
                                            .min_w(px(0.0))
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .text_color(rgb(INK_PRIMARY()))
                                                    .truncate()
                                                    .child(
                                                        humans
                                                            .first()
                                                            .map(|h| h.display_name.clone())
                                                            .unwrap_or_else(|| "Operator".into()),
                                                    ),
                                            )
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .text_color(rgb(INK_MUTED()))
                                                    .truncate()
                                                    .child("Personal workspace"),
                                            ),
                                    ),
                            )
                            .child(
                                div()
                                    .id("btn-settings-bolt").focusable().tab_stop(true).focus(|s| s.bg(rgb(BG_ACTIVE_ROW())))
                                    .tooltip(simple_tooltip("Workspace & settings"))
                                    .cursor_pointer()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .size(px(26.0))
                                    .flex_shrink_0()
                                    .rounded_md()
                                    .hover(|s| s.bg(rgb(BG_CANVAS())).text_color(rgb(INK_PRIMARY())))
                                    .text_sm()
                                    .text_color(rgb(INK_MUTED()))
                                    .child(crate::icons::control_icon("settings"))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.active_modal = ActiveModal::Settings;
                                        cx.notify();
                                    })),
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.active_modal = ActiveModal::Settings;
                                cx.notify();
                            })),
                    ),
            )
    }
}
