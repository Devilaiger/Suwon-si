use gpui::{prelude::*, *};

use crate::components::composer_editor::ComposerEditor;
use crate::global_chat::{
    HarnessAgent, HarnessProvider, HarnessRun, HarnessSessionLaunch, UpsertHarnessAgentRequest,
    UpsertHarnessProviderRequest,
};
use crate::icons::control_icon;
use crate::state::GlobalChatApp;
use crate::theme::*;
use crate::types::BackendCommand;

const DIALECTS: [(&str, &str); 4] = [
    ("OpenAI Chat", "openai-completions"),
    ("OpenAI Responses", "openai-responses"),
    ("Anthropic", "anthropic-messages"),
    ("Gemini", "google-generative-ai"),
];

pub enum HarnessSetup {
    Provider {
        name: Entity<ComposerEditor>,
        endpoint: Entity<ComposerEditor>,
        models: Entity<ComposerEditor>,
        credential: Entity<ComposerEditor>,
        api: &'static str,
    },
    Agent {
        name: Entity<ComposerEditor>,
        workspace: Entity<ComposerEditor>,
        instructions: Entity<ComposerEditor>,
        provider_id: String,
        model_id: String,
    },
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum HarnessPage {
    Sessions,
    Providers,
    Agents,
    Runs,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum HarnessMenu {
    Workspace,
    Model,
    ModelList,
    Commands,
    Session,
    Mode,
    Permissions,
}

pub const HARNESS_RAIL_WIDTH: f32 = 280.0;
pub const HARNESS_COMPACT_WIDTH: f32 = 760.0;
pub const HARNESS_CHROME_HEIGHT: f32 = 40.0;

fn solo_profile(agent: &HarnessAgent) -> bool {
    agent.id.starts_with("solo-")
}

fn workspace_key(path: &str) -> String {
    path.replace('\\', "/")
}

fn menu_bounds(menu: HarnessMenu, cx: &Context<GlobalChatApp>) -> AnyElement {
    crate::components::composer::bounds_tracker(cx.entity().downgrade(), move |this, bounds| {
        let slot = &mut this.harness_menu_bounds[menu as usize];
        if !crate::components::composer::bounds_drifted(*slot, bounds) {
            return false;
        }
        *slot = bounds;
        this.harness_menu == Some(menu)
            || (menu == HarnessMenu::Model && this.harness_menu == Some(HarnessMenu::ModelList))
    })
}

pub fn harness_canvas() -> u32 {
    if resolved_theme() == ResolvedTheme::Dark {
        0x161618
    } else {
        BG_CANVAS()
    }
}

pub fn harness_rail() -> u32 {
    if resolved_theme() == ResolvedTheme::Dark {
        0x1c1c1f
    } else {
        BG_SIDEBAR_LEFT()
    }
}

fn harness_surface() -> u32 {
    if resolved_theme() == ResolvedTheme::Dark {
        0x2a2a2e
    } else {
        BG_CARD_SUBTLE()
    }
}

fn workspace_name(path: &str) -> &str {
    path.trim_end_matches(['/', '\\'])
        .rsplit(['/', '\\'])
        .next()
        .filter(|name| !name.is_empty())
        .unwrap_or(path)
}

fn editor(placeholder: &'static str, cx: &mut Context<GlobalChatApp>) -> Entity<ComposerEditor> {
    cx.new(|cx| ComposerEditor::new(placeholder, cx))
}

fn panel() -> Div {
    div()
        .flex()
        .flex_col()
        .min_w(px(0.0))
        .gap_3()
        .p_4()
        .rounded_xl()
        .bg(rgb(BG_CARD_SUBTLE()))
        .border_1()
        .border_color(rgba(PANEL_HAIRLINE()))
}

fn label(text: impl Into<SharedString>) -> Div {
    div()
        .text_sm()
        .font_weight(FontWeight::SEMIBOLD)
        .child(text.into())
}

fn detail(text: impl Into<SharedString>) -> Div {
    div()
        .text_xs()
        .text_color(rgb(INK_SECONDARY()))
        .child(text.into())
}

fn menu_row(
    id: impl Into<ElementId>,
    icon: &'static str,
    title: impl Into<SharedString>,
    selected: bool,
) -> Stateful<Div> {
    let title = title.into();
    div()
        .id(id)
        .focusable()
        .tab_stop(true)
        .cursor_pointer()
        .flex()
        .items_center()
        .gap_2()
        .px_2()
        .py_1p5()
        .min_h(px(30.0))
        .rounded_md()
        .text_sm()
        .when(selected, |row| row.bg(rgb(BG_ACTIVE_ROW())))
        .hover(|row| row.bg(rgb(BG_HOVER())))
        .focus(|row| row.bg(rgb(BG_HOVER())))
        .child(control_icon(icon).size(px(14.0)))
        .when(title.is_empty(), |row| row.p_0().justify_center())
        .when(!title.is_empty(), |row| {
            row.child(div().flex_1().min_w(px(0.0)).truncate().child(title))
        })
}

fn popup(id: &'static str, width: f32) -> Stateful<Div> {
    div()
        .id(id)
        .occlude()
        .flex()
        .flex_col()
        .gap_1()
        .p_1p5()
        .w(px(width))
        .rounded_lg()
        .shadow_xl()
        .border_1()
        .border_color(rgba(PANEL_HAIRLINE()))
        .bg(rgb(harness_surface()))
}

fn search_field(input: Entity<ComposerEditor>) -> Div {
    div()
        .flex()
        .items_center()
        .gap_2()
        .rounded_md()
        .border_1()
        .border_color(rgb(BORDER_SUBTLE()))
        .px_2()
        .py_1()
        .child(control_icon("search").size(px(13.0)))
        .child(div().min_w(px(0.0)).flex_1().child(input))
}

fn config_row(icon: &'static str, name: &str, subtitle: String) -> Div {
    div()
        .flex()
        .items_center()
        .gap_3()
        .border_b_1()
        .border_color(rgba(PANEL_HAIRLINE()))
        .py_3()
        .child(
            div()
                .flex()
                .items_center()
                .justify_center()
                .size(px(44.0))
                .flex_shrink_0()
                .rounded_lg()
                .border_1()
                .border_color(rgb(BORDER_SUBTLE()))
                .child(
                    control_icon(icon)
                        .size(px(20.0))
                        .text_color(rgb(ACCENT_INK())),
                ),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .min_w(px(0.0))
                .flex_1()
                .gap_1()
                .child(label(name.to_owned()))
                .child(detail(subtitle)),
        )
}

fn round_action(
    id: &'static str,
    icon: &'static str,
    title: &'static str,
    enabled: bool,
) -> Stateful<Div> {
    div()
        .id(id)
        .focusable()
        .tab_stop(enabled)
        .flex()
        .items_center()
        .justify_center()
        .size(px(32.0))
        .flex_shrink_0()
        .rounded_full()
        .bg(rgb(if enabled {
            ACCENT_PRIMARY()
        } else {
            BG_SUBTLE()
        }))
        .tooltip(crate::components::composer_editor::simple_tooltip(title))
        .when(enabled, |button| {
            button
                .cursor_pointer()
                .hover(|s| s.bg(rgb(ACCENT_PRIMARY_HOVER())))
        })
        .focus(|style| style.border_1().border_color(rgb(ACCENT_INK())))
        .child(control_icon(icon).text_color(rgb(if enabled {
            ACCENT_ON_PRIMARY()
        } else {
            INK_MUTED()
        })))
}

fn field(title: &'static str, input: Entity<ComposerEditor>) -> Div {
    div().flex().flex_col().gap_1().child(detail(title)).child(
        div()
            .min_h(px(33.0))
            .px_3()
            .py_2()
            .rounded_md()
            .bg(rgb(BG_CANVAS()))
            .border_1()
            .border_color(rgb(BORDER_SUBTLE()))
            .child(input),
    )
}

fn button(
    id: impl Into<ElementId>,
    text: impl Into<SharedString>,
    primary: bool,
    enabled: bool,
) -> Stateful<Div> {
    div()
        .id(id)
        .focusable()
        .tab_stop(enabled)
        .focus(|style| style.border_color(rgb(ACCENT_INK())))
        .min_h(px(30.0))
        .px_3()
        .py_1()
        .flex()
        .items_center()
        .rounded_md()
        .text_xs()
        .font_weight(FontWeight::SEMIBOLD)
        .bg(rgb(if primary && enabled {
            ACCENT_SOFT_BG()
        } else {
            BG_SUBTLE()
        }))
        .border_1()
        .border_color(rgb(if primary && enabled {
            ACCENT_SOFT_BORDER()
        } else {
            BORDER_SUBTLE()
        }))
        .text_color(rgb(if enabled { INK_PRIMARY() } else { INK_MUTED() }))
        .when(enabled, |el| {
            el.cursor_pointer().hover(|s| s.bg(rgb(BG_HOVER())))
        })
        .child(text.into())
}

fn running(state: &str) -> bool {
    matches!(state, "QUEUED" | "RUNNING" | "AWAITING_APPROVAL")
}

fn status(state: &str) -> &str {
    match state {
        "QUEUED" => "Queued",
        "RUNNING" => "Running",
        "AWAITING_APPROVAL" => "Awaiting approval",
        "COMPLETED" => "Completed",
        "FAILED" => "Failed",
        "CANCELLED" => "Cancelled",
        "RECOVERY_REQUIRED" => "Recovery required",
        _ => state,
    }
}

fn session_key(run: &HarnessRun) -> &str {
    if run.session_id.is_empty() {
        &run.id
    } else {
        &run.session_id
    }
}

fn session_title(run: &HarnessRun) -> String {
    run.prompt_text
        .lines()
        .find(|line| !line.trim().is_empty())
        .map_or_else(
            || "Untitled session".into(),
            |line| line.trim().chars().take(100).collect(),
        )
}

fn run_status(run: &HarnessRun) -> String {
    let name = status(&run.state);
    if run.created_at_ms > 0 && run.updated_at_ms >= run.created_at_ms && !running(&run.state) {
        let seconds = (run.updated_at_ms - run.created_at_ms) / 1000;
        if seconds >= 60 {
            format!("{name} · {}m {:02}s", seconds / 60, seconds % 60)
        } else {
            format!("{name} · {seconds}s")
        }
    } else {
        name.to_owned()
    }
}

impl GlobalChatApp {
    fn harness_model_choice(&self) -> Option<(&str, &str)> {
        let mut choices = self
            .harness_providers
            .iter()
            .filter(|provider| provider.enabled != Some(false))
            .flat_map(|provider| {
                provider
                    .models
                    .iter()
                    .map(|model| (provider.id.as_str(), model.as_str()))
            });
        if let Some((provider, model)) = self.harness_model.as_ref() {
            return choices.find(|choice| *choice == (provider.as_str(), model.as_str()));
        }
        let choice = choices.next()?;
        choices.next().is_none().then_some(choice)
    }

    pub(crate) fn harness_launch(&self) -> Option<HarnessSessionLaunch> {
        let (provider_id, model_id) = self.harness_model_choice()?;
        Some(HarnessSessionLaunch {
            provider_id: provider_id.to_owned(),
            model_id: model_id.to_owned(),
            workspace_path: self.harness_workspace.clone().unwrap_or_default(),
        })
    }

    fn harness_draft_workspace(&self) -> &str {
        self.harness_workspace
            .as_deref()
            .unwrap_or(&self.harness_default_workspace)
    }

    fn harness_workspace_label(&self, path: &str) -> String {
        if path.is_empty() || workspace_key(path) == workspace_key(&self.harness_default_workspace)
        {
            "Default workspace".into()
        } else {
            workspace_name(path).to_owned()
        }
    }

    fn harness_workspace_paths(&self) -> Vec<String> {
        let mut paths = Vec::new();
        for path in std::iter::once(&self.harness_default_workspace)
            .chain(self.harness_workspaces.iter())
            .chain(
                self.harness_agents
                    .iter()
                    .map(|agent| &agent.workspace_path),
            )
        {
            let key = workspace_key(path);
            if !key.is_empty() && !paths.contains(&key) {
                paths.push(key);
            }
        }
        paths
    }

    fn choose_harness_workspace(&mut self, path: String, cx: &mut Context<Self>) {
        if self.harness_busy {
            return;
        }
        let path = workspace_key(&path);
        self.harness_workspace =
            (path != workspace_key(&self.harness_default_workspace)).then_some(path);
        if self.harness_selected_agent.as_ref().is_some_and(|id| {
            self.harness_agents.iter().any(|agent| {
                &agent.id == id
                    && workspace_key(&agent.workspace_path)
                        != workspace_key(self.harness_draft_workspace())
            })
        }) {
            self.harness_selected_agent = None;
        }
        self.open_harness_session(None, cx);
        self.persist_ui_prefs();
    }

    fn add_harness_workspace(&mut self, cx: &mut Context<Self>) {
        if self.harness_busy {
            return;
        }
        self.harness_menu = None;
        cx.notify();
        let picker = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some("Add a Harness workspace".into()),
        });
        cx.spawn(async move |this, cx| {
            let Some(path) = picker
                .await
                .ok()
                .and_then(Result::ok)
                .flatten()
                .and_then(|paths| paths.into_iter().next())
            else {
                return;
            };
            let _ = this.update(cx, |this, cx| {
                let path = workspace_key(&path.to_string_lossy());
                if !this.harness_workspace_paths().contains(&path) {
                    this.harness_workspaces.push(path.clone());
                }
                this.choose_harness_workspace(path, cx);
            });
        })
        .detach();
    }

