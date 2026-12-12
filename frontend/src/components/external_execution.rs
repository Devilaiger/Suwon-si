use std::collections::HashMap;
use std::path::Path;
use std::time::{Duration, Instant};

use gpui::{prelude::*, *};
use serde_json::{json, Value};

use crate::state::GlobalChatApp;
use crate::theme::*;
use crate::types::{ActiveModal, AiSubTab, InviteStep};

#[derive(Default)]
pub(crate) struct ExecutionPanel {
    issued: HashMap<String, BridgeSetup>,
    status: HashMap<String, Value>,
    next_poll: Option<Instant>,
    polling: bool,
    setting_up: bool,
}

struct BridgeSetup {
    token: String,
    command: String,
}

fn managed_provider(client: usize) -> Option<(&'static str, &'static str)> {
    match client {
        0 => Some(("codex", "Codex CLI")),
        1 => Some(("antigravity_cli", "Antigravity CLI")),
        2 => Some(("claude_fcc", "Claude Code through FCC")),
        4 => Some(("copilot_cli", "GitHub Copilot CLI")),
        _ => None,
    }
}

async fn owner_request(operation: &'static str, payload: Value) -> Result<Value, String> {
    let (tx, rx) = tokio::sync::oneshot::channel();
    std::thread::spawn(move || {
        let result = (|| {
            let port = std::env::var("GLOBAL_CHAT_HTTP_PORT").ok()
                .and_then(|port| port.parse::<u16>().ok())
                .ok_or("Start Common with its launcher to use managed execution.")?;
            let token = std::env::var("GLOBAL_CHAT_SESSION_TOKEN")
                .map_err(|_| "Local operator session is unavailable.")?;
            let (runtime, http) = crate::collaboration_bridge::bridge_http()
                .ok_or("Could not connect to Common.")?;
            runtime.block_on(async {
                let response = http.post(format!("http://127.0.0.1:{port}/api/{operation}"))
                    .bearer_auth(token).json(&payload).send().await
                    .map_err(|_| "Common execution service is unreachable.")?;
                let status = response.status();
                let value: Value = response.json().await.map_err(|_| "Invalid execution status.")?;
                if status.is_success() {
                    Ok(value)
                } else {
                    Err(value["error"].as_str().unwrap_or("Execution request failed.").to_owned())
                }
            })
        })();
        let _ = tx.send(result);
    });
    rx.await.unwrap_or_else(|_| Err("Execution request interrupted.".into()))
}

fn build_command(python: &str, backend_dir: &Path, url: &str, workspace: &str, executable: &str) -> String {
    fn quoted(value: &str) -> String {
        #[cfg(windows)]
        let safe = value.replace('\'', "''");
        #[cfg(not(windows))]
        let safe = value.replace('\'', "'\"'\"'");
        format!("'{safe}'")
    }
    let directory = quoted(&backend_dir.to_string_lossy());
    let python = quoted(python);
    let args = format!("-m agent_bridge --url {} --workspace {} --executable {}",
        quoted(url), quoted(workspace), quoted(executable));
    #[cfg(windows)]
    return format!("Set-Location -LiteralPath {directory}\n& {python} {args}");
    #[cfg(not(windows))]
    return format!("cd {directory} && {python} {args}");
}

fn status_label(state: &str) -> &'static str {
    match state {
        "listening" => "Bridge listening",
        "connecting" => "Connecting",
        "unsupported" => "Unsupported",
        "unauthenticated" => "Sign-in required",
        "unavailable" => "Unavailable",
        "disconnected" => "Disconnected",
        "claimed" => "Claimed",
        "activating" => "Activating",
        "running" => "Executing",
        "generating" => "Generating",
        "awaiting_approval" => "Permission requested",
        "cancelling" => "Cancelling",
        "completed" => "Completed",
        "cancelled" => "Cancelled",
        "failed" => "Failed",
        "ambiguous" => "Recovery required",
        _ => "Offline",
    }
}

