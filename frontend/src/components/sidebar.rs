use gpui::{prelude::*, *};
use crate::components::composer::{bounds_drifted, bounds_tracker};
use crate::components::composer_editor::simple_tooltip;
use crate::state::GlobalChatApp;
use crate::theme::*;
use crate::types::*;

/// Live runtime state derived from loaded messages and roster connectivity.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AgentLiveState {
    Thinking,
    Responding,
    Online,
    Offline,
}

impl AgentLiveState {
    pub fn label(&self) -> &'static str {
        match self {
            Self::Thinking => "Thinking",
            Self::Responding => "Responding",
            Self::Online => "Online",
            Self::Offline => "Offline",
        }
    }

    pub fn dot_color(&self) -> u32 {
        match self {
            Self::Thinking | Self::Responding => ACCENT_INK(),
            Self::Online => STATUS_READY_DOT,
            Self::Offline => BORDER_DEFAULT(),
        }
    }
}

pub fn agent_live_state(p: &UiParticipant, messages: &[UiMessage]) -> AgentLiveState {
    for msg in messages.iter().rev() {
        let matches_sender = msg.sender.eq_ignore_ascii_case(&p.display_name)
            || msg
                .retry_meta
                .as_ref()
                .map(|rm| rm.target_participant_id == p.id)
                .unwrap_or(false);
        if !matches_sender {
            continue;
        }
        match msg.activity_state.as_deref() {
            Some("Generating" | "Streaming") => return AgentLiveState::Responding,
            Some(
                "Thinking"
                | "Searching"
                | "Processing"
                | "Queued"
                | "CheckingCapabilities"
                | "PreparingAttachment"
                | "Uploading"
                | "AttachmentAccepted",
            ) => return AgentLiveState::Thinking,
            _ => break,
        }
    }
    if p.is_online {
        AgentLiveState::Online
    } else {
        AgentLiveState::Offline
    }
}

/// Extracts a single uppercase initial monogram for a DM contact name.
pub fn dm_avatar_letter(dm_name: &str) -> String {
    dm_name
        .trim()
        .chars()
        .next()
        .map(|c| c.to_uppercase().to_string())
        .unwrap_or_else(|| "?".into())
}

/// Filters spaces by `SpaceFilter` and places pinned spaces first while preserving order.
pub fn filter_and_order_spaces<'a>(
    rooms: &'a [(String, Option<usize>)],
    metadata: &std::collections::HashMap<String, RoomMetadata>,
    filter: SpaceFilter,
) -> Vec<(usize, &'a String, Option<usize>)> {
    let mut pinned = Vec::new();
    let mut regular = Vec::new();
    for (idx, (name, unread)) in rooms.iter().enumerate() {
        let is_pinned = metadata.get(name).map(|m| m.is_pinned).unwrap_or(false);
        let unread_n = unread.unwrap_or(0);
        let matches = match filter {
            SpaceFilter::All => true,
            SpaceFilter::Pinned => is_pinned,
            SpaceFilter::Unread => unread_n > 0,
        };
        if !matches {
            continue;
        }
        if is_pinned {
            pinned.push((idx, name, *unread));
        } else {
            regular.push((idx, name, *unread));
        }
    }
    pinned.extend(regular);
    pinned
}

/// Filters spaces by `SpaceFilter`, optional `selected_chat_list`, and `archived_rooms`.
pub fn filter_and_order_spaces_for_list<'a>(
    rooms: &'a [(String, Option<usize>)],
    metadata: &std::collections::HashMap<String, RoomMetadata>,
    filter: SpaceFilter,
    selected_list: Option<&str>,
    room_list_tags: &std::collections::HashMap<String, Vec<String>>,
    archived_rooms: &std::collections::HashSet<String>,
) -> Vec<(usize, &'a String, Option<usize>)> {
    let mut pinned = Vec::new();
    let mut regular = Vec::new();
    for (idx, (name, unread)) in rooms.iter().enumerate() {
        let is_archived = archived_rooms.contains(name);
        let is_pinned = metadata.get(name).map(|m| m.is_pinned).unwrap_or(false);
        let unread_n = unread.unwrap_or(0);
        let tags = room_list_tags.get(name);
        let list_ok = match selected_list {
            None => !is_archived,
            Some("archived") => is_archived,
            Some("favorites") => !is_archived && (is_pinned || tags.map(|t| t.iter().any(|id| id == "favorites")).unwrap_or(false)),
            Some(list_id) => !is_archived && tags.map(|t| t.iter().any(|id| id == list_id)).unwrap_or(false),
        };
        if !list_ok {
            continue;
        }
        let filter_ok = match filter {
            SpaceFilter::All => true,
            SpaceFilter::Pinned => is_pinned,
            SpaceFilter::Unread => unread_n > 0,
        };
        if !filter_ok {
            continue;
        }
        if is_pinned {
            pinned.push((idx, name, *unread));
        } else {
            regular.push((idx, name, *unread));
        }
    }
    pinned.extend(regular);
    pinned
}

pub fn room_has_unsent_draft(
    room_key: &str,
    is_active: bool,
    active_text: &str,
    active_att_count: usize,
    room_drafts: &std::collections::HashMap<String, String>,
    att_drafts: &std::collections::HashMap<String, Vec<ComposerAttachment>>,
) -> bool {
    if is_active {
        return !active_text.trim().is_empty() || active_att_count > 0;
    }
    let has_text = room_drafts
        .get(room_key)
        .map(|t| !t.trim().is_empty())
        .unwrap_or(false);
    let has_att = att_drafts
        .get(room_key)
        .map(|a| !a.is_empty())
        .unwrap_or(false);
    has_text || has_att
}

impl GlobalChatApp {
    pub fn render_left_chrome_slot(&mut self, compact: bool, cx: &mut Context<Self>) -> impl IntoElement {
        self.render_left_chrome_slot_view(compact, self.left_sidebar_rail, false, cx)
    }

