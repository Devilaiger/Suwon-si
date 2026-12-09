use crate::{
    global_chat::{SubmitToolApprovalRequest, ToolCallRecord},
    state::GlobalChatApp,
    theme::*,
    types::BackendCommand,
};
use gpui::{prelude::*, *};

fn approval_request(
    call: &ToolCallRecord,
    current: Option<&ToolCallRecord>,
    active_room: Option<&String>,
    allow: bool,
) -> Option<SubmitToolApprovalRequest> {
    if active_room != Some(&call.room_id)
        || current != Some(call)
        || call.state != 3
        || call.args_sha256.len() != 64
        || !call.args_sha256.bytes().all(|b| b.is_ascii_hexdigit())
        || (allow && !matches!(call.risk_tier, 1..=3))
    {
        return None;
    }
    Some(SubmitToolApprovalRequest {
        tool_call_id: call.id.clone(),
        args_sha256: call.args_sha256.clone(),
        decision: if allow { 1 } else { 2 },
        reason: String::new(),
    })
}

impl GlobalChatApp {
    fn decide_tool(&mut self, call: &ToolCallRecord, allow: bool, cx: &mut Context<Self>) {
        if !self.is_connected || self.submitting_approval.contains(&call.id) {
            return;
        }
        let Some(request) = approval_request(
            call,
            self.awaiting_approval.get(&call.id),
            self.room_ids.get(&self.active_room),
            allow,
        ) else {
            return;
        };
        if self
            .cmd_tx
            .as_ref()
            .is_some_and(|tx| tx.try_send(BackendCommand::DecideTool(request)).is_ok())
        {
            self.submitting_approval.insert(call.id.clone());
        } else {
            self.set_toast("Connection busy. Retry the decision.");
        }
        cx.notify();
    }

    pub fn render_approvals(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let room = self.room_ids.get(&self.active_room);
        div()
            .id("room-tool-approvals")
            .max_h(px(230.))
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap_2()
            .children(
                self.awaiting_approval
                    .values()
                    .filter(|call| Some(&call.room_id) == room)
                    .map(|call| {
                        let submitting = self.submitting_approval.contains(&call.id);
                        let risk = match call.risk_tier {
                            1 => "Read only",
                            2 => "Changes data",
                            3 => "Privileged",
                            _ => "Unknown risk",
                        };
                        let mut card = div()
                            .flex()
                            .flex_col()
                            .gap_2()
                            .rounded_lg()
                            .border_1()
                            .border_color(rgb(BORDER_DEFAULT()))
                            .bg(rgb(BG_ELEVATED()))
                            .p_3()
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::BOLD)
                                    .child(format!("Approval required · {risk}")),
                            )
                            .child(div().text_sm().child(call.tool_name.clone()))
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(rgb(INK_MUTED()))
                                    .child(format!("Requested by {}", call.caller_id)),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .p_2()
                                    .rounded_md()
                                    .bg(rgb(BG_CARD_SUBTLE()))
                                    .child(call.args_json.clone()),
                            );
                        if submitting {
                            return card.child(div().text_xs().child("Submitting decision…"));
                        }
                        let mut actions = div().flex().gap_2();
                        for (key, label, allow) in [
                            ("deny-tool", "Deny", false),
                            ("allow-tool", "Allow once", true),
                        ] {
                            if allow && !matches!(call.risk_tier, 1..=3) {
                                continue;
                            }
                            let snapshot = call.clone();
                            actions = actions.child(
                                div()
                                    .id(SharedString::from(format!("{key}-{}", call.id)))
                                    .focusable()
                                    .tab_stop(true)
                                    .focus(|s| s.border_color(rgb(ACCENT_PRIMARY())))
                                    .border_1()
                                    .border_color(rgb(BORDER_DEFAULT()))
                                    .rounded_md()
                                    .cursor_pointer()
                                    .px_3()
                                    .py_1()
                                    .text_sm()
                                    .bg(rgb(if allow {
                                        ACCENT_SOFT_BG()
                                    } else {
                                        BG_CARD_SUBTLE()
                                    }))
                                    .child(label)
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.decide_tool(&snapshot, allow, cx)
                                    })),
                            );
                        }
                        card = card.child(actions);
                        card
                    }),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::{approval_request, ToolCallRecord};

    #[test]
    fn decisions_are_bound_to_current_room_snapshot_and_arguments() {
        let mut tool = ToolCallRecord {
            id: "tool".into(),
            room_id: "room".into(),
            args_sha256: "a".repeat(64),
            risk_tier: 2,
            state: 3,
            ..Default::default()
        };
        let room = tool.room_id.clone();
        let request = approval_request(&tool, Some(&tool), Some(&room), true).unwrap();
        assert_eq!(
            (request.tool_call_id, request.args_sha256, request.decision),
            (tool.id.clone(), tool.args_sha256.clone(), 1)
        );
        assert!(approval_request(&tool, Some(&tool), None, true).is_none());
        let old = tool.clone();
        tool.args_sha256 = "b".repeat(64);
        assert!(approval_request(&old, Some(&tool), Some(&room), true).is_none());
        tool.risk_tier = 0;
        assert!(approval_request(&tool, Some(&tool), Some(&room), true).is_none());
        assert_eq!(
            approval_request(&tool, Some(&tool), Some(&room), false)
                .unwrap()
                .decision,
            2
        );
        tool.state = 7;
        assert!(approval_request(&tool, Some(&tool), Some(&room), false).is_none());
        tool.state = 3;
        tool.args_sha256 = "z".repeat(64);
        assert!(approval_request(&tool, Some(&tool), Some(&room), false).is_none());
    }
}