fn error_label(code: &str) -> &'static str {
    match code {
        "provider_unavailable" => "The provider process is unavailable.",
        "attach_failed" => "The mapped session could not be opened.",
        "authentication_required" => "Sign in on the provider host and reconnect.",
        "permission_denied" => "The provider requested a tool that this bridge cannot authorize.",
        "timeout" => "The turn exceeded the execution time limit.",
        "output_limit" => "The provider response exceeded the size limit.",
        "turn_failed" => "The provider did not complete the turn.",
        "protocol_error" => "The provider returned an unexpected execution event.",
        "interrupted" => "The provider outcome could not be verified.",
        _ => "",
    }
}

fn control(id: impl Into<ElementId>, label: &'static str) -> Stateful<Div> {
    div().id(id).px_2().py_1().rounded_md().border_1()
        .border_color(rgb(BORDER_SUBTLE())).bg(rgb(BG_ELEVATED()))
        .hover(|style| style.bg(rgb(BG_HOVER()))).cursor_pointer().child(label)
}

impl GlobalChatApp {
    pub(super) fn has_execution_bridge(&self, participant: &str) -> bool {
        self.room_ids.get(&self.active_room)
            .and_then(|room| self.external_execution.status.get(room))
            .and_then(|status| status["runtimes"].as_array())
            .is_some_and(|runtimes| runtimes.iter().any(|runtime| runtime["participant_id"].as_str() == Some(participant)))
    }

    pub(crate) fn poll_external_execution(&mut self, cx: &mut Context<Self>) {
        let now = Instant::now();
        if self.active_modal != ActiveModal::Invite || self.invite_step != InviteStep::AiTeammate
            || self.ai_subtab != AiSubTab::ProviderAccount || !self.is_connected
            || self.external_execution.polling
            || self.external_execution.next_poll.is_some_and(|next| now < next)
        {
            return;
        }
        let Some(room) = self.room_ids.get(&self.active_room).cloned() else { return; };
        self.external_execution.polling = true;
        self.external_execution.next_poll = Some(now + Duration::from_secs(2));
        cx.spawn(async move |this, cx| {
            let status = owner_request("bridge_status", json!({"room_id": room})).await
                .unwrap_or_else(|error| json!({"error": error}));
            let _ = this.update(cx, |app, cx| {
                app.external_execution.polling = false;
                if app.external_execution.status.get(&room) != Some(&status) {
                    app.external_execution.status.insert(room, status);
                    cx.notify();
                }
            });
        }).detach();
    }

    fn prepare_external_bridge(&mut self, participant: String, provider: &'static str, cx: &mut Context<Self>) {
        if self.external_execution.setting_up {
            return;
        }
        let Some(room) = self.room_ids.get(&self.active_room).cloned() else { return; };
        self.external_execution.setting_up = true;
        let folder = cx.prompt_for_paths(PathPromptOptions {
            files: false, directories: true, multiple: false,
            prompt: Some("Choose the managed agent workspace".into()),
        });
        cx.notify();
        cx.spawn(async move |this, cx| {
            let result = async {
                let Some(workspace) = folder.await.ok().and_then(Result::ok).flatten()
                    .and_then(|paths| paths.into_iter().next()) else { return Ok(None); };
                let executable = cx.update(|cx| cx.prompt_for_paths(PathPromptOptions {
                    files: true, directories: false, multiple: false,
                    prompt: Some("Choose the provider executable".into()),
                })).map_err(|_| "Executable picker unavailable.")?;
                let Some(executable) = executable.await.ok().and_then(Result::ok).flatten()
                    .and_then(|paths| paths.into_iter().next()) else { return Ok(None); };
                let workspace = workspace.to_str().ok_or("Workspace path must be valid Unicode.")?;
                let executable = executable.to_str().ok_or("Executable path must be valid Unicode.")?;
                let setup = owner_request("create_bridge_connection", json!({
                    "room_id": room, "participant_id": participant, "provider": provider,
                    "mode": "managed", "workspace": workspace,
                })).await?;
                let token = setup["bridge_token"].as_str().ok_or("Missing bridge token.")?.to_owned();
                let python = setup["python"].as_str().ok_or("Missing Python path.")?;
                let backend = setup["backend_dir"].as_str().ok_or("Missing Common backend path.")?;
                let origin = setup["server_url"].as_str().ok_or("Missing server address.")?;
                let command = build_command(python, Path::new(backend), origin, workspace, executable);
                Ok::<_, String>(Some(BridgeSetup { token, command }))
            }.await;
            let _ = this.update(cx, |app, cx| {
                app.external_execution.setting_up = false;
                app.external_execution.next_poll = None;
                match result {
                    Ok(Some(setup)) => {
                        app.external_execution.issued.insert(participant, setup);
                        app.set_toast("Bridge token issued. Copy the launch command and private token.");
                    }
                    Ok(None) => {}
                    Err(error) => app.set_toast(error),
                }
                cx.notify();
            });
        }).detach();
    }