    pub fn render_left_chrome_slot_view(&mut self, compact: bool, use_rail: bool, is_drawer: bool, cx: &mut Context<Self>) -> impl IntoElement {
        let ws_name = self.current_workspace.clone();
        let is_harness = self.workspace_mode == WorkspaceMode::Harness;
        let header_height = if is_harness { crate::components::harness::HARNESS_CHROME_HEIGHT } else { HEADER_HEIGHT };
        if use_rail {
            return div()
                .flex()
                .flex_row()
                .w(px(LEFT_SIDEBAR_RAIL_WIDTH))
                .min_w(px(LEFT_SIDEBAR_RAIL_WIDTH))
                .flex_shrink_0()
                .h(px(HEADER_HEIGHT))
                .bg(rgba(SIDEBAR_LEFT_GLASS()))
                .border_r_1()
                .border_b_1()
                .border_color(rgba(SIDEBAR_GLASS_RIM()))
                .child(
                    div()
                        .flex_1()
                        .h(px(HEADER_HEIGHT - TOP_RESIZE_EDGE_PX))
                        .mt(px(TOP_RESIZE_EDGE_PX))
                        .px_1p5()
                        .flex()
                        .items_center()
                        .justify_center()
                        .gap_1()
                        .child(
                            div()
                                .id("btn-rail-expand")
                                .tooltip(simple_tooltip("Expand navigation sidebar"))
                                .cursor_pointer()
                                .flex()
                                .items_center()
                                .justify_center()
                                .size(px(28.0))
                                .rounded_full()
                                .hover(|s| s.bg(rgba(SIDEBAR_SURFACE_HOVER())).text_color(rgb(INK_PRIMARY())))
                                .child(crate::icons::control_icon("chevron_right").size(px(15.0)).text_color(rgb(INK_MUTED())))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.left_sidebar_rail = false;
                                    this.persist_ui_prefs();
                                    cx.notify();
                                })),
                        ),
                );
        }
        let sidebar_w = self.left_width;

        div()
            .flex()
            .flex_row()
            .when(is_drawer, |d| d.w_full())
            .when(!is_drawer, |d| d.w(px(sidebar_w)).min_w(px(LEFT_MIN)))
            .when(is_harness, |d| d.w_full().min_w(px(0.0)))
            .flex_shrink_0()
            .h(px(header_height))
            .bg(if is_harness {
                rgb(crate::components::harness::harness_rail()).into()
            } else {
                rgba(SIDEBAR_LEFT_GLASS())
            })
            .border_r_1()
            .border_b_1()
            .border_color(rgba(SIDEBAR_GLASS_RIM()))
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.0))
                    .h(px(header_height - TOP_RESIZE_EDGE_PX))
                    .mt(px(TOP_RESIZE_EDGE_PX))
                    .pl_3()
                    .pr_2()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_1()
                    .when(cfg!(target_os = "macos") && !is_drawer, |row| {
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
                            .id("btn-brand-header").focusable().tab_stop(true).focus(|s| s.bg(rgb(BG_ROW_HOVER())))
                            .cursor_pointer()
                            .flex()
                            .items_center()
                            .min_w(px(0.0))
                            .overflow_hidden()
                            .px_1p5()
                            .py_0p5()
                            .rounded_lg()
                            .bg(if self.workspace_menu_open { rgba((BG_ROW_HOVER() << 8) | 0xff) } else { rgba(0x00000000) })
                            .hover(|s| s.bg(rgb(BG_ROW_HOVER())))
                            .child(bounds_tracker(cx.entity().downgrade(), |this, b| {
                                let changed = bounds_drifted(this.workspace_btn_bounds, b);
                                this.workspace_btn_bounds = b;
                                changed && this.workspace_menu_open
                            }))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .justify_center()
                                    .gap(px(1.5))
                                    .min_w(px(0.0))
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap_1p5()
                                            .min_w(px(0.0))
                                            .child(
                                                div()
                                                    .text_size(px(17.5))
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .text_color(rgb(INK_PRIMARY()))
                                                    .truncate()
                                                    .child(ws_name),
                                            )
                                            .child(
                                                crate::icons::control_icon("chevron_down")
                                                    .size(px(12.0))
                                                    .flex_shrink_0()
                                                    .text_color(rgb(INK_MUTED())),
                                            ),
                                    )
                                    .when(!compact, |hdr| {
                                        hdr.child(
                                            div()
                                                .text_size(px(12.0))
                                                .font_weight(FontWeight::NORMAL)
                                                .text_color(rgb(INK_MUTED()))
                                                .truncate()
                                                .child(if is_harness { "Solo Harness" } else { "Humans + AI workspace" }),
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
                    .when(!is_harness, |row| row.child(
                        div()
                            .id("btn-left-sidebar-collapse").focusable().tab_stop(true).focus(|s| s.bg(rgb(BG_ROW_HOVER())))
                            .tooltip(simple_tooltip(if is_drawer { "Close navigation drawer" } else { "Collapse to minimal icon rail" }))
                            .cursor_pointer()
                            .flex()
                            .items_center()
                            .justify_center()
                            .size(px(26.0))
                            .flex_shrink_0()
                            .rounded_full()
                            .hover(|s| s.bg(rgba(SIDEBAR_SURFACE_HOVER())).text_color(rgb(INK_PRIMARY())))
                            .child(crate::icons::control_icon("chevron_left").size(px(15.0)).text_color(rgb(INK_MUTED())))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if is_drawer {
                                    this.left_overlay_open = false;
                                } else {
                                    this.left_sidebar_rail = true;
                                    this.persist_ui_prefs();
                                }
                                cx.notify();
                            })),
                    )),
            )
    }

    pub fn render_left_sidebar(&mut self, compact: bool, cx: &mut Context<Self>) -> impl IntoElement {
        self.render_left_sidebar_view(compact, self.left_sidebar_rail, false, cx)
    }

    pub fn render_left_sidebar_view(&mut self, compact: bool, use_rail: bool, is_drawer: bool, cx: &mut Context<Self>) -> impl IntoElement {
        let cur_room = self.active_room.clone();
        let humans: Vec<_> = self
            .participants
            .iter()
            .filter(|p| p.principal_type == "HUMAN")
            .cloned()
            .collect();
        let active_composer_text = self.composer_editor.read(cx).text();
        let active_att_count = self.pending_attachments.len();
        let space_filter = self.space_filter;
        let selected_list = self.selected_chat_list.clone();
        let filtered_spaces: Vec<(usize, String, Option<usize>)> = filter_and_order_spaces_for_list(
            &self.rooms,
            &self.room_metadata,
            space_filter,
            selected_list.as_deref(),
            &self.room_list_tags,
            &self.archived_rooms,
        )
        .into_iter()
        .map(|(i, n, u)| (i, n.clone(), u))
        .collect();
        let mut total_docs_count = self.shared_files.len();
        for (r_key, files) in &self.room_shared_context {
            if r_key != &self.active_room {
                total_docs_count += files.len();
            }
        }
        let chat_lists = self.all_chat_lists();

        if use_rail {
            let user_initial = humans
                .first()
                .and_then(|h| h.display_name.chars().next())
                .map(|c| c.to_uppercase().to_string())
                .unwrap_or_else(|| "O".into());
            return div()
                .id("left-sidebar-icon-rail")
                .flex()
                .flex_col()
                .items_center()
                .justify_between()
                .w(px(LEFT_SIDEBAR_RAIL_WIDTH))
                .min_w(px(LEFT_SIDEBAR_RAIL_WIDTH))
                .flex_shrink_0()
                .h_full()
                .py_2()
                .bg(rgba(SIDEBAR_LEFT_GLASS()))
                .border_r_1()
                .border_color(rgba(SIDEBAR_GLASS_RIM()))
                .shadow(sidebar_edge_shadow(true))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .items_center()
                        .gap_1p5()
                        .child(
                            div()
                                .id("btn-rail-new-conversation")
                                .tooltip(simple_tooltip("New conversation"))
                                .cursor_pointer()
                                .size(px(34.0))
                                .rounded_lg()
                                .bg(rgb(ACCENT_PRIMARY()))
                                .hover(|s| s.bg(rgb(ACCENT_PRIMARY_HOVER())))
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(crate::icons::control_icon("edit").size(px(14.0)).text_color(rgb(ACCENT_ON_PRIMARY())))
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.messages.clear();
                                    this.typing_user = None;
                                    this.set_workspace_mode(WorkspaceMode::ChatRoom, window, cx);
                                })),
                        )
                        .child(
                            div()
                                .id("btn-rail-search")
                                .tooltip(simple_tooltip(format!("Search chats ({})", platform_search_shortcut())))
                                .cursor_pointer()
                                .size(px(34.0))
                                .rounded_lg()
                                .hover(|s| s.bg(rgb(BG_HOVER())))
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(crate::icons::control_icon("search").size(px(14.0)).text_color(rgb(INK_MUTED())))
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.command_open = true;
                                    this.command_query.clear();
                                    this.command_index = 0;
                                    this.command_editor.update(cx, |ed, cx| ed.clear(cx));
                                    let fh = this.command_editor.read(cx).focus_handle.clone();
                                    window.focus(&fh);
                                    cx.notify();
                                })),
                        )
                        .child(
                            div()
                                .id("btn-rail-templates")
                                .tooltip(simple_tooltip("Templates"))
                                .cursor_pointer()
                                .size(px(34.0))
                                .rounded_lg()
                                .hover(|s| s.bg(rgb(BG_HOVER())))
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(crate::icons::control_icon("book").size(px(14.0)).text_color(rgb(INK_MUTED())))
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.open_prompt_library(false, cx);
                                    window.focus(&this.focus_handle);
                                })),
                        )
                        .child(
                            div()
                                .id("btn-rail-documents")
                                .tooltip(simple_tooltip("Documents"))
                                .cursor_pointer()
                                .size(px(34.0))
                                .rounded_lg()
                                .hover(|s| s.bg(rgb(BG_HOVER())))
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(crate::icons::control_icon("file").size(px(14.0)).text_color(rgb(INK_MUTED())))
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.open_documents_modal(cx);
                                    window.focus(&this.focus_handle);
                                })),
                        )
                        .child(div().my_1().w(px(24.0)).h(px(1.0)).bg(rgb(BORDER_HAIRLINE())))
                        .children(filtered_spaces.into_iter().take(6).map(|(idx, room_name, unread_opt)| {
                            let is_active = cur_room == room_name;
                            let r_click = room_name.clone();
                            let initial = room_name
                                .chars()
                                .next()
                                .map(|c| c.to_uppercase().to_string())
                                .unwrap_or_else(|| "#".into());
                            let unread_n = unread_opt.unwrap_or(0);
                            div()
                                .id(("rail-room-item", idx))
                                .tooltip(simple_tooltip(format!("# {}", room_name)))
                                .relative()
                                .cursor_pointer()
                                .size(px(34.0))
                                .rounded_lg()
                                .bg(if is_active { rgb(BG_ACTIVE_ROW()) } else { rgb(BG_CARD_SUBTLE()) })
                                .hover(|s| s.bg(rgb(if is_active { BG_ACTIVE_ROW() } else { BG_HOVER() })))
                                .flex()
                                .items_center()
                                .justify_center()
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(if is_active { rgb(ACCENT_INK()) } else { rgb(INK_SECONDARY()) })
                                .when(is_active, |el| {
                                    el.child(div().absolute().left(px(-6.0)).w(px(3.0)).h(px(16.0)).rounded_full().bg(rgb(ACCENT_PRIMARY())))
                                })
                                .when(unread_n > 0 && !is_active, |el| {
                                    el.child(div().absolute().top(px(4.0)).right(px(4.0)).size(px(6.0)).rounded_full().bg(rgb(ACCENT_PRIMARY())))
                                })
                                .child(initial)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.switch_room(&r_click, cx);
                                }))
                        })),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .items_center()
                        .gap_1p5()
                        .child(
                            div()
                                .id("btn-rail-manage-ai")
                                .tooltip(simple_tooltip("Manage AI teammates & models"))
                                .cursor_pointer()
                                .size(px(32.0))
                                .rounded_lg()
                                .hover(|s| s.bg(rgb(BG_HOVER())))
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(crate::icons::control_icon("sparkles").size(px(14.0)).text_color(rgb(INK_MUTED())))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.dismiss_all_floating_overlays();
                                    this.room_modal_target = Some(this.active_room.clone());
                                    this.room_manage_tab_ais = true;
                                    this.active_modal = ActiveModal::ManageAiTeammates;
                                    cx.notify();
                                })),
                        )
                        .child(
                            div()
                                .id("btn-rail-settings")
                                .tooltip(simple_tooltip("Workspace & settings"))
                                .cursor_pointer()
                                .size(px(32.0))
                                .rounded_lg()
                                .bg(rgb(ACCENT_SOFT_BG()))
                                .border_1()
                                .border_color(rgb(BORDER_HAIRLINE()))
                                .hover(|s| s.bg(rgb(BG_HOVER())))
                                .flex()
                                .items_center()
                                .justify_center()
                                .text_xs()
                                .font_weight(FontWeight::BOLD)
                                .text_color(rgb(ACCENT_INK()))
                                .child(user_initial)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.active_modal = ActiveModal::Settings;
                                    cx.notify();
                                })),
                        )
                        .child(
                            div()
                                .id("btn-rail-hide-sidebar")
                                .tooltip(simple_tooltip("Hide navigation sidebar"))
                                .cursor_pointer()
                                .size(px(28.0))
                                .rounded_md()
                                .hover(|s| s.bg(rgb(BG_HOVER())))
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(crate::icons::control_icon("chevron_left").size(px(12.0)).text_color(rgb(INK_SUBTLE())))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.left_sidebar_open = false;
                                    this.persist_ui_prefs();
                                    cx.notify();
                                })),
                        ),
                );
        }

        let sidebar_w = self.left_width;

        div()
            .id(if is_drawer { "left-sidebar-drawer-panel" } else { "left-sidebar-panel" })
            .flex()
            .flex_col()
            .when(is_drawer, |d| d.w_full().flex_1().min_h(px(0.0)))
            .when(!is_drawer, |d| d.w(px(sidebar_w)).min_w(px(LEFT_MIN)).h_full())
            .flex_shrink_0()
            .bg(rgba(SIDEBAR_LEFT_GLASS()))
            .border_r_1()
            .border_color(rgba(SIDEBAR_GLASS_RIM()))
            .shadow(sidebar_edge_shadow(true))
            .justify_between()
            // Scrollable Navigation Area
            .child(
                div()
                    .id("sidebar-nav-scroll")
                    .flex_1()
                    .min_h(px(0.0))
                    .flex()
                    .flex_col()
                    .pt_2p5()
                    .overflow_y_scroll()
                    .track_scroll(&self.sidebar_scroll_handle)
                    // Primary Action: New conversation
                    .child(
                        div().px_2p5().pb_2().child(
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
                                .text_color(rgb(ACCENT_ON_PRIMARY()))
                                .child(crate::icons::control_icon("edit").size(px(13.0)).text_color(rgb(ACCENT_ON_PRIMARY())))
                                .child("New conversation")
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.messages.clear();
                                    this.typing_user = None;
                                    this.set_workspace_mode(WorkspaceMode::ChatRoom, window, cx);
                                })),
                        ),
                    )
                    // Primary Navigation (Search & Inbox)
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .px_2p5()
                            .child(
                                div()
                                    .id("btn-search-anything").focusable().tab_stop(true).focus(|s| s.bg(rgb(BG_ACTIVE_ROW())))
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .px_2p5()
                                    .py_1p5()
                                    .rounded_lg()
                                    .border_1()
                                    .border_color(if self.search_active { rgb(ACCENT_PRIMARY()) } else { rgba(SIDEBAR_GLASS_RIM()) })
                                    .bg(if self.search_active { rgb(BG_ACTIVE_ROW()) } else { rgba(SIDEBAR_SURFACE_SOFT()) })
                                    .hover(|s| s.bg(rgba(SIDEBAR_SURFACE_HOVER())))
                                    .cursor_pointer()
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap_2()
                                            .min_w(px(0.0))
                                            .child(
                                                div()
                                                    .w(px(15.0))
                                                    .text_center()
                                                    .text_sm()
                                                    .text_color(rgb(INK_MUTED()))
                                                    .child(crate::icons::control_icon("search").size(px(13.0))),
                                            )
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .font_weight(FontWeight::MEDIUM)
                                                    .text_color(rgb(INK_MUTED()))
                                                    .truncate()
                                                    .child("Search chats..."),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .px_1p5()
                                            .py_0p5()
                                            .rounded_md()
                                            .bg(rgb(BG_SUBTLE()))
                                            .border_1()
                                            .border_color(rgb(BORDER_HAIRLINE()))
                                            .text_size(px(10.0))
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
                            .child({
                                let library_active = self.active_modal == ActiveModal::PromptLibrary;
                                let custom_prompt_count = self.saved_prompts.len();
                                div()
                                    .id("btn-prompt-library").focusable().tab_stop(true).focus(|s| s.bg(rgb(BG_ACTIVE_ROW())))
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .gap_2()
                                    .px_2()
                                    .py_1()
                                    .rounded_lg()
                                    .bg(if library_active { rgba((BG_ACTIVE_ROW() << 8) | 0xff) } else { rgba(0x00000000) })
                                    .hover(|s| s.bg(rgba(SIDEBAR_SURFACE_HOVER())))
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
                                                    .child(crate::icons::control_icon("book")),
                                            )
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .font_weight(FontWeight::MEDIUM)
                                                    .text_color(if library_active { rgb(INK_PRIMARY()) } else { rgb(INK_SECONDARY()) })
                                                    .child("Templates"),
                                            ),
                                    )
                                    .when(custom_prompt_count > 0, |row| {
                                        row.child(compact_badge(
                                            &format!("{}", custom_prompt_count),
                                            ACCENT_SOFT_BG(),
                                            ACCENT_INK(),
                                            None,
                                        ))
                                    })
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.open_prompt_library(false, cx);
                                        window.focus(&this.focus_handle);
                                    }))
                            })
                            .child({
                                let docs_active = self.active_modal == ActiveModal::Documents;
                                div()
                                    .id("btn-sidebar-documents").focusable().tab_stop(true).focus(|s| s.bg(rgb(BG_ACTIVE_ROW())))
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .gap_2()
                                    .px_2()
                                    .py_1()
                                    .rounded_lg()
                                    .bg(if docs_active { rgba((BG_ACTIVE_ROW() << 8) | 0xff) } else { rgba(0x00000000) })
                                    .hover(|s| s.bg(rgba(SIDEBAR_SURFACE_HOVER())))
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
                                                    .child(crate::icons::control_icon("file")),
                                            )
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .font_weight(FontWeight::MEDIUM)
                                                    .text_color(if docs_active { rgb(INK_PRIMARY()) } else { rgb(INK_SECONDARY()) })
                                                    .child("Documents"),
                                            ),
                                    )
                                    .when(total_docs_count > 0, |row| {
                                        row.child(
                                            div()
                                                .text_size(px(10.0))
                                                .text_color(rgb(INK_SUBTLE()))
                                                .child(format!("{}", total_docs_count)),
                                        )
                                    })
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.open_documents_modal(cx);
                                        window.focus(&this.focus_handle);
                                    }))
                            })
                            .child(div().mt_1p5().mx_1().h(px(1.0)).bg(rgba(SIDEBAR_SEPARATOR()))),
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
                                    .child(div().id("toggle-spaces").cursor_pointer().focusable().tab_stop(true).focus(|s| s.bg(rgb(BG_ACTIVE_ROW()))).child(section_label(if self.spaces_collapsed { "▸ YOUR SPACES" } else { "▾ YOUR SPACES" })).on_click(cx.listener(|this, _, _, cx| {
                                        this.spaces_collapsed = !this.spaces_collapsed;
                                        if !this.spaces_collapsed {
                                            this.section_anim_gens[0] = this.section_anim_gens[0].wrapping_add(1);
                                        }
                                        this.persist_ui_prefs();
                                        cx.notify();
                                    })))
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap_1()
                                            .child(
                                                div()
                                                    .id("btn-spaces-filter").focusable().tab_stop(true).focus(|s| s.bg(rgb(BG_ACTIVE_ROW())))
                                                    .tooltip(simple_tooltip(match space_filter {
                                                        SpaceFilter::All => "Filter spaces (All · click for Pinned)",
                                                        SpaceFilter::Pinned => "Showing Pinned · click for Unread",
                                                        SpaceFilter::Unread => "Showing Unread · click for All",
                                                    }))
                                                    .cursor_pointer()
                                                    .flex()
                                                    .items_center()
                                                    .justify_center()
                                                    .h(px(20.0))
                                                    .when(space_filter == SpaceFilter::All, |d| d.w(px(20.0)))
                                                    .when(space_filter != SpaceFilter::All, |d| {
                                                        d.px_1p5()
                                                            .gap_1()
                                                            .bg(rgb(ACCENT_SOFT_BG()))
                                                            .border_1()
                                                            .border_color(rgb(ACCENT_SOFT_BORDER()))
                                                    })
                                                    .rounded_md()
                                                    .hover(|s| s.bg(rgb(BG_HOVER())).text_color(rgb(INK_PRIMARY())))
                                                    .child(
                                                        crate::icons::control_icon("filter")
                                                            .size(px(11.0))
                                                            .text_color(rgb(if space_filter == SpaceFilter::All { INK_MUTED() } else { ACCENT_INK() })),
                                                    )
                                                    .when(space_filter != SpaceFilter::All, |d| {
                                                        d.child(
                                                            div()
                                                                .text_size(px(10.0))
                                                                .font_weight(FontWeight::SEMIBOLD)
                                                                .text_color(rgb(ACCENT_INK()))
                                                                .child(space_filter.label()),
                                                        )
                                                    })
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.space_filter = this.space_filter.next();
                                                        if this.spaces_collapsed && this.space_filter != SpaceFilter::All {
                                                            this.spaces_collapsed = false;
                                                        }
                                                        cx.notify();
                                                    })),
                                            )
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
                                    ),
                            )
                            .when(!self.spaces_collapsed, |col| {
                                let gen = self.section_anim_gens[0];
                                col.child(with_section_reveal(
                                    div().flex().flex_col().gap_0p5(),
                                    "sec-reveal-spaces",
                                    gen,
                                    self.reduced_motion,
                                    |list| {
                                        list.when(filtered_spaces.is_empty(), |box_el| {
                                            box_el.child(
                                                div()
                                                    .id("spaces-filter-empty")
                                                    .cursor_pointer()
                                                    .px_2()
                                                    .py_1()
                                                    .rounded_md()
                                                    .hover(|s| s.bg(rgba(SIDEBAR_SURFACE_HOVER())))
                                                    .text_xs()
                                                    .text_color(rgb(INK_SUBTLE()))
                                                    .child(match (selected_list.as_deref(), space_filter) {
                                                        (Some("archived"), _) => "No archived spaces · click to reset",
                                                        (Some(_), _) => "No spaces in list · click to reset",
                                                        (None, SpaceFilter::Pinned) => "No pinned spaces · click to reset",
                                                        (None, SpaceFilter::Unread) => "All caught up · click to reset",
                                                        (None, SpaceFilter::All) => "No spaces yet",
                                                    })
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.space_filter = SpaceFilter::All;
                                                        this.selected_chat_list = None;
                                                        cx.notify();
                                                    })),
                                            )
                                        })
                                        .children(filtered_spaces.into_iter().map(|(idx, room_name, unread_opt)| {
                                        let is_active = cur_room == room_name;
                                        let r_name = room_name.clone();
                                        let r_ctx = room_name.clone();
                                        let r_ctx_btn = room_name.clone();
                                        let r_bounds = room_name.clone();
                                        let meta = self.room_metadata.get(&room_name).cloned().unwrap_or_default();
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
                                        let has_draft = !is_active
                                            && room_has_unsent_draft(
                                                &room_name,
                                                false,
                                                &active_composer_text,
                                                active_att_count,
                                                &self.room_drafts,
                                                &self.room_attachment_drafts,
                                            );
                                        let last_ts_ms = if is_active {
                                            self.messages.last().map(|m| m.created_at_ms).unwrap_or(0)
                                        } else {
                                            self.channel_history
                                                .get(&room_name)
                                                .and_then(|v| v.last())
                                                .map(|m| m.created_at_ms)
                                                .unwrap_or(0)
                                        };
                                        let rel_age = if unread_n == 0 && !is_active && !has_draft {
                                            crate::time::compact_relative_age(last_ts_ms, crate::persistence::now_ms())
                                        } else {
                                            None
                                        };
                                        let grp: SharedString = format!("space-row-{}", idx).into();

                                        div()
                                            .id(("room-item", idx)).focusable().tab_stop(true).focus(|s| s.bg(rgb(BG_ACTIVE_ROW())))
                                            .group(grp.clone())
                                            .relative()
                                            .flex()
                                            .items_center()
                                            .justify_between()
                                            .gap_1p5()
                                            .pl_2p5()
                                            .pr_2()
                                            .py_1p5()
                                            .rounded_lg()
                                            .cursor_pointer()
                                            .bg(if is_active { rgba((BG_ACTIVE_ROW() << 8) | 0xff) } else { rgba(0x00000000) })
                                            .hover(|s| s.bg(if is_active { rgba((BG_ACTIVE_ROW() << 8) | 0xff) } else { rgba(SIDEBAR_SURFACE_HOVER()) }))
                                            .when(is_active, |row| {
                                                row.child(
                                                    div()
                                                        .absolute()
                                                        .left(px(3.0))
                                                        .w(px(3.0))
                                                        .h(px(16.0))
                                                        .rounded_full()
                                                        .bg(rgb(ACCENT_PRIMARY())),
                                                )
                                            })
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
                                                        row.child(
                                                            div()
                                                                .id(("room-pinned-icon", idx))
                                                                .tooltip(simple_tooltip("Pinned space"))
                                                                .child(crate::icons::control_icon("pin").size(px(11.0)).text_color(rgb(INK_SUBTLE()))),
                                                        )
                                                    })
                                                    .when(has_draft, |row| {
                                                        row.child(compact_badge(
                                                            "Draft",
                                                            BG_SUBTLE(),
                                                            INK_MUTED(),
                                                            None,
                                                        ))
                                                    })
                                                    .when(meta.is_muted, |row| {
                                                        row.child(
                                                            div()
                                                                .id(("room-muted-icon", idx))
                                                                .tooltip(simple_tooltip("Muted"))
                                                                .child(crate::icons::control_icon("volume_off").size(px(12.0)).text_color(rgb(INK_SUBTLE()))),
                                                        )
                                                    })
                                                    .when(unread_n > 0 && !is_active, |row| {
                                                        row.child(compact_badge(
                                                            &format!("{}", unread_n),
                                                            ACCENT_SOFT_BG(),
                                                            ACCENT_INK(),
                                                            None,
                                                        ))
                                                    })
                                                    .when_some(rel_age, |row, age| {
                                                        row.child(
                                                            div()
                                                                .text_size(px(10.0))
                                                                .text_color(rgb(INK_SUBTLE()))
                                                                .child(age),
                                                        )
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
                                                    ),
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
                                        }))
                                    },
                                ))
                            }),
                    )
                    // DIRECT MESSAGES
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .mt_2p5()
                            .pt_2p5()
                            .border_t_1()
                            .border_color(rgba(SIDEBAR_SEPARATOR()))
                            .px_2p5()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .px_2()
                                    .mb_1()
                                    .child(div().id("toggle-dms").cursor_pointer().focusable().tab_stop(true).focus(|s| s.bg(rgb(BG_ACTIVE_ROW()))).child(section_label(if self.dms_collapsed { "▸ DIRECT MESSAGES" } else { "▾ DIRECT MESSAGES" })).on_click(cx.listener(|this, _, _, cx| {
                                        this.dms_collapsed = !this.dms_collapsed;
                                        if !this.dms_collapsed {
                                            this.section_anim_gens[1] = this.section_anim_gens[1].wrapping_add(1);
                                        }
                                        this.persist_ui_prefs();
                                        cx.notify();
                                    })))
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
                            .when(!self.dms_collapsed, |col| {
                                let gen = self.section_anim_gens[1];
                                col.child(with_section_reveal(
                                    div().flex().flex_col().gap_0p5(),
                                    "sec-reveal-dms",
                                    gen,
                                    self.reduced_motion,
                                    |list| {
                                        list.when(self.direct_messages.is_empty(), |dm_box| {
                                            dm_box.child(
                                                div()
                                                    .px_2()
                                                    .py_1()
                                                    .text_xs()
                                                    .text_color(rgb(INK_SUBTLE()))
                                                    .child("No direct messages"),
                                            )
                                        })
                                        .children(self.direct_messages.iter().enumerate().map(|(idx, (dm_name, is_online))| {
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

                                        let live_state = self
                                            .participants
                                            .iter()
                                            .find(|p| p.display_name.eq_ignore_ascii_case(&d_name))
                                            .map(|p| agent_live_state(p, &self.messages))
                                            .unwrap_or(if *is_online { AgentLiveState::Online } else { AgentLiveState::Offline });
                                        let status_dot = live_state.dot_color();
                                        let status_label = live_state.label();
                                        let dm_has_draft = !is_active
                                            && room_has_unsent_draft(
                                                &dm_title,
                                                false,
                                                &active_composer_text,
                                                active_att_count,
                                                &self.room_drafts,
                                                &self.room_attachment_drafts,
                                            );

                                        div()
                                            .id(("dm-item", idx)).focusable().tab_stop(true).focus(|s| s.bg(rgb(BG_ACTIVE_ROW())))
                                            .tooltip(simple_tooltip(format!("{} · {}", d_name, status_label)))
                                            .relative()
                                            .flex()
                                            .items_center()
                                            .justify_between()
                                            .gap_2()
                                            .pl_2p5()
                                            .pr_2()
                                            .py_1p5()
                                            .rounded_lg()
                                            .cursor_pointer()
                                            .bg(if is_active { rgba((BG_ACTIVE_ROW() << 8) | 0xff) } else { rgba(0x00000000) })
                                            .hover(|s| s.bg(if is_active { rgba((BG_ACTIVE_ROW() << 8) | 0xff) } else { rgba(SIDEBAR_SURFACE_HOVER()) }))
                                            .when(is_active, |row| {
                                                row.child(
                                                    div()
                                                        .absolute()
                                                        .left(px(3.0))
                                                        .w(px(3.0))
                                                        .h(px(16.0))
                                                        .rounded_full()
                                                        .bg(rgb(ACCENT_PRIMARY())),
                                                )
                                            })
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
                                                div()
                                                    .flex()
                                                    .items_center()
                                                    .gap_1()
                                                    .flex_shrink_0()
                                                    .when(dm_has_draft, |el| {
                                                        el.child(compact_badge("Draft", BG_SUBTLE(), INK_MUTED(), None))
                                                    })
                                                    .when(matches!(live_state, AgentLiveState::Thinking | AgentLiveState::Responding), |el| {
                                                        el.child(
                                                            div()
                                                                .text_size(px(10.0))
                                                                .font_weight(FontWeight::MEDIUM)
                                                                .text_color(rgb(ACCENT_INK()))
                                                                .child(status_label),
                                                        )
                                                    })
                                                    .child(div().size(px(6.0)).rounded_full().bg(rgb(status_dot))),
                                            )
                                            .on_click(cx.listener({
                                                let dm_target = dm_title.clone();
                                                move |this, _, _, cx| {
                                                    this.switch_room(&dm_target, cx);
                                                }
                                            }))
                                        }))
                                    },
                                ))
                            }),
                    )
                    // CHAT LISTS (Color-coded categories & custom lists)
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .mt_2p5()
                            .pt_2p5()
                            .border_t_1()
                            .border_color(rgba(SIDEBAR_SEPARATOR()))
                            .px_2p5()
                            .pb_3()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .px_2()
                                    .mb_1()
                                    .child(
                                        div()
                                            .id("toggle-personal")
                                            .cursor_pointer()
                                            .focusable()
                                            .tab_stop(true)
                                            .focus(|s| s.bg(rgb(BG_ACTIVE_ROW())))
                                            .child(section_label(if self.personal_collapsed { "▸ CHAT LIST" } else { "▾ CHAT LIST" }))
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.personal_collapsed = !this.personal_collapsed;
                                                if !this.personal_collapsed {
                                                    this.section_anim_gens[2] = this.section_anim_gens[2].wrapping_add(1);
                                                }
                                                this.persist_ui_prefs();
                                                cx.notify();
                                            })),
                                    )
                                    .when(selected_list.is_some(), |hdr| {
                                        hdr.child(
                                            div()
                                                .id("btn-clear-chat-list")
                                                .cursor_pointer()
                                                .px_1p5()
                                                .py_0p5()
                                                .rounded_full()
                                                .bg(rgb(ACCENT_SOFT_BG()))
                                                .text_size(px(10.0))
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(rgb(ACCENT_INK()))
                                                .child("Clear")
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.selected_chat_list = None;
                                                    cx.notify();
                                                })),
                                        )
                                    }),
                            )
                            .when(!self.personal_collapsed, |sec| {
                                let new_list_focused = self.active_input_field == ActiveInputField::NewChatListName;
                                let gen = self.section_anim_gens[2];
                                sec.child(with_section_reveal(
                                    div().flex().flex_col().gap_0p5(),
                                    "sec-reveal-lists",
                                    gen,
                                    self.reduced_motion,
                                    |list_root| {
                                        list_root
                                            .children(chat_lists.into_iter().enumerate().map(|(li, lst)| {
                                            let is_sel = selected_list.as_deref() == Some(lst.id.as_str());
                                            let lid = lst.id.clone();
                                            let lid_del = lst.id.clone();
                                            let count = filter_and_order_spaces_for_list(
                                                &self.rooms,
                                                &self.room_metadata,
                                                SpaceFilter::All,
                                                Some(lst.id.as_str()),
                                                &self.room_list_tags,
                                                &self.archived_rooms,
                                            )
                                            .len();
                                            let grp: SharedString = format!("chat-list-row-{li}").into();
                                            div()
                                                .id(("chat-list-item", li)).focusable().tab_stop(true).focus(|s| s.bg(rgb(BG_ACTIVE_ROW())))
                                                .group(grp.clone())
                                                .relative()
                                                .flex()
                                                .items_center()
                                                .justify_between()
                                                .gap_2()
                                                .pl_2p5()
                                                .pr_2()
                                                .py_1()
                                                .rounded_lg()
                                                .cursor_pointer()
                                                .bg(if is_sel { rgba((BG_ACTIVE_ROW() << 8) | 0xff) } else { rgba(0x00000000) })
                                                .hover(|s| s.bg(if is_sel { rgba((BG_ACTIVE_ROW() << 8) | 0xff) } else { rgba(SIDEBAR_SURFACE_HOVER()) }))
                                                .when(is_sel, |row| {
                                                    row.child(
                                                        div()
                                                            .absolute()
                                                            .left(px(3.0))
                                                            .w(px(3.0))
                                                            .h(px(14.0))
                                                            .rounded_full()
                                                            .bg(rgb(ACCENT_PRIMARY())),
                                                    )
                                                })
                                                .child(
                                                    div()
                                                        .flex()
                                                        .items_center()
                                                        .gap_2p5()
                                                        .flex_1()
                                                        .min_w(px(0.0))
                                                        .child(div().size(px(9.0)).rounded(px(2.5)).flex_shrink_0().bg(rgb(lst.color_hex)))
                                                        .child(
                                                            div()
                                                                .text_xs()
                                                                .font_weight(if is_sel { FontWeight::SEMIBOLD } else { FontWeight::MEDIUM })
                                                                .text_color(if is_sel { rgb(INK_PRIMARY()) } else { rgb(INK_SECONDARY()) })
                                                                .truncate()
                                                                .child(lst.name),
                                                        ),
                                                )
                                                .child(
                                                    div()
                                                        .flex()
                                                        .items_center()
                                                        .gap_1()
                                                        .flex_shrink_0()
                                                        .when(!lst.is_builtin, |row| {
                                                            row.child(
                                                                div()
                                                                    .id(("btn-del-chat-list", li))
                                                                    .opacity(0.0)
                                                                    .group_hover(grp, |s| s.opacity(1.0))
                                                                    .px_1()
                                                                    .rounded_md()
                                                                    .hover(|s| s.bg(rgb(BG_CANVAS())))
                                                                    .text_xs()
                                                                    .text_color(rgb(INK_MUTED()))
                                                                    .child("×")
                                                                    .on_click(cx.listener(move |this, _, _, cx| {
                                                                        cx.stop_propagation();
                                                                        this.delete_custom_chat_list(&lid_del, cx);
                                                                    })),
                                                            )
                                                        })
                                                        .when(count > 0, |row| {
                                                            row.child(
                                                                div()
                                                                    .text_size(px(10.0))
                                                                    .text_color(rgb(if is_sel { ACCENT_INK() } else { INK_SUBTLE() }))
                                                                    .child(format!("{}", count)),
                                                            )
                                                        }),
                                                )
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    if this.selected_chat_list.as_deref() == Some(lid.as_str()) {
                                                        this.selected_chat_list = None;
                                                    } else {
                                                        this.selected_chat_list = Some(lid.clone());
                                                        if this.spaces_collapsed {
                                                            this.spaces_collapsed = false;
                                                        }
                                                    }
                                                    cx.notify();
                                                }))
                                        }))
                                        .when(!self.new_chat_list_open, |list_col| {
                                            list_col.child(
                                                div()
                                                    .id("btn-new-chat-list").focusable().tab_stop(true).focus(|s| s.bg(rgb(BG_ACTIVE_ROW())))
                                                    .flex()
                                                    .items_center()
                                                    .gap_2()
                                                    .px_2()
                                                    .py_1()
                                                    .rounded_lg()
                                                    .hover(|s| s.bg(rgb(BG_HOVER())))
                                                    .cursor_pointer()
                                                    .child(
                                                        div()
                                                            .size(px(14.0))
                                                            .rounded_full()
                                                            .border_1()
                                                            .border_color(rgb(INK_MUTED()))
                                                            .flex()
                                                            .items_center()
                                                            .justify_center()
                                                            .child(crate::icons::control_icon("plus").size(px(9.0)).text_color(rgb(INK_MUTED()))),
                                                    )
                                                    .child(
                                                        div()
                                                            .text_xs()
                                                            .font_weight(FontWeight::MEDIUM)
                                                            .text_color(rgb(INK_MUTED()))
                                                            .child("New list"),
                                                    )
                                                    .on_click(cx.listener(|this, _, window, cx| {
                                                        this.new_chat_list_open = true;
                                                        this.new_chat_list_name.clear();
                                                        this.active_input_field = ActiveInputField::NewChatListName;
                                                        window.focus(&this.focus_handle);
                                                        cx.notify();
                                                    })),
                                            )
                                        })
                                        .when(self.new_chat_list_open, |list_col| {
                                            list_col.child(
                                                div()
                                                    .id("new-chat-list-inline")
                                                    .mt_1()
                                                    .p_2()
                                                    .rounded_lg()
                                                    .bg(rgb(BG_CARD_SUBTLE()))
                                                    .border_1()
                                                    .border_color(rgb(BORDER_SUBTLE()))
                                                    .flex()
                                                    .flex_col()
                                                    .gap_1p5()
                                                    .child(
                                                        div()
                                                            .flex()
                                                            .items_center()
                                                            .gap_1()
                                                            .children([0x0ea5e9u32, 0x14b8a6, 0x8b5cf6, 0xf59e0b, 0x10b981, 0xf43f5e].into_iter().enumerate().map(|(ci, hex)| {
                                                                let sel = self.new_chat_list_color == hex;
                                                                div()
                                                                    .id(("new-list-swatch", ci))
                                                                    .cursor_pointer()
                                                                    .size(px(14.0))
                                                                    .rounded(px(4.0))
                                                                    .bg(rgb(hex))
                                                                    .border_1()
                                                                    .border_color(rgb(if sel { INK_PRIMARY() } else { hex }))
                                                                    .on_click(cx.listener(move |this, _, _, cx| {
                                                                        this.new_chat_list_color = hex;
                                                                        cx.notify();
                                                                    }))
                                                            })),
                                                    )
                                                    .child(
                                                        div()
                                                            .flex()
                                                            .items_center()
                                                            .gap_1()
                                                            .child(
                                                                div()
                                                                    .id("input-new-chat-list-name")
                                                                    .cursor_text()
                                                                    .flex_1()
                                                                    .px_2()
                                                                    .py_1()
                                                                    .rounded_md()
                                                                    .bg(rgb(BG_CANVAS()))
                                                                    .border_1()
                                                                    .border_color(rgb(if new_list_focused { ACCENT_PRIMARY() } else { BORDER_SUBTLE() }))
                                                                    .text_xs()
                                                                    .text_color(rgb(if self.new_chat_list_name.is_empty() { INK_MUTED() } else { INK_PRIMARY() }))
                                                                    .truncate()
                                                                    .child(if self.new_chat_list_name.is_empty() {
                                                                        "List name...".to_string()
                                                                    } else {
                                                                        self.new_chat_list_name.clone()
                                                                    })
                                                                    .on_mouse_down(MouseButton::Left, cx.listener(|this, _, window, cx| {
                                                                        this.active_input_field = ActiveInputField::NewChatListName;
                                                                        window.focus(&this.focus_handle);
                                                                        cx.notify();
                                                                    })),
                                                            )
                                                            .child(
                                                                div()
                                                                    .id("btn-save-new-chat-list")
                                                                    .cursor_pointer()
                                                                    .px_2()
                                                                    .py_1()
                                                                    .rounded_md()
                                                                    .bg(rgb(ACCENT_PRIMARY()))
                                                                    .text_xs()
                                                                    .font_weight(FontWeight::SEMIBOLD)
                                                                    .text_color(rgb(ACCENT_ON_PRIMARY()))
                                                                    .child("Add")
                                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                                        this.create_custom_chat_list(cx);
                                                                    })),
                                                            ),
                                                    ),
                                            )
                                        })
                                    },
                                ))
                            }),
                    ),
            )
            // Bottom Account Switcher Card
            .child(
                div()
                    .px_2p5()
                    .pt_2()
                    .pb_2p5()
                    .border_t_1()
                    .border_color(rgba(SIDEBAR_GLASS_RIM()))
                    .child(
                        div()
                            .id("btn-user-profile-alex").focusable().tab_stop(true).focus(|s| s.bg(rgb(BG_ACTIVE_ROW())))
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .px_2p5()
                            .py_2()
                            .rounded_xl()
                            .bg(rgba(SIDEBAR_SURFACE_SOFT()))
                            .border_1()
                            .border_color(rgba(SIDEBAR_GLASS_RIM()))
                            .hover(|s| s.bg(rgba(SIDEBAR_SURFACE_HOVER())).border_color(rgb(BORDER_SUBTLE())))
                            .cursor_pointer()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2p5()
                                    .flex_1()
                                    .min_w(px(0.0))
                                    .overflow_hidden()
                                    .child(
                                        div()
                                            .relative()
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .size(px(30.0))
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
                                            )
                                            .child(
                                                div()
                                                    .absolute()
                                                    .right(px(-1.0))
                                                    .bottom(px(-1.0))
                                                    .size(px(8.0))
                                                    .rounded_full()
                                                    .bg(rgb(STATUS_READY_DOT_COLOR()))
                                                    .border_1()
                                                    .border_color(rgb(BG_CARD_SUBTLE())),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .flex_col()
                                            .gap(px(1.0))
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
                                                    .text_size(px(11.0))
                                                    .text_color(rgb(INK_MUTED()))
                                                    .truncate()
                                                    .child("Personal workspace"),
                                            ),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_1()
                                    .flex_shrink_0()
                                    .child(
                                        div()
                                            .id("btn-sidebar-manage-ai").focusable().tab_stop(true).focus(|s| s.bg(rgb(BG_ACTIVE_ROW())))
                                            .tooltip(simple_tooltip("Manage AI teammates & models"))
                                            .cursor_pointer()
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .size(px(26.0))
                                            .rounded_lg()
                                            .hover(|s| s.bg(rgb(BG_HOVER())).text_color(rgb(INK_PRIMARY())))
                                            .text_color(rgb(INK_MUTED()))
                                            .child(crate::icons::control_icon("sparkles").size(px(13.0)))
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                cx.stop_propagation();
                                                this.dismiss_all_floating_overlays();
                                                this.room_modal_target = Some(this.active_room.clone());
                                                this.room_manage_tab_ais = true;
                                                this.active_modal = ActiveModal::ManageAiTeammates;
                                                cx.notify();
                                            })),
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
                                            .rounded_lg()
                                            .hover(|s| s.bg(rgb(BG_HOVER())).text_color(rgb(INK_PRIMARY())))
                                            .text_color(rgb(INK_MUTED()))
                                            .child(crate::icons::control_icon("settings").size(px(13.0)))
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                cx.stop_propagation();
                                                this.active_modal = ActiveModal::Settings;
                                                cx.notify();
                                            })),
                                    ),
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.active_modal = ActiveModal::Settings;
                                cx.notify();
                            })),
                    ),
            )
    }
}
