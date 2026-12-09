use crate::{state::GlobalChatApp, theme::*, types::RoomPanel};
use gpui::{prelude::*, *};

fn entry(title: String, detail: String) -> Div {
    div()
        .p_2()
        .rounded_lg()
        .bg(rgb(BG_CARD_SUBTLE()))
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
        .bg(rgb(BG_ELEVATED()))
        .border_1()
        .border_color(rgb(BORDER_SUBTLE()))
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
        div()
            .m_2()
            .p_1()
            .rounded_lg()
            .bg(rgb(BG_CANVAS()))
            .flex()
            .gap_1()
            .children(
                [
                    (RoomPanel::Roster, "Room"),
                    (RoomPanel::Runs, "Activity"),
                    (RoomPanel::Routes, "Routes"),
                    (RoomPanel::Models, "Models"),
                ]
                .into_iter()
                .map(|(panel, label)| {
                    div()
                        .id(label)
                        .flex_1()
                        .flex()
                        .justify_center()
                        .py_1()
                        .rounded_md()
                        .text_xs()
                        .cursor_pointer()
                        .focusable()
                        .tab_stop(true)
                        .focus(|s| s.bg(rgb(BG_HOVER())))
                        .when(self.room_panel == panel, |tab| {
                            tab.bg(rgb(ACCENT_SOFT_BG()))
                                .text_color(rgb(ACCENT_INK()))
                                .font_weight(FontWeight::BOLD)
                        })
                        .child(label)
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
}