    fn harness_workspace_for_tools(&self) -> Option<&str> {
        if let Some(session) = self.harness_selected_session.as_deref() {
            let run = self
                .harness_runs
                .iter()
                .find(|run| run.room_id.is_empty() && session_key(run) == session)?;
            return self
                .harness_agents
                .iter()
                .find(|agent| agent.id == run.agent_id)
                .map(|agent| agent.workspace_path.as_str());
        }
        let path = self.harness_draft_workspace();
        (!path.is_empty()).then_some(path)
    }

    pub(crate) fn open_harness_workspace_files(&mut self, cx: &mut Context<Self>) {
        let path = self.harness_workspace_for_tools().map(std::path::Path::new);
        if let Some(path) = path.filter(|path| path.is_dir()) {
            cx.open_with_system(path);
        } else {
            self.set_toast("Choose an available workspace folder");
        }
    }

    pub(crate) fn open_harness_browser(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.harness_tools_open = true;
        let input = self
            .harness_browser_editor
            .get_or_insert_with(|| editor("https://", cx));
        window.focus(&input.read(cx).focus_handle);
        cx.notify();
    }

    fn open_harness_terminal(&mut self) {
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            let workspace = self
                .harness_workspace_for_tools()
                .map(std::path::PathBuf::from);
            let Some(workspace) = workspace.filter(|path| path.is_dir()) else {
                self.set_toast("Choose an available workspace folder");
                return;
            };
            if workspace.to_string_lossy().starts_with(['/', '\\']) {
                self.set_toast("This terminal needs a local drive workspace");
                return;
            }
            let Some(system_root) = std::env::var_os("SystemRoot") else {
                self.set_toast("Windows terminal is unavailable");
                return;
            };
            let shell = std::path::PathBuf::from(system_root)
                .join("System32")
                .join("cmd.exe");
            if std::process::Command::new(shell)
                .arg("/D")
                .current_dir(workspace)
                .env_remove("GLOBAL_CHAT_SESSION_TOKEN")
                .env_remove("COMMON_AGENT_TOKEN")
                .creation_flags(0x10) // CREATE_NEW_CONSOLE
                .spawn()
                .is_err()
            {
                self.set_toast("Could not open the workspace terminal");
            }
        }
    }
    fn save_harness_setup(&mut self, cx: &mut Context<Self>) {
        if self.harness_busy {
            return;
        }
        let text = |editor: &Entity<ComposerEditor>| editor.read(cx).text().trim().to_string();
        let request = match self.harness_setup.as_ref() {
            Some(HarnessSetup::Provider {
                name,
                endpoint,
                models,
                credential,
                api,
            }) => {
                let display_name = text(name);
                let base_url = text(endpoint);
                let models: Vec<_> = text(models)
                    .split([',', '\n'])
                    .map(str::trim)
                    .filter(|model| !model.is_empty())
                    .map(str::to_owned)
                    .collect();
                let credential_ref = text(credential);
                if display_name.is_empty() || base_url.is_empty() || models.is_empty() {
                    self.harness_notice =
                        "Enter a provider name, endpoint and at least one model ID.".into();
                    cx.notify();
                    return;
                }
                if !credential_ref.is_empty()
                    && !credential_ref
                        .strip_prefix("common-llm-")
                        .is_some_and(|suffix| {
                            (1..=32).contains(&suffix.len())
                                && suffix
                                    .bytes()
                                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
                        })
                {
                    self.harness_notice =
                        "Use a saved credential name in the form common-llm-name.".into();
                    cx.notify();
                    return;
                }
                BackendCommand::SaveHarnessProvider(UpsertHarnessProviderRequest {
                    provider: Some(HarnessProvider {
                        template_key: display_name.clone(),
                        display_name,
                        api: (*api).into(),
                        base_url,
                        models,
                        credential_ref,
                        ..Default::default()
                    }),
                    ..Default::default()
                })
            }
            Some(HarnessSetup::Agent {
                name,
                workspace,
                instructions,
                provider_id,
                model_id,
            }) => {
                let display_name = text(name);
                let workspace_path = text(workspace);
                if display_name.is_empty() || workspace_path.is_empty() || model_id.is_empty() {
                    self.harness_notice =
                        "Enter an agent name and workspace folder, then choose a model.".into();
                    cx.notify();
                    return;
                }
                BackendCommand::SaveHarnessAgent(UpsertHarnessAgentRequest {
                    agent: Some(HarnessAgent {
                        display_name,
                        provider_id: provider_id.clone(),
                        model_id: model_id.clone(),
                        workspace_path,
                        instructions: text(instructions),
                        approval_policy: "ask".into(),
                        ..Default::default()
                    }),
                    ..Default::default()
                })
            }
            None => return,
        };
        self.harness_busy = self
            .cmd_tx
            .as_ref()
            .is_some_and(|tx| tx.try_send(request).is_ok());
        self.harness_notice = if self.harness_busy {
            "Saving…".into()
        } else {
            "Harness backend is unavailable.".into()
        };
        cx.notify();
    }

    fn render_harness_setup(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let mut body = panel().gap_4();
        match &self.harness_setup {
            Some(HarnessSetup::Provider {
                name,
                endpoint,
                models,
                credential,
                api,
            }) => {
                body = body
                    .child(label("Add provider"))
                    .child(field("Provider name", name.clone()))
                    .child(field("Endpoint", endpoint.clone()))
                    .child(detail("API format"))
                    .child(div().flex().flex_wrap().gap_2().children(DIALECTS.map(
                        |(name, value)| {
                            button(
                                SharedString::from(format!("harness-dialect-{value}")),
                                name,
                                *api == value,
                                !self.harness_busy,
                            )
                            .on_click(cx.listener(
                                move |this, _, _, cx| {
                                    if !this.harness_busy {
                                        if let Some(HarnessSetup::Provider { api, .. }) =
                                            &mut this.harness_setup
                                        {
                                            *api = value;
                                        }
                                        cx.notify();
                                    }
                                },
                            ))
                        },
                    )))
                    .child(field("Model IDs", models.clone()))
                    .child(field(
                        "Saved credential name (optional for local providers)",
                        credential.clone(),
                    ));
            }
            Some(HarnessSetup::Agent {
                name,
                workspace,
                instructions,
                provider_id,
                model_id,
            }) => {
                body = body
                    .child(label("Add agent"))
                    .child(field("Agent name", name.clone()))
                    .child(detail("Provider"))
                    .child(div().flex().flex_wrap().gap_2().children(
                        self.harness_providers.iter().map(|provider| {
                            let id = provider.id.clone();
                            let first_model = provider.models.first().cloned().unwrap_or_default();
                            button(
                                SharedString::from(format!("harness-agent-provider-{id}")),
                                provider.display_name.clone(),
                                provider_id == &id,
                                !self.harness_busy,
                            )
                            .on_click(cx.listener(
                                move |this, _, _, cx| {
                                    if !this.harness_busy {
                                        if let Some(HarnessSetup::Agent {
                                            provider_id,
                                            model_id,
                                            ..
                                        }) = &mut this.harness_setup
                                        {
                                            *provider_id = id.clone();
                                            *model_id = first_model.clone();
                                        }
                                        cx.notify();
                                    }
                                },
                            ))
                        }),
                    ))
                    .child(detail("Model"))
                    .child(
                        div().flex().flex_wrap().gap_2().children(
                            self.harness_providers
                                .iter()
                                .find(|p| p.id == *provider_id)
                                .into_iter()
                                .flat_map(|p| p.models.iter())
                                .map(|model| {
                                    let model = model.clone();
                                    button(
                                        SharedString::from(format!("harness-agent-model-{model}")),
                                        model.clone(),
                                        model_id == &model,
                                        !self.harness_busy,
                                    )
                                    .on_click(cx.listener(
                                        move |this, _, _, cx| {
                                            if !this.harness_busy {
                                                if let Some(HarnessSetup::Agent {
                                                    model_id, ..
                                                }) = &mut this.harness_setup
                                                {
                                                    *model_id = model.clone();
                                                }
                                                cx.notify();
                                            }
                                        },
                                    ))
                                }),
                        ),
                    )
                    .child(field("Workspace folder", workspace.clone()))
                    .child(
                        div().flex().child(
                            button(
                                "harness-browse-folder",
                                "Choose folder…",
                                false,
                                !self.harness_busy,
                            )
                            .on_click(cx.listener({
                                let workspace = workspace.downgrade();
                                move |this, _, _, cx| {
                                    if this.harness_busy {
                                        return;
                                    }
                                    let picker = cx.prompt_for_paths(PathPromptOptions {
                                        files: false,
                                        directories: true,
                                        multiple: false,
                                        prompt: Some("Choose the agent’s workspace".into()),
                                    });
                                    let workspace = workspace.clone();
                                    cx.spawn(async move |_, cx| {
                                        let Some(path) = picker
                                            .await
                                            .ok()
                                            .and_then(Result::ok)
                                            .flatten()
                                            .and_then(|paths| paths.into_iter().next())
                                        else {
                                            return;
                                        };
                                        let _ = workspace.update(cx, |editor, cx| {
                                            editor.set_text(path.to_string_lossy().into_owned(), cx)
                                        });
                                    })
                                    .detach();
                                }
                            })),
                        ),
                    )
                    .child(field("Instructions (optional)", instructions.clone()));
            }
            None => {}
        }
        body.child(
            div()
                .flex()
                .gap_2()
                .child(
                    button("harness-save-setup", "Save", true, !self.harness_busy)
                        .on_click(cx.listener(|this, _, _, cx| this.save_harness_setup(cx))),
                )
                .child(
                    button("harness-discard-setup", "Cancel", false, !self.harness_busy).on_click(
                        cx.listener(|this, _, _, cx| {
                            if !this.harness_busy {
                                this.harness_setup = None;
                                this.harness_notice.clear();
                                cx.notify();
                            }
                        }),
                    ),
                ),
        )
    }

    fn open_harness_setup(
        &mut self,
        page: HarnessPage,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.is_connected || self.harness_busy || self.harness_loading {
            return;
        }
        let name = editor(
            if page == HarnessPage::Agents {
                "Agent name"
            } else {
                "e.g. Ollama"
            },
            cx,
        );
        let setup = if page == HarnessPage::Agents {
            let Some(provider) = self
                .harness_providers
                .iter()
                .find(|p| p.enabled != Some(false))
            else {
                self.harness_page = HarnessPage::Providers;
                self.harness_menu = None;
                cx.notify();
                return;
            };
            HarnessSetup::Agent {
                name: name.clone(),
                workspace: editor(r"C:\Projects\My project", cx),
                instructions: editor("What this agent should do", cx),
                provider_id: provider.id.clone(),
                model_id: provider.models.first().cloned().unwrap_or_default(),
            }
        } else {
            HarnessSetup::Provider {
                name: name.clone(),
                endpoint: editor("http://127.0.0.1:11434/v1", cx),
                models: editor("Model IDs, separated by commas", cx),
                credential: editor("common-llm-name", cx),
                api: DIALECTS[0].1,
            }
        };
        self.harness_page = page;
        self.harness_setup = Some(setup);
        self.harness_notice.clear();
        self.harness_menu = None;
        window.focus(&name.read(cx).focus_handle);
        cx.notify();
    }

    fn open_harness_session(&mut self, session: Option<String>, cx: &mut Context<Self>) {
        if self.harness_busy {
            return;
        }
        self.harness_selected_session = session;
        self.harness_page = HarnessPage::Sessions;
        self.harness_setup = None;
        self.harness_menu = None;
        self.harness_history_open = false;
        self.harness_activity = false;
        self.harness_details = false;
        self.harness_selected_run = None;
        self.harness_notice.clear();
        self.harness_activity_search
            .update(cx, |editor, cx| editor.clear(cx));
        self.harness_transcript_scroll.scroll_to_bottom();
        cx.notify();
    }

    fn harness_navigation(
        &self,
        compact: bool,
        runs: &[&HarnessRun],
        cx: &mut Context<Self>,
    ) -> Div {
        let busy = self.harness_busy;
        let page = self.harness_page;
        let draft = page == HarnessPage::Sessions && self.harness_selected_session.is_none();
        let query = if self.harness_search_open {
            self.harness_search.read(cx).text().trim().to_lowercase()
        } else {
            String::new()
        };

        // Keep each session's first prompt as its title and sort by latest activity.
        let mut first_turns = std::collections::HashMap::new();
        for &run in runs {
            first_turns.entry(session_key(run)).or_insert(run);
        }
        let mut workspaces = std::collections::BTreeMap::<_, Vec<_>>::new();
        for path in self.harness_workspace_paths() {
            if path.to_lowercase().contains(&query)
                || self
                    .harness_workspace_label(&path)
                    .to_lowercase()
                    .contains(&query)
            {
                workspaces.entry(path).or_default();
            }
        }
        let mut seen = std::collections::HashSet::new();
        for &run in runs.iter().rev() {
            let key = session_key(run);
            if !seen.insert(key) {
                continue;
            }
            let first = first_turns[key];
            let path = self
                .harness_agents
                .iter()
                .find(|a| a.id == run.agent_id)
                .map_or("", |a| a.workspace_path.as_str());
            if first.prompt_text.to_lowercase().contains(&query)
                || path.to_lowercase().contains(&query)
            {
                workspaces
                    .entry(workspace_key(path))
                    .or_default()
                    .push((first, run));
            }
        }
        let now = chrono::Local::now().timestamp_millis();
        let header = div()
            .flex()
            .items_center()
            .justify_between()
            .gap_1()
            .px_2()
            .child(detail("Workspaces"))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .child(
                        menu_row(
                            "harness-search-toggle",
                            "search",
                            "",
                            self.harness_search_open,
                        )
                        .size(px(28.0))
                        .tooltip(crate::components::composer_editor::simple_tooltip(
                            "Find a session",
                        ))
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.harness_search_open = !this.harness_search_open;
                            if this.harness_search_open {
                                window.focus(&this.harness_search.read(cx).focus_handle);
                            }
                            cx.notify();
                        })),
                    )
                    .child(
                        menu_row("harness-add-workspace", "plus", "", false)
                            .size(px(28.0))
                            .tooltip(crate::components::composer_editor::simple_tooltip(
                                "Add workspace",
                            ))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.add_harness_workspace(cx);
                            })),
                    ),
            );
        div()
            .flex()
            .flex_col()
            .flex_shrink_0()
            .min_h(px(0.0))
            .p_3()
            .gap_3()
            .bg(rgb(harness_rail()))
            .border_color(rgba(PANEL_HAIRLINE()))
            .when(compact, |rail| rail.border_b_1())
            .when(!compact, |rail| rail.w(px(HARNESS_RAIL_WIDTH)).border_r_1())
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_1()
                    .when(!compact, |nav| nav.flex_col())
                    .when(!compact, |nav| {
                        nav.child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .px_2()
                                .pt_1()
                                .pb_2()
                                .child(
                                    control_icon("layers")
                                        .size(px(16.0))
                                        .text_color(rgb(ACCENT_INK())),
                                )
                                .child(label("Suwon-si Harness")),
                        )
                    })
                    .child(
                        menu_row("harness-new-session", "plus", "New session", false)
                            .bg(rgb(harness_surface()))
                            .h(px(36.0))
                            .mb_2()
                            .font_weight(FontWeight::SEMIBOLD)
                            .on_click(cx.listener(|this, _, window, cx| {
                                if !this.harness_busy {
                                    this.open_harness_session(None, cx);
                                    window.focus(&this.harness_editor.read(cx).focus_handle);
                                }
                            })),
                    )
                    .children(
                        [
                            ("providers", "cube", "Providers", HarnessPage::Providers),
                            ("agents", "layers", "Agents", HarnessPage::Agents),
                            ("runs", "clock", "Run history", HarnessPage::Runs),
                        ]
                        .map(|(id, icon, title, target)| {
                            menu_row(id, icon, title, page == target).on_click(cx.listener(
                                move |this, _, _, cx| {
                                    if !busy {
                                        this.show_harness_page(target, cx);
                                    }
                                },
                            ))
                        }),
                    )
                    .when(compact, |nav| {
                        nav.child(
                            menu_row(
                                "harness-history",
                                "folder",
                                "Sessions",
                                self.harness_history_open,
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.harness_history_open = !this.harness_history_open;
                                cx.notify();
                            })),
                        )
                    }),
            )
            .when(!compact || self.harness_history_open, |rail| {
                rail.child(header)
                    .when(self.harness_search_open, |rail| {
                        rail.child(search_field(self.harness_search.clone()))
                    })
                    .child(
                        div()
                            .id("harness-session-history")
                            .flex()
                            .flex_col()
                            .min_h(px(0.0))
                            .overflow_y_scroll()
                            .gap_1()
                            .when(compact, |list| list.max_h(px(180.0)))
                            .when(workspaces.is_empty(), |list| {
                                list.child(
                                    detail(if self.harness_loading {
                                        "Loading…"
                                    } else if query.is_empty() {
                                        "No workspaces yet"
                                    } else {
                                        "No matching sessions"
                                    })
                                    .px_2()
                                    .py_1(),
                                )
                            })
                            .children(workspaces.into_iter().map(|(path, sessions)| {
                                let name = if path.is_empty() {
                                    "Saved sessions".to_owned()
                                } else {
                                    self.harness_workspace_label(&path)
                                };
                                let current =
                                    draft && path == workspace_key(self.harness_draft_workspace());
                                let key = path.clone();
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap_1()
                                    .child(
                                        menu_row(
                                            SharedString::from(format!("harness-folder-{path}")),
                                            "folder",
                                            name,
                                            false,
                                        )
                                        .on_click(
                                            cx.listener(move |this, _, window, cx| {
                                                if !key.is_empty() {
                                                    this.choose_harness_workspace(key.clone(), cx);
                                                    window.focus(
                                                        &this.harness_editor.read(cx).focus_handle,
                                                    );
                                                }
                                            }),
                                        ),
                                    )
                                    .when(current && query.is_empty(), |group| {
                                        group.child(
                                            menu_row(
                                                "harness-workspace-draft",
                                                "thread",
                                                "New session",
                                                true,
                                            )
                                            .ml_3()
                                            .on_click(
                                                cx.listener(|this, _, window, cx| {
                                                    window.focus(
                                                        &this.harness_editor.read(cx).focus_handle,
                                                    );
                                                }),
                                            ),
                                        )
                                    })
                                    .children(sessions.into_iter().map(|(first, latest)| {
                                        let id = session_key(latest).to_owned();
                                        let selected = page == HarnessPage::Sessions
                                            && self.harness_selected_session.as_ref() == Some(&id);
                                        let age = crate::time::compact_relative_age(
                                            latest.updated_at_ms,
                                            now,
                                        );
                                        menu_row(
                                            SharedString::from(format!("harness-session-{id}")),
                                            if running(&latest.state) {
                                                "clock"
                                            } else {
                                                "thread"
                                            },
                                            session_title(first),
                                            selected,
                                        )
                                        .ml_3()
                                        .when_some(age, |row, age| {
                                            row.child(detail(age).flex_shrink_0())
                                        })
                                        .on_click(
                                            cx.listener(move |this, _, _, cx| {
                                                this.open_harness_session(Some(id.clone()), cx);
                                            }),
                                        )
                                    }))
                            })),
                    )
            })
            .when(!compact, |rail| {
                rail.child(div().flex_1().min_h(px(0.0))).child(
                    menu_row(
                        "harness-refresh",
                        "refresh",
                        if self.harness_loading {
                            "Refreshing…"
                        } else {
                            "Refresh"
                        },
                        false,
                    )
                    .on_click(cx.listener(|this, _, _, cx| this.refresh_harness(cx))),
                )
            })
            .when(draft && compact && !self.is_connected, |rail| {
                rail.child(detail("Connecting…"))
            })
    }

    fn harness_configuration(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        let agents = self.harness_page == HarnessPage::Agents;
        let ready = self.is_connected && !self.harness_busy && !self.harness_loading;
        let can_add = ready
            && (!agents
                || self
                    .harness_providers
                    .iter()
                    .any(|p| p.enabled != Some(false)));
        let page = self.harness_page;
        let entries: Vec<_> = if agents {
            self.harness_agents
                .iter()
                .filter(|agent| !solo_profile(agent))
                .map(|agent| {
                    config_row(
                        "layers",
                        &agent.display_name,
                        format!("{} · {}", agent.model_id, agent.workspace_path),
                    )
                    .when(agent.enabled == Some(false), |row| {
                        row.child(detail("Disabled"))
                    })
                })
                .collect()
        } else {
            self.harness_providers
                .iter()
                .map(|provider| {
                    config_row(
                        "cube",
                        &provider.display_name,
                        format!("{} · {}", provider.models.join(", "), provider.base_url),
                    )
                    .when(provider.enabled == Some(false), |row| {
                        row.child(detail("Disabled"))
                    })
                })
                .collect()
        };
        div()
            .id("harness-configuration")
            .flex_1()
            .min_h(px(0.0))
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .items_center()
            .px_5()
            .py_6()
            .child(
                div()
                    .w_full()
                    .max_w(px(960.0))
                    .flex()
                    .flex_col()
                    .gap_5()
                    .child(
                        div()
                            .flex()
                            .items_start()
                            .justify_between()
                            .gap_3()
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap_1()
                                    .child(
                                        div()
                                            .text_size(px(21.0))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .child(if agents { "Agents" } else { "Providers" }),
                                    )
                                    .child(detail(if agents {
                                        "Choose the workspace and model each agent uses."
                                    } else {
                                        "Connect local and hosted models to Suwon-si."
                                    })),
                            )
                            .when(self.harness_setup.is_none(), |row| {
                                row.child(
                                    div()
                                        .flex()
                                        .gap_2()
                                        .flex_wrap()
                                        .child(
                                            button(
                                                "harness-config-refresh",
                                                "Refresh",
                                                false,
                                                ready,
                                            )
                                            .on_click(
                                                cx.listener(|this, _, _, cx| {
                                                    this.refresh_harness(cx)
                                                }),
                                            ),
                                        )
                                        .child(
                                            button(
                                                if agents {
                                                    "harness-add-agent"
                                                } else {
                                                    "harness-add-provider"
                                                },
                                                if agents { "Add agent" } else { "Add provider" },
                                                true,
                                                can_add,
                                            )
                                            .on_click(
                                                cx.listener(move |this, _, window, cx| {
                                                    if can_add {
                                                        this.open_harness_setup(page, window, cx);
                                                    }
                                                }),
                                            ),
                                        ),
                                )
                            }),
                    )
                    .when(self.harness_setup.is_some(), |body| {
                        body.child(self.render_harness_setup(cx))
                    })
                    .when(entries.is_empty() && self.harness_setup.is_none(), |body| {
                        body.child(detail(if self.harness_loading {
                            "Loading…"
                        } else if agents && self.harness_providers.is_empty() {
                            "Add a provider before creating an agent."
                        } else if agents {
                            "No agents configured."
                        } else {
                            "No providers configured."
                        }))
                    })
                    .children(entries),
            )
    }

    fn toggle_harness_menu(
        &mut self,
        menu: HarnessMenu,
        position: Point<Pixels>,
        cx: &mut Context<Self>,
    ) {
        let open = self.harness_menu != Some(menu);
        self.dismiss_all_floating_overlays();
        self.harness_menu = open.then_some(menu);
        if open && matches!(menu, HarnessMenu::Model | HarnessMenu::Workspace) {
            self.harness_picker_search
                .update(cx, |editor, cx| editor.clear(cx));
        }
        self.overlay_anchor = position;
        cx.notify();
    }

    fn show_harness_page(&mut self, page: HarnessPage, cx: &mut Context<Self>) {
        if !self.harness_busy {
            self.harness_page = page;
            self.harness_setup = None;
            self.harness_menu = None;
            self.harness_history_open = false;
            self.harness_notice.clear();
            cx.notify();
        }
    }

    fn harness_composer(
        &self,
        agent: Option<&HarnessAgent>,
        session: Option<&HarnessRun>,
        active: Option<&HarnessRun>,
        cx: &mut Context<Self>,
    ) -> Div {
        use crate::components::composer_editor::simple_tooltip;
        let continuing = session.is_some();
        let ready = self.is_connected && !self.harness_busy && !self.harness_loading;
        let agent_available = agent.is_some_and(|agent| self.harness_agent_available(agent));
        let direct_model =
            !continuing && self.harness_selected_agent.is_none() && self.harness_launch().is_some();
        let available = agent_available || direct_model;
        let can_click = ready
            && !self.harness_prompt.trim().is_empty()
            && session.is_none_or(|run| !run.session_id.is_empty());
        let model = agent
            .map(|agent| agent.model_id.clone())
            .or_else(|| {
                self.harness_model_choice()
                    .map(|(_, model)| model.to_owned())
            })
            .unwrap_or_else(|| "Select model".into());

        let mut toolbar = div()
            .flex()
            .items_center()
            .flex_wrap()
            .gap_2()
            .child(
                menu_row(
                    "harness-actions",
                    "plus",
                    "",
                    self.harness_menu == Some(HarnessMenu::Commands),
                )
                .size(px(32.0))
                .rounded_full()
                .bg(rgb(harness_rail()))
                .tooltip(simple_tooltip("Session actions"))
                .child(menu_bounds(HarnessMenu::Commands, cx))
                .on_click(cx.listener(|this, event: &ClickEvent, _, cx| {
                    this.toggle_harness_menu(HarnessMenu::Commands, event.position(), cx);
                })),
            )
            .child(
                menu_row(
                    "harness-workspace-policy",
                    "shield",
                    "Workspace Write",
                    self.harness_menu == Some(HarnessMenu::Permissions),
                )
                .font_weight(FontWeight::SEMIBOLD)
                .text_xs()
                .h(px(28.0))
                .child(control_icon("chevron_down").size(px(12.0)))
                .child(menu_bounds(HarnessMenu::Permissions, cx))
                .on_click(cx.listener(|this, event: &ClickEvent, _, cx| {
                    this.toggle_harness_menu(HarnessMenu::Permissions, event.position(), cx);
                })),
            )
            .child(div().flex_1().min_w(px(0.0)))
            .when(continuing, |row| {
                row.child(detail(model.clone()).truncate().max_w(px(190.0)))
            })
            .when(!continuing, |row| {
                row.child(
                    menu_row(
                        "harness-model-picker",
                        "cube",
                        model,
                        matches!(
                            self.harness_menu,
                            Some(HarnessMenu::Model | HarnessMenu::ModelList)
                        ),
                    )
                    .h(px(28.0))
                    .max_w(px(230.0))
                    .text_xs()
                    .child(control_icon("chevron_down").size(px(12.0)))
                    .child(menu_bounds(HarnessMenu::Model, cx))
                    .on_click(cx.listener(
                        move |this, event: &ClickEvent, _, cx| {
                            if ready {
                                this.toggle_harness_menu(HarnessMenu::Model, event.position(), cx);
                            }
                        },
                    )),
                )
            });

        if let Some(run) = active {
            let id = run.id.clone();
            toolbar = toolbar.child(
                round_action(
                    "harness-stop-run",
                    "stop",
                    "Stop this run",
                    self.is_connected,
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    if this.is_connected
                        && !this.cmd_tx.as_ref().is_some_and(|tx| {
                            tx.try_send(BackendCommand::StopHarnessRun { run_id: id.clone() })
                                .is_ok()
                        })
                    {
                        this.harness_notice = "Could not send the stop request.".into();
                        cx.notify();
                    }
                })),
            );
        } else {
            let send_button = if continuing {
                round_action(
                    "btn-harness-continue-task",
                    "send",
                    "Continue session",
                    can_click && available,
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    if can_click && available {
                        this.start_harness_task(true, cx);
                    }
                }))
            } else {
                round_action(
                    "btn-harness-new-task",
                    "send",
                    if available {
                        "Start session"
                    } else {
                        "Choose a model to send"
                    },
                    can_click,
                )
                .on_click(cx.listener(move |this, _, window, cx| {
                    if can_click && available {
                        this.start_harness_task(false, cx);
                    } else if can_click {
                        this.harness_menu = Some(HarnessMenu::ModelList);
                        this.harness_picker_search
                            .update(cx, |editor, cx| editor.clear(cx));
                        window.focus(&this.harness_picker_search.read(cx).focus_handle);
                        cx.notify();
                    }
                }))
            };
            toolbar = toolbar.child(send_button);
        }
        div()
            .flex()
            .flex_col()
            .min_w(px(0.0))
            .gap_1()
            .when(!continuing, |body| {
                body.child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap_1()
                        .px_1()
                        .child(
                            menu_row(
                                "harness-workspace-picker",
                                "folder",
                                self.harness_workspace_label(self.harness_draft_workspace()),
                                self.harness_menu == Some(HarnessMenu::Workspace),
                            )
                            .h(px(28.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_xs()
                            .child(control_icon("chevron_down").size(px(12.0)))
                            .child(menu_bounds(HarnessMenu::Workspace, cx))
                            .on_click(cx.listener(
                                |this, event: &ClickEvent, _, cx| {
                                    this.toggle_harness_menu(
                                        HarnessMenu::Workspace,
                                        event.position(),
                                        cx,
                                    );
                                },
                            )),
                        )
                        .child(
                            menu_row(
                                "harness-mode-picker",
                                "layers",
                                agent
                                    .filter(|agent| !solo_profile(agent))
                                    .map_or("Standard mode".into(), |agent| {
                                        agent.display_name.clone()
                                    }),
                                self.harness_menu == Some(HarnessMenu::Mode),
                            )
                            .h(px(28.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_xs()
                            .child(control_icon("chevron_down").size(px(12.0)))
                            .child(menu_bounds(HarnessMenu::Mode, cx))
                            .on_click(cx.listener(
                                |this, event: &ClickEvent, _, cx| {
                                    this.toggle_harness_menu(
                                        HarnessMenu::Mode,
                                        event.position(),
                                        cx,
                                    );
                                },
                            )),
                        ),
                )
            })
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .px_3()
                    .py_2()
                    .rounded(px(20.0))
                    .bg(rgb(harness_surface()))
                    .child(
                        div()
                            .id("harness-task-editor")
                            .min_h(px(60.0))
                            .px_1()
                            .pt_1()
                            .child(self.harness_editor.clone()),
                    )
                    .child(toolbar),
            )
            .when_some(active, |body, run| {
                body.child(detail(status(&run.state).to_owned()))
            })
            .when(continuing && !agent_available, |body| {
                body.child(detail("This session’s model or agent is unavailable."))
            })
    }

    pub(crate) fn harness_agent_available(&self, agent: &HarnessAgent) -> bool {
        agent.enabled != Some(false)
            && self.harness_providers.iter().any(|provider| {
                provider.id == agent.provider_id
                    && provider.enabled != Some(false)
                    && provider.models.contains(&agent.model_id)
            })
    }

    fn harness_popup(
        &self,
        agent: Option<&HarnessAgent>,
        session: &[&HarnessRun],
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let kind = self.harness_menu?;
        let opens_above = matches!(
            kind,
            HarnessMenu::Model
                | HarnessMenu::ModelList
                | HarnessMenu::Commands
                | HarnessMenu::Permissions
        );
        let right_aligned = matches!(
            kind,
            HarnessMenu::Model | HarnessMenu::ModelList | HarnessMenu::Session
        );
        let body = match kind {
            HarnessMenu::Workspace => {
                let selected = workspace_key(self.harness_draft_workspace());
                popup("harness-workspace-menu", 205.0)
                    .child(
                        div()
                            .id("harness-workspace-choices")
                            .flex()
                            .flex_col()
                            .max_h(px(200.0))
                            .overflow_y_scroll()
                            .gap_1()
                            .children(self.harness_workspace_paths().into_iter().map(|path| {
                                let current = path == selected;
                                menu_row(
                                    SharedString::from(format!("harness-workspace-{path}")),
                                    "folder",
                                    self.harness_workspace_label(&path),
                                    current,
                                )
                                .when(current, |row| {
                                    row.child(control_icon("check").size(px(12.0)))
                                })
                                .on_click(cx.listener(
                                    move |this, _, window, cx| {
                                        this.choose_harness_workspace(path.clone(), cx);
                                        window.focus(&this.harness_editor.read(cx).focus_handle);
                                    },
                                ))
                            })),
                    )
                    .child(
                        menu_row("harness-picker-add", "plus", "Add workspace…", false)
                            .on_click(cx.listener(|this, _, _, cx| this.add_harness_workspace(cx))),
                    )
            }
            HarnessMenu::Model => {
                let model = agent
                    .map(|a| a.model_id.as_str())
                    .or_else(|| self.harness_model_choice().map(|(_, model)| model));
                popup("harness-model-settings", 242.0)
                    .child(
                        menu_row("harness-open-model-list", "cube", "Model", false)
                            .child(
                                detail(model.unwrap_or("Select").to_owned())
                                    .truncate()
                                    .max_w(px(118.0)),
                            )
                            .child(control_icon("chevron_right").size(px(12.0)))
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.harness_menu = Some(HarnessMenu::ModelList);
                                this.harness_picker_search
                                    .update(cx, |editor, cx| editor.clear(cx));
                                window.focus(&this.harness_picker_search.read(cx).focus_handle);
                                cx.notify();
                            })),
                    )
                    .child(
                        menu_row(
                            "harness-model-providers",
                            "settings",
                            "Provider settings",
                            false,
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.show_harness_page(HarnessPage::Providers, cx);
                        })),
                    )
            }
            HarnessMenu::ModelList => {
                let query = self
                    .harness_picker_search
                    .read(cx)
                    .text()
                    .trim()
                    .to_lowercase();
                let no_providers = self.harness_providers.is_empty();
                popup("harness-model-list", 270.0)
                    .child(detail("Configured models").px_2().pt_1())
                    .child(search_field(self.harness_picker_search.clone()))
                    .child(
                        div()
                            .id("harness-configured-models")
                            .flex()
                            .flex_col()
                            .gap_1()
                            .max_h(px(280.0))
                            .overflow_y_scroll()
                            .children(
                                self.harness_providers
                                    .iter()
                                    .filter(|p| p.enabled != Some(false))
                                    .filter_map(|provider| {
                                        let models: Vec<_> = provider
                                            .models
                                            .iter()
                                            .filter(|model| {
                                                model.to_lowercase().contains(&query)
                                                    || provider
                                                        .display_name
                                                        .to_lowercase()
                                                        .contains(&query)
                                            })
                                            .collect();
                                        (!models.is_empty()).then(|| {
                                            div()
                                                .flex()
                                                .flex_col()
                                                .child(
                                                    detail(provider.display_name.clone())
                                                        .px_2()
                                                        .py_1()
                                                        .truncate(),
                                                )
                                                .children(models.into_iter().map(|model| {
                                                    let choice =
                                                        (provider.id.clone(), model.clone());
                                                    let selected =
                                                        self.harness_selected_agent.is_none()
                                                            && self.harness_model_choice()
                                                                == Some((
                                                                    choice.0.as_str(),
                                                                    choice.1.as_str(),
                                                                ));
                                                    menu_row(
                                                        SharedString::from(format!(
                                                            "harness-model-{}-{model}",
                                                            provider.id
                                                        )),
                                                        "cube",
                                                        model.clone(),
                                                        selected,
                                                    )
                                                    .when(selected, |row| {
                                                        row.child(
                                                            control_icon("check").size(px(12.0)),
                                                        )
                                                    })
                                                    .on_click(cx.listener(
                                                        move |this, _, window, cx| {
                                                            this.harness_selected_agent = None;
                                                            this.harness_model =
                                                                Some(choice.clone());
                                                            this.harness_menu = None;
                                                            this.harness_notice.clear();
                                                            this.persist_ui_prefs();
                                                            window.focus(
                                                                &this
                                                                    .harness_editor
                                                                    .read(cx)
                                                                    .focus_handle,
                                                            );
                                                            cx.notify();
                                                        },
                                                    ))
                                                }))
                                        })
                                    }),
                            ),
                    )
                    .child(
                        menu_row(
                            "harness-model-setup",
                            if no_providers { "plus" } else { "settings" },
                            if no_providers {
                                "Add provider"
                            } else {
                                "Provider settings"
                            },
                            false,
                        )
                        .on_click(cx.listener(
                            move |this, _, window, cx| {
                                if no_providers {
                                    this.open_harness_setup(HarnessPage::Providers, window, cx);
                                } else {
                                    this.show_harness_page(HarnessPage::Providers, cx);
                                }
                            },
                        )),
                    )
            }
            HarnessMenu::Mode => {
                let path = workspace_key(self.harness_draft_workspace());
                popup("harness-mode-menu", 250.0)
                    .child(
                        menu_row(
                            "harness-standard-mode",
                            "layers",
                            "Standard mode",
                            self.harness_selected_agent.is_none(),
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.harness_selected_agent = None;
                            this.harness_menu = None;
                            cx.notify();
                        })),
                    )
                    .child(
                        div()
                            .id("harness-workspace-agent-choices")
                            .flex()
                            .flex_col()
                            .max_h(px(180.0))
                            .overflow_y_scroll()
                            .children(
                                self.harness_agents
                                    .iter()
                                    .filter(|choice| {
                                        !solo_profile(choice)
                                            && self.harness_agent_available(choice)
                                            && workspace_key(&choice.workspace_path) == path
                                    })
                                    .map(|choice| {
                                        let id = choice.id.clone();
                                        menu_row(
                                            SharedString::from(format!("harness-mode-{id}")),
                                            "layers",
                                            choice.display_name.clone(),
                                            self.harness_selected_agent.as_ref() == Some(&id),
                                        )
                                        .on_click(
                                            cx.listener(move |this, _, window, cx| {
                                                this.harness_selected_agent = Some(id.clone());
                                                this.harness_menu = None;
                                                window.focus(
                                                    &this.harness_editor.read(cx).focus_handle,
                                                );
                                                cx.notify();
                                            }),
                                        )
                                    }),
                            ),
                    )
                    .child(
                        menu_row(
                            "harness-profile-settings",
                            "settings",
                            "Agent profiles",
                            false,
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.show_harness_page(HarnessPage::Agents, cx);
                        })),
                    )
            }
            HarnessMenu::Permissions => popup("harness-permissions", 224.0)
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .px_2()
                        .py_1()
                        .child(control_icon("shield"))
                        .child(label("Workspace write"))
                        .child(control_icon("check").size(px(12.0))),
                )
                .child(
                    detail("Tool access is scoped to this workspace.")
                        .px_2()
                        .pb_1(),
                ),

            HarnessMenu::Commands => popup("harness-command-menu", 228.0)
                .child(
                    menu_row("harness-command-providers", "cube", "Providers", false).on_click(
                        cx.listener(|this, _, _, cx| {
                            this.harness_menu = None;
                            this.harness_setup = None;
                            this.harness_page = HarnessPage::Providers;
                            cx.notify();
                        }),
                    ),
                )
                .child(
                    menu_row("harness-command-agents", "layers", "Agents", false).on_click(
                        cx.listener(|this, _, _, cx| {
                            this.harness_menu = None;
                            this.harness_setup = None;
                            this.harness_page = HarnessPage::Agents;
                            cx.notify();
                        }),
                    ),
                )
                .when(!session.is_empty(), |menu| {
                    menu.child(self.harness_copy_transcript(session, cx))
                }),
            HarnessMenu::Session => {
                let first = session.first()?;
                let id = first.session_id.clone();
                let path = agent.map(|a| a.workspace_path.clone());
                popup("harness-session-menu", 240.0)
                    .child(self.harness_copy_transcript(session, cx))
                    .when(!id.is_empty(), |menu| {
                        menu.child(
                            menu_row("harness-session-copy-id", "copy", "Copy session ID", false)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.harness_menu = None;
                                    cx.write_to_clipboard(ClipboardItem::new_string(id.clone()));
                                    this.set_toast("Copied session ID");
                                    cx.notify();
                                })),
                        )
                    })
                    .when_some(path, |menu, path| {
                        menu.child(
                            menu_row(
                                "harness-session-copy-path",
                                "folder",
                                "Copy workspace path",
                                false,
                            )
                            .on_click(cx.listener(
                                move |this, _, _, cx| {
                                    this.harness_menu = None;
                                    cx.write_to_clipboard(ClipboardItem::new_string(path.clone()));
                                    this.set_toast("Copied workspace path");
                                    cx.notify();
                                },
                            )),
                        )
                    })
            }
        };
        let anchor = match (opens_above, right_aligned) {
            (true, true) => Corner::BottomRight,
            (true, false) => Corner::BottomLeft,
            (false, true) => Corner::TopRight,
            (false, false) => Corner::TopLeft,
        };
        let trigger = if kind == HarnessMenu::ModelList {
            HarnessMenu::Model
        } else {
            kind
        };
        let bounds = self.harness_menu_bounds[trigger as usize];
        let position = if bounds.size.width > px(0.0) {
            point(
                if right_aligned {
                    bounds.right()
                } else {
                    bounds.left()
                },
                if opens_above {
                    bounds.top() - px(4.0)
                } else {
                    bounds.bottom() + px(4.0)
                },
            )
        } else {
            self.overlay_anchor
        };
        Some(
            deferred(
                anchored()
                    .position(position)
                    .anchor(anchor)
                    .snap_to_window_with_margin(px(8.0))
                    .child(body),
            )
            .with_priority(18)
            .into_any_element(),
        )
    }

    fn harness_copy_transcript(
        &self,
        session: &[&HarnessRun],
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let id = session
            .first()
            .map(|run| session_key(run).to_owned())
            .unwrap_or_default();
        menu_row(
            "harness-copy-transcript",
            "copy",
            "Copy conversation as Markdown",
            false,
        )
        .on_click(cx.listener(move |this, _, _, cx| {
            let mut runs = this
                .harness_runs
                .iter()
                .filter(|run| run.room_id.is_empty() && session_key(run) == id)
                .collect::<Vec<_>>();
            runs.sort_by_key(|run| run.created_at_ms);
            let Some(first) = runs.first() else { return };
            let mut markdown = format!("# {}\n\n", session_title(first));
            for run in runs {
                markdown.push_str(&format!(
                    "## Operator\n\n{}\n\n## {}\n\n",
                    run.prompt_text,
                    run_status(run)
                ));
                if !run.result_text.is_empty() {
                    markdown.push_str(&run.result_text);
                    markdown.push_str("\n\n");
                }
                if !run.error_message.is_empty() {
                    markdown.push_str(&run.error_message);
                    markdown.push_str("\n\n");
                }
            }
            this.harness_menu = None;
            cx.write_to_clipboard(ClipboardItem::new_string(markdown));
            this.set_toast("Copied conversation");
            cx.notify();
        }))
    }

    fn harness_run_view(
        &self,
        run: &HarnessRun,
        prompt_max_width: f32,
        cx: &mut Context<Self>,
    ) -> Div {
        let run_status = run_status(run);
        let id = run.id.clone();
        let copy_text = run.result_text.clone();
        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(
                div().w_full().flex().flex_col().items_end().child(
                    div()
                        .min_w(px(48.0))
                        .max_w(px(prompt_max_width))
                        .flex_shrink_0()
                        .p_3()
                        .rounded_lg()
                        .bg(rgb(ACCENT_SOFT_BG()))
                        .border_1()
                        .border_color(rgb(ACCENT_SOFT_BORDER()))
                        .text_sm()
                        .child(run.prompt_text.clone()),
                ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap_2()
                            .child(detail(run_status).font_weight(FontWeight::SEMIBOLD))
                            .child(detail(crate::time::format_local_ms(run.created_at_ms))),
                    )
                    .when(!run.result_text.is_empty(), |reply| {
                        reply
                            .child(
                                div()
                                    .text_sm()
                                    .line_height(px(22.0))
                                    .child(run.result_text.clone()),
                            )
                            .child(
                                div().flex().child(
                                    button(
                                        SharedString::from(format!("harness-copy-reply-{id}")),
                                        "Copy reply",
                                        false,
                                        true,
                                    )
                                    .on_click(cx.listener(
                                        move |this, _, _, cx| {
                                            cx.write_to_clipboard(ClipboardItem::new_string(
                                                copy_text.clone(),
                                            ));
                                            this.set_toast("Copied reply");
                                        },
                                    )),
                                ),
                            )
                    })
                    .when(!run.error_message.is_empty(), |reply| {
                        reply
                            .child(detail(run.error_message.clone()).text_color(rgb(INK_PRIMARY())))
                    }),
            )
    }

    fn harness_inspector(
        &self,
        agent: Option<&HarnessAgent>,
        run: &HarnessRun,
        cx: &mut Context<Self>,
    ) -> Div {
        let session = run.session_id.clone();
        panel()
            .gap_3()
            .child(label("Session details"))
            .when_some(agent, |body, agent| {
                body.child(detail("Workspace"))
                    .child(label(agent.workspace_path.clone()))
                    .child(detail("Agent and model"))
                    .child(label(format!(
                        "{} · {}",
                        agent.display_name, agent.model_id
                    )))
            })
            .child(detail("Run status"))
            .child(label(run_status(run)))
            .child(detail("Started"))
            .child(label(crate::time::format_local_ms(run.created_at_ms)))
            .when(!run.error_message.is_empty(), |body| {
                body.child(detail("Error"))
                    .child(label(run.error_message.clone()))
            })
            .when(self.harness_activity, |body| {
                body.child(detail("Prompt"))
                    .child(div().text_sm().child(run.prompt_text.clone()))
                    .when(!run.result_text.is_empty(), |body| {
                        body.child(detail("Result"))
                            .child(div().text_sm().child(run.result_text.clone()))
                    })
            })
            .when(!session.is_empty(), |body| {
                body.child(div().flex().child(
                    button("harness-copy-session-id", "Copy session ID", false, true).on_click(
                        cx.listener(move |this, _, _, cx| {
                            cx.write_to_clipboard(ClipboardItem::new_string(session.clone()));
                            this.set_toast("Copied session ID");
                        }),
                    ),
                ))
            })
    }

    fn harness_activity_view(
        &self,
        runs: &[&HarnessRun],
        overview: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        let query = self
            .harness_activity_search
            .read(cx)
            .text()
            .trim()
            .to_lowercase();
        let rows = runs
            .iter()
            .copied()
            .enumerate()
            .filter(|(_, run)| {
                query.is_empty()
                    || [
                        &run.prompt_text,
                        &run.result_text,
                        &run.error_message,
                        &run.state,
                    ]
                    .iter()
                    .any(|value| value.to_lowercase().contains(&query))
            })
            .collect::<Vec<_>>();
        let duration = |run: &HarnessRun| {
            run.updated_at_ms
                .saturating_sub(run.created_at_ms)
                .clamp(1, i64::MAX) as f32
        };
        let total_weight = rows
            .iter()
            .map(|(_, run)| duration(run))
            .sum::<f32>()
            .max(1.0);
        let selection_active = |run: &HarnessRun| {
            self.harness_selected_run.as_ref() == Some(&run.id) && self.harness_details
        };
        div()
            .flex()
            .flex_col()
            .child(
                div()
                    .flex()
                    .items_center()
                    .flex_wrap()
                    .justify_between()
                    .gap_2()
                    .px_3()
                    .py_2()
                    .border_b_1()
                    .border_color(rgba(PANEL_HAIRLINE()))
                    .child(
                        div().flex().gap_1().items_center().children(
                            [
                                ("harness-duration", "Duration", false),
                                ("harness-turns", "Turns", true),
                            ]
                            .map(|(id, title, by_turn)| {
                                menu_row(
                                    id,
                                    if by_turn { "layers" } else { "clock" },
                                    title,
                                    self.harness_activity_by_turn == by_turn,
                                )
                                .on_click(cx.listener(
                                    move |this, _, _, cx| {
                                        this.harness_activity_by_turn = by_turn;
                                        cx.notify();
                                    },
                                ))
                            }),
                        ),
                    )
                    .child(search_field(self.harness_activity_search.clone()).w(px(190.0))),
            )
            .when(!rows.is_empty(), |body| {
                body.child(
                    div()
                        .flex()
                        .items_center()
                        .gap_3()
                        .px_3()
                        .py_2()
                        .bg(rgb(harness_rail()))
                        .border_b_1()
                        .border_color(rgba(PANEL_HAIRLINE()))
                        .child(
                            detail(if overview { "Runs" } else { "Session activity" })
                                .w(px(88.0))
                                .flex_shrink_0(),
                        )
                        .child(
                            div()
                                .flex_1()
                                .flex()
                                .min_w(px(0.0))
                                .items_center()
                                .gap(px(2.0))
                                .children(rows.iter().map(|(_, run)| {
                                    let id = run.id.clone();
                                    let session = session_key(run).to_owned();
                                    div()
                                        .id(SharedString::from(format!("harness-timing-{id}")))
                                        .min_w(px(2.0))
                                        .h(px(12.0))
                                        .rounded_sm()
                                        .w(relative(if self.harness_activity_by_turn {
                                            1.0 / rows.len() as f32
                                        } else {
                                            duration(run) / total_weight
                                        }))
                                        .bg(rgb(if selection_active(run) {
                                            ACCENT_PRIMARY()
                                        } else if run.state == "FAILED" {
                                            INK_TOAST(true)
                                        } else {
                                            ACCENT_SOFT_BORDER()
                                        }))
                                        .tooltip(
                                            crate::components::composer_editor::simple_tooltip(
                                                format!(
                                                    "{} · {}",
                                                    session_title(run),
                                                    run_status(run)
                                                ),
                                            ),
                                        )
                                        .cursor_pointer()
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.inspect_harness_run(&session, &id, overview, cx);
                                        }))
                                })),
                        ),
                )
            })
            .when(rows.is_empty(), |body| {
                body.child(
                    detail(if query.is_empty() {
                        "No runs yet"
                    } else {
                        "No matching runs"
                    })
                    .p_4(),
                )
            })
            .children(rows.into_iter().map(|(index, run)| {
                let id = run.id.clone();
                let session = session_key(run).to_owned();
                div()
                    .id(SharedString::from(format!("harness-activity-{id}")))
                    .focusable()
                    .tab_stop(true)
                    .cursor_pointer()
                    .flex()
                    .items_center()
                    .gap_3()
                    .px_3()
                    .py_2()
                    .text_sm()
                    .border_b_1()
                    .border_color(rgba(PANEL_HAIRLINE()))
                    .when(selection_active(run), |row| row.bg(rgb(BG_ACTIVE_ROW())))
                    .hover(|row| row.bg(rgb(BG_ROW_HOVER())))
                    .focus(|row| row.bg(rgb(BG_HOVER())))
                    .child(
                        detail(if overview {
                            crate::time::format_local_ms(run.created_at_ms)
                        } else {
                            format!("Turn {}", index + 1)
                        })
                        .w(px(if overview { 135.0 } else { 53.0 }))
                        .flex_shrink_0()
                        .truncate(),
                    )
                    .child(
                        detail(status(&run.state).to_owned())
                            .px_2()
                            .py_1()
                            .rounded_md()
                            .bg(rgb(if run.state == "FAILED" {
                                BG_TOAST(true)
                            } else {
                                harness_surface()
                            }))
                            .text_color(rgb(if run.state == "FAILED" {
                                INK_TOAST(true)
                            } else {
                                INK_SECONDARY()
                            }))
                            .flex_shrink_0(),
                    )
                    .child(
                        div()
                            .min_w(px(0.0))
                            .flex_1()
                            .truncate()
                            .child(session_title(run)),
                    )
                    .when(!overview, |row| {
                        row.child(detail(run_status(run)).flex_shrink_0())
                    })
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.inspect_harness_run(&session, &id, overview, cx);
                    }))
            }))
    }

    fn inspect_harness_run(
        &mut self,
        session: &str,
        id: &str,
        overview: bool,
        cx: &mut Context<Self>,
    ) {
        if overview {
            if self.harness_busy {
                return;
            }
            self.open_harness_session(Some(session.to_owned()), cx);
        }
        self.harness_activity = true;
        self.harness_details = true;
        self.harness_selected_run = Some(id.to_owned());
        cx.notify();
    }

    fn harness_session_header(
        &self,
        first: &HarnessRun,
        agent: Option<&HarnessAgent>,
        cx: &mut Context<Self>,
    ) -> Div {
        div()
            .flex()
            .flex_col()
            .flex_shrink_0()
            .border_b_1()
            .border_color(rgba(PANEL_HAIRLINE()))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .px_4()
                    .pr(px(52.0))
                    .pt_2()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_3()
                            .min_w(px(0.0))
                            .flex_1()
                            .child(label(session_title(first)).truncate())
                            .when_some(agent, |row, agent| {
                                row.child(detail(agent.display_name.clone()).truncate())
                            }),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_1()
                            .child(
                                menu_row(
                                    "harness-details",
                                    "panel_right",
                                    "",
                                    self.harness_details,
                                )
                                .size(px(30.0))
                                .tooltip(crate::components::composer_editor::simple_tooltip(
                                    "Session details",
                                ))
                                .on_click(cx.listener(
                                    |this, _, _, cx| {
                                        this.harness_details = !this.harness_details;
                                        cx.notify();
                                    },
                                )),
                            )
                            .child(
                                menu_row(
                                    "harness-session-actions",
                                    "more",
                                    "",
                                    self.harness_menu == Some(HarnessMenu::Session),
                                )
                                .size(px(30.0))
                                .tooltip(crate::components::composer_editor::simple_tooltip(
                                    "Session actions",
                                ))
                                .child(menu_bounds(HarnessMenu::Session, cx))
                                .on_click(cx.listener(
                                    |this, ev: &ClickEvent, _, cx| {
                                        this.toggle_harness_menu(
                                            HarnessMenu::Session,
                                            ev.position(),
                                            cx,
                                        );
                                    },
                                )),
                            ),
                    ),
            )
            .child(
                div().flex().items_center().gap_4().px_4().children(
                    [
                        ("compact-conversation", "Conversation", false),
                        ("compact-trajectory", "Activity", true),
                    ]
                    .map(|(id, title, activity)| {
                        let active = self.harness_activity == activity;
                        div()
                            .id(id)
                            .focusable()
                            .tab_stop(true)
                            .cursor_pointer()
                            .px_1()
                            .py_2()
                            .text_sm()
                            .border_b_2()
                            .border_color(if active {
                                rgb(ACCENT_PRIMARY()).into()
                            } else {
                                transparent_black()
                            })
                            .text_color(rgb(if active {
                                ACCENT_INK()
                            } else {
                                INK_SECONDARY()
                            }))
                            .hover(|tab| tab.text_color(rgb(INK_PRIMARY())))
                            .child(title)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if this.harness_activity != activity {
                                    this.harness_activity = activity;
                                    if !activity {
                                        this.harness_transcript_scroll.scroll_to_bottom();
                                    }
                                    cx.notify();
                                }
                            }))
                    }),
                ),
            )
    }

    fn harness_tools_panel(
        &self,
        width: f32,
        overlay: bool,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let card = |id, icon, title, description| {
            menu_row(id, icon, "", false)
                .w_full()
                .justify_start()
                .gap_3()
                .px_4()
                .py_3()
                .min_h(px(56.0))
                .rounded_xl()
                .bg(rgb(harness_surface()))
                .border_1()
                .border_color(rgba(PANEL_HAIRLINE()))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .min_w(px(0.0))
                        .gap_1()
                        .child(label(title))
                        .child(detail(description)),
                )
        };
        div()
            .id("harness-tools-panel")
            .flex()
            .flex_col()
            .flex_shrink_0()
            .min_h(px(0.0))
            .w(px(width))
            .bg(rgb(harness_rail()))
            .border_l_1()
            .border_color(rgba(PANEL_HAIRLINE()))
            .when(overlay, |panel| {
                panel.absolute().top_0().bottom_0().right_0().occlude()
            })
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .px_3()
                    .py_2()
                    .border_b_1()
                    .border_color(rgba(PANEL_HAIRLINE()))
                    .child(
                        control_icon("compass")
                            .size(px(15.0))
                            .text_color(rgb(ACCENT_INK())),
                    )
                    .child(label("Start"))
                    .child(div().flex_1())
                    .child(
                        menu_row("harness-close-tools", "panel_right", "", true)
                            .size(px(30.0))
                            .tooltip(crate::components::composer_editor::simple_tooltip(
                                "Close tools sidebar",
                            ))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.harness_tools_open = false;
                                cx.notify();
                            })),
                    ),
            )
            .child(
                div()
                    .id("harness-tools-items")
                    .flex_1()
                    .min_h(px(0.0))
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .items_center()
                    .px_4()
                    .child(div().flex_1().min_h(px(20.0)))
                    .child(
                        div()
                            .w_full()
                            .max_w(px(380.0))
                            .flex()
                            .flex_col()
                            .flex_shrink_0()
                            .gap_2()
                            .child(
                                card(
                                    "harness-workspace-files",
                                    "folder",
                                    "Workspace files",
                                    "Open the workspace in File Explorer",
                                )
                                .on_click(cx.listener(
                                    |this, _, _, cx| this.open_harness_workspace_files(cx),
                                )),
                            )
                            .child(
                                card(
                                    "harness-new-terminal",
                                    "code",
                                    "New terminal",
                                    "Open a shell in this workspace",
                                )
                                .on_click(cx.listener(
                                    |this, _, _, cx| {
                                        this.open_harness_terminal();
                                        cx.notify();
                                    },
                                )),
                            )
                            .child(
                                card(
                                    "harness-browser",
                                    "compass",
                                    "Browser",
                                    "Open a web address in your browser",
                                )
                                .on_click(cx.listener(
                                    |this, _, window, cx| this.open_harness_browser(window, cx),
                                )),
                            )
                            .when_some(self.harness_browser_editor.clone(), |tools, input| {
                                tools.child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap_2()
                                        .child(
                                            div()
                                                .flex_1()
                                                .min_w(px(0.0))
                                                .child(search_field(input.clone())),
                                        )
                                        .child(
                                            menu_row(
                                                "harness-browser-open",
                                                "arrow_up_right",
                                                "Open",
                                                false,
                                            )
                                            .on_click(
                                                cx.listener(move |this, _, _, cx| {
                                                    let address = input.read(cx).text();
                                                    if let Some(url) =
                                                        reqwest::Url::parse(address.trim())
                                                            .ok()
                                                            .filter(|url| {
                                                                matches!(
                                                                    url.scheme(),
                                                                    "http" | "https"
                                                                ) && url.host_str().is_some()
                                                            })
                                                    {
                                                        cx.open_url(url.as_str());
                                                    } else {
                                                        this.set_toast(
                                                            "Enter an HTTP or HTTPS web address",
                                                        );
                                                        cx.notify();
                                                    }
                                                }),
                                            ),
                                        ),
                                )
                            })
                            .child(
                                card(
                                    "harness-more-tools",
                                    "more",
                                    "More tools",
                                    "Providers, agent profiles, and run history",
                                )
                                .on_click(cx.listener(
                                    |this, _, _, cx| {
                                        this.harness_more_tools = !this.harness_more_tools;
                                        cx.notify();
                                    },
                                )),
                            )
                            .when(self.harness_more_tools, |tools| {
                                tools.children(
                                    [
                                        (
                                            "harness-tool-providers",
                                            "cube",
                                            "Providers",
                                            HarnessPage::Providers,
                                        ),
                                        (
                                            "harness-tool-agents",
                                            "layers",
                                            "Agents",
                                            HarnessPage::Agents,
                                        ),
                                        (
                                            "harness-tool-runs",
                                            "clock",
                                            "Run history",
                                            HarnessPage::Runs,
                                        ),
                                    ]
                                    .map(
                                        |(id, icon, name, page)| {
                                            menu_row(id, icon, name, false).on_click(cx.listener(
                                                move |this, _, _, cx| {
                                                    if !this.harness_busy {
                                                        this.harness_tools_open = false;
                                                        this.show_harness_page(page, cx);
                                                    }
                                                },
                                            ))
                                        },
                                    ),
                                )
                            }),
                    )
                    .child(div().flex_1().min_h(px(20.0))),
            )
    }

    pub fn render_harness_workspace(
        &mut self,
        viewport_width: f32,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        if self.is_connected && !self.harness_loaded && !self.harness_loading {
            self.refresh_harness(cx);
        }
        let compact = viewport_width < HARNESS_COMPACT_WIDTH;
        let rail_width = if compact || self.harness_rail_collapsed {
            0.0
        } else {
            HARNESS_RAIL_WIDTH
        };
        let tools_width = ((viewport_width - rail_width) * 0.40)
            .clamp(290.0, 490.0)
            .min((viewport_width - 16.0).max(0.0));
        let tools_overlay = viewport_width - rail_width - tools_width < 440.0;
        let main_width = viewport_width
            - rail_width
            - if self.harness_tools_open && !tools_overlay {
                tools_width
            } else {
                0.0
            };
        let draft_width = (main_width * 0.72).clamp(713.0, 850.0);
        let dock_details = main_width >= 940.0;
        let inspector_width = if dock_details && self.harness_details {
            320.0
        } else {
            0.0
        };
        let prompt_max_width = ((main_width - inspector_width - 32.0) * 0.82).clamp(140.0, 620.0);
        let mut runs: Vec<_> = self
            .harness_runs
            .iter()
            .filter(|run| run.room_id.is_empty())
            .collect();
        runs.sort_by_key(|run| run.created_at_ms);
        let session: Vec<_> = runs
            .iter()
            .copied()
            .filter(|run| self.harness_selected_session.as_deref() == Some(session_key(run)))
            .collect();
        let first = session.first().copied();
        let latest = session.last().copied();
        let saved_agent = first
            .map(|run| &run.agent_id)
            .or(self.harness_selected_agent.as_ref());
        let draft = first.is_none().then(|| self.harness_launch()).flatten();
        let agent = self.harness_agents.iter().find(|agent| {
            Some(&agent.id) == saved_agent
                || (saved_agent.is_none()
                    && solo_profile(agent)
                    && draft.as_ref().is_some_and(|launch| {
                        launch.provider_id == agent.provider_id
                            && launch.model_id == agent.model_id
                            && workspace_key(&agent.workspace_path)
                                == workspace_key(self.harness_draft_workspace())
                    }))
        });
        let agent_id = agent.map(|profile| &profile.id);
        let active = runs
            .iter()
            .rev()
            .copied()
            .find(|run| Some(&run.agent_id) == agent_id && running(&run.state));
        let inspected = session
            .iter()
            .copied()
            .find(|run| {
                self.harness_activity && self.harness_selected_run.as_ref() == Some(&run.id)
            })
            .or(latest);
        let inspector = inspected
            .filter(|_| self.harness_details)
            .map(|run| self.harness_inspector(agent, run, cx));
        let (docked, inline) = if dock_details {
            (inspector, None)
        } else {
            (None, inspector)
        };
        let navigation = (!self.harness_rail_collapsed || compact)
            .then(|| self.harness_navigation(compact, &runs, cx));

        let main = match (self.harness_page, first) {
            (HarnessPage::Sessions, Some(first)) => {
                let composer = self.harness_composer(agent, Some(first), active, cx);
                let feed = if self.harness_activity {
                    self.harness_activity_view(&session, false, cx)
                } else {
                    div()
                        .w_full()
                        .max_w(px(880.0))
                        .px_4()
                        .py_4()
                        .flex()
                        .flex_col()
                        .gap(px(28.0))
                        .children(
                            session
                                .iter()
                                .map(|run| self.harness_run_view(run, prompt_max_width, cx)),
                        )
                };
                div()
                    .flex()
                    .flex_col()
                    .min_h(px(0.0))
                    .flex_1()
                    .child(self.harness_session_header(first, agent, cx))
                    .child(
                        div()
                            .flex()
                            .min_h(px(0.0))
                            .min_w(px(0.0))
                            .flex_1()
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .min_w(px(0.0))
                                    .flex_1()
                                    .child(
                                        div()
                                            .id(if self.harness_activity {
                                                "harness-activity-feed"
                                            } else {
                                                "harness-transcript"
                                            })
                                            .when(!self.harness_activity, |body| {
                                                body.track_scroll(&self.harness_transcript_scroll)
                                            })
                                            .flex()
                                            .flex_col()
                                            .flex_1()
                                            .min_h(px(0.0))
                                            .overflow_y_scroll()
                                            .when(!self.harness_activity, |body| {
                                                body.items_center()
                                            })
                                            .when_some(inline, |body, inspector| {
                                                body.child(inspector.w_full())
                                            })
                                            .child(feed.w_full()),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .flex_col()
                                            .items_center()
                                            .flex_shrink_0()
                                            .px_4()
                                            .pb_2()
                                            .pt_2()
                                            .gap_1()
                                            .child(composer.w_full().max_w(px(880.0)))
                                            .child(detail(format!(
                                                "{} {}",
                                                session.len(),
                                                if session.len() == 1 { "turn" } else { "turns" }
                                            ))),
                                    ),
                            )
                            .when_some(docked, |body, inspector| {
                                body.child(
                                    div()
                                        .id("harness-inspector")
                                        .w(px(320.0))
                                        .flex_shrink_0()
                                        .overflow_y_scroll()
                                        .border_l_1()
                                        .border_color(rgba(PANEL_HAIRLINE()))
                                        .bg(rgb(harness_rail()))
                                        .child(inspector),
                                )
                            }),
                    )
            }
            (HarnessPage::Sessions, None) => div().flex().flex_col().min_h(px(0.0)).flex_1().child(
                div()
                    .id("harness-new-session-canvas")
                    .flex_1()
                    .min_h(px(0.0))
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .items_center()
                    .px_5()
                    .child(div().flex_1().min_h(px(32.0)))
                    .child(
                        div()
                            .w_full()
                            .max_w(px(draft_width))
                            .flex()
                            .flex_col()
                            .gap_4()
                            .flex_shrink_0()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .gap_2()
                                    .mb_1()
                                    .child(
                                        control_icon("layers")
                                            .size(px(24.0))
                                            .text_color(rgb(ACCENT_INK())),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(26.0))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .child("Suwon-si Harness"),
                                    ),
                            )
                            .child(self.harness_composer(agent, None, active, cx)),
                    )
                    .child(div().flex_1().min_h(px(20.0))),
            ),
            (HarnessPage::Runs, _) => div()
                .flex()
                .flex_col()
                .min_h(px(0.0))
                .flex_1()
                .child(
                    div()
                        .text_size(px(20.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .px_4()
                        .py_3()
                        .child("Run history"),
                )
                .child(
                    div()
                        .id("harness-all-runs")
                        .flex_1()
                        .min_h(px(0.0))
                        .overflow_y_scroll()
                        .child(self.harness_activity_view(&runs, true, cx)),
                ),
            _ => div()
                .flex()
                .flex_col()
                .min_h(px(0.0))
                .flex_1()
                .child(self.harness_configuration(cx)),
        };

        let notice = if self.is_connected {
            self.harness_notice.as_str()
        } else {
            "Connecting to Harness…"
        };
        let popup = self.harness_popup(agent, &session, cx);
        let tools = self
            .harness_tools_open
            .then(|| self.harness_tools_panel(tools_width, tools_overlay, cx));
        div()
            .id("harness-workspace-canvas")
            .relative()
            .size_full()
            .flex()
            .when(compact, |shell| shell.flex_col())
            .bg(rgb(harness_canvas()))
            .when_some(navigation, |shell, nav| shell.child(nav))
            .child(
                div()
                    .flex()
                    .relative()
                    .flex_1()
                    .min_w(px(0.0))
                    .min_h(px(0.0))
                    .child(
                        div()
                            .relative()
                            .min_w(px(0.0))
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_h(px(0.0))
                            .child(main)
                            .when(!notice.is_empty(), |body| {
                                body.child(
                                    detail(notice.to_owned())
                                        .border_t_1()
                                        .border_color(rgba(PANEL_HAIRLINE()))
                                        .px_4()
                                        .py_2(),
                                )
                            })
                            .when(!self.harness_tools_open, |body| {
                                body.child(
                                    menu_row("harness-open-tools", "panel_right", "", false)
                                        .absolute()
                                        .top_2()
                                        .right_3()
                                        .size(px(30.0))
                                        .tooltip(
                                            crate::components::composer_editor::simple_tooltip(
                                                "Open tools sidebar (Ctrl+Alt+B)",
                                            ),
                                        )
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.harness_tools_open = true;
                                            cx.notify();
                                        })),
                                )
                            }),
                    )
                    .when_some(tools, |body, panel| body.child(panel)),
            )
            .when_some(popup, |shell, popup| {
                shell
                    .child(
                        deferred(div().absolute().inset_0().occlude().on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _, _, cx| {
                                this.harness_menu = None;
                                cx.notify();
                            }),
                        ))
                        .with_priority(17),
                    )
                    .child(popup)
            })
    }
}
