use gpui::{prelude::*, *};
use crate::state::GlobalChatApp;
use crate::theme::*;
use crate::types::WorkspaceMode;

impl GlobalChatApp {
    /// Renders the dedicated clean Agent Harness mode workspace in the center canvas.
    pub fn render_harness_workspace(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .id("harness-workspace-canvas")
            .flex_1()
            .size_full()
            .bg(rgb(BG_CANVAS()))
            .px_8()
            .py_8()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .child(
                div()
                    .max_w(px(420.0))
                    .w_full()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap_4()
                    .child(
                        div()
                            .size(px(44.0))
                            .rounded_xl()
                            .bg(rgb(ACCENT_SOFT_BG()))
                            .border_1()
                            .border_color(rgb(ACCENT_SOFT_BORDER()))
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(
                                crate::icons::control_icon("layers")
                                    .size(px(20.0))
                                    .text_color(rgb(ACCENT_INK())),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .items_center()
                            .gap_1p5()
                            .child(
                                div()
                                    .text_size(px(20.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(INK_PRIMARY()))
                                    .text_center()
                                    .child("Agent Harness"),
                            )
                            .child(
                                div()
                                    .text_sm()
                                    .text_color(rgb(INK_MUTED()))
                                    .text_center()
                                    .child("Dedicated workspace for autonomous harness runs and workflows."),
                            ),
                    )
                    .child(
                        div()
                            .px_3()
                            .py_1()
                            .rounded_full()
                            .bg(rgb(BG_CARD_SUBTLE()))
                            .border_1()
                            .border_color(rgba(PANEL_HAIRLINE()))
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(div().size(px(7.0)).rounded_full().bg(rgb(ACCENT_PRIMARY())))
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(rgb(INK_SECONDARY()))
                                    .child("Harness mode active"),
                            ),
                    )
                    .child(
                        div()
                            .id("btn-harness-back-to-chat")
                            .focusable()
                            .tab_stop(true)
                            .focus(|s| s.bg(rgb(BG_ACTIVE_ROW())))
                            .h(px(32.0))
                            .px_3p5()
                            .rounded_lg()
                            .bg(rgb(BG_SUBTLE()))
                            .border_1()
                            .border_color(rgb(BORDER_SUBTLE()))
                            .hover(|s| s.bg(rgb(BG_HOVER())))
                            .cursor_pointer()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                crate::icons::control_icon("thread")
                                    .size(px(13.0))
                                    .text_color(rgb(INK_SECONDARY())),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(rgb(INK_PRIMARY()))
                                    .child("Switch to Chat room"),
                            )
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.set_workspace_mode(WorkspaceMode::ChatRoom, window, cx);
                            })),
                    ),
            )
    }
}
