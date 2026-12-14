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
        let is_dm = cur_room.starts_with("DM: ");
        let room_label = cur_room.strip_prefix("DM: ").unwrap_or(&cur_room).to_string();
        let meta = self.room_metadata.get(&cur_room).cloned().unwrap_or_default();
        let avatar_path = meta
            .avatar_path
            .clone()
            .filter(|p| std::path::PathBuf::from(p).exists());
        let show_desc = vp_w == 0.0 || vp_w >= 860.0;
        let member_count = self
            .participants
            .iter()
            .filter(|p| p.principal_type != "SYSTEM")
            .count();
        let member_subtitle = if is_dm {
            "Direct conversation".to_string()
        } else {
            let count_label = if member_count == 1 {
                "1 member".to_string()
            } else {
                format!("{} members", member_count)
            };
            if show_desc && !meta.description.trim().is_empty() {
                format!("{} · {}", count_label, meta.description.trim())
            } else {
                count_label
            }
        };
        let search_active = self.search_active;
        let is_maximized = window.is_maximized();
        let is_harness = self.workspace_mode == WorkspaceMode::Harness;
        let header_height = if is_harness { crate::components::harness::HARNESS_CHROME_HEIGHT } else { HEADER_HEIGHT };
        let harness_rail_docked = is_harness && vp_w >= crate::components::harness::HARNESS_COMPACT_WIDTH;
        let right_open = self.visible_right && !is_harness;
        let cur_left_w = if is_harness {
            if harness_rail_docked && !self.harness_rail_collapsed {
                crate::components::harness::HARNESS_RAIL_WIDTH
            } else {
                144.0
            }
        } else {
            self.left_width_anim.value
        };
        let use_rail_left = !is_harness && self.left_sidebar_rail && cur_left_w <= LEFT_SIDEBAR_RAIL_WIDTH + 4.0;
        let left_inner_w = if is_harness {
            cur_left_w
        } else if use_rail_left {
            LEFT_SIDEBAR_RAIL_WIDTH
        } else {
            self.left_width
        };
        let left_offset_x = -(left_inner_w - cur_left_w).max(0.0);
        let left_opacity = 0.25 + 0.75 * (cur_left_w / left_inner_w.max(1.0)).clamp(0.0, 1.0);
        let cur_right_w = if is_harness { 0.0 } else { self.right_width_anim.value };
        let right_inner_w = self.right_width;
        let right_opacity = 0.25 + 0.75 * (cur_right_w / right_inner_w.max(1.0)).clamp(0.0, 1.0);
        let right_settled_captions = right_open && cur_right_w >= right_inner_w - 0.5;

        div()
            .id("window-chrome-bar")
            .flex()
            .flex_row()
            .w_full()
            .h(px(header_height))
            .flex_shrink_0()
            .bg(rgb(if is_harness { crate::components::harness::harness_canvas() } else { BG_CANVAS() }))
            .when(cur_left_w >= 0.5, |bar| {
                bar.child(
                    div()
                        .w(px(cur_left_w))
                        .h(px(header_height))
                        .flex_shrink_0()
                        .overflow_hidden()
                        .opacity(left_opacity)
                        .child(
                            div()
                                .w(px(left_inner_w))
                                .h_full()
                                .ml(px(left_offset_x))
                                .child(self.render_left_chrome_slot_view(compact || is_harness, use_rail_left, false, cx)),
                        ),
                )
            })
            // Center Header Chrome
            .child(
                div()
                    .flex_1()
                    .min_w(px(260.0))
                    .h(px(header_height))
                    .flex()
                    .flex_col()
                    .bg(rgb(if is_harness { crate::components::harness::harness_canvas() } else { BG_CANVAS() }))
                    .border_b_1()
                    .border_color(rgba(PANEL_HAIRLINE()))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .gap_3()
                            .h(px(header_height - TOP_RESIZE_EDGE_PX))
                            .mt(px(TOP_RESIZE_EDGE_PX))
                            .pl_5()
                            .pr_3()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2p5()
                                    .flex_1()
                                    .min_w(px(0.0))
                                    .h_full()
                                    .overflow_hidden()
                                    .when(harness_rail_docked, |bar| {
                                        bar.child(div()
                                            .id("harness-toggle-rail").focusable().tab_stop(true)
                                            .focus(|s| s.bg(rgb(BG_ACTIVE_ROW())))
                                            .tooltip(simple_tooltip(if self.harness_rail_collapsed { "Show workspaces" } else { "Hide workspaces" }))
                                            .flex().items_center().justify_center().size(px(28.0)).flex_shrink_0()
                                            .rounded_md().hover(|s| s.bg(rgb(BG_SUBTLE())))
                                            .cursor_pointer()
                                            .child(crate::icons::control_icon("menu").size(px(14.0)))
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.harness_rail_collapsed = !this.harness_rail_collapsed;
                                                this.harness_menu = None;
                                                cx.notify();
                                            })))
                                    })
                                    .when(!is_harness && !self.visible_left, |bar| {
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
                                                .hover(|s| s.bg(rgb(BG_SUBTLE())))
                                                .cursor_pointer()
                                                .child(crate::icons::control_icon("menu").size(px(14.0)).text_color(rgb(INK_SECONDARY())))
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.toggle_left_sidebar(cx);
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
                                            .when(is_harness, |hdr| {
                                                hdr.child(
                                                    div()
                                                        .flex()
                                                        .items_center()
                                                        .gap_2()
                                                        .min_w(px(0.0))
                                                        .overflow_hidden()
                                                        .child(
                                                            crate::icons::control_icon("layers")
                                                                .size(px(16.0))
                                                                .text_color(rgb(ACCENT_INK())),
                                                        )
                                                        .child(
                                                            div()
                                                                .text_size(px(15.5))
                                                                .font_weight(FontWeight::SEMIBOLD)
                                                                .text_color(rgb(INK_PRIMARY()))
                                                                .truncate()
                                                                .child("Harness"),
                                                        ),
                                                )
                                            })
                                            .when(!is_harness, |hdr| {
                                                let room_glyph = if is_dm {
                                                    "mention"
                                                } else if room_label.eq_ignore_ascii_case("Launch room") {
                                                    "rocket"
                                                } else {
                                                    "hash"
                                                };
                                                hdr.child(
                                                    div()
                                                        .flex()
                                                        .items_center()
                                                        .gap_2p5()
                                                        .min_w(px(0.0))
                                                        .overflow_hidden()
                                                        .when_some(avatar_path.clone(), |row, path| {
                                                            row.child(
                                                                gpui::img(std::path::PathBuf::from(path))
                                                                    .size(px(32.0))
                                                                    .rounded_full()
                                                                    .flex_shrink_0(),
                                                            )
                                                        })
                                                        .when(avatar_path.is_none(), |row| {
                                                            row.child(
                                                                div()
                                                                    .size(px(32.0))
                                                                    .rounded_full()
                                                                    .flex_shrink_0()
                                                                    .bg(rgb(ACCENT_SOFT_BG()))
                                                                    .border_1()
                                                                    .border_color(rgba(SIDEBAR_GLASS_RIM()))
                                                                    .flex()
                                                                    .items_center()
                                                                    .justify_center()
                                                                    .child(
                                                                        crate::icons::control_icon(room_glyph)
                                                                            .size(px(15.0))
                                                                            .text_color(rgb(ACCENT_INK())),
                                                                    ),
                                                            )
                                                        })
                                                        .child(
                                                            div()
                                                                .flex()
                                                                .flex_col()
                                                                .justify_center()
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
                                                                                .flex_shrink_0()
                                                                                .text_size(px(14.5))
                                                                                .line_height(px(18.0))
                                                                                .font_weight(FontWeight::SEMIBOLD)
                                                                                .text_color(rgb(ACCENT_INK()))
                                                                                .child(if is_dm { "@" } else { "#" }),
                                                                        )
                                                                        .child(
                                                                            div()
                                                                                .text_size(px(14.5))
                                                                                .line_height(px(18.0))
                                                                                .font_weight(FontWeight::SEMIBOLD)
                                                                                .text_color(rgb(INK_PRIMARY()))
                                                                                .truncate()
                                                                                .child(room_label),
                                                                        )
                                                                        .when(meta.is_muted, |row| {
                                                                            row.child(compact_badge("Muted", BG_SUBTLE(), INK_MUTED(), None))
                                                                        }),
                                                                )
                                                                .child(
                                                                    div()
                                                                        .text_size(px(11.5))
                                                                        .line_height(px(14.0))
                                                                        .text_color(rgb(INK_MUTED()))
                                                                        .truncate()
                                                                        .child(member_subtitle),
                                                                ),
                                                        ),
                                                )
                                            }),
                                    ),
                            )
                            // Right Controls (+ Native Caption Buttons if right sidebar hidden)
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .flex_shrink_0()
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap_1()
                                            .child(
                                                div()
                                                    .id("btn-header-theme-toggle").focusable().tab_stop(true).focus(|s| s.bg(rgb(BG_ROW_HOVER())))
                                                    .tooltip(simple_tooltip(if is_dark() { "Switch to Light theme" } else { "Switch to Dark theme" }))
                                                    .cursor_pointer()
                                                    .flex()
                                                    .items_center()
                                                    .justify_center()
                                                    .size(px(30.0))
                                                    .rounded_full()
                                                    .hover(|s| s.bg(rgb(BG_ROW_HOVER())).text_color(rgb(INK_PRIMARY())))
                                                    .child(
                                                        crate::icons::control_icon(if is_dark() { "sun" } else { "moon" })
                                                            .size(px(15.5))
                                                            .text_color(rgb(INK_MUTED())),
                                                    )
                                                    .on_click(cx.listener(|this, _, window, cx| {
                                                        this.appearance = if is_dark() { Appearance::Light } else { Appearance::Dark };
                                                        apply_appearance(this.appearance, window.appearance());
                                                        this.persist_ui_prefs();
                                                        this.set_toast(if is_dark() { "Switched to Dark theme" } else { "Switched to Light theme" });
                                                        window.refresh();
                                                        cx.notify();
                                                    })),
                                            )
                                            .child(
                                                div()
                                                    .id("btn-header-palette").focusable().tab_stop(true).focus(|s| s.bg(rgb(BG_ROW_HOVER())))
                                                    .tooltip(simple_tooltip(if is_harness { "Theme and accent color" } else { "Theme, accent color & density" }))
                                                    .relative()
                                                    .cursor_pointer()
                                                    .flex()
                                                    .items_center()
                                                    .justify_center()
                                                    .size(px(30.0))
                                                    .rounded_full()
                                                    .bg(if self.palette_menu_open { rgba((BG_ROW_HOVER() << 8) | 0xff) } else { rgba(0x00000000) })
                                                    .hover(|s| s.bg(rgb(BG_ROW_HOVER())).text_color(rgb(INK_PRIMARY())))
                                                    .child(bounds_tracker(cx.entity().downgrade(), |this, b| {
                                                        let changed = bounds_drifted(this.palette_btn_bounds, b);
                                                        this.palette_btn_bounds = b;
                                                        changed && this.palette_menu_open
                                                    }))
                                                    .child(
                                                        crate::icons::control_icon("palette")
                                                            .size(px(15.5))
                                                            .text_color(if self.palette_menu_open { rgb(ACCENT_INK()) } else { rgb(INK_MUTED()) }),
                                                    )
                                                    .on_click(cx.listener(|this, ev: &ClickEvent, window, cx| {
                                                        let next = this.should_reopen_after_click(
                                                            ev,
                                                            this.palette_menu_open,
                                                            |s| s.palette_menu_open,
                                                        );
                                                        this.dismiss_all_floating_overlays();
                                                        if next {
                                                            this.overlay_anchor = ev.position();
                                                            this.palette_menu_open = true;
                                                        }
                                                        window.focus(&this.focus_handle);
                                                        cx.notify();
                                                    })),
                                            )
                                            .when(!is_harness, |bar| {
                                                bar.child(
                                                    div()
                                                        .id("btn-center-search").focusable().tab_stop(true).focus(|s| s.bg(rgb(BG_ROW_HOVER())))
                                                        .tooltip(simple_tooltip(&format!("Search messages in room ({})", platform_search_shortcut())))
                                                        .cursor_pointer()
                                                        .flex()
                                                        .items_center()
                                                        .justify_center()
                                                        .size(px(30.0))
                                                        .rounded_full()
                                                        .bg(if search_active { rgba((BG_ROW_HOVER() << 8) | 0xff) } else { rgba(0x00000000) })
                                                        .hover(|s| s.bg(rgb(BG_ROW_HOVER())).text_color(rgb(INK_PRIMARY())))
                                                        .child(
                                                            crate::icons::control_icon("search")
                                                                .size(px(15.5))
                                                                .text_color(if search_active { rgb(ACCENT_INK()) } else { rgb(INK_MUTED()) }),
                                                        )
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
                                                        .id("btn-center-toggle-sidebar").focusable().tab_stop(true).focus(|s| s.bg(rgb(BG_ROW_HOVER())))
                                                        .tooltip(simple_tooltip(if right_open {
                                                            "Hide room panel"
                                                        } else {
                                                            "Show room panel"
                                                        }))
                                                        .cursor_pointer()
                                                        .flex()
                                                        .items_center()
                                                        .justify_center()
                                                        .size(px(30.0))
                                                        .rounded_full()
                                                        .hover(|s| s.bg(rgb(BG_ROW_HOVER())).text_color(rgb(INK_PRIMARY())))
                                                        .child(
                                                            crate::icons::control_icon("panel_right")
                                                                .size(px(15.5))
                                                                .text_color(if right_open || self.right_overlay_open { rgb(ACCENT_INK()) } else { rgb(INK_MUTED()) }),
                                                        )
                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                            this.toggle_right_sidebar(cx);
                                                        })),
                                                )
                                                .child(
                                                    div()
                                                        .id("btn-center-more").focusable().tab_stop(true).focus(|s| s.bg(rgb(BG_ROW_HOVER())))
                                                        .tooltip(simple_tooltip("Room actions & settings"))
                                                        .cursor_pointer()
                                                        .flex()
                                                        .items_center()
                                                        .justify_center()
                                                        .size(px(30.0))
                                                        .rounded_full()
                                                        .hover(|s| s.bg(rgb(BG_ROW_HOVER())).text_color(rgb(INK_PRIMARY())))
                                                        .child(crate::icons::control_icon("more").size(px(15.5)).text_color(rgb(INK_MUTED())))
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
                                            }),
                                    )
                                    .when(!right_settled_captions && !cfg!(target_os = "macos"), |row| {
                                        row.child(div().w(px(1.0)).h(px(14.0)).bg(rgba(PANEL_HAIRLINE())).mx_0p5())
                                            .child(render_windows_caption_controls(is_maximized))
                                    }),
                            ),
                    ),
            )
            .when(cur_right_w >= 0.5, |bar| {
                bar.child(
                    div()
                        .w(px(cur_right_w))
                        .h(px(HEADER_HEIGHT))
                        .flex_shrink_0()
                        .overflow_hidden()
                        .opacity(right_opacity)
                        .child(
                            div()
                                .w(px(right_inner_w))
                                .h_full()
                                .child(self.render_right_chrome_slot(is_maximized, right_settled_captions, compact, cx)),
                        ),
                )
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
            .w(px(3.)).h_full().flex_shrink_0().cursor_col_resize()
            .bg(rgba(0x00000000)).hover(|s| s.bg(rgb(ACCENT_SOFT_BORDER())))
            .tooltip(simple_tooltip("Drag to resize sidebar"))
            .on_mouse_down(MouseButton::Left, cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                this.dismiss_all_floating_overlays();
                this.resizing_panel = Some((left, event.position.x.into(), if left { this.left_width } else { this.right_width }));
                cx.stop_propagation(); cx.notify();
            }))
    }
    pub fn render_appearance_settings(&self, cx: &mut Context<Self>) -> impl IntoElement {
        div().flex().flex_col().gap_3()
            .child(
                div().flex().flex_col().gap_1p5()
                    .child(section_label("Color Palettes"))
                    .child(div().grid().grid_cols(2).gap_2().children(ThemePalette::ALL.into_iter().map(|pal| {
                        let (bg_m, sb, el, acc) = pal.swatches();
                        let selected = self.theme_palette == pal && matches!(self.appearance, Appearance::Dark | Appearance::System);
                        div().id(SharedString::from(format!("settings-palette-{}", pal.label())))
                            .px_2p5().py_2().rounded_lg().cursor_pointer().focusable().tab_stop(true).border_1()
                            .border_color(rgb(if selected { ACCENT_PRIMARY() } else { BORDER_HAIRLINE() }))
                            .bg(rgb(if selected { BG_ACTIVE_ROW() } else { BG_CARD_SUBTLE() }))
                            .hover(|s| s.bg(rgb(BG_HOVER())))
                            .flex().items_center().justify_between().gap_2()
                            .child(
                                div().flex().flex_col().gap_0p5().min_w(px(0.0))
                                    .child(div().text_xs().font_weight(FontWeight::SEMIBOLD).text_color(rgb(INK_PRIMARY())).child(pal.label()))
                                    .child(div().text_xs().text_color(rgb(INK_MUTED())).child(pal.personality())),
                            )
                            .child(
                                div().flex().items_center().gap_1().flex_shrink_0()
                                    .child(div().size(px(10.0)).rounded_full().border_1().border_color(rgb(BORDER_DEFAULT())).bg(rgb(bg_m)))
                                    .child(div().size(px(10.0)).rounded_full().border_1().border_color(rgb(BORDER_DEFAULT())).bg(rgb(sb)))
                                    .child(div().size(px(10.0)).rounded_full().border_1().border_color(rgb(BORDER_DEFAULT())).bg(rgb(el)))
                                    .child(div().size(px(10.0)).rounded_full().bg(rgb(acc))),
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
                    }))),
            )
            .child(
                div().flex().flex_col().gap_1p5()
                    .child(section_label("Surface Mode"))
                    .child(div().flex().flex_wrap().gap_1p5().children([
                        (Appearance::Dark, "Dark"),
                        (Appearance::Light, "Light"),
                        (Appearance::Midnight, "Midnight"),
                        (Appearance::HighContrast, "High Contrast"),
                        (Appearance::System, "System"),
                    ].into_iter().map(|(mode, label)| {
                        div().id(SharedString::from(format!("appearance-{label}")))
                            .px_2p5().py_1p5().rounded_lg().cursor_pointer().focusable().tab_stop(true).border_1()
                            .border_color(rgb(if self.appearance == mode { ACCENT_SOFT_BORDER() } else { BORDER_HAIRLINE() }))
                            .bg(rgb(if self.appearance == mode { BG_ACTIVE_ROW() } else { BG_SUBTLE() }))
                            .text_xs().font_weight(FontWeight::MEDIUM)
                            .text_color(rgb(INK_PRIMARY())).child(label)
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.appearance = mode; apply_appearance(mode, window.appearance());
                                this.persist_ui_prefs(); window.refresh(); cx.notify();
                            }))
                    }))),
            )
            .child(
                div().flex().flex_col().gap_1p5()
                    .child(section_label("Accent override"))
                    .child(div().flex().flex_wrap().gap_1p5().children(AccentColor::ALL.into_iter().map(|acc| {
                        let selected = self.accent == acc;
                        div().id(SharedString::from(format!("settings-accent-{}", acc.label())))
                            .px_2p5().py_1p5().rounded_lg().cursor_pointer().focusable().tab_stop(true).border_1()
                            .border_color(rgb(if selected { ACCENT_SOFT_BORDER() } else { BORDER_HAIRLINE() }))
                            .bg(rgb(if selected { BG_ACTIVE_ROW() } else { BG_SUBTLE() }))
                            .flex().items_center().gap_1p5()
                            .child(div().size(px(10.0)).rounded_full().bg(rgb(acc.swatch_hex())))
                            .child(div().text_xs().font_weight(if selected { FontWeight::SEMIBOLD } else { FontWeight::MEDIUM }).text_color(rgb(INK_PRIMARY())).child(acc.label()))
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.accent = acc;
                                apply_accent(acc);
                                this.persist_ui_prefs();
                                window.refresh();
                                cx.notify();
                            }))
                    }))),
            )
            .child(
                div().flex().flex_col().gap_1p5()
                    .child(section_label("Message density"))
                    .child(div().flex().gap_1p5().children(["Compact", "Comfortable", "Spacious"].into_iter().enumerate().map(|(i, label)| {
                        div().id(("density", i)).px_3().py_1p5().rounded_lg().cursor_pointer().border_1()
                            .border_color(rgb(if self.density == i as u32 { ACCENT_SOFT_BORDER() } else { BORDER_HAIRLINE() }))
                            .bg(rgb(if self.density == i as u32 { BG_ACTIVE_ROW() } else { BG_SUBTLE() }))
                            .text_xs().font_weight(FontWeight::MEDIUM)
                            .text_color(rgb(INK_PRIMARY())).child(label)
                            .on_click(cx.listener(move |this, _, _, cx| { this.density = i as u32; this.persist_ui_prefs(); cx.notify(); }))
                    }))),
            )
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