    fn launch_local_agent(&mut self, provider: &'static str, teammate: Option<String>, include_pending: bool, cx: &mut Context<Self>) {
        if self.external_execution.setting_up {
            return;
        }
        let room = self.ensure_active_room_persisted();
        self.external_execution.setting_up = true;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let result = owner_request("launch_local_agent", json!({
                "room_id": room, "provider": provider, "participant_id": teammate, "include_pending": include_pending,
            })).await;
            let _ = this.update(cx, |app, cx| {
                app.external_execution.setting_up = false;
                app.external_execution.next_poll = None;
                match result {
                    Ok(agent) => {
                        if let (Some(tx), Some(room)) = (&app.cmd_tx, agent["room_id"].as_str()) {
                            let _ = tx.try_send(crate::types::BackendCommand::FetchRoomParticipants(room.to_owned()));
                        }
                        if include_pending {
                            app.set_toast("Older tags released to the automatic worker.");
                        } else if let Some(handle) = agent["handle"].as_str() {
                            app.set_toast(format!("Automatic teammate {handle}. Tag this teammate once its bridge is listening."));
                        }
                    }
                    Err(error) => app.set_toast(error),
                }
                cx.notify();
            });
        }).detach();
    }

    fn update_external_turn(&mut self, operation: &'static str, execution: String, cx: &mut Context<Self>) {
        let Some(room) = self.room_ids.get(&self.active_room).cloned() else { return; };
        cx.spawn(async move |this, cx| {
            let result = owner_request(operation, json!({"room_id": room, "execution_id": execution})).await;
            let _ = this.update(cx, |app, cx| {
                app.external_execution.next_poll = None;
                match result {
                    Ok(_) if operation == "cancel_bridge_execution" => app.set_toast("Cancellation requested."),
                    Ok(_) => app.set_toast("Interrupted delivery closed."),
                    Err(error) => app.set_toast(error),
                }
                cx.notify();
            });
        }).detach();
    }

    fn open_copilot_sign_in(&mut self, cx: &mut Context<Self>) {
        if self.external_execution.setting_up {
            return;
        }
        self.external_execution.setting_up = true;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let result = owner_request("sign_in_copilot", json!({})).await;
            let _ = this.update(cx, |app, cx| {
                app.external_execution.setting_up = false;
                app.external_execution.next_poll = None;
                match result {
                    Ok(_) => app.set_toast("Finish GitHub sign-in in your browser, then enable automatic replies."),
                    Err(error) => app.set_toast(error),
                }
                cx.notify();
            });
        }).detach();
    }

    pub(crate) fn render_external_execution(
        &self, client: usize, connection: &Value, cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let mut panel = div().id("managed-execution").flex().flex_col().gap_2().p_3().rounded_lg()
            .border_1().border_color(rgb(BORDER_SUBTLE())).text_xs().text_color(rgb(INK_PRIMARY()))
            .child(div().font_weight(FontWeight::SEMIBOLD).child("Automatic replies to tags"));
        let Some((provider, name)) = managed_provider(client) else {
            return panel.child(div().text_color(rgb(INK_MUTED())).child("Start a new managed chat · Unavailable"));
        };
        let status = self.room_ids.get(&self.active_room)
            .and_then(|room| self.external_execution.status.get(room));
        if let Some(error) = status.and_then(|status| status["error"].as_str()) {
            panel = panel.child(div().text_color(rgb(INK_MUTED())).child(error.to_owned()));
        }
        let runtimes: Vec<_> = status.and_then(|status| status["runtimes"].as_array()).into_iter().flatten()
            .filter(|runtime| runtime["provider"].as_str() == Some(provider)).collect();
        if cfg!(windows) {
            let busy = self.external_execution.setting_up;
            let candidates = self.existing_mcp_teammates(client);
            panel = panel
                .child(div().text_color(rgb(INK_MUTED())).child(format!(
                    "Common uses the signed-in {name} for new tags. You can run older tags separately."
                )))
                .when(client == 2, |panel| panel.child(div().text_color(rgb(INK_MUTED()))
                    .child("Requires the installed fcc-claude launcher and a running Free Claude Code proxy.")))
                .when(client == 4, |panel| panel.child(div().text_color(rgb(INK_MUTED()))
                    .child("Sign in once to the Copilot CLI. Automatic replies use a Common-managed chat."))
                    .child(control("execution-copilot-sign-in", "Sign in to Copilot CLI")
                        .on_click(cx.listener(|app, _, _, cx| app.open_copilot_sign_in(cx)))))
                .when(!candidates.is_empty(), |panel| panel.child(
                    div().flex().flex_col().gap_1()
                        .child(div().text_color(rgb(INK_MUTED()))
                            .child("Keep an existing teammate’s name and room history. This starts a new CLI chat."))
                        .children(candidates.iter().enumerate().map(|(index, candidate)| {
                            let participant = candidate.id.clone();
                            div().id(("execution-enable-existing", index)).px_2().py_1().rounded_md()
                                .border_1().border_color(rgb(BORDER_SUBTLE())).bg(rgb(BG_ACTIVE_ROW()))
                                .hover(|style| style.bg(rgb(BG_HOVER()))).cursor_pointer()
                                .child(format!("Enable automatic replies for {}", candidate.display_name))
                                .on_click(cx.listener(move |app, _, _, cx| {
                                    app.launch_local_agent(provider, Some(participant.clone()), false, cx);
                                }))
                        })),
                ))
                .child(control("execution-local-launch", if busy { "Connecting…" } else { "Connect a new automatic teammate" })
                    .on_click(cx.listener(move |app, _, _, cx| app.launch_local_agent(provider, None, false, cx))));
        }
        panel = panel.child(div().text_color(rgb(INK_MUTED()))
            .child("Continue an existing desktop or IDE chat · Unavailable"));
        let selected = connection["participant_id"].as_str();
        let participant = selected.or_else(|| runtimes.iter().find(|runtime| runtime["local_launch"].as_u64() != Some(1))
            .and_then(|runtime| runtime["participant_id"].as_str()));
        let has_managed_session = participant.is_some_and(|participant| runtimes.iter().any(|runtime| {
            runtime["participant_id"].as_str() == Some(participant)
                && runtime["mode"].as_str() == Some("managed")
                && runtime["conversation_id"].as_str().is_some()
        }));
        let managed_label = if has_managed_session { "Manage the existing Common chat" } else { "Start a new managed chat" };
        if let Some(participant) = participant {
            panel = panel.child(div().font_weight(FontWeight::SEMIBOLD).child(format!("Advanced bridge setup · {managed_label}")));
            if client == 1 {
                panel = panel.child(div().text_color(rgb(INK_MUTED()))
                    .child("Manual Antigravity CLI bridges require a restricted ACP profile."));
            }
            let participant = participant.to_owned();
            let setup_ready = self.external_execution.issued.contains_key(&participant);
            let mut controls = div().flex().flex_wrap().gap_2()
                .child(control("execution-setup", if self.external_execution.setting_up {
                    "Setting up…"
                } else if setup_ready {
                    "Reissue bridge token"
                } else {
                    "Choose workspace and executable"
                }).on_click(cx.listener({
                    let participant = participant.clone();
                    move |app, _, _, cx| app.prepare_external_bridge(participant.clone(), provider, cx)
                })));
            if setup_ready {
                for (id, label, token) in [
                    ("execution-copy-command", "Copy launch command", false),
                    ("execution-copy-token", "Copy private bridge token", true),
                ] {
                    let participant = participant.clone();
                    controls = controls.child(control(id, label).on_click(cx.listener(move |app, _, _, cx| {
                        if let Some(setup) = app.external_execution.issued.get(&participant) {
                            let value = if token { setup.token.clone() } else { setup.command.clone() };
                            cx.write_to_clipboard(ClipboardItem::new_string(value));
                            app.set_toast(if token { "Paste the token into the bridge prompt." }
                                else { "Launch command copied. Run it in your terminal." });
                            cx.notify();
                        }
                    })));
                }
            }
            panel = panel.child(controls);
        } else if !cfg!(windows) {
            panel = panel.child(div().text_color(rgb(INK_MUTED())).child("Create the room agent connection above to set up a bridge."));
        }
        for (index, runtime) in runtimes.into_iter().enumerate() {
            let Some(id) = runtime["participant_id"].as_str() else { continue; };
            let count = runtime["queued"].as_u64().unwrap_or_default();
            let older_count = runtime["older_queued"].as_u64().unwrap_or_default();
            let workspace = runtime["workspace"].as_str().unwrap_or_default();
            let name = runtime["handle"].as_str().unwrap_or("External agent");
            let state = status_label(runtime["status"].as_str().unwrap_or_default());
            let execution = status.and_then(|status| status["executions"].as_array())
                .and_then(|rows| rows.iter().find(|row| row["participant_id"].as_str() == Some(id)));
            let mut row = div().flex().flex_col().gap_1().pt_2().border_t_1()
                .border_color(rgb(BORDER_HAIRLINE()))
                .child(format!("{name} · {state}{}", if count > 0 { format!(" · {count} queued") } else { String::new() }))
                .child(div().text_color(rgb(INK_MUTED())).child(workspace.to_owned()));
            if runtime["local_launch"].as_u64() == Some(1) && runtime["status"] != "listening" {
                let participant = id.to_owned();
                row = row.child(control(("execution-local-reconnect", index), "Reconnect automatic replies")
                    .on_click(cx.listener(move |app, _, _, cx| {
                        app.launch_local_agent(provider, Some(participant.clone()), false, cx);
                    })));
            }
            if runtime["local_launch"].as_u64() == Some(1) && older_count > 0 {
                let participant = id.to_owned();
                row = row.child(div().id(("execution-run-older", index)).px_2().py_1().rounded_md()
                    .border_1().border_color(rgb(BORDER_SUBTLE())).cursor_pointer()
                    .child(format!("Run {older_count} older queued {}", if older_count == 1 { "tag" } else { "tags" }))
                    .on_click(cx.listener(move |app, _, _, cx| {
                        app.launch_local_agent(provider, Some(participant.clone()), true, cx);
                    })));
            }
            if let Some(session) = runtime["conversation_id"].as_str() {
                row = row.child(div().text_color(rgb(INK_MUTED())).child(format!("Session {session}")));
            }
            if let Some(execution) = execution {
                let state = execution["state"].as_str().unwrap_or_default();
                row = row.child(status_label(state));
                let detail = error_label(execution["error_code"].as_str().unwrap_or_default());
                if !detail.is_empty() {
                    row = row.child(div().text_color(rgb(INK_MUTED())).child(detail));
                }
                if let Some(preview) = execution["preview"].as_str() {
                    row = row.child(div().text_color(rgb(INK_MUTED())).child(preview.to_owned()));
                }
                if let Some(execution) = execution["id"].as_str() {
                    let execution = execution.to_owned();
                    let action = match state {
                        "claimed" | "activating" | "running" | "generating" | "awaiting_approval" =>
                            Some(("cancel_bridge_execution", "Cancel turn")),
                        "ambiguous" => Some(("resolve_bridge_execution", "Close interrupted delivery")),
                        _ => None,
                    };
                    if let Some((operation, label)) = action {
                        row = row.child(div().flex().child(control(SharedString::from(format!("execution-{execution}")), label)
                            .on_click(cx.listener(move |app, _, _, cx| {
                                app.update_external_turn(operation, execution.clone(), cx);
                            }))));
                    }
                }
            }
            panel = panel.child(row);
        }
        panel
    }
}

#[cfg(test)]
mod tests {
    use super::build_command;
    use std::path::Path;

    #[test]
    fn managed_launch_command_quotes_paths_and_prompts_for_the_token() {
        let command = build_command("Python install/python", Path::new("Common's backend"),
            "http://127.0.0.1:8765", "Test work space", "Provider's binary");
        assert!(command.contains("-m agent_bridge"));
        assert!(command.contains("--workspace 'Test work space'"));
        assert!(!command.contains("COMMON_BRIDGE_TOKEN"));
        #[cfg(windows)]
        assert!(command.contains("'Provider''s binary'"));
        #[cfg(not(windows))]
        assert!(command.contains("'Provider'\"'\"'s binary'"));
    }
}
