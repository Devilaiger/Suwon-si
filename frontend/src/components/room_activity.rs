use crate::{state::GlobalChatApp, theme::*, types::RoomPanel};
use gpui::{prelude::*, *};

fn entry(title: String, detail: String) -> Div {
    div()
        .p_2()
        .rounded_lg()
        .bg(rgba(SIDEBAR_SURFACE_SOFT()))
        .flex()
        .flex_col()
        .gap_1()
        .child(
            div()
                .text_sm()
                .font_weight(FontWeight::SEMIBOLD)
                .child(title),
        )
        .child(
            div()
                .text_xs()
                .text_color(rgb(INK_SECONDARY()))
                .child(detail),
        )
}

fn section(name: &str, rows: Vec<Div>, empty: &str) -> Div {
    div()
        .flex()
        .flex_col()
        .gap_2()
        .p_3()
        .rounded_xl()
        .bg(rgba(SIDEBAR_SURFACE_SOFT()))
        .border_1()
        .border_color(rgba(SIDEBAR_GLASS_RIM()))
        .child(
            div()
                .text_sm()
                .font_weight(FontWeight::BOLD)
                .child(name.to_owned()),
        )
        .when(rows.is_empty(), |card| {
            card.child(
                div()
                    .text_xs()
                    .text_color(rgb(INK_MUTED()))
                    .child(empty.to_owned()),
            )
        })
        .children(rows)
}

