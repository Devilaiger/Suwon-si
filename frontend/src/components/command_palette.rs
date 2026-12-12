use gpui::{prelude::*, *};
use crate::{state::GlobalChatApp, theme::*, types::*};

impl GlobalChatApp {
    pub fn bind_navigation_editors(&mut self, window: &Window, cx: &mut Context<Self>) {
        use crate::components::composer_editor::ComposerEditorEvent as Event;
        // Native editor key bindings dispatch actions before raw key events.
        // Reuse its popup navigation events and bind them to this window.
        self.command_editor.update(cx, |editor, _| editor.set_mention_popup_open(true));
        self._command_sub = cx.subscribe_in(&self.command_editor, window, |this, _, event, window, cx| {
            match event {
                Event::Changed(text) => { this.command_query = text.clone(); this.command_index = 0; }
                Event::Submit | Event::MentionConfirm => {
                    if let Some((_, action)) = this.command_items().get(this.command_index).cloned() {
                        this.execute_palette_command(&action, window, cx);
                    }
                }
                Event::MentionNavUp => this.command_index = this.command_index.saturating_sub(1),
                Event::MentionNavDown => this.command_index = (this.command_index + 1).min(this.command_items().len().saturating_sub(1)),
                Event::MentionDismiss => {
                    this.command_open = false;
                    window.focus(&this.composer_editor.read(cx).focus_handle);
                }
                _ => {}
            }
            cx.notify();
        });
        self._search_sub = cx.subscribe_in(&self.search_editor, window, |this, _, event, _, cx| {
            match event {
                Event::Changed(text) => { this.search_query = text.clone(); this.search_index = 0; }
                Event::Submit => this.navigate_search_result(1, cx),
                _ => {}
            }
            cx.notify();
        });
        self._thread_sub = cx.subscribe_in(&self.thread_editor, window, |this, _, event, _, cx| {
            if let Event::Submit = event {
                this.submit_thread_reply(cx);
            }
            cx.notify();
        });
    }

    pub fn command_items(&self) -> Vec<(String, String)> {
        let mut items = vec![
            ("New room".into(), "new".into()),
            ("Settings and appearance".into(), "settings".into()),
            ("Inbox and saved messages".into(), "inbox".into()),
            ("Search this conversation".into(), "search".into()),
            ("Toggle navigation sidebar".into(), "left".into()),
            ("Toggle room context".into(), "right".into()),
            ("Toggle compact message density".into(), "compact".into()),
            ("Toggle Dark / Light theme".into(), "theme".into()),
            ("Open Prompt Library".into(), "library".into()),
            ("Open Workspace Documents".into(), "documents".into()),
            ("Open Conversation History".into(), "history".into()),
            ("Export conversation as Markdown".into(), "export".into()),
        ];
        items.extend(self.rooms.iter().map(|(name, _)| (format!("# {name}"), format!("room:{name}"))));
        items.extend(self.direct_messages.iter().map(|(name, _)| (format!("@ {name}"), format!("room:DM: {name}"))));
        items.extend(self.participants.iter().filter(|p| p.principal_type != "HUMAN" && p.principal_type != "SYSTEM")
            .map(|p| (format!("Message {}", p.display_name), format!("person:{}", p.id))));
        let query = self.command_query.to_lowercase();
        items.into_iter().filter(|(label, _)| label.to_lowercase().contains(&query)).take(24).collect()
    }

    pub fn execute_palette_command(&mut self, action: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.command_open = false;
        if let Some(room) = action.strip_prefix("room:") { self.switch_room(room, cx); }
        else if let Some(id) = action.strip_prefix("person:") {
            if let Some(p) = self.participants.iter().find(|p| p.id == id).cloned() { self.open_or_resume_dm(&p, cx); }
        } else { match action {
            "new" => self.open_create_room_modal(cx),
            "settings" => self.active_modal = ActiveModal::Settings,
            "inbox" => self.open_inbox_modal(cx),
            "search" => { self.search_active = true; self.active_input_field = ActiveInputField::SearchWorkspace; },
            "left" => self.toggle_left_sidebar(cx),
            "right" => self.toggle_right_sidebar(cx),
            "compact" => {
                self.density = if self.density == 0 { 1 } else { 0 };
                self.persist_ui_prefs();
                self.set_toast(if self.density == 0 { "Switched to Compact density" } else { "Switched to Comfortable density" });
            }
            "theme" => {
                self.appearance = if crate::theme::is_dark() { Appearance::Light } else { Appearance::Dark };
                crate::theme::apply_appearance(self.appearance, window.appearance());
                self.persist_ui_prefs();
                self.set_toast(if crate::theme::is_dark() { "Switched to Dark theme" } else { "Switched to Light theme" });
            }
            "library" => {
                self.open_prompt_library(false, cx);
            }
            "documents" => {
                self.open_documents_modal(cx);
            }
            "history" => {
                self.open_history_modal(cx);
            }
            "export" => {
                self.export_room_markdown(cx);
            }
            _ => {}
        }}
        let fh = if self.search_active { self.search_editor.update(cx, |ed, cx| ed.set_text(self.search_query.clone(), cx)); self.search_editor.read(cx).focus_handle.clone() } else if self.active_modal != ActiveModal::None { self.focus_handle.clone() } else { self.composer_editor.read(cx).focus_handle.clone() };
        window.focus(&fh);
        cx.notify();
    }

    pub fn render_command_palette(&self, window: &Window, cx: &mut Context<Self>) -> impl IntoElement {
        let items = self.command_items();
        let width = (f32::from(window.viewport_size().width) - 32.).clamp(1., 540.);
        let height = (f32::from(window.viewport_size().height) - 100.).clamp(1., 560.);
        deferred(div().id("command-backdrop").absolute().inset_0().occlude()
            .key_context("tandem-chat")
            .capture_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                this.handle_capture_key_down(event, window, cx);
            }))
            .bg(rgba(BG_BACKDROP)).flex().justify_center().pt(px(70.))
            .on_mouse_down(MouseButton::Left, cx.listener(|this, _, window, cx| {
                this.command_open = false;
                window.focus(&this.composer_editor.read(cx).focus_handle);
                cx.notify();
            }))
            .child(div().id("command-palette")
                .w(px(width)).max_h(px(height)).p_3().rounded_xl().shadow_xl()
                .bg(rgb(BG_ELEVATED())).border_1().border_color(rgb(BORDER_SUBTLE()))
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .flex().flex_col().gap_2()
                .child(div().px_3().py_2().rounded_lg().bg(rgb(BG_CARD_SUBTLE())).border_1().border_color(rgb(BORDER_DEFAULT())).child(self.command_editor.clone()))
                .when(items.is_empty(), |panel| panel.child(div().p_3().text_sm().text_color(rgb(INK_MUTED())).child("No matching commands")))
                .child(div().id("command-results").overflow_y_scroll().flex().flex_col().gap_1()
                    .children(items.into_iter().enumerate().skip(self.command_index.saturating_sub(7)).take(8).map(|(index, (label, action))| {
                        div().id(("command", index)).px_3().py_2().rounded_md().cursor_pointer()
                            .bg(rgb(if index == self.command_index { BG_ACTIVE_ROW() } else { BG_ELEVATED() }))
                            .text_color(rgb(INK_PRIMARY())).hover(|s| s.bg(rgb(BG_HOVER()))).child(label)
                            .on_click(cx.listener(move |this, _, window, cx| this.execute_palette_command(&action, window, cx)))
                    })))
                .child(div().text_xs().text_color(rgb(INK_MUTED())).child("↑ ↓ Select   Enter Open   Esc Close"))))
            .with_priority(30)
    }
}