impl GlobalChatApp {
    pub fn room_panel_tabs(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let active_runs = self.active_generation_ids.len();
        let activity_label = if active_runs > 0 {
            format!("Activity · {}", active_runs)
        } else {
            "Activity".to_string()
        };

        div()
            .mx_3p5()
            .mt_2p5()
            .mb_1p5()
            .p_1()
            .rounded_xl()
            .bg(rgba(SIDEBAR_SURFACE_SOFT()))
            .border_1()
            .border_color(rgba(SIDEBAR_GLASS_RIM()))
            .flex()
            .items_center()
            .gap_1()
            .children(
                [
                    (RoomPanel::Roster, "Room", "Room".to_string()),
                    (RoomPanel::Runs, "Activity", activity_label),
                    (RoomPanel::Routes, "Routes", "Routes".to_string()),
                    (RoomPanel::Models, "Models", "Models".to_string()),
                ]
                .into_iter()
                .map(|(panel, id_label, display_label)| {
                    let active = self.room_panel == panel;
                    div()
                        .id(id_label)
                        .relative()
                        .flex_1()
                        .flex()
                        .flex_col()
                        .items_center()
                        .justify_center()
                        .h(px(28.0))
                        .px_1p5()
                        .rounded_lg()
                        .text_size(px(11.5))
                        .cursor_pointer()
                        .focusable()
                        .tab_stop(true)
                        .focus(|s| s.border_color(rgb(ACCENT_PRIMARY())).bg(rgb(BG_HOVER())))
                        .hover(|s| {
                            if active {
                                s
                            } else {
                                s.bg(rgba(SIDEBAR_SURFACE_HOVER())).text_color(rgb(INK_PRIMARY()))
                            }
                        })
                        .when(active, |tab| {
                            tab.bg(rgb(ACCENT_SOFT_BG()))
                                .border_1()
                                .border_color(rgb(ACCENT_SOFT_BORDER()))
                                .text_color(rgb(ACCENT_INK()))
                                .font_weight(FontWeight::SEMIBOLD)
                                .shadow_sm()
                                .child(div().truncate().child(display_label.clone()))
                                .child(
                                    div()
                                        .absolute()
                                        .bottom(px(1.5))
                                        .w(px(14.0))
                                        .h(px(2.0))
                                        .rounded_full()
                                        .bg(rgb(ACCENT_PRIMARY())),
                                )
                        })
                        .when(!active, |tab| {
                            tab.border_1()
                                .border_color(transparent_black())
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(rgb(INK_MUTED()))
                                .child(div().truncate().child(display_label.clone()))
                        })
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.room_panel = panel;
                            cx.notify();
                        }))
                }),
            )
    }

    pub fn room_activity(&self) -> impl IntoElement {
        let panel = div()
            .id("room-activity-scroll")
            .flex_1()
            .min_h(px(0.))
            .px_2()
            .pb_2()
            .overflow_y_scroll();
        let mut cards = div().flex().flex_col().gap_2();
        if self.room_panel == RoomPanel::Models {
            let models = self
                .participants
                .iter()
                .filter(|p| !matches!(p.principal_type.as_str(), "HUMAN" | "SYSTEM"))
                .map(|p| {
                    let mut model = entry(p.display_name.clone(), p.role_title.clone());
                    if let Some(profile) = self.connected_local_models.iter().find(|profile| {
                        profile.id == p.id
                            || format!("local-{}", profile.id) == p.id
                            || (!profile.handle.is_empty()
                                && profile.handle.eq_ignore_ascii_case(&p.handle))
                    }) {
                        model = model
                            .child(div().text_sm().child(profile.model_id.clone()))
                            .child(div().text_xs().text_color(rgb(INK_MUTED())).child(format!(
                                "{} token context � {}",
                                profile.capabilities.context_length,
                                if profile.capabilities.vision {
                                    "Vision"
                                } else {
                                    "Text"
                                }
                            )));
                    } else if !p.provider_model.is_empty() {
                        model = model.child(div().text_xs().child(p.provider_model.clone()));
                    }
                    if let Some(session) = self
                        .browser_sessions
                        .values()
                        .find(|s| s.participant_id.as_ref() == Some(&p.id))
                    {
                        model = model.child(
                            div()
                                .p_2()
                                .rounded_md()
                                .bg(rgb(BG_CANVAS()))
                                .text_xs()
                                .child(format!(
                                    "Browser � {} � {}",
                                    session.operating_mode.as_str(),
                                    session.state
                                )),
                        );
                    }
                    model
                })
                .collect();
            cards = cards.child(section(
                "Room models",
                models,
                "Invite an AI teammate to see its model here.",
            ));
        } else if self.room_panel == RoomPanel::Routes {
            let routes = self
                .messages
                .iter()
                .rev()
                .filter(|m| !m.recipient_labels.is_empty() || !m.recipient_ids.is_empty())
                .take(24)
                .map(|m| {
                    let names = if m.recipient_labels.is_empty() {
                        m.recipient_ids
                            .iter()
                            .map(|id| {
                                self.participants
                                    .iter()
                                    .find(|p| &p.id == id)
                                    .map(|p| p.display_name.as_str())
                                    .unwrap_or(id)
                            })
                            .collect::<Vec<_>>()
                            .join(", ")
                    } else {
                        m.recipient_labels.join(", ")
                    };
                    entry(format!("{}  →  {}", m.sender, names), m.timestamp.clone())
                })
                .collect();
            cards = cards.child(section(
                "Room routing",
                routes,
                "Tagged messages will appear here.",
            ));
        } else {
            let runs = self
                .messages
                .iter()
                .rev()
                .filter(|m| {
                    m.sender_type != "HUMAN"
                        && (m.activity_state.is_some()
                            || m.generation_status.is_some()
                            || !m.tools.is_empty())
                })
                .take(24)
                .map(|m| {
                    let state = m
                        .activity_state
                        .as_deref()
                        .or(m.generation_status.as_deref())
                        .unwrap_or("Tool activity");
                    let mut card = entry(m.sender.clone(), format!("{state}  ·  {}", m.timestamp));
                    for tool in &m.tools {
                        card = card.child(
                            div()
                                .text_xs()
                                .text_color(rgb(ACCENT_INK()))
                                .child(format!("{}  ·  {}", tool.name, tool.state)),
                        );
                    }
                    card
                })
                .collect();
            let room_id = self.room_ids.get(&self.active_room);
            let scheduled = self
                .scheduled_messages
                .iter()
                .filter(|s| Some(&s.room_id) == room_id)
                .rev()
                .take(24)
                .map(|s| {
                    entry(
                        s.content_text.chars().take(100).collect(),
                        format!(
                            "{}  ·  {}",
                            s.status,
                            crate::time::format_local_ms(s.scheduled_at_ms)
                        ),
                    )
                })
                .collect();
            cards = cards
                .child(section(
                    "Recent runs",
                    runs,
                    "No agent activity in loaded history.",
                ))
                .child(section(
                    "Scheduled messages",
                    scheduled,
                    "Nothing scheduled in this room.",
                ));
        }
        panel.child(cards)
    }

    pub fn render_thread_panel(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let root_opt = self
            .active_thread_root_id
            .as_ref()
            .and_then(|rid| self.messages.iter().find(|m| &m.id == rid).cloned());

        let mut container = div()
            .flex_1()
            .min_h(px(0.0))
            .flex()
            .flex_col()
            .justify_between()
            .px_3()
            .pb_3()
            .gap_2();

        let Some(root) = root_opt else {
            return container.child(
                div()
                    .p_3()
                    .rounded_xl()
                    .bg(rgb(BG_ELEVATED()))
                    .border_1()
                    .border_color(rgb(BORDER_SUBTLE()))
                    .flex()
                    .flex_col()
                    .gap_1p5()
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::BOLD)
                            .text_color(rgb(INK_PRIMARY()))
                            .child("Focused thread"),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(INK_MUTED()))
                            .child("Hover any message and click the thread icon to open a focused discussion here without cluttering the main feed."),
                    ),
            );
        };

        let mut thread_ids = std::collections::HashSet::new();
        thread_ids.insert(root.id.clone());
        let mut replies = Vec::new();
        for m in &self.messages {
            if let Some(pid) = m.parent_message_id.as_deref() {
                if thread_ids.contains(pid) {
                    thread_ids.insert(m.id.clone());
                    replies.push(m.clone());
                }
            }
        }
        let reply_count = replies.len();

        let scroll = div()
            .id("thread-panel-scroll")
            .flex_1()
            .min_h(px(0.0))
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .p_2p5()
                    .rounded_xl()
                    .bg(rgb(BG_ELEVATED()))
                    .border_1()
                    .border_color(rgb(ACCENT_SOFT_BORDER()))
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
                                    .text_xs()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(rgb(INK_PRIMARY()))
                                    .truncate()
                                    .child(root.sender.clone()),
                            )
                            .child(
                                div()
                                    .text_size(px(10.0))
                                    .text_color(rgb(INK_SUBTLE()))
                                    .child(root.timestamp.clone()),
                            ),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(INK_BODY()))
                            .child(root.text.clone()),
                    ),
            )
            .child(
                div()
                    .px_1()
                    .text_size(px(11.0))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(rgb(INK_MUTED()))
                    .child(if reply_count == 0 {
                        "No replies yet".to_string()
                    } else if reply_count == 1 {
                        "1 reply".to_string()
                    } else {
                        format!("{} replies", reply_count)
                    }),
            )
            .children(replies.into_iter().enumerate().map(|(idx, r)| {
                let r_id = r.id.clone();
                div()
                    .id(("thread-reply-card", idx))
                    .p_2p5()
                    .rounded_lg()
                    .bg(rgb(BG_CARD_SUBTLE()))
                    .border_1()
                    .border_color(rgb(BORDER_HAIRLINE()))
                    .hover(|s| s.border_color(rgb(BORDER_SUBTLE())))
                    .cursor_pointer()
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
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(INK_PRIMARY()))
                                    .truncate()
                                    .child(r.sender),
                            )
                            .child(
                                div()
                                    .text_size(px(10.0))
                                    .text_color(rgb(INK_SUBTLE()))
                                    .child(r.timestamp),
                            ),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(INK_BODY()))
                            .child(r.text),
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.pending_scroll_message = Some(r_id.clone());
                        this.highlighted_message_id = Some(r_id.clone());
                        this.follow_latest = false;
                        cx.notify();
                    }))
            }));

        let input_box = div()
            .flex_shrink_0()
            .p_2()
            .rounded_xl()
            .bg(rgb(BG_ELEVATED()))
            .border_1()
            .border_color(rgb(BORDER_SUBTLE()))
            .flex()
            .items_center()
            .gap_2()
            .child(div().flex_1().min_w(px(0.0)).child(self.thread_editor.clone()))
            .child(
                div()
                    .id("btn-send-thread-reply")
                    .cursor_pointer()
                    .flex()
                    .items_center()
                    .justify_center()
                    .size(px(28.0))
                    .flex_shrink_0()
                    .rounded_lg()
                    .bg(rgb(ACCENT_PRIMARY()))
                    .hover(|s| s.bg(rgb(ACCENT_PRIMARY_HOVER())))
                    .child(crate::icons::control_icon("send").size(px(13.0)).text_color(rgb(ACCENT_ON_PRIMARY())))
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.submit_thread_reply(cx);
                        let fh = this.thread_editor.read(cx).focus_handle.clone();
                        window.focus(&fh);
                    })),
            );

        container = container.child(scroll).child(input_box);
        container
    }
}
