use gpui::{prelude::*, *};
use crate::state::GlobalChatApp;
use crate::types::*;
use crate::time::*;

impl GlobalChatApp {
    pub fn render_invite_modal(&mut self, vp_w: f32, vp_h: f32, cx: &mut Context<Self>) -> impl IntoElement {
        let current_step = self.invite_step;
        let cur_ai_tab = self.ai_subtab;
        let cur_human_tab = self.human_subtab;
        let p_prov_idx = self.ai_provider_index;
        let local_preset = self.ai_local_preset;
        let h_email = self.human_email.clone();
        let link_copied = self.invite_link_copied;

        let gm_gemini = self.godmode_gemini_verified;
        let gm_gpt = self.godmode_gpt_verified;
        let gm_claude = self.godmode_claude_verified;
        let gm_sov = self.godmode_sovereign_verified;
        let gm_px = self.godmode_perplexity_verified;
        let has_gemini = self.participants.iter().any(|p| p.display_name == "Orbit" || p.provider_model.contains("Gemini"));
        let has_gpt = self.participants.iter().any(|p| p.display_name == "Nova" || p.provider_model.contains("GPT"));
        let has_claude = self.participants.iter().any(|p| p.display_name == "Atlas" || p.provider_model.contains("Claude"));
        let has_sov = self.participants.iter().any(|p| p.display_name.contains("Sovereign") || p.provider_model.contains("RTX"));
        let has_px = self.participants.iter().any(|p| p.display_name.contains("Perplexity"));


        if self.active_modal == ActiveModal::Invite {
                    div()
                        .id("figma-invite-modal-backdrop")
                        .absolute()
                        .inset_0()
                        .flex()
                        .items_center()
                        .justify_center()
                        .bg(gpui::rgba(crate::theme::BG_BACKDROP))
                        .on_mouse_down(MouseButton::Left, cx.listener(|this, _, window, cx| {
                            this.active_modal = ActiveModal::None;
                            this.active_input_field = ActiveInputField::ChatMessage;
                            let fh = this.composer_editor.read(cx).focus_handle.clone();
                            window.focus(&fh);
                            cx.notify();
                        }))
                        .child(
                            div()
                                .id("figma-invite-card")
                                .occlude()
                                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                                .flex()
                                .flex_col()
                                .w(px(crate::theme::modal_width(vp_w, 720.0)))
                                .max_h(px(crate::theme::modal_max_height(vp_h, if cur_ai_tab == AiSubTab::ProviderAccount { 820.0 } else { 690.0 })))
                                .overflow_y_scroll()
                                .p_6()
                                .rounded_2xl()
                                .bg(rgb(crate::theme::BG_ELEVATED()))
                                .border_1()
                                .border_color(rgb(crate::theme::BORDER_SUBTLE()))
                                .shadow_lg()
                                .gap_4()
                                // Header: Breadcrumb + Close '✕'
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .child(
                                            div()
                                                .text_xs()
                                                .font_weight(gpui::FontWeight::BOLD)
                                                .text_color(rgb(crate::theme::INK_MUTED()))
                                                .child("PRODUCT LAUNCH / INVITE")
                                        )
                                        .child(
                                            div()
                                                .id("btn-close-invite")
                                                .flex()
                                                .items_center()
                                                .justify_center()
                                                .size(px(26.0))
                                                .rounded_full()
                                                .hover(|s| s.bg(rgb(crate::theme::BG_SUBTLE())))
                                                .cursor_pointer()
                                                .text_xs()
                                                .font_weight(gpui::FontWeight::BOLD)
                                                .text_color(rgb(crate::theme::INK_MUTED()))
                                                .child("✕")
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.active_modal = ActiveModal::None;
                                                    cx.notify();
                                                }))
                                        )
                                )
                                // STEP 1: CHOOSE AI OR HUMAN (Top Frame of Figma Image 4)
                                .when(current_step == InviteStep::ChooseType, |card| {
                                    card
                                        .child(
                                            div()
                                                .flex()
                                                .flex_col()
                                                .gap_1()
                                                .child(
                                                    div()
                                                        .text_xl()
                                                        .font_weight(gpui::FontWeight::BOLD)
                                                        .text_color(rgb(crate::theme::INK_PRIMARY()))
                                                        .child("Who's joining the conversation?")
                                                )
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .text_color(rgb(crate::theme::INK_MUTED()))
                                                        .child("Choose a teammate type to see your connection options.")
                                                )
                                        )
                                        .child(
                                            div()
                                                .flex()
                                                .flex_row()
                                                .gap_4()
                                                // Card A: AI teammate
                                                .child(
                                                    div()
                                                        .id("card-choose-ai")
                                                        .flex_1()
                                                        .h(px(140.0))
                                                        .flex()
                                                        .flex_col()
                                                        .justify_between()
                                                        .p_4()
                                                        .rounded_2xl()
                                                        .bg(rgb(crate::theme::BG_ELEVATED()))
                                                        .border_1()
                                                        .border_color(rgb(crate::theme::BORDER_DEFAULT()))
                                                        .cursor_pointer()
                                                        .hover(|s| s.bg(rgb(crate::theme::ACCENT_SOFT_BG())).border_color(rgb(crate::theme::STATUS_READY_BORDER())))
                                                        .child(
                                                            div()
                                                                .flex()
                                                                .items_center()
                                                                .justify_between()
                                                                .child(div().text_lg().text_color(rgb(crate::theme::ACCENT_INK())).child("✦"))
                                                                .child(div().text_sm().text_color(rgb(crate::theme::INK_SUBTLE())).child(">"))
                                                        )
                                                        .child(
                                                            div()
                                                                .flex()
                                                                .flex_col()
                                                                .gap_1()
                                                                .child(div().text_sm().font_weight(gpui::FontWeight::BOLD).text_color(rgb(crate::theme::INK_PRIMARY())).child("AI teammate"))
                                                                .child(div().text_xs().text_color(rgb(crate::theme::INK_MUTED())).child("Provider, API key, or local model"))
                                                        )
                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                            this.invite_step = InviteStep::AiTeammate;
                                                            this.ai_subtab = AiSubTab::ProviderAccount;
                                                            cx.notify();
                                                        }))
                                                )
                                                // Card B: Human
                                                .child(
                                                    div()
                                                        .id("card-choose-human")
                                                        .flex_1()
                                                        .h(px(140.0))
                                                        .flex()
                                                        .flex_col()
                                                        .justify_between()
                                                        .p_4()
                                                        .rounded_2xl()
                                                        .bg(rgb(crate::theme::BG_ELEVATED()))
                                                        .border_1()
                                                        .border_color(rgb(crate::theme::BORDER_DEFAULT()))
                                                        .cursor_pointer()
                                                        .hover(|s| s.bg(rgb(crate::theme::BG_CARD_SUBTLE())).border_color(rgb(0x93c5fd)))
                                                        .child(
                                                            div()
                                                                .flex()
                                                                .items_center()
                                                                .justify_between()
                                                                .child(div().text_lg().text_color(rgb(crate::theme::INK_BODY())).child("👤"))
                                                                .child(div().text_sm().text_color(rgb(crate::theme::INK_SUBTLE())).child(">"))
                                                        )
                                                        .child(
                                                            div()
                                                                .flex()
                                                                .flex_col()
                                                                .gap_1()
                                                                .child(div().text_sm().font_weight(gpui::FontWeight::BOLD).text_color(rgb(crate::theme::INK_PRIMARY())).child("Human"))
                                                                .child(div().text_xs().text_color(rgb(crate::theme::INK_MUTED())).child("Email, invite link, or workspace"))
                                                        )
                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                            this.invite_step = InviteStep::HumanTeammate;
                                                            this.human_subtab = HumanSubTab::Email;
                                                            cx.notify();
                                                        }))
                                                )
                                        )
                                        .child(
                                            div()
                                                .pt_2()
                                                .text_xs()
                                                .text_color(rgb(crate::theme::INK_SUBTLE()))
                                                .child("One room for your people and your AI teammates.")
                                        )
                                })
                                // STEP 2A: AI TEAMMATE FLOW (Bottom-Left and Bottom-Right of Figma Image 4)
                                .when(current_step == InviteStep::AiTeammate, |card| {
                                    card
                                        .child(
                                            div()
                                                .flex()
                                                .flex_col()
                                                .gap_1()
                                                .child(
                                                    div()
                                                        .text_xl()
                                                        .font_weight(gpui::FontWeight::BOLD)
                                                        .text_color(rgb(crate::theme::INK_PRIMARY()))
                                                        .child("Invite a teammate")
                                                )
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .text_color(rgb(crate::theme::INK_MUTED()))
                                                        .child("Bring a new perspective into the conversation.")
                                                )
                                        )
                                        // Type Selector (AI teammate ✓ vs Human ○)
                                        .child(
                                            div()
                                                .flex()
                                                .flex_row()
                                                .gap_3()
                                                // AI teammate (Active)
                                                .child(
                                                    div()
                                                        .flex_1()
                                                        .flex()
                                                        .items_center()
                                                        .justify_between()
                                                        .p_3()
                                                        .rounded_xl()
                                                        .bg(rgb(crate::theme::ACCENT_SOFT_BG()))
                                                        .border_2()
                                                        .border_color(rgb(crate::theme::ACCENT_PRIMARY()))
                                                        .child(
                                                            div()
                                                                .flex()
                                                                .items_center()
                                                                .gap_2p5()
                                                                .child(div().text_sm().text_color(rgb(crate::theme::ACCENT_INK())).child("✦"))
                                                                .child(
                                                                    div()
                                                                        .flex()
                                                                        .flex_col()
                                                                        .child(div().text_xs().font_weight(gpui::FontWeight::BOLD).text_color(rgb(crate::theme::INK_PRIMARY())).child("AI teammate"))
                                                                        .child(div().text_xs().text_color(rgb(crate::theme::INK_MUTED())).child("Connect an AI to your room"))
                                                                )
                                                        )
                                                        .child(div().text_sm().font_weight(gpui::FontWeight::BOLD).text_color(rgb(crate::theme::ACCENT_PRIMARY())).child("✓"))
                                                )
                                                // Human (Inactive)
                                                .child(
                                                    div()
                                                        .id("tab-card-human-toggle")
                                                        .flex_1()
                                                        .flex()
                                                        .items_center()
                                                        .justify_between()
                                                        .p_3()
                                                        .rounded_xl()
                                                        .bg(rgb(crate::theme::BG_ELEVATED()))
                                                        .border_1()
                                                        .border_color(rgb(crate::theme::BORDER_SUBTLE()))
                                                        .cursor_pointer()
                                                        .hover(|s| s.bg(rgb(crate::theme::BG_CARD_SUBTLE())))
                                                        .child(
                                                            div()
                                                                .flex()
                                                                .items_center()
                                                                .gap_2p5()
                                                                .child(div().text_sm().text_color(rgb(crate::theme::INK_MUTED())).child("👤"))
                                                                .child(
                                                                    div()
                                                                        .flex()
                                                                        .flex_col()
                                                                        .child(div().text_xs().font_weight(gpui::FontWeight::BOLD).text_color(rgb(crate::theme::INK_PRIMARY())).child("Human"))
                                                                        .child(div().text_xs().text_color(rgb(crate::theme::INK_MUTED())).child("Invite people to collaborate"))
                                                                )
                                                        )
                                                        .child(div().text_sm().text_color(rgb(crate::theme::BORDER_DEFAULT())).child("○"))
                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                            this.invite_step = InviteStep::HumanTeammate;
                                                            this.human_subtab = HumanSubTab::Email;
                                                            cx.notify();
                                                        }))
                                                )
                                        )
                                        // HOW WOULD YOU LIKE TO CONNECT?
                                        .child(
                                            div()
                                                .flex()
                                                .flex_col()
                                                .gap_2()
                                                .child(div().text_xs().font_weight(gpui::FontWeight::BOLD).text_color(rgb(crate::theme::INK_MUTED())).child("HOW WOULD YOU LIKE TO CONNECT?"))
                                                .child(
                                                    div()
                                                        .flex()
                                                        .flex_row()
                                                        .gap_2()
                                                        // 1. Provider account button
                                                        .child(
                                                            div()
                                                                .id("subtab-ai-provider")
                                                                .flex_1()
                                                                .py_2()
                                                                .rounded_lg()
                                                                .cursor_pointer()
                                                                .bg(if cur_ai_tab == AiSubTab::ProviderAccount { rgb(crate::theme::ACCENT_PRIMARY()) } else { rgb(crate::theme::BG_SUBTLE()) })
                                                                .text_xs()
                                                                .font_weight(gpui::FontWeight::BOLD)
                                                                .text_color(if cur_ai_tab == AiSubTab::ProviderAccount { rgb(crate::theme::ACCENT_ON_PRIMARY()) } else { rgb(crate::theme::INK_SECONDARY()) })
                                                                .flex()
                                                                .justify_center()
                                                                .child("MCP")
                                                                .on_click(cx.listener(|this, _, _, cx| {
                                                                    this.ai_subtab = AiSubTab::ProviderAccount;
                                                                    cx.notify();
                                                                }))
                                                        )
                                                        // 2. API key button
                                                        .child(
                                                            div()
                                                                .id("subtab-ai-apikey")
                                                                .flex_1()
                                                                .py_2()
                                                                .rounded_lg()
                                                                .cursor_pointer()
                                                                .bg(if cur_ai_tab == AiSubTab::ApiKey { rgb(crate::theme::ACCENT_PRIMARY()) } else { rgb(crate::theme::BG_SUBTLE()) })
                                                                .text_xs()
                                                                .font_weight(gpui::FontWeight::BOLD)
                                                                .text_color(if cur_ai_tab == AiSubTab::ApiKey { rgb(crate::theme::ACCENT_ON_PRIMARY()) } else { rgb(crate::theme::INK_SECONDARY()) })
                                                                .flex()
                                                                .justify_center()
                                                                .child("API key")
                                                                .on_click(cx.listener(|this, _, _, cx| {
                                                                    this.ai_subtab = AiSubTab::ApiKey;
                                                                    cx.notify();
                                                                }))
                                                        )
                                                        // 3. Local endpoint button
                                                        .child(
                                                            div()
                                                                .id("subtab-ai-local")
                                                                .flex_1()
                                                                .py_2()
                                                                .rounded_lg()
                                                                .cursor_pointer()
                                                                .bg(if cur_ai_tab == AiSubTab::LocalEndpoint { rgb(crate::theme::ACCENT_PRIMARY()) } else { rgb(crate::theme::BG_SUBTLE()) })
                                                                .text_xs()
                                                                .font_weight(gpui::FontWeight::BOLD)
                                                                .text_color(if cur_ai_tab == AiSubTab::LocalEndpoint { rgb(crate::theme::ACCENT_ON_PRIMARY()) } else { rgb(crate::theme::INK_SECONDARY()) })
                                                                .flex()
                                                                .justify_center()
                                                                .child("Local endpoint")
                                                                .on_click(cx.listener(|this, _, _, cx| {
                                                                    this.ai_subtab = AiSubTab::LocalEndpoint;
                                                                    cx.notify();
                                                                }))
                                                        )
                                                        // 4. Web Models Hub button
                                                        .child(
                                                            div()
                                                                .id("subtab-ai-godmode")
                                                                .flex_1()
                                                                .py_2()
                                                                .rounded_lg()
                                                                .cursor_pointer()
                                                                .bg(if cur_ai_tab == AiSubTab::GodMode { rgb(crate::theme::ACCENT_PRIMARY()) } else { rgb(crate::theme::BG_SUBTLE()) })
                                                                .text_xs()
                                                                .font_weight(gpui::FontWeight::BOLD)
                                                                .text_color(if cur_ai_tab == AiSubTab::GodMode { rgb(crate::theme::ACCENT_ON_PRIMARY()) } else { rgb(crate::theme::INK_SECONDARY()) })
                                                                .flex()
                                                                .justify_center()
                                                                .child("🌐 Web Models")
                                                                .on_click(cx.listener(|this, _, _, cx| {
                                                                    this.ai_subtab = AiSubTab::GodMode;
                                                                    cx.notify();
                                                                }))
                                                        )
                                                )
                                        )
                                        // TAB 1: Connect with a provider (Bottom-Left of Figma Image 4)
                                        .when(cur_ai_tab == AiSubTab::ProviderAccount, |body| body.child(self.render_mcp_setup(cx)))
                                        // TAB 2: Use your own API key (Bottom-Right of Figma Image 4 / User Image 1)
                                        .when(cur_ai_tab == AiSubTab::ApiKey, |body| {
                                            let prov_name = match self.ai_apikey_provider {
                                                0 => "Anthropic",
                                                1 => "OpenAI",
                                                2 => "Google AI",
                                                _ => "Anthropic",
                                            };
                                            let is_name_active = self.active_input_field == ActiveInputField::ModalTeammateName;
                                            let is_key_active = self.active_input_field == ActiveInputField::ModalApiKey;
                                            let this_name = self.ai_apikey_name.clone();
                                            let key_val = self.ai_apikey_key.clone();
                                            let key_display = if self.ai_key_revealed {
                                                if key_val.is_empty() {
                                                    "Paste your API key here...".to_string()
                                                } else {
                                                    key_val.clone()
                                                }
                                            } else {
                                                if key_val.is_empty() {
                                                    "Paste your API key here...".to_string()
                                                } else {
                                                    "••••••••••••••••".to_string()
                                                }
                                            };

                                            body
                                                .child(
                                                    div()
                                                        .flex()
                                                        .flex_col()
                                                        .gap_0p5()
                                                        .child(div().text_sm().font_weight(gpui::FontWeight::BOLD).text_color(rgb(crate::theme::INK_PRIMARY())).child("Use your own API key"))
                                                        .child(div().text_xs().text_color(rgb(crate::theme::INK_MUTED())).child("Connect a model with credentials from your provider."))
                                                )
                                                .child(
                                                    div()
                                                        .flex()
                                                        .flex_row()
                                                        .gap_3()
                                                        // Provider Dropdown (Anthropic, OpenAI, Google AI)
                                                        .child(
                                                            div()
                                                                .flex_1()
                                                                .flex()
                                                                .flex_col()
                                                                .gap_1()
                                                                .child(div().text_xs().font_weight(gpui::FontWeight::MEDIUM).text_color(rgb(crate::theme::INK_BODY())).child("Provider"))
                                                                .child(
                                                                    div()
                                                                        .id("btn-apikey-prov-dropdown")
                                                                        .flex()
                                                                        .items_center()
                                                                        .justify_between()
                                                                        .px_3()
                                                                        .py_2()
                                                                        .rounded_lg()
                                                                        .bg(rgb(crate::theme::BG_ELEVATED()))
                                                                        .border_1()
                                                                        .border_color(rgb(crate::theme::BORDER_DEFAULT()))
                                                                        .hover(|s| s.border_color(rgb(crate::theme::INK_SUBTLE())))
                                                                        .cursor_pointer()
                                                                        .child(div().text_xs().text_color(rgb(crate::theme::INK_PRIMARY())).child(prov_name))
                                                                        .child(div().text_xs().text_color(rgb(crate::theme::INK_MUTED())).child("▾"))
                                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                                            this.ai_provider_menu_open = !this.ai_provider_menu_open;
                                                                            cx.notify();
                                                                        }))
                                                                )
                                                                .when(self.ai_provider_menu_open, |menu| menu.child(
                                                                    div().flex().flex_col().p_1().rounded_lg().border_1().border_color(rgb(crate::theme::BORDER_DEFAULT()))
                                                                        .children(["Anthropic", "OpenAI", "Google AI"].iter().enumerate().map(|(index, label)|
                                                                            div().id(("api-provider-choice", index)).px_3().py_2().cursor_pointer()
                                                                                .text_color(rgb(crate::theme::INK_PRIMARY())).hover(|s| s.bg(rgb(crate::theme::BG_ACTIVE_ROW())))
                                                                                .child(*label).on_click(cx.listener(move |this, _, _, cx| {
                                                                                    if this.ai_apikey_provider != index { this.ai_apikey_key.clear(); this.ai_key_revealed = false; }
                                                                                    this.ai_apikey_provider = index;
                                                                                    this.ai_provider_menu_open = false;
                                                                                    cx.notify();
                                                                                })))))
                                                                )
                                                        )
                                                        // Teammate name input
                                                        .child(
                                                            div()
                                                                .flex_1()
                                                                .flex()
                                                                .flex_col()
                                                                .gap_1()
                                                                .child(div().text_xs().font_weight(gpui::FontWeight::MEDIUM).text_color(rgb(crate::theme::INK_BODY())).child("Teammate name"))
                                                                .child(
                                                                    div()
                                                                        .id("btn-apikey-name-box")
                                                                        .flex()
                                                                        .items_center()
                                                                        .justify_between()
                                                                        .px_3()
                                                                        .py_2()
                                                                        .rounded_lg()
                                                                        .bg(rgb(crate::theme::BG_ELEVATED()))
                                                                        .border_1()
                                                                        .border_color(if is_name_active { rgb(crate::theme::ACCENT_PRIMARY()) } else { rgb(crate::theme::BORDER_DEFAULT()) })
                                                                        .hover(|s| s.border_color(rgb(crate::theme::INK_SUBTLE())))
                                                                        .cursor_text()
                                                                        .child(
                                                                            div()
                                                                                .flex()
                                                                                .items_center()
                                                                                .child(
                                                                                    div()
                                                                                        .text_xs()
                                                                                        .text_color(if this_name.is_empty() { rgb(crate::theme::INK_SUBTLE()) } else { rgb(crate::theme::INK_PRIMARY()) })
                                                                                        .child(if this_name.is_empty() { "Name your teammate...".to_string() } else { this_name.clone() })
                                                                                )
                                                                                .when(is_name_active, |c| c.child(div().text_xs().text_color(rgb(crate::theme::ACCENT_INK())).child("▎")))
                                                                        )
                                                                        .on_click(cx.listener(|this, _, window, cx| {
                                                                            this.active_input_field = ActiveInputField::ModalTeammateName;
                                                                            window.focus(&this.focus_handle);
                                                                            cx.notify();
                                                                        }))
                                                                )
                                                        )
                                                )
                                                // API key input
                                                .child(
                                                    div()
                                                        .flex()
                                                        .flex_col()
                                                        .gap_1()
                                                        .child(div().text_xs().font_weight(gpui::FontWeight::MEDIUM).text_color(rgb(crate::theme::INK_BODY())).child("API key"))
                                                        .child(
                                                            div()
                                                                .id("btn-paste-api-key")
                                                                .flex()
                                                                .items_center()
                                                                .justify_between()
                                                                .px_3()
                                                                .py_2()
                                                                .rounded_lg()
                                                                .bg(rgb(crate::theme::BG_ELEVATED()))
                                                                .border_1()
                                                                .border_color(if is_key_active { rgb(crate::theme::ACCENT_PRIMARY()) } else { rgb(crate::theme::BORDER_DEFAULT()) })
                                                                .hover(|s| s.border_color(rgb(crate::theme::INK_SUBTLE())))
                                                                .cursor_text()
                                                                .child(
                                                                    div()
                                                                        .flex_1()
                                                                        .flex()
                                                                        .items_center()
                                                                        .child(
                                                                            div()
                                                                                .text_xs()
                                                                                .text_color(if key_val.is_empty() { rgb(crate::theme::INK_SUBTLE()) } else { rgb(crate::theme::INK_PRIMARY()) })
                                                                                .child(key_display)
                                                                        )
                                                                        .when(is_key_active, |c| c.child(div().text_xs().text_color(rgb(crate::theme::ACCENT_INK())).child("▎")))
                                                                )
                                                                .child(
                                                                    div()
                                                                        .id("btn-toggle-eye")
                                                                        .cursor_pointer()
                                                                        .p_1()
                                                                        .hover(|s| s.bg(rgb(crate::theme::BG_SUBTLE())))
                                                                        .rounded_md()
                                                                        .text_xs()
                                                                        .text_color(if self.ai_key_revealed { rgb(crate::theme::ACCENT_INK()) } else { rgb(crate::theme::INK_SUBTLE()) })
                                                                        .child("👁")
                                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                                            this.ai_key_revealed = !this.ai_key_revealed;
                                                                            cx.notify();
                                                                        }))
                                                                )
                                                                .on_click(cx.listener(|this, _, window, cx| {
                                                                    this.active_input_field = ActiveInputField::ModalApiKey;
                                                                    window.focus(&this.focus_handle);
                                                                    cx.notify();
                                                                }))
                                                        )
                                                )
                                                .child(div().text_xs().text_color(rgb(crate::theme::INK_SUBTLE())).child("Your key is private and is never shown in the conversation."))
                                                // Footer
                                                .child(
                                                    div()
                                                        .flex()
                                                        .items_center()
                                                        .justify_between()
                                                        .pt_2()
                                                        .child(
                                                            div()
                                                                .flex()
                                                                .flex_col()
                                                                .child(div().text_xs().font_weight(gpui::FontWeight::MEDIUM).text_color(rgb(crate::theme::INK_BODY())).child("🔒 Access to this room only"))
                                                                .child(div().text_xs().text_color(rgb(crate::theme::INK_SUBTLE())).child("You control when your AI responds."))
                                                        )
                                                        .child(
                                                            div()
                                                                .flex()
                                                                .items_center()
                                                                .gap_2()
                                                                .child(
                                                                    div()
                                                                        .id("btn-cancel-apikey")
                                                                        .px_4()
                                                                        .py_2()
                                                                        .rounded_lg()
                                                                        .border_1()
                                                                        .border_color(rgb(crate::theme::BORDER_DEFAULT()))
                                                                        .hover(|s| s.bg(rgb(crate::theme::BG_CARD_SUBTLE())))
                                                                        .cursor_pointer()
                                                                        .text_xs()
                                                                        .font_weight(gpui::FontWeight::MEDIUM)
                                                                        .text_color(rgb(crate::theme::INK_BODY()))
                                                                        .child("Cancel")
                                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                                            this.active_modal = ActiveModal::None;
                                                                            cx.notify();
                                                                        }))
                                                                )
                                                                .child(
                                                                    div()
                                                                        .id("btn-validate-key")
                                                                        .px_5()
                                                                        .py_2()
                                                                        .rounded_lg()
                                                                        .bg(rgb(crate::theme::ACCENT_PRIMARY()))
                                                                        .hover(|s| s.bg(rgb(crate::theme::ACCENT_PRIMARY_HOVER())))
                                                                        .cursor_pointer()
                                                                        .text_xs()
                                                                        .font_weight(gpui::FontWeight::BOLD)
                                                                        .text_color(rgb(crate::theme::ACCENT_ON_PRIMARY()))
                                                                        .child("Validate key")
                                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                                            if this.ai_apikey_name.trim().is_empty() {
                                                                                this.set_toast("Enter a teammate name.");
                                                                            } else if this.ai_apikey_key.trim().is_empty() {
                                                                                this.set_toast("Enter your provider API key.");
                                                                            } else {
                                                                                this.set_toast("Provider API validation is not connected yet. No teammate was added and your key was not sent.");
                                                                            }
                                                                            cx.notify();
                                                                        }))
                                                                )
                                                        )
                                                )
                                        })
                                        // TAB 3: Extensible Local Model Endpoint Configuration & Discovery (Phase 3)
                                        .when(cur_ai_tab == AiSubTab::LocalEndpoint, |body| {
                                            use crate::local_models::{ALL_LOCAL_PRESETS, LocalProtocol};
                                            let active_f = self.active_input_field;
                                            let is_ep_active = active_f == ActiveInputField::ModalLocalEndpointUrl;
                                            let is_host_active = active_f == ActiveInputField::ModalLocalHost;
                                            let is_port_active = active_f == ActiveInputField::ModalLocalPort;
                                            let is_path_active = active_f == ActiveInputField::ModalLocalPath;
                                            let is_model_active = active_f == ActiveInputField::ModalLocalModelId;
                                            let is_filter_active = active_f == ActiveInputField::ModalLocalModelFilter;
                                            let is_name_active = active_f == ActiveInputField::ModalLocalTeammateName;
                                            let is_desc_active = active_f == ActiveInputField::ModalLocalDescription;
                                            let is_ctx_active = active_f == ActiveInputField::ModalLocalContextLength;
                                            let is_key_active = active_f == ActiveInputField::ModalLocalApiKey;

                                            let ep_val = self.ai_local_endpoint.clone();
                                            let model_val = self.ai_local_model.clone();
                                            let filter_val = self.ai_local_model_filter.clone();
                                            let filter_lower = filter_val.trim().to_lowercase();
                                            let name_val = self.ai_local_name.clone();
                                            let desc_val = self.ai_local_desc.clone();
                                            let ctx_val = self.ai_local_ctx_input.clone();
                                            let key_masked = if self.ai_local_api_key.is_empty() {
                                                String::new()
                                            } else if self.ai_local_api_key_visible {
                                                self.ai_local_api_key.clone()
                                            } else {
                                                "•".repeat(self.ai_local_api_key.chars().count().min(28))
                                            };
                                            let proto = self.ai_local_protocol;
                                            let caps = self.ai_local_caps.clone();
                                            let discovered: Vec<_> = self
                                                .ai_local_discovered_models
                                                .iter()
                                                .filter(|m| {
                                                    filter_lower.is_empty()
                                                        || m.id.to_lowercase().contains(&filter_lower)
                                                        || m.display_name.to_lowercase().contains(&filter_lower)
                                                })
                                                .cloned()
                                                .collect();
                                            let probe_busy = self.ai_local_probe_in_flight;
                                            let probe_status = self.ai_local_probe_status.clone();
                                            let probe_err = self.ai_local_probe_error.clone();
                                            let connect_err = self.ai_local_connect_error.clone();
                                            let connected_profiles = self.connected_local_models.clone();
                                            let room_parts = self.participants.clone();

                                            body
                                                .child(
                                                    div()
                                                        .flex()
                                                        .items_center()
                                                        .justify_between()
                                                        .child(
                                                            div()
                                                                .flex()
                                                                .flex_col()
                                                                .gap_0p5()
                                                                .child(div().text_sm().font_weight(gpui::FontWeight::BOLD).text_color(rgb(crate::theme::INK_PRIMARY())).child("Connect Local Model Endpoint"))
                                                                .child(div().text_xs().text_color(rgb(crate::theme::INK_MUTED())).child("Ollama, LM Studio, llama.cpp, vLLM, LocalAI, Sovereign RTX, or any OpenAI-compatible local server."))
                                                        )
                                                        .child(
                                                            div()
                                                                .id("btn-local-refresh-probe")
                                                                .cursor_pointer()
                                                                .px_3()
                                                                .py_1p5()
                                                                .rounded_lg()
                                                                .bg(rgb(crate::theme::ACCENT_SOFT_BG()))
                                                                .border_1()
                                                                .border_color(rgb(crate::theme::STATUS_READY_BORDER()))
                                                                .hover(|s| s.bg(rgb(crate::theme::ACCENT_SOFT_BG())))
                                                                .text_xs()
                                                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                                                .text_color(rgb(crate::theme::ACCENT_INK()))
                                                                .child(if probe_busy { "Testing..." } else { "⚡ Test Connection" })
                                                                .on_click(cx.listener(|this, _, _, cx| {
                                                                    this.trigger_local_endpoint_probe(cx);
                                                                })),
                                                        ),
                                                )
                                                // Provider Presets Grid (7 options including Custom Local Endpoint)
                                                .child(
                                                    div()
                                                        .flex()
                                                        .flex_wrap()
                                                        .gap_1p5()
                                                        .children(ALL_LOCAL_PRESETS.iter().enumerate().map(|(idx, preset)| {
                                                            let spec = preset.spec();
                                                            let active = local_preset == idx;
                                                            div()
                                                                .id(("preset-local-idx", idx))
                                                                .px_2p5()
                                                                .py_1()
                                                                .rounded_md()
                                                                .cursor_pointer()
                                                                .bg(if active { rgb(crate::theme::ACCENT_PRIMARY()) } else { rgb(crate::theme::BG_SUBTLE()) })
                                                                .border_1()
                                                                .border_color(if active { rgb(crate::theme::ACCENT_PRIMARY()) } else { rgb(crate::theme::BORDER_SUBTLE()) })
                                                                .hover(|s| s.bg(if active { rgb(crate::theme::ACCENT_PRIMARY()) } else { rgb(crate::theme::BORDER_SUBTLE()) }))
                                                                .text_xs()
                                                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                                                .text_color(if active { rgb(crate::theme::ACCENT_ON_PRIMARY()) } else { rgb(crate::theme::INK_BODY()) })
                                                                .child(spec.display_name)
                                                                .on_click(cx.listener(move |this, _, window, cx| {
                                                                    this.select_local_preset(idx, cx);
                                                                    window.focus(&this.focus_handle);
                                                                }))
                                                        })),
                                                )
                                                // Protocol Selector + Host/Port/Path Toggle + Allow Non-Loopback
                                                .child(
                                                    div()
                                                        .flex()
                                                        .flex_wrap()
                                                        .items_center()
                                                        .justify_between()
                                                        .gap_2()
                                                        .child(
                                                            div()
                                                                .flex()
                                                                .items_center()
                                                                .gap_1p5()
                                                                .child(div().text_xs().font_weight(gpui::FontWeight::MEDIUM).text_color(rgb(crate::theme::INK_SECONDARY())).child("Protocol:"))
                                                                .child(
                                                                    div()
                                                                        .id("btn-proto-ollama")
                                                                        .cursor_pointer()
                                                                        .px_2p5()
                                                                        .py_1()
                                                                        .rounded_md()
                                                                        .bg(if proto == LocalProtocol::OllamaNative { rgb(crate::theme::BG_ACTIVE_ROW()) } else { rgb(crate::theme::BG_CARD_SUBTLE()) })
                                                                        .border_1()
                                                                        .border_color(if proto == LocalProtocol::OllamaNative { rgb(crate::theme::ACCENT_PRIMARY()) } else { rgb(crate::theme::BORDER_DEFAULT()) })
                                                                        .text_xs()
                                                                        .font_weight(gpui::FontWeight::SEMIBOLD)
                                                                        .text_color(rgb(crate::theme::INK_PRIMARY()))
                                                                        .child("Ollama Native")
                                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                                            this.ai_local_protocol = LocalProtocol::OllamaNative;
                                                                            cx.notify();
                                                                        })),
                                                                )
                                                                .child(
                                                                    div()
                                                                        .id("btn-proto-openai")
                                                                        .cursor_pointer()
                                                                        .px_2p5()
                                                                        .py_1()
                                                                        .rounded_md()
                                                                        .bg(if proto == LocalProtocol::OpenAiCompatible { rgb(crate::theme::BG_ACTIVE_ROW()) } else { rgb(crate::theme::BG_CARD_SUBTLE()) })
                                                                        .border_1()
                                                                        .border_color(if proto == LocalProtocol::OpenAiCompatible { rgb(crate::theme::ACCENT_PRIMARY()) } else { rgb(crate::theme::BORDER_DEFAULT()) })
                                                                        .text_xs()
                                                                        .font_weight(gpui::FontWeight::SEMIBOLD)
                                                                        .text_color(rgb(crate::theme::INK_PRIMARY()))
                                                                        .child("OpenAI-Compatible")
                                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                                            this.ai_local_protocol = LocalProtocol::OpenAiCompatible;
                                                                            cx.notify();
                                                                        })),
                                                                ),
                                                        )
                                                        .child(
                                                            div()
                                                                .flex()
                                                                .items_center()
                                                                .gap_1p5()
                                                                .child(
                                                                    div()
                                                                        .id("btn-toggle-local-split")
                                                                        .cursor_pointer()
                                                                        .px_2()
                                                                        .py_1()
                                                                        .rounded_md()
                                                                        .bg(if self.ai_local_url_split_mode { rgb(crate::theme::STATUS_INFO_BG()) } else { rgb(crate::theme::BG_SUBTLE()) })
                                                                        .text_xs()
                                                                        .text_color(rgb(crate::theme::INK_BODY()))
                                                                        .child("Host / Port / Path")
                                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                                            this.ai_local_url_split_mode = !this.ai_local_url_split_mode;
                                                                            this.sync_local_parts_from_url();
                                                                            cx.notify();
                                                                        })),
                                                                )
                                                                .child(
                                                                    div()
                                                                        .id("btn-toggle-local-remote")
                                                                        .cursor_pointer()
                                                                        .px_2()
                                                                        .py_1()
                                                                        .rounded_md()
                                                                        .bg(if self.ai_local_allow_remote { rgb(crate::theme::STATUS_WARN_BG()) } else { rgb(crate::theme::BG_SUBTLE()) })
                                                                        .text_xs()
                                                                        .text_color(if self.ai_local_allow_remote { rgb(crate::theme::STATUS_WARN_INK()) } else { rgb(crate::theme::INK_MUTED()) })
                                                                        .child(if self.ai_local_allow_remote { "✓ LAN Allowed" } else { "Loopback Only" })
                                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                                            this.ai_local_allow_remote = !this.ai_local_allow_remote;
                                                                            cx.notify();
                                                                        })),
                                                                ),
                                                        ),
                                                )
                                                // Full Endpoint URL Input
                                                .child(
                                                    div()
                                                        .flex()
                                                        .flex_col()
                                                        .gap_1()
                                                        .child(div().text_xs().font_weight(gpui::FontWeight::MEDIUM).text_color(rgb(crate::theme::INK_BODY())).child("Endpoint URL (supports localhost, 127.0.0.1, [::1], custom port & path)"))
                                                        .child(
                                                            div()
                                                                .id("input-modal-local-endpoint-url")
                                                                .flex()
                                                                .items_center()
                                                                .px_3()
                                                                .py_2()
                                                                .rounded_lg()
                                                                .bg(rgb(crate::theme::BG_ELEVATED()))
                                                                .border_1()
                                                                .border_color(if is_ep_active { rgb(crate::theme::ACCENT_PRIMARY()) } else { rgb(crate::theme::BORDER_DEFAULT()) })
                                                                .hover(|s| s.border_color(rgb(crate::theme::INK_SUBTLE())))
                                                                .cursor_text()
                                                                .child(
                                                                    div()
                                                                        .flex_1()
                                                                        .text_xs()
                                                                        .text_color(if ep_val.is_empty() { rgb(crate::theme::INK_SUBTLE()) } else { rgb(crate::theme::INK_PRIMARY()) })
                                                                        .child(if ep_val.is_empty() { "http://127.0.0.1:8080".to_string() } else { ep_val.clone() }),
                                                                )
                                                                .when(is_ep_active, |c| c.child(div().text_xs().text_color(rgb(crate::theme::ACCENT_INK())).child("▎")))
                                                                .on_click(cx.listener(|this, _, window, cx| {
                                                                    this.active_input_field = ActiveInputField::ModalLocalEndpointUrl;
                                                                    window.focus(&this.focus_handle);
                                                                    cx.notify();
                                                                })),
                                                        ),
                                                )
                                                // Optional Configurable Host / Port / Base Path Breakdown
                                                .when(self.ai_local_url_split_mode, |b| {
                                                    b.child(
                                                        div()
                                                            .flex()
                                                            .gap_2()
                                                            .child(
                                                                div()
                                                                    .flex_1()
                                                                    .flex()
                                                                    .flex_col()
                                                                    .gap_1()
                                                                    .child(div().text_xs().text_color(rgb(crate::theme::INK_MUTED())).child("Hostname / IP"))
                                                                    .child(
                                                                        div()
                                                                            .id("input-local-host")
                                                                            .px_2p5()
                                                                            .py_1p5()
                                                                            .rounded_lg()
                                                                            .bg(rgb(crate::theme::BG_CARD_SUBTLE()))
                                                                            .border_1()
                                                                            .border_color(if is_host_active { rgb(crate::theme::ACCENT_PRIMARY()) } else { rgb(crate::theme::BORDER_DEFAULT()) })
                                                                            .cursor_text()
                                                                            .text_xs()
                                                                            .child(if self.ai_local_host.is_empty() { "127.0.0.1".into() } else if is_host_active { format!("{}▎", self.ai_local_host) } else { self.ai_local_host.clone() })
                                                                            .on_click(cx.listener(|this, _, window, cx| {
                                                                                this.active_input_field = ActiveInputField::ModalLocalHost;
                                                                                window.focus(&this.focus_handle);
                                                                                cx.notify();
                                                                            })),
                                                                    ),
                                                            )
                                                            .child(
                                                                div()
                                                                    .w(px(96.0))
                                                                    .flex()
                                                                    .flex_col()
                                                                    .gap_1()
                                                                    .child(div().text_xs().text_color(rgb(crate::theme::INK_MUTED())).child("Port"))
                                                                    .child(
                                                                        div()
                                                                            .id("input-local-port")
                                                                            .px_2p5()
                                                                            .py_1p5()
                                                                            .rounded_lg()
                                                                            .bg(rgb(crate::theme::BG_CARD_SUBTLE()))
                                                                            .border_1()
                                                                            .border_color(if is_port_active { rgb(crate::theme::ACCENT_PRIMARY()) } else { rgb(crate::theme::BORDER_DEFAULT()) })
                                                                            .cursor_text()
                                                                            .text_xs()
                                                                            .child(if self.ai_local_port.is_empty() { "11434".into() } else if is_port_active { format!("{}▎", self.ai_local_port) } else { self.ai_local_port.clone() })
                                                                            .on_click(cx.listener(|this, _, window, cx| {
                                                                                this.active_input_field = ActiveInputField::ModalLocalPort;
                                                                                window.focus(&this.focus_handle);
                                                                                cx.notify();
                                                                            })),
                                                                    ),
                                                            )
                                                            .child(
                                                                div()
                                                                    .flex_1()
                                                                    .flex()
                                                                    .flex_col()
                                                                    .gap_1()
                                                                    .child(div().text_xs().text_color(rgb(crate::theme::INK_MUTED())).child("API Base Path (Optional)"))
                                                                    .child(
                                                                        div()
                                                                            .id("input-local-path")
                                                                            .px_2p5()
                                                                            .py_1p5()
                                                                            .rounded_lg()
                                                                            .bg(rgb(crate::theme::BG_CARD_SUBTLE()))
                                                                            .border_1()
                                                                            .border_color(if is_path_active { rgb(crate::theme::ACCENT_PRIMARY()) } else { rgb(crate::theme::BORDER_DEFAULT()) })
                                                                            .cursor_text()
                                                                            .text_xs()
                                                                            .child(if self.ai_local_path.is_empty() { "/v1".into() } else if is_path_active { format!("{}▎", self.ai_local_path) } else { self.ai_local_path.clone() })
                                                                            .on_click(cx.listener(|this, _, window, cx| {
                                                                                this.active_input_field = ActiveInputField::ModalLocalPath;
                                                                                window.focus(&this.focus_handle);
                                                                                cx.notify();
                                                                            })),
                                                                    ),
                                                            ),
                                                    )
                                                })
                                                // Probe Status / Error Feedback & Clear Lifecycle Stages
                                                .child({
                                                    let server_ok = probe_err.is_none()
                                                        && (probe_status
                                                            .as_deref()
                                                            .map(|s| s.starts_with("Connected"))
                                                            .unwrap_or(false)
                                                            || !self.ai_local_discovered_models.is_empty());
                                                    let disc_cnt = self.ai_local_discovered_models.len();
                                                    let model_selected = !model_val.trim().is_empty();
                                                    let model_tested = model_selected
                                                        && self.ai_local_tested_model_id.as_deref() == Some(model_val.trim());
                                                    let norm_ep = crate::local_models::validate_and_normalize_endpoint_url(
                                                        &ep_val,
                                                        self.ai_local_allow_remote,
                                                    )
                                                    .ok()
                                                    .map(|n| n.base_url);
                                                    let matched_prof_id = connected_profiles
                                                        .iter()
                                                        .find(|prof| {
                                                            prof.model_id == model_val.trim()
                                                                && norm_ep.as_deref().map(|u| u == prof.endpoint_url).unwrap_or(false)
                                                        })
                                                        .map(|prof| prof.id.clone());
                                                    let model_connected = matched_prof_id.is_some();
                                                    let added_to_room = room_parts.iter().any(|rp| {
                                                        matched_prof_id.as_deref() == Some(rp.id.as_str())
                                                            || (model_selected
                                                                && rp.provider_model.starts_with("Local:")
                                                                && rp.provider_model.contains(model_val.trim()))
                                                    });

                                                    let stage_pill = |label: String, done: bool| {
                                                        crate::theme::compact_badge(
                                                            &format!("{} {}", if done { "✓" } else { "○" }, label),
                                                            if done { crate::theme::ACCENT_SOFT_BG() } else { crate::theme::BG_SUBTLE() },
                                                            if done { crate::theme::ACCENT_INK() } else { crate::theme::INK_MUTED() },
                                                            Some(if done { crate::theme::ACCENT_SOFT_BORDER() } else { crate::theme::BORDER_SUBTLE() }),
                                                        )
                                                    };

                                                    div()
                                                        .id("local-stage-lifecycle")
                                                        .flex()
                                                        .flex_wrap()
                                                        .items_center()
                                                        .gap_1p5()
                                                        .p_2()
                                                        .rounded_lg()
                                                        .bg(rgb(crate::theme::BG_CARD_SUBTLE()))
                                                        .border_1()
                                                        .border_color(rgb(crate::theme::BORDER_HAIRLINE()))
                                                        .child(stage_pill("Server connected".into(), server_ok))
                                                        .child(stage_pill(
                                                            if disc_cnt > 0 { format!("{} discovered", disc_cnt) } else { "Model discovered".into() },
                                                            disc_cnt > 0,
                                                        ))
                                                        .child(stage_pill("Model selected".into(), model_selected))
                                                        .child(stage_pill("Model tested".into(), model_tested))
                                                        .child(stage_pill("Model connected".into(), model_connected))
                                                        .child(stage_pill("Added to room".into(), added_to_room))
                                                })
                                                .when_some(probe_err, |b, err| {
                                                    b.child(div().px_3().py_1p5().rounded_lg().bg(rgb(crate::theme::STATUS_DANGER_BG())).border_1().border_color(rgb(crate::theme::STATUS_DANGER_BORDER())).text_xs().text_color(rgb(crate::theme::STATUS_DANGER_INK())).child(err))
                                                })
                                                .when_some(probe_status, |b, st| {
                                                    b.child(div().px_3().py_1p5().rounded_lg().bg(rgb(crate::theme::ACCENT_SOFT_BG())).border_1().border_color(rgb(crate::theme::ACCENT_SOFT_BORDER())).text_xs().text_color(rgb(crate::theme::ACCENT_INK())).child(st))
                                                })
                                                // Discovered Models Filter & Selectable List
                                                .when(!self.ai_local_discovered_models.is_empty(), |b| {
                                                    b.child(
                                                        div()
                                                            .flex()
                                                            .flex_col()
                                                            .gap_1p5()
                                                            .p_2()
                                                            .rounded_xl()
                                                            .bg(rgb(crate::theme::BG_CARD_SUBTLE()))
                                                            .border_1()
                                                            .border_color(rgb(crate::theme::BORDER_SUBTLE()))
                                                            .child(
                                                                div()
                                                                    .flex()
                                                                    .items_center()
                                                                    .justify_between()
                                                                    .gap_2()
                                                                    .child(div().text_xs().font_weight(gpui::FontWeight::BOLD).text_color(rgb(crate::theme::INK_SECONDARY())).child(format!("Discovered Models ({})", discovered.len())))
                                                                    .child(
                                                                        div()
                                                                            .id("input-local-model-filter")
                                                                            .w(px(180.0))
                                                                            .px_2()
                                                                            .py_1()
                                                                            .rounded_md()
                                                                            .bg(rgb(crate::theme::BG_ELEVATED()))
                                                                            .border_1()
                                                                            .border_color(if is_filter_active { rgb(crate::theme::ACCENT_PRIMARY()) } else { rgb(crate::theme::BORDER_DEFAULT()) })
                                                                            .cursor_text()
                                                                            .text_xs()
                                                                            .text_color(if filter_val.is_empty() { rgb(crate::theme::INK_SUBTLE()) } else { rgb(crate::theme::INK_PRIMARY()) })
                                                                            .child(if filter_val.is_empty() { "Filter models...".into() } else if is_filter_active { format!("{}▎", filter_val) } else { filter_val.clone() })
                                                                            .on_click(cx.listener(|this, _, window, cx| {
                                                                                this.active_input_field = ActiveInputField::ModalLocalModelFilter;
                                                                                window.focus(&this.focus_handle);
                                                                                cx.notify();
                                                                            })),
                                                                    ),
                                                            )
                                                            .child(
                                                                div()
                                                                    .id("local-discovered-list")
                                                                    .max_h(px(110.0))
                                                                    .overflow_y_scroll()
                                                                    .flex()
                                                                    .flex_wrap()
                                                                    .gap_1p5()
                                                                    .children(discovered.into_iter().enumerate().map(|(m_idx, m)| {
                                                                        let mid = m.id.clone();
                                                                        let selected = model_val == mid;
                                                                        let mut meta_tags = Vec::new();
                                                                        if let Some(ps) = m.parameter_size {
                                                                            meta_tags.push(ps);
                                                                        }
                                                                        if m.capabilities.vision {
                                                                            meta_tags.push("Vision".into());
                                                                        } else if m.capabilities.vision_probed == Some(false) {
                                                                            meta_tags.push("Text-only".into());
                                                                        }
                                                                        if !m.loaded_instances.is_empty() {
                                                                            meta_tags.push("Loaded".into());
                                                                        }
                                                                        let label = if meta_tags.is_empty() {
                                                                            m.id.clone()
                                                                        } else {
                                                                            format!("{} [{}]", m.id, meta_tags.join(" · "))
                                                                        };
                                                                        div()
                                                                            .id(("local-discovered-m", m_idx))
                                                                            .cursor_pointer()
                                                                            .px_2p5()
                                                                            .py_1()
                                                                            .rounded_md()
                                                                            .bg(if selected { rgb(crate::theme::ACCENT_PRIMARY()) } else { rgb(crate::theme::BG_ELEVATED()) })
                                                                            .border_1()
                                                                            .border_color(if selected { rgb(crate::theme::ACCENT_PRIMARY()) } else { rgb(crate::theme::BORDER_DEFAULT()) })
                                                                            .text_xs()
                                                                            .text_color(if selected { rgb(crate::theme::ACCENT_ON_PRIMARY()) } else { rgb(crate::theme::INK_BODY()) })
                                                                            .child(label)
                                                                            .on_click(cx.listener(move |this, _, window, cx| {
                                                                                this.select_discovered_local_model(&mid, cx);
                                                                                window.focus(&this.focus_handle);
                                                                            }))
                                                                    })),
                                                            ),
                                                    )
                                                })
                                                // Model ID (Manual Always Allowed) & Display Name Row
                                                .child(
                                                    div()
                                                        .flex()
                                                        .flex_row()
                                                        .gap_3()
                                                        .child(
                                                            div()
                                                                .flex_1()
                                                                .flex()
                                                                .flex_col()
                                                                .gap_1()
                                                                .child(div().text_xs().font_weight(gpui::FontWeight::MEDIUM).text_color(rgb(crate::theme::INK_BODY())).child("Model Identifier *"))
                                                                .child(
                                                                    div()
                                                                        .id("input-local-model-id")
                                                                        .flex()
                                                                        .items_center()
                                                                        .px_3()
                                                                        .py_2()
                                                                        .rounded_lg()
                                                                        .bg(rgb(crate::theme::BG_ELEVATED()))
                                                                        .border_1()
                                                                        .border_color(if is_model_active { rgb(crate::theme::ACCENT_PRIMARY()) } else { rgb(crate::theme::BORDER_DEFAULT()) })
                                                                        .cursor_text()
                                                                        .text_xs()
                                                                        .text_color(if model_val.is_empty() { rgb(crate::theme::INK_SUBTLE()) } else { rgb(crate::theme::INK_PRIMARY()) })
                                                                        .child(if model_val.is_empty() { "e.g. qwen2.5:14b or local-model".into() } else if is_model_active { format!("{}▎", model_val) } else { model_val.clone() })
                                                                        .on_click(cx.listener(|this, _, window, cx| {
                                                                            this.active_input_field = ActiveInputField::ModalLocalModelId;
                                                                            window.focus(&this.focus_handle);
                                                                            cx.notify();
                                                                        })),
                                                                ),
                                                        )
                                                        .child(
                                                            div()
                                                                .flex_1()
                                                                .flex()
                                                                .flex_col()
                                                                .gap_1()
                                                                .child(div().text_xs().font_weight(gpui::FontWeight::MEDIUM).text_color(rgb(crate::theme::INK_BODY())).child("Teammate Display Name"))
                                                                .child(
                                                                    div()
                                                                        .id("input-modal-local-teammate-name")
                                                                        .flex()
                                                                        .items_center()
                                                                        .px_3()
                                                                        .py_2()
                                                                        .rounded_lg()
                                                                        .bg(rgb(crate::theme::BG_ELEVATED()))
                                                                        .border_1()
                                                                        .border_color(if is_name_active { rgb(crate::theme::ACCENT_PRIMARY()) } else { rgb(crate::theme::BORDER_DEFAULT()) })
                                                                        .cursor_text()
                                                                        .text_xs()
                                                                        .text_color(if name_val.is_empty() { rgb(crate::theme::INK_SUBTLE()) } else { rgb(crate::theme::INK_PRIMARY()) })
                                                                        .child(if name_val.is_empty() { "Teammate name".into() } else if is_name_active { format!("{}▎", name_val) } else { name_val.clone() })
                                                                        .on_click(cx.listener(|this, _, window, cx| {
                                                                            this.active_input_field = ActiveInputField::ModalLocalTeammateName;
                                                                            window.focus(&this.focus_handle);
                                                                            cx.notify();
                                                                        })),
                                                                ),
                                                        ),
                                                )
                                                // Capabilities, Context Length & Optional API Key
                                                .child(
                                                    div()
                                                        .flex()
                                                        .flex_row()
                                                        .gap_3()
                                                        .child(
                                                            div()
                                                                .flex_1()
                                                                .flex()
                                                                .flex_col()
                                                                .gap_1()
                                                                .child(div().text_xs().font_weight(gpui::FontWeight::MEDIUM).text_color(rgb(crate::theme::INK_BODY())).child("API Key (Optional — Vault Stored)"))
                                                                .child(
                                                                    div()
                                                                        .id("input-local-apikey")
                                                                        .flex()
                                                                        .items_center()
                                                                        .justify_between()
                                                                        .px_3()
                                                                        .py_1p5()
                                                                        .rounded_lg()
                                                                        .bg(rgb(crate::theme::BG_ELEVATED()))
                                                                        .border_1()
                                                                        .border_color(if is_key_active { rgb(crate::theme::ACCENT_PRIMARY()) } else { rgb(crate::theme::BORDER_DEFAULT()) })
                                                                        .cursor_text()
                                                                        .child(
                                                                            div()
                                                                                .text_xs()
                                                                                .text_color(if key_masked.is_empty() { rgb(crate::theme::INK_SUBTLE()) } else { rgb(crate::theme::INK_PRIMARY()) })
                                                                                .child(if key_masked.is_empty() { "Leave blank if local auth disabled".into() } else if is_key_active { format!("{}▎", key_masked) } else { key_masked }),
                                                                        )
                                                                        .child(
                                                                            div()
                                                                                .id("btn-local-key-eye")
                                                                                .cursor_pointer()
                                                                                .px_1()
                                                                                .text_xs()
                                                                                .text_color(if self.ai_local_api_key_visible { rgb(crate::theme::ACCENT_INK()) } else { rgb(crate::theme::INK_SUBTLE()) })
                                                                                .child("👁")
                                                                                .on_click(cx.listener(|this, _, _, cx| {
                                                                                    this.ai_local_api_key_visible = !this.ai_local_api_key_visible;
                                                                                    cx.notify();
                                                                                })),
                                                                        )
                                                                        .on_click(cx.listener(|this, _, window, cx| {
                                                                            this.active_input_field = ActiveInputField::ModalLocalApiKey;
                                                                            window.focus(&this.focus_handle);
                                                                            cx.notify();
                                                                        })),
                                                                ),
                                                        )
                                                        .child(
                                                            div()
                                                                .w(px(130.0))
                                                                .flex()
                                                                .flex_col()
                                                                .gap_1()
                                                                .child(div().text_xs().font_weight(gpui::FontWeight::MEDIUM).text_color(rgb(crate::theme::INK_BODY())).child("Context Length"))
                                                                .child(
                                                                    div()
                                                                        .id("input-local-ctx")
                                                                        .px_3()
                                                                        .py_1p5()
                                                                        .rounded_lg()
                                                                        .bg(rgb(crate::theme::BG_ELEVATED()))
                                                                        .border_1()
                                                                        .border_color(if is_ctx_active { rgb(crate::theme::ACCENT_PRIMARY()) } else { rgb(crate::theme::BORDER_DEFAULT()) })
                                                                        .cursor_text()
                                                                        .text_xs()
                                                                        .child(if ctx_val.is_empty() { "32768".into() } else if is_ctx_active { format!("{}▎", ctx_val) } else { ctx_val })
                                                                        .on_click(cx.listener(|this, _, window, cx| {
                                                                            this.active_input_field = ActiveInputField::ModalLocalContextLength;
                                                                            window.focus(&this.focus_handle);
                                                                            cx.notify();
                                                                        })),
                                                                ),
                                                        ),
                                                )
                                                // Description & Capabilities Checkboxes
                                                .child(
                                                    div()
                                                        .flex()
                                                        .flex_wrap()
                                                        .items_center()
                                                        .justify_between()
                                                        .gap_2()
                                                        .child(
                                                            div()
                                                                .flex_1()
                                                                .min_w(px(180.0))
                                                                .id("input-local-desc")
                                                                .px_3()
                                                                .py_1p5()
                                                                .rounded_lg()
                                                                .bg(rgb(crate::theme::BG_CARD_SUBTLE()))
                                                                .border_1()
                                                                .border_color(if is_desc_active { rgb(crate::theme::ACCENT_PRIMARY()) } else { rgb(crate::theme::BORDER_DEFAULT()) })
                                                                .cursor_text()
                                                                .text_xs()
                                                                .text_color(if desc_val.is_empty() { rgb(crate::theme::INK_SUBTLE()) } else { rgb(crate::theme::INK_PRIMARY()) })
                                                                .child(if desc_val.is_empty() { "Optional role/description...".into() } else if is_desc_active { format!("{}▎", desc_val) } else { desc_val })
                                                                .on_click(cx.listener(|this, _, window, cx| {
                                                                    this.active_input_field = ActiveInputField::ModalLocalDescription;
                                                                    window.focus(&this.focus_handle);
                                                                    cx.notify();
                                                                })),
                                                        )
                                                        .child(
                                                            div()
                                                                .flex()
                                                                .items_center()
                                                                .gap_1()
                                                                .child(cap_pill("cap-stream", "Stream", caps.streaming, cx.listener(|this, _, _, cx| { this.ai_local_caps.streaming = !this.ai_local_caps.streaming; cx.notify(); })))
                                                                .child(cap_pill("cap-tools", "Tools", caps.tools, cx.listener(|this, _, _, cx| { this.ai_local_caps.tools = !this.ai_local_caps.tools; cx.notify(); })))
                                                                .child(cap_pill("cap-vision", "Vision", caps.vision, cx.listener(|this, _, _, cx| { this.ai_local_caps.vision = !this.ai_local_caps.vision; cx.notify(); })))
                                                                .child(cap_pill("cap-think", "Reason", caps.thinking, cx.listener(|this, _, _, cx| { this.ai_local_caps.thinking = !this.ai_local_caps.thinking; cx.notify(); })))
                                                        ),
                                                )
                                                // Connected Local Profiles (Catalog distinct from Current Room Membership)
                                                .when(!connected_profiles.is_empty(), |b| {
                                                    b.child(
                                                        div()
                                                            .flex()
                                                            .flex_col()
                                                            .gap_1()
                                                            .p_2()
                                                            .rounded_xl()
                                                            .bg(rgb(crate::theme::BG_CALLOUT()))
                                                            .border_1()
                                                            .border_color(rgb(crate::theme::BORDER_SUBTLE()))
                                                            .child(div().text_xs().font_weight(gpui::FontWeight::BOLD).text_color(rgb(crate::theme::INK_SECONDARY())).child(format!("Connected Local Models ({})", connected_profiles.len())))
                                                            .children(connected_profiles.into_iter().enumerate().map(|(c_idx, prof)| {
                                                                let pid_add = prof.id.clone();
                                                                let pid_rm = prof.id.clone();
                                                                let in_room = room_parts.iter().any(|p| p.id == pid_add || p.handle.eq_ignore_ascii_case(&prof.handle));
                                                                div()
                                                                    .id(("connected-local-row", c_idx))
                                                                    .flex()
                                                                    .items_center()
                                                                    .justify_between()
                                                                    .px_2()
                                                                    .py_1()
                                                                    .rounded_lg()
                                                                    .bg(rgb(crate::theme::BG_ELEVATED()))
                                                                    .border_1()
                                                                    .border_color(rgb(crate::theme::BORDER_SUBTLE()))
                                                                    .child(
                                                                        div()
                                                                            .flex()
                                                                            .flex_col()
                                                                            .child(div().text_xs().font_weight(gpui::FontWeight::SEMIBOLD).text_color(rgb(crate::theme::INK_PRIMARY())).child(format!("{} • {} ({})", prof.display_name, prof.model_id, prof.handle)))
                                                                            .child(div().text_xs().text_color(rgb(crate::theme::INK_MUTED())).child(format!(
                                                                                "{} • {} • Ctx {} • {} • Conc {}",
                                                                                prof.endpoint_url,
                                                                                prof.status,
                                                                                prof.capabilities.context_length,
                                                                                if prof.capabilities.vision { "Vision✓" } else { "Text-only" },
                                                                                prof.effective_concurrency_limit()
                                                                            ))),
                                                                    )
                                                                    .child(
                                                                        div()
                                                                            .flex()
                                                                            .items_center()
                                                                            .gap_1p5()
                                                                            .child(
                                                                                div()
                                                                                    .id(("btn-local-add-room", c_idx))
                                                                                    .cursor_pointer()
                                                                                    .px_2()
                                                                                    .py_0p5()
                                                                                    .rounded_md()
                                                                                    .bg(if in_room { rgb(crate::theme::ACCENT_SOFT_BG()) } else { rgb(crate::theme::ACCENT_SOFT_BG()) })
                                                                                    .border_1()
                                                                                    .border_color(rgb(crate::theme::STATUS_READY_BORDER()))
                                                                                    .text_xs()
                                                                                    .text_color(rgb(crate::theme::ACCENT_INK()))
                                                                                    .child(if in_room { "✓ In Room" } else { "+ Add to Room" })
                                                                                    .on_click(cx.listener(move |this, _, _, cx| {
                                                                                        this.add_local_profile_to_room(&pid_add, cx);
                                                                                    })),
                                                                            )
                                                                            .child(
                                                                                div()
                                                                                    .id(("btn-local-rm-prof", c_idx))
                                                                                    .cursor_pointer()
                                                                                    .px_1p5()
                                                                                    .py_0p5()
                                                                                    .rounded_md()
                                                                                    .text_xs()
                                                                                    .text_color(rgb(crate::theme::STATUS_DANGER_INK()))
                                                                                    .hover(|s| s.bg(rgb(crate::theme::STATUS_DANGER_BG())))
                                                                                    .child("✕")
                                                                                    .on_click(cx.listener(move |this, _, _, cx| {
                                                                                        this.remove_local_model_profile(&pid_rm, cx);
                                                                                    })),
                                                                            ),
                                                                    )
                                                            })),
                                                    )
                                                })
                                                .when_some(connect_err, |b, err| {
                                                    b.child(div().px_3().py_1p5().rounded_lg().bg(rgb(crate::theme::STATUS_DANGER_BG())).border_1().border_color(rgb(crate::theme::STATUS_DANGER_BORDER())).text_xs().text_color(rgb(crate::theme::STATUS_DANGER_INK())).child(err))
                                                })
                                                // Footer
                                                .child(
                                                    div()
                                                        .flex()
                                                        .items_center()
                                                        .justify_between()
                                                        .pt_1()
                                                        .child(
                                                            div()
                                                                .id("btn-local-add-on-connect")
                                                                .cursor_pointer()
                                                                .flex()
                                                                .items_center()
                                                                .gap_1p5()
                                                                .px_2()
                                                                .py_1()
                                                                .rounded_md()
                                                                .hover(|s| s.bg(rgb(crate::theme::BG_SUBTLE())))
                                                                .text_xs()
                                                                .text_color(rgb(crate::theme::INK_BODY()))
                                                                .child(if self.ai_local_add_to_room_on_connect { "☑ Add to current room on connect" } else { "☐ Connect only (add to room later)" })
                                                                .on_click(cx.listener(|this, _, _, cx| {
                                                                    this.ai_local_add_to_room_on_connect = !this.ai_local_add_to_room_on_connect;
                                                                    cx.notify();
                                                                })),
                                                        )
                                                        .child(
                                                            div()
                                                                .flex()
                                                                .items_center()
                                                                .gap_2()
                                                                .child(
                                                                    div()
                                                                        .id("btn-cancel-local")
                                                                        .px_4()
                                                                        .py_2()
                                                                        .rounded_lg()
                                                                        .border_1()
                                                                        .border_color(rgb(crate::theme::BORDER_DEFAULT()))
                                                                        .hover(|s| s.bg(rgb(crate::theme::BG_CARD_SUBTLE())))
                                                                        .cursor_pointer()
                                                                        .text_xs()
                                                                        .font_weight(gpui::FontWeight::MEDIUM)
                                                                        .text_color(rgb(crate::theme::INK_BODY()))
                                                                        .child("Cancel")
                                                                        .on_click(cx.listener(|this, _, window, cx| {
                                                                            this.active_modal = ActiveModal::None;
                                                                            this.active_input_field = ActiveInputField::ChatMessage;
                                                                            let fh = this.composer_editor.read(cx).focus_handle.clone();
                                                                            window.focus(&fh);
                                                                            cx.notify();
                                                                        })),
                                                                )
                                                                .child(
                                                                    div()
                                                                        .id("btn-connect-local")
                                                                        .px_5()
                                                                        .py_2()
                                                                        .rounded_lg()
                                                                        .bg(rgb(crate::theme::ACCENT_PRIMARY()))
                                                                        .hover(|s| s.bg(rgb(crate::theme::ACCENT_PRIMARY_HOVER())))
                                                                        .cursor_pointer()
                                                                        .text_xs()
                                                                        .font_weight(gpui::FontWeight::BOLD)
                                                                        .text_color(rgb(crate::theme::ACCENT_ON_PRIMARY()))
                                                                        .child("Connect model")
                                                                        .on_click(cx.listener(|this, _, window, cx| {
                                                                            this.connect_local_model(cx);
                                                                            if this.active_modal == ActiveModal::None {
                                                                                let fh = this.composer_editor.read(cx).focus_handle.clone();
                                                                                window.focus(&fh);
                                                                            }
                                                                        })),
                                                                ),
                                                        ),
                                                )
                                        })
                                        // TAB 4: Web Models Frontier Hub
                                        .when(cur_ai_tab == AiSubTab::GodMode, |body| {
                                            struct WebCatalogModel {
                                                id: &'static str,
                                                name: &'static str,
                                                org: &'static str,
                                                tagline: &'static str,
                                                role: &'static str,
                                                icon: &'static str,
                                                icon_bg: gpui::Rgba,
                                                icon_color: gpui::Rgba,
                                                url: &'static str,
                                                is_local_gpu: bool,
                                            }

                                            let catalog: &[WebCatalogModel] = &[
                                                WebCatalogModel {
                                                    id: "gemini",
                                                    name: "Gemini 2.5 Pro",
                                                    org: "Google DeepMind",
                                                    tagline: "Data & analysis · 2M multimodal tokens",
                                                    role: "Data & Analysis",
                                                    icon: "✦",
                                                    icon_bg: rgb(crate::theme::STATUS_INFO_BG()),
                                                    icon_color: rgb(crate::theme::STATUS_INFO_INK()),
                                                    url: "https://gemini.google.com",
                                                    is_local_gpu: false,
                                                },
                                                WebCatalogModel {
                                                    id: "chatgpt",
                                                    name: "ChatGPT (GPT-4.1)",
                                                    org: "OpenAI",
                                                    tagline: "Creative partner · Narrative, coding & execution",
                                                    role: "Creative Partner",
                                                    icon: "⬡",
                                                    icon_bg: rgb(crate::theme::ACCENT_SOFT_BG()),
                                                    icon_color: rgb(crate::theme::ACCENT_INK()),
                                                    url: "https://chatgpt.com",
                                                    is_local_gpu: false,
                                                },
                                                WebCatalogModel {
                                                    id: "claude",
                                                    name: "Claude 3.7 Sonnet",
                                                    org: "Anthropic",
                                                    tagline: "Strategy & research · Deep reasoning engine",
                                                    role: "Strategy & Systems",
                                                    icon: "*",
                                                    icon_bg: rgb(crate::theme::ACCENT_SOFT_BG()),
                                                    icon_color: rgb(crate::theme::ACCENT_INK()),
                                                    url: "https://claude.ai",
                                                    is_local_gpu: false,
                                                },
                                                WebCatalogModel {
                                                    id: "deepseek",
                                                    name: "DeepSeek (V3 / R1)",
                                                    org: "DeepSeek AI",
                                                    tagline: "Open frontier reasoning & algorithmic code generation",
                                                    role: "Algorithmic Reasoning",
                                                    icon: "✦",
                                                    icon_bg: rgb(crate::theme::STATUS_INFO_BG()),
                                                    icon_color: rgb(crate::theme::STATUS_INFO_INK()),
                                                    url: "https://chat.deepseek.com/",
                                                    is_local_gpu: false,
                                                },
                                                WebCatalogModel {
                                                    id: "kimi",
                                                    name: "Kimi",
                                                    org: "Moonshot AI",
                                                    tagline: "200k+ long context document & knowledge synthesis",
                                                    role: "Long-Context Synthesis",
                                                    icon: "★",
                                                    icon_bg: rgb(crate::theme::STATUS_WARN_BG()),
                                                    icon_color: rgb(crate::theme::STATUS_WARN_INK()),
                                                    url: "https://www.kimi.com/",
                                                    is_local_gpu: false,
                                                },
                                                WebCatalogModel {
                                                    id: "zai",
                                                    name: "Zai GLM",
                                                    org: "Z.AI",
                                                    tagline: "Bilingual English & Chinese frontier intelligence",
                                                    role: "Bilingual Polymath",
                                                    icon: "◆",
                                                    icon_bg: rgb(crate::theme::STATUS_READY_BG()),
                                                    icon_color: rgb(crate::theme::STATUS_READY_INK()),
                                                    url: "https://chat.z.ai/",
                                                    is_local_gpu: false,
                                                },
                                                WebCatalogModel {
                                                    id: "grok",
                                                    name: "Grok",
                                                    org: "xAI",
                                                    tagline: "Real-time search, live internet intelligence & truth engine",
                                                    role: "Real-Time Intelligence",
                                                    icon: "𝕏",
                                                    icon_bg: rgb(crate::theme::BG_SUBTLE()),
                                                    icon_color: rgb(crate::theme::INK_PRIMARY()),
                                                    url: "https://grok.com/",
                                                    is_local_gpu: false,
                                                },
                                                WebCatalogModel {
                                                    id: "mistral",
                                                    name: "Mistral (Le Chat)",
                                                    org: "Mistral AI",
                                                    tagline: "European frontier AI · Efficient reasoning & code",
                                                    role: "Frontier Coding",
                                                    icon: "▲",
                                                    icon_bg: rgb(crate::theme::STATUS_WARN_BG()),
                                                    icon_color: rgb(crate::theme::STATUS_WARN_INK()),
                                                    url: "https://chat.mistral.ai/work",
                                                    is_local_gpu: false,
                                                },
                                                WebCatalogModel {
                                                    id: "qwen",
                                                    name: "Qwen AI",
                                                    org: "Alibaba Cloud",
                                                    tagline: "Multimodal polymath · Advanced multilingual reasoning",
                                                    role: "Multimodal Polymath",
                                                    icon: "◎",
                                                    icon_bg: rgb(crate::theme::ACCENT_SOFT_BG()),
                                                    icon_color: rgb(crate::theme::ACCENT_INK()),
                                                    url: "https://chat.qwen.ai/",
                                                    is_local_gpu: false,
                                                },
                                                WebCatalogModel {
                                                    id: "perplexity",
                                                    name: "Perplexity Research",
                                                    org: "Perplexity AI",
                                                    tagline: "Real-time web search · Citations & empirical evidence",
                                                    role: "Empirical Research",
                                                    icon: "🌐",
                                                    icon_bg: rgb(crate::theme::STATUS_INFO_BG()),
                                                    icon_color: rgb(crate::theme::STATUS_INFO_INK()),
                                                    url: "https://www.perplexity.ai/",
                                                    is_local_gpu: false,
                                                },
                                                WebCatalogModel {
                                                    id: "genspark",
                                                    name: "Genspark",
                                                    org: "Genspark AI",
                                                    tagline: "Autonomous multi-agent research & live knowledge sheets",
                                                    role: "Autonomous Research",
                                                    icon: "✨",
                                                    icon_bg: rgb(crate::theme::STATUS_WARN_BG()),
                                                    icon_color: rgb(crate::theme::STATUS_WARN_INK()),
                                                    url: "https://www.genspark.ai/",
                                                    is_local_gpu: false,
                                                },
                                                WebCatalogModel {
                                                    id: "meta",
                                                    name: "Meta AI",
                                                    org: "Meta Llama",
                                                    tagline: "Frontier open intelligence powered by Llama 3.3",
                                                    role: "Open Intelligence",
                                                    icon: "∞",
                                                    icon_bg: rgb(crate::theme::STATUS_INFO_BG()),
                                                    icon_color: rgb(crate::theme::STATUS_INFO_INK()),
                                                    url: "https://www.meta.ai/",
                                                    is_local_gpu: false,
                                                },
                                                WebCatalogModel {
                                                    id: "sovereign",
                                                    name: "Sovereign Rig",
                                                    org: "RTX 5070 Ti",
                                                    tagline: "Local GPU · Ornith-1.0-9B Custom · Zero cloud telemetry",
                                                    role: "Hardware Inference",
                                                    icon: "⚡",
                                                    icon_bg: rgb(crate::theme::STATUS_WARN_BG()),
                                                    icon_color: rgb(crate::theme::STATUS_WARN_INK()),
                                                    url: "",
                                                    is_local_gpu: true,
                                                },
                                            ];

                                            body
                                                .child(
                                                    div()
                                                        .flex()
                                                        .flex_col()
                                                        .gap_0p5()
                                                        .child(
                                                            div()
                                                                .text_sm()
                                                                .font_weight(gpui::FontWeight::BOLD)
                                                                .text_color(rgb(crate::theme::INK_PRIMARY()))
                                                                .child("🌐 Web Models Frontier Hub")
                                                        )
                                                        .child(
                                                            div()
                                                                .text_xs()
                                                                .text_color(rgb(crate::theme::INK_MUTED()))
                                                                .child("Launch isolated browser sessions to authenticate, and add web AI models into this chatroom.")
                                                        )
                                                )
                                                // Scrollable Models List
                                                .child(
                                                    div()
                                                        .id("web-models-scroll-list")
                                                        .flex()
                                                        .flex_col()
                                                        .gap_2()
                                                        .max_h(px(360.0))
                                                        .overflow_y_scroll()
                                                        .children(catalog.iter().enumerate().map(|(idx, item)| {
                                                            let item_id = item.id;
                                                            let is_in_room = self.participants.iter().any(|p| {
                                                                p.display_name.to_lowercase().contains(item_id)
                                                                    || p.handle.to_lowercase().contains(item_id)
                                                                    || (item_id == "sovereign" && p.display_name.contains("Sovereign"))
                                                                    || (item_id == "gemini" && p.display_name == "Orbit")
                                                                    || (item_id == "chatgpt" && p.display_name == "Nova")
                                                                    || (item_id == "claude" && p.display_name == "Atlas")
                                                            });

                                                            let auth_state = if item.is_local_gpu {
                                                                ProviderAuthState::Authenticated
                                                            } else {
                                                                self.provider_auth_states.get(item_id).copied().unwrap_or(ProviderAuthState::Disconnected)
                                                            };
                                                            let is_auth = auth_state.is_authenticated();

                                                            let id_verify = item.id.to_string();
                                                            let id_add = item.id.to_string();
                                                            let url_str = item.url.to_string();
                                                            let model_name = item.name.to_string();
                                                            let model_name_v = item.name.to_string();
                                                            let model_org = item.org.to_string();
                                                            let model_role = item.role.to_string();
                                                            let model_tagline = item.tagline.to_string();
                                                            let is_gpu = item.is_local_gpu;

                                                            let (verify_label, verify_bg, verify_text_color, verify_hover_bg) = match auth_state {
                                                                ProviderAuthState::Authenticated => {
                                                                    if is_gpu {
                                                                        ("✓ Local Active", rgb(crate::theme::ACCENT_SOFT_BG()), rgb(crate::theme::ACCENT_INK()), rgb(crate::theme::STATUS_READY_BORDER()))
                                                                    } else {
                                                                        ("✓ Verified", rgb(crate::theme::ACCENT_SOFT_BG()), rgb(crate::theme::ACCENT_INK()), rgb(crate::theme::STATUS_READY_BORDER()))
                                                                    }
                                                                }
                                                                ProviderAuthState::Authenticating => {
                                                                    ("⏳ Authenticating...", rgb(crate::theme::STATUS_WARN_BG()), rgb(crate::theme::STATUS_WARN_INK()), rgb(crate::theme::STATUS_WARN_BORDER()))
                                                                }
                                                                ProviderAuthState::VerificationPending => {
                                                                    ("⏳ Pending Verification...", rgb(crate::theme::STATUS_WARN_BG()), rgb(crate::theme::STATUS_WARN_INK()), rgb(crate::theme::STATUS_WARN_BORDER()))
                                                                }
                                                                ProviderAuthState::VerifyingSession => {
                                                                    ("⏳ Verifying...", rgb(crate::theme::STATUS_WARN_BG()), rgb(crate::theme::STATUS_WARN_INK()), rgb(crate::theme::STATUS_WARN_BORDER()))
                                                                }
                                                                ProviderAuthState::AuthenticationFailed | ProviderAuthState::Invalid => {
                                                                    ("⚠️ Retry Verification", rgb(crate::theme::STATUS_DANGER_BG()), rgb(crate::theme::STATUS_DANGER_INK()), rgb(crate::theme::STATUS_DANGER_BORDER()))
                                                                }
                                                                ProviderAuthState::SessionExpired => {
                                                                    ("⚠️ Reauth Required", rgb(crate::theme::STATUS_DANGER_BG()), rgb(crate::theme::STATUS_DANGER_INK()), rgb(crate::theme::STATUS_DANGER_BORDER()))
                                                                }
                                                                ProviderAuthState::LoginCancelled => {
                                                                    ("🔑 Login Cancelled · Retry", rgb(crate::theme::BG_SUBTLE()), rgb(crate::theme::INK_BODY()), rgb(crate::theme::BORDER_SUBTLE()))
                                                                }
                                                                ProviderAuthState::Disconnected | ProviderAuthState::LoginRequired => {
                                                                    ("🔑 Login / Verify", rgb(crate::theme::BG_SUBTLE()), rgb(crate::theme::INK_BODY()), rgb(crate::theme::BORDER_SUBTLE()))
                                                                }
                                                            };

                                                            div()
                                                                .flex()
                                                                .items_center()
                                                                .justify_between()
                                                                .gap_2()
                                                                .p_3()
                                                                .rounded_xl()
                                                                .w_full()
                                                                .bg(if is_in_room { rgb(crate::theme::ACCENT_SOFT_BG()) } else { rgb(crate::theme::BG_ELEVATED()) })
                                                                .border_1()
                                                                .border_color(if is_in_room { rgb(crate::theme::ACCENT_PRIMARY()) } else { rgb(crate::theme::BORDER_SUBTLE()) })
                                                                .child(
                                                                    div()
                                                                        .flex_1()
                                                                        .min_w(px(0.0))
                                                                        .flex()
                                                                        .items_center()
                                                                        .gap_3()
                                                                        .child(
                                                                            div()
                                                                                .flex_shrink_0()
                                                                                .flex()
                                                                                .items_center()
                                                                                .justify_center()
                                                                                .size(px(32.0))
                                                                                .rounded_lg()
                                                                                .bg(item.icon_bg)
                                                                                .text_color(item.icon_color)
                                                                                .text_xs()
                                                                                .font_weight(gpui::FontWeight::BOLD)
                                                                                .child(item.icon)
                                                                        )
                                                                        .child(
                                                                            div()
                                                                                .flex_1()
                                                                                .min_w(px(0.0))
                                                                                .flex()
                                                                                .flex_col()
                                                                                .gap_0p5()
                                                                                .child(
                                                                                    div()
                                                                                        .flex()
                                                                                        .items_center()
                                                                                        .gap_2()
                                                                                        .child(div().text_xs().font_weight(gpui::FontWeight::BOLD).text_color(rgb(crate::theme::INK_PRIMARY())).child(item.name))
                                                                                        .child(div().text_xs().font_weight(gpui::FontWeight::MEDIUM).text_color(item.icon_color).child(item.org))
                                                                                )
                                                                                .child(div().text_xs().text_color(rgb(crate::theme::INK_MUTED())).child(item.tagline))
                                                                        )
                                                                )
                                                                .child(
                                                                    div()
                                                                        .flex_shrink_0()
                                                                        .flex()
                                                                        .items_center()
                                                                        .gap_2()
                                                                        .child(
                                                                            div()
                                                                                .id(("btn-verify-model", idx))
                                                                                .px_2p5()
                                                                                .py_1()
                                                                                .rounded_md()
                                                                                .cursor_pointer()
                                                                                .text_xs()
                                                                                .font_weight(gpui::FontWeight::MEDIUM)
                                                                                .bg(verify_bg)
                                                                                .hover(move |s| s.bg(verify_hover_bg))
                                                                                .text_color(verify_text_color)
                                                                                .child(verify_label)
                                                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                                                    if !is_gpu {
                                                                                        if is_auth {
                                                                                            this.post_login_choice_provider = Some((id_verify.clone(), model_name_v.clone()));
                                                                                        } else if matches!(
                                                                                            auth_state,
                                                                                            ProviderAuthState::Authenticating
                                                                                                | ProviderAuthState::VerificationPending
                                                                                                | ProviderAuthState::VerifyingSession
                                                                                                | ProviderAuthState::AuthenticationFailed
                                                                                        ) {
                                                                                            // Trigger live verification check bound strictly to active attempt_id
                                                                                            let attempt_id = format!("att-verify-{}-{}", id_verify, uuid_simple());
                                                                                            this.active_auth_attempts.insert(id_verify.clone(), attempt_id.clone());
                                                                                            this.provider_auth_states.insert(id_verify.clone(), ProviderAuthState::VerifyingSession);
                                                                                            if let Some(tx) = &this.cmd_tx {
                                                                                                let _ = tx.try_send(BackendCommand::VerifyBrowserSession {
                                                                                                    provider: id_verify.clone(),
                                                                                                    attempt_id,
                                                                                                });
                                                                                            }
                                                                                        } else {
                                                                                            // Start new login attempt with fresh attempt_id
                                                                                            let attempt_id = format!("att-{}-{}", id_verify, uuid_simple());
                                                                                            this.active_auth_attempts.insert(id_verify.clone(), attempt_id.clone());
                                                                                            this.provider_auth_states.insert(id_verify.clone(), ProviderAuthState::Authenticating);
                                                                                            if let Some(tx) = &this.cmd_tx {
                                                                                                let _ = tx.try_send(BackendCommand::CreateBrowserSession {
                                                                                                    provider: id_verify.clone(),
                                                                                                    initial_url: Some(url_str.clone()),
                                                                                                    attempt_id,
                                                                                                });
                                                                                            }
                                                                                        }
                                                                                    }
                                                                                    cx.notify();
                                                                                }))
                                                                        )
                                                                        .child(
                                                                            div()
                                                                                .id(("btn-add-room-model", idx))
                                                                                .px_3()
                                                                                .py_1()
                                                                                .rounded_md()
                                                                                .cursor_pointer()
                                                                                .text_xs()
                                                                                .font_weight(gpui::FontWeight::BOLD)
                                                                                .bg(if is_in_room { rgb(crate::theme::BORDER_SUBTLE()) } else if is_auth { rgb(crate::theme::ACCENT_PRIMARY()) } else { rgb(crate::theme::BG_SUBTLE()) })
                                                                                .hover(|s| s.bg(if is_in_room { rgb(crate::theme::BORDER_DEFAULT()) } else if is_auth { rgb(crate::theme::ACCENT_PRIMARY_HOVER()) } else { rgb(crate::theme::BG_SUBTLE()) }))
                                                                                .text_color(if is_in_room { rgb(crate::theme::INK_MUTED()) } else if is_auth { rgb(crate::theme::BG_CANVAS()) } else { rgb(crate::theme::INK_SUBTLE()) })
                                                                                .child(if is_in_room { "✓ In Room" } else if is_auth { "+ Add to Room" } else { "🔒 Locked" })
                                                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                                                    if !is_in_room && !is_auth {
                                                                                        this.toast_message = Some(format!("Authentication required: click 'Login / Verify' to authenticate {}.", model_name));
                                                                                        cx.notify();
                                                                                        return;
                                                                                    }
                                                                                    let existing_match = this.participants.iter().find(|p| {
                                                                                        p.display_name.to_lowercase().contains(&id_add)
                                                                                            || p.handle.to_lowercase().contains(&id_add)
                                                                                            || (id_add == "sovereign" && p.display_name.contains("Sovereign"))
                                                                                            || (id_add == "gemini" && p.display_name == "Orbit")
                                                                                            || (id_add == "chatgpt" && p.display_name == "Nova")
                                                                                            || (id_add == "claude" && p.display_name == "Atlas")
                                                                                    }).cloned();

                                                                                    if let Some(target_rm) = existing_match {
                                                                                        let rm_msg = UiMessage {
                                                                                            id: format!("msg-{}", uuid_simple()),
                                                                                            sender: "System".into(),
                                                                                            sender_type: "SYSTEM".into(),
                                                                                            badge: "SYSTEM".into(),
                                                                                            role_subtitle: "Workspace Update".into(),
                                                                                            text: format!("Removed {} from #{}.", model_name, this.active_room),
                                                                                            timestamp: current_timestamp(),
                    created_at_ms: crate::persistence::now_ms(),
                                                                                            ..Default::default()
                                                                                        };
                                                                                        this.remove_and_persist_participant(&target_rm, Some(rm_msg));
                                                                                    } else {
                                                                                        let new_part_id = format!("agent-{}", uuid_simple());
                                                                                        let new_p = UiParticipant {
                                                                                            id: new_part_id.clone(),
                                                                                            display_name: model_name.clone(),
                                                                                            handle: format!("@{}", id_add),
                                                                                            principal_type: "EXTERNAL_AGENT".into(),
                                                                                            role_title: model_role.clone(),
                                                                                            provider_model: if is_gpu { "RTX 5070 Ti (Local)".into() } else { format!("{} (Web)", model_name) },
                                                                                            is_online: true,
                                                                                        };
                                                                                        let add_msg = UiMessage {
                                                                                            id: format!("msg-{}", uuid_simple()),
                                                                                            sender: "System".into(),
                                                                                            sender_type: "SYSTEM".into(),
                                                                                            badge: "SYSTEM".into(),
                                                                                            role_subtitle: "Web Model Integration".into(),
                                                                                            text: format!("Connected {} into #{}.", model_name, this.active_room),
                                                                                            timestamp: current_timestamp(),
                    created_at_ms: crate::persistence::now_ms(),
                                                                                            items: vec![
                                                                                                ("Provider".into(), model_org.clone()),
                                                                                                ("Capabilities".into(), model_tagline.clone()),
                                                                                            ],
                                                                                            ..Default::default()
                                                                                        };
                                                                                        this.add_or_persist_participant_and_message(new_p, Some(add_msg));
                                                                                        if !is_gpu {
                                                                                            if let Some(tx) = &this.cmd_tx {
                                                                                                let _ = tx.try_send(BackendCommand::BindParticipantProvider {
                                                                                                    provider: id_add.clone(),
                                                                                                    participant_id: new_part_id,
                                                                                                });
                                                                                            }
                                                                                        }
                                                                                    }
                                                                                    cx.notify();
                                                                                }))
                                                                        )
                                                                )
                                                        }))
                                                )
                                                // Footer
                                                .child(
                                                    div()
                                                        .flex()
                                                        .items_center()
                                                        .justify_between()
                                                        .pt_2()
                                                        .child(
                                                            div()
                                                                .flex()
                                                                .flex_col()
                                                                .child(div().text_xs().font_weight(gpui::FontWeight::MEDIUM).text_color(rgb(crate::theme::INK_BODY())).child("🔒 Access to this room only"))
                                                                .child(div().text_xs().text_color(rgb(crate::theme::INK_SUBTLE())).child("You control when your AI responds."))
                                                        )
                                                        .child(
                                                            div()
                                                                .id("btn-done-godmode")
                                                                .px_5()
                                                                .py_2()
                                                                .rounded_lg()
                                                                .bg(rgb(crate::theme::ACCENT_PRIMARY()))
                                                                .hover(|s| s.bg(rgb(crate::theme::ACCENT_PRIMARY_HOVER())))
                                                                .cursor_pointer()
                                                                .text_xs()
                                                                .font_weight(gpui::FontWeight::BOLD)
                                                                .text_color(rgb(crate::theme::ACCENT_ON_PRIMARY()))
                                                                .child("Done")
                                                                .on_click(cx.listener(|this, _, _, cx| {
                                                                    this.active_modal = ActiveModal::None;
                                                                    cx.notify();
                                                                }))
                                                        )
                                                )
                                        })
                                })
                                // STEP 2B: HUMAN TEAMMATE FLOW
                                .when(current_step == InviteStep::HumanTeammate, |card| {
                                    card
                                        .child(
                                            div()
                                                .flex()
                                                .flex_col()
                                                .gap_1()
                                                .child(
                                                    div()
                                                        .text_xl()
                                                        .font_weight(gpui::FontWeight::BOLD)
                                                        .text_color(rgb(crate::theme::INK_PRIMARY()))
                                                        .child("Invite a teammate")
                                                )
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .text_color(rgb(crate::theme::INK_MUTED()))
                                                        .child("Bring a new perspective into the conversation.")
                                                )
                                        )
                                        // Type Selector (AI teammate ○ vs Human ✓)
                                        .child(
                                            div()
                                                .flex()
                                                .flex_row()
                                                .gap_3()
                                                // AI teammate (Inactive)
                                                .child(
                                                    div()
                                                        .id("tab-card-ai-toggle")
                                                        .flex_1()
                                                        .flex()
                                                        .items_center()
                                                        .justify_between()
                                                        .p_3()
                                                        .rounded_xl()
                                                        .bg(rgb(crate::theme::BG_ELEVATED()))
                                                        .border_1()
                                                        .border_color(rgb(crate::theme::BORDER_SUBTLE()))
                                                        .cursor_pointer()
                                                        .hover(|s| s.bg(rgb(crate::theme::BG_CARD_SUBTLE())))
                                                        .child(
                                                            div()
                                                                .flex()
                                                                .items_center()
                                                                .gap_2p5()
                                                                .child(div().text_sm().text_color(rgb(crate::theme::INK_MUTED())).child("✦"))
                                                                .child(
                                                                    div()
                                                                        .flex()
                                                                        .flex_col()
                                                                        .child(div().text_xs().font_weight(gpui::FontWeight::BOLD).text_color(rgb(crate::theme::INK_PRIMARY())).child("AI teammate"))
                                                                        .child(div().text_xs().text_color(rgb(crate::theme::INK_MUTED())).child("Connect an AI to your room"))
                                                                )
                                                        )
                                                        .child(div().text_sm().text_color(rgb(crate::theme::BORDER_DEFAULT())).child("○"))
                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                            this.invite_step = InviteStep::AiTeammate;
                                                            this.ai_subtab = AiSubTab::ProviderAccount;
                                                            cx.notify();
                                                        }))
                                                )
                                                // Human (Active ✓)
                                                .child(
                                                    div()
                                                        .flex_1()
                                                        .flex()
                                                        .items_center()
                                                        .justify_between()
                                                        .p_3()
                                                        .rounded_xl()
                                                        .bg(rgb(crate::theme::ACCENT_SOFT_BG()))
                                                        .border_2()
                                                        .border_color(rgb(crate::theme::ACCENT_PRIMARY()))
                                                        .child(
                                                            div()
                                                                .flex()
                                                                .items_center()
                                                                .gap_2p5()
                                                                .child(div().text_sm().text_color(rgb(crate::theme::ACCENT_INK())).child("👤"))
                                                                .child(
                                                                    div()
                                                                        .flex()
                                                                        .flex_col()
                                                                        .child(div().text_xs().font_weight(gpui::FontWeight::BOLD).text_color(rgb(crate::theme::INK_PRIMARY())).child("Human"))
                                                                        .child(div().text_xs().text_color(rgb(crate::theme::INK_MUTED())).child("Invite people to collaborate"))
                                                                )
                                                        )
                                                        .child(div().text_sm().font_weight(gpui::FontWeight::BOLD).text_color(rgb(crate::theme::ACCENT_PRIMARY())).child("✓"))
                                                )
                                        )
                                        // HOW WOULD YOU LIKE TO INVITE?
                                        .child(
                                            div()
                                                .flex()
                                                .flex_col()
                                                .gap_2()
                                                .child(div().text_xs().font_weight(gpui::FontWeight::BOLD).text_color(rgb(crate::theme::INK_MUTED())).child("HOW WOULD YOU LIKE TO INVITE?"))
                                                .child(
                                                    div()
                                                        .flex()
                                                        .flex_row()
                                                        .gap_2()
                                                        .child(div().id("subtab-email").flex_1().py_2().rounded_lg().cursor_pointer().bg(if cur_human_tab == HumanSubTab::Email { rgb(crate::theme::ACCENT_PRIMARY()) } else { rgb(crate::theme::BG_SUBTLE()) }).text_xs().font_weight(gpui::FontWeight::BOLD).text_color(if cur_human_tab == HumanSubTab::Email { rgb(crate::theme::ACCENT_ON_PRIMARY()) } else { rgb(crate::theme::INK_SECONDARY()) }).flex().justify_center().child("Email").on_click(cx.listener(|this, _, _, cx| { this.human_subtab = HumanSubTab::Email; cx.notify(); })))
                                                        .child(div().id("subtab-link").flex_1().py_2().rounded_lg().cursor_pointer().bg(if cur_human_tab == HumanSubTab::InviteLink { rgb(crate::theme::ACCENT_PRIMARY()) } else { rgb(crate::theme::BG_SUBTLE()) }).text_xs().font_weight(gpui::FontWeight::BOLD).text_color(if cur_human_tab == HumanSubTab::InviteLink { rgb(crate::theme::ACCENT_ON_PRIMARY()) } else { rgb(crate::theme::INK_SECONDARY()) }).flex().justify_center().child("Invite link").on_click(cx.listener(|this, _, _, cx| { this.human_subtab = HumanSubTab::InviteLink; cx.notify(); })))
                                                        .child(div().id("subtab-ws").flex_1().py_2().rounded_lg().cursor_pointer().bg(if cur_human_tab == HumanSubTab::Workspace { rgb(crate::theme::ACCENT_PRIMARY()) } else { rgb(crate::theme::BG_SUBTLE()) }).text_xs().font_weight(gpui::FontWeight::BOLD).text_color(if cur_human_tab == HumanSubTab::Workspace { rgb(crate::theme::ACCENT_ON_PRIMARY()) } else { rgb(crate::theme::INK_SECONDARY()) }).flex().justify_center().child("Workspace").on_click(cx.listener(|this, _, _, cx| { this.human_subtab = HumanSubTab::Workspace; cx.notify(); })))
                                                )
                                        )
                                        // Email tab (User Image 2)
                                        .when(cur_human_tab == HumanSubTab::Email, |body| {
                                            let is_email_active = self.active_input_field == ActiveInputField::ModalHumanEmail;
                                            let this_email = self.human_email.clone();
                                            let this_role = self.human_role.clone();

                                            body
                                                .child(
                                                    div()
                                                        .flex()
                                                        .flex_col()
                                                        .gap_0p5()
                                                        .child(div().text_sm().font_weight(gpui::FontWeight::BOLD).text_color(rgb(crate::theme::INK_PRIMARY())).child("Send an email invitation"))
                                                        .child(div().text_xs().text_color(rgb(crate::theme::INK_MUTED())).child("Invite a colleague to join this conversation."))
                                                )
                                                .child(
                                                    div()
                                                        .flex()
                                                        .flex_row()
                                                        .gap_3()
                                                        // Email Address Box (Interactive & editable)
                                                        .child(
                                                            div()
                                                                .flex_1()
                                                                .flex()
                                                                .flex_col()
                                                                .gap_1()
                                                                .child(div().text_xs().font_weight(gpui::FontWeight::MEDIUM).text_color(rgb(crate::theme::INK_BODY())).child("Email address"))
                                                                .child(
                                                                    div()
                                                                        .id("btn-human-email-input")
                                                                        .flex()
                                                                        .items_center()
                                                                        .justify_between()
                                                                        .px_3()
                                                                        .py_2()
                                                                        .rounded_lg()
                                                                        .bg(rgb(crate::theme::BG_ELEVATED()))
                                                                        .border_1()
                                                                        .border_color(if is_email_active { rgb(crate::theme::ACCENT_PRIMARY()) } else { rgb(crate::theme::BORDER_DEFAULT()) })
                                                                        .hover(|s| s.border_color(rgb(crate::theme::INK_SUBTLE())))
                                                                        .cursor_text()
                                                                        .child(
                                                                            div()
                                                                                .flex()
                                                                                .items_center()
                                                                                .child(
                                                                                    div()
                                                                                        .text_xs()
                                                                                        .text_color(if this_email.is_empty() { rgb(crate::theme::INK_SUBTLE()) } else { rgb(crate::theme::INK_PRIMARY()) })
                                                                                        .child(if this_email.is_empty() { "colleague@acme.com".to_string() } else { this_email.clone() })
                                                                                )
                                                                                .when(is_email_active, |c| c.child(div().text_xs().text_color(rgb(crate::theme::ACCENT_INK())).child("▎")))
                                                                        )
                                                                        .on_click(cx.listener(|this, _, window, cx| {
                                                                            this.active_input_field = ActiveInputField::ModalHumanEmail;
                                                                            window.focus(&this.focus_handle);
                                                                            cx.notify();
                                                                        }))
                                                                )
                                                        )
                                                        // Role Dropdown (Observer ▾, Member ▾, Admin ▾)
                                                        .child(
                                                            div()
                                                                .w(px(140.0))
                                                                .flex()
                                                                .flex_col()
                                                                .gap_1()
                                                                .child(div().text_xs().font_weight(gpui::FontWeight::MEDIUM).text_color(rgb(crate::theme::INK_BODY())).child("Role"))
                                                                .child(
                                                                    div()
                                                                        .id("btn-human-role-select")
                                                                        .flex()
                                                                        .items_center()
                                                                        .justify_between()
                                                                        .px_3()
                                                                        .py_2()
                                                                        .rounded_lg()
                                                                        .bg(rgb(crate::theme::BG_ELEVATED()))
                                                                        .border_1()
                                                                        .border_color(rgb(crate::theme::BORDER_DEFAULT()))
                                                                        .hover(|s| s.border_color(rgb(crate::theme::INK_SUBTLE())))
                                                                        .cursor_pointer()
                                                                        .child(div().text_xs().text_color(rgb(crate::theme::INK_PRIMARY())).child(this_role))
                                                                        .child(div().text_xs().text_color(rgb(crate::theme::INK_MUTED())).child("▾"))
                                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                                            this.human_role = match this.human_role.as_str() {
                                                                                "Observer" => "Member".into(),
                                                                                "Member" => "Admin".into(),
                                                                                _ => "Observer".into(),
                                                                            };
                                                                            cx.notify();
                                                                        }))
                                                                )
                                                        )
                                                )
                                                .child(div().text_xs().text_color(rgb(crate::theme::INK_SUBTLE())).child("They'll receive an email invitation to join this room."))
                                                // Footer
                                                .child(
                                                    div()
                                                        .flex()
                                                        .items_center()
                                                        .justify_between()
                                                        .pt_2()
                                                        .child(
                                                            div()
                                                                .flex()
                                                                .flex_col()
                                                                .child(div().text_xs().font_weight(gpui::FontWeight::MEDIUM).text_color(rgb(crate::theme::INK_BODY())).child("🔒 Access to this room only"))
                                                                .child(div().text_xs().text_color(rgb(crate::theme::INK_SUBTLE())).child("You can change roles anytime."))
                                                        )
                                                        .child(
                                                            div()
                                                                .flex()
                                                                .items_center()
                                                                .gap_2()
                                                                .child(
                                                                    div()
                                                                        .id("btn-cancel-email")
                                                                        .px_4()
                                                                        .py_2()
                                                                        .rounded_lg()
                                                                        .border_1()
                                                                        .border_color(rgb(crate::theme::BORDER_DEFAULT()))
                                                                        .hover(|s| s.bg(rgb(crate::theme::BG_CARD_SUBTLE())))
                                                                        .cursor_pointer()
                                                                        .text_xs()
                                                                        .font_weight(gpui::FontWeight::MEDIUM)
                                                                        .text_color(rgb(crate::theme::INK_BODY()))
                                                                        .child("Cancel")
                                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                                            this.active_modal = ActiveModal::None;
                                                                            cx.notify();
                                                                        }))
                                                                )
                                                                .child(
                                                                    div()
                                                                        .id("btn-send-email-inv")
                                                                        .px_5()
                                                                        .py_2()
                                                                        .rounded_lg()
                                                                        .bg(rgb(crate::theme::ACCENT_PRIMARY()))
                                                                        .hover(|s| s.bg(rgb(crate::theme::ACCENT_PRIMARY_HOVER())))
                                                                        .cursor_pointer()
                                                                        .text_xs()
                                                                        .font_weight(gpui::FontWeight::BOLD)
                                                                        .text_color(rgb(crate::theme::ACCENT_ON_PRIMARY()))
                                                                        .child("Send invite")
                                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                                            this.request_room_invitation(Some(this.human_email.trim().to_string()), false, cx);
                                                                        }))
                                                                )
                                                        )
                                                )
                                        })
                                        // Invite link tab
                                        .when(cur_human_tab == HumanSubTab::InviteLink, |body| {
                                            body
                                                .child(
                                                    div()
                                                        .flex()
                                                        .flex_col()
                                                        .gap_0p5()
                                                        .child(div().text_sm().font_weight(gpui::FontWeight::BOLD).text_color(rgb(crate::theme::INK_PRIMARY())).child("Share an invite link"))
                                                        .child(div().text_xs().text_color(rgb(crate::theme::INK_MUTED())).child("Share privately with one person. Generate a separate link for each guest."))
                                                )
                                                .child(
                                                    div()
                                                        .flex()
                                                        .items_center()
                                                        .justify_between()
                                                        .px_3()
                                                        .py_2()
                                                        .rounded_lg()
                                                        .bg(rgb(crate::theme::BG_CARD_SUBTLE()))
                                                        .border_1()
                                                        .border_color(rgb(crate::theme::BORDER_DEFAULT()))
                                                        .child(div().text_xs().text_color(rgb(crate::theme::INK_PRIMARY())).child("Create a private, single-use invitation"))
                                                        .child(
                                                            div()
                                                                .id("btn-copy-link-box")
                                                                .px_3()
                                                                .py_1()
                                                                .rounded_md()
                                                                .bg(if link_copied { rgb(crate::theme::ACCENT_PRIMARY()) } else { rgb(crate::theme::ACCENT_PRIMARY()) })
                                                                .cursor_pointer()
                                                                .text_xs()
                                                                .font_weight(gpui::FontWeight::BOLD)
                                                                .text_color(rgb(crate::theme::ACCENT_ON_PRIMARY()))
                                                                .child(if link_copied { "✓ Copied" } else { "Copy Link" })
                                                                .on_click(cx.listener(|this, _, _, cx| {
                                                                    this.request_room_invitation(None, false, cx);
                                                                }))
                                                        )
                                                )
                                                .child(div().text_xs().text_color(rgb(crate::theme::INK_SUBTLE())).child("Expires in 24 hours. The first person to redeem it joins this room."))
                                                // Footer
                                                .child(
                                                    div()
                                                        .flex()
                                                        .justify_end()
                                                        .pt_2()
                                                        .child(
                                                            div()
                                                                .id("btn-done-invite-link")
                                                                .px_5()
                                                                .py_2()
                                                                .rounded_lg()
                                                                .bg(rgb(crate::theme::ACCENT_PRIMARY()))
                                                                .hover(|s| s.bg(rgb(crate::theme::ACCENT_PRIMARY_HOVER())))
                                                                .cursor_pointer()
                                                                .text_xs()
                                                                .font_weight(gpui::FontWeight::BOLD)
                                                                .text_color(rgb(crate::theme::ACCENT_ON_PRIMARY()))
                                                                .child("Done")
                                                                .on_click(cx.listener(|this, _, _, cx| {
                                                                    this.active_modal = ActiveModal::None;
                                                                    cx.notify();
                                                                }))
                                                        )
                                                )
                                        })
                                        // Workspace tab
                                        .when(cur_human_tab == HumanSubTab::Workspace, |body| {
                                            body
                                                .child(
                                                    div()
                                                        .flex()
                                                        .flex_col()
                                                        .gap_0p5()
                                                        .child(div().text_sm().font_weight(gpui::FontWeight::BOLD).text_color(rgb(crate::theme::INK_PRIMARY())).child("People in this room"))
                                                        .child(div().text_xs().text_color(rgb(crate::theme::INK_MUTED())).child("Share an invitation with a new teammate using Email or Invite link."))
                                                )
                                                .child(
                                                    div()
                                                        .flex()
                                                        .flex_col()
                                                        .gap_2()
                                                        .children(self.participants.iter().filter(|p| p.principal_type == "HUMAN").map(|p| {
                                                            div().p_2p5().rounded_lg().bg(rgb(crate::theme::BG_CARD_SUBTLE()))
                                                                .text_color(rgb(crate::theme::INK_PRIMARY()))
                                                                .child(format!("{} · {}", p.display_name, p.role_title))
                                                        }))
                                                )
                                                // Footer
                                                .child(
                                                    div()
                                                        .flex()
                                                        .justify_end()
                                                        .pt_2()
                                                        .child(
                                                            div()
                                                                .id("btn-done-workspace")
                                                                .px_5()
                                                                .py_2()
                                                                .rounded_lg()
                                                                .bg(rgb(crate::theme::ACCENT_PRIMARY()))
                                                                .hover(|s| s.bg(rgb(crate::theme::ACCENT_PRIMARY_HOVER())))
                                                                .cursor_pointer()
                                                                .text_xs()
                                                                .font_weight(gpui::FontWeight::BOLD)
                                                                .text_color(rgb(crate::theme::ACCENT_ON_PRIMARY()))
                                                                .child("Done")
                                                                .on_click(cx.listener(|this, _, _, cx| {
                                                                    this.active_modal = ActiveModal::None;
                                                                    cx.notify();
                                                                }))
                                                        )
                                                )
                                        })
                                })
                        )

        } else if self.active_modal == ActiveModal::Settings {
                    div()
                        .id("modal-backdrop-settings")
                        .absolute()
                        .inset_0()
                        .flex()
                        .items_center()
                        .justify_center()
                        .bg(gpui::rgba(crate::theme::BG_BACKDROP))
                        .on_mouse_down(MouseButton::Left, cx.listener(|this, _, window, cx| {
                            this.active_modal = ActiveModal::None;
                            this.active_input_field = ActiveInputField::ChatMessage;
                            let fh = this.composer_editor.read(cx).focus_handle.clone();
                            window.focus(&fh);
                            cx.notify();
                        }))
                        .child(
                            div()
                                .id("settings-modal-card")
                                .occlude()
                                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                                .flex()
                                .flex_col()
                                .w(px(crate::theme::modal_width(vp_w, 520.0)))
                                .max_h(px(crate::theme::modal_max_height(vp_h, 640.0)))
                                .overflow_y_scroll()
                                .p_6()
                                .rounded_2xl()
                                .bg(rgb(crate::theme::BG_ELEVATED()))
                                .border_1()
                                .border_color(rgb(crate::theme::BORDER_SUBTLE()))
                                .shadow_xl()
                                .gap_4()
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .gap_2()
                                                .child(div().text_sm().text_color(rgb(crate::theme::INK_SECONDARY())).child("⚙"))
                                                .child(
                                                    div()
                                                        .text_sm()
                                                        .font_weight(gpui::FontWeight::BOLD)
                                                        .text_color(rgb(crate::theme::INK_PRIMARY()))
                                                        .child("Workspace & Provider Settings"),
                                                ),
                                        )
                                        .child(
                                            div()
                                                .id("btn-close-settings-x")
                                                .cursor_pointer()
                                                .px_2()
                                                .py_1()
                                                .rounded_md()
                                                .hover(|s| s.bg(rgb(crate::theme::BG_HOVER())))
                                                .text_color(rgb(crate::theme::INK_MUTED()))
                                                .child("✕")
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.active_modal = ActiveModal::None;
                                                    cx.notify();
                                                })),
                                        ),
                                )
                                .child(self.render_appearance_settings(cx))
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .gap_2()
                                        .child(
                                            div()
                                                .id("setting-anthropic")
                                                .flex()
                                                .items_center()
                                                .justify_between()
                                                .p_3()
                                                .rounded_xl()
                                                .bg(rgb(crate::theme::BG_CARD_SUBTLE()))
                                                .border_1()
                                                .border_color(rgb(crate::theme::BORDER_SUBTLE()))
                                                .cursor_pointer()
                                                .hover(|s| s.bg(rgb(crate::theme::BG_SUBTLE())))
                                                .child(div().text_xs().font_weight(gpui::FontWeight::SEMIBOLD).text_color(rgb(crate::theme::INK_PRIMARY())).child(format!("Anthropic Claude ({})", self.anthropic_model)))
                                                .child(div().text_xs().font_weight(gpui::FontWeight::MEDIUM).text_color(if self.anthropic_enabled { rgb(crate::theme::ACCENT_INK()) } else { rgb(crate::theme::INK_MUTED()) }).child(if self.anthropic_enabled { "● Enabled" } else { "○ Disabled" }))
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.anthropic_enabled = !this.anthropic_enabled;
                                                    this.set_toast(if this.anthropic_enabled { "Anthropic Claude enabled" } else { "Anthropic Claude paused" });
                                                    cx.notify();
                                                }))
                                        )
                                        .child(
                                            div()
                                                .id("setting-openai")
                                                .flex()
                                                .items_center()
                                                .justify_between()
                                                .p_3()
                                                .rounded_xl()
                                                .bg(rgb(crate::theme::BG_CARD_SUBTLE()))
                                                .border_1()
                                                .border_color(rgb(crate::theme::BORDER_SUBTLE()))
                                                .cursor_pointer()
                                                .hover(|s| s.bg(rgb(crate::theme::BG_SUBTLE())))
                                                .child(div().text_xs().font_weight(gpui::FontWeight::SEMIBOLD).text_color(rgb(crate::theme::INK_PRIMARY())).child(format!("OpenAI ({})", self.openai_model)))
                                                .child(div().text_xs().font_weight(gpui::FontWeight::MEDIUM).text_color(if self.openai_enabled { rgb(crate::theme::ACCENT_INK()) } else { rgb(crate::theme::INK_MUTED()) }).child(if self.openai_enabled { "● Enabled" } else { "○ Disabled" }))
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.openai_enabled = !this.openai_enabled;
                                                    this.set_toast(if this.openai_enabled { "OpenAI enabled" } else { "OpenAI paused" });
                                                    cx.notify();
                                                }))
                                        )
                                        .child(
                                            div()
                                                .id("setting-ollama")
                                                .flex()
                                                .items_center()
                                                .justify_between()
                                                .p_3()
                                                .rounded_xl()
                                                .bg(rgb(crate::theme::BG_CARD_SUBTLE()))
                                                .border_1()
                                                .border_color(rgb(crate::theme::BORDER_SUBTLE()))
                                                .cursor_pointer()
                                                .hover(|s| s.bg(rgb(crate::theme::ACCENT_SOFT_BG())))
                                                .child(div().text_xs().font_weight(gpui::FontWeight::SEMIBOLD).text_color(rgb(crate::theme::INK_PRIMARY())).child(format!("Local Models Configured ({}) — Manage Endpoints", self.connected_local_models.len())))
                                                .child(div().text_xs().font_weight(gpui::FontWeight::SEMIBOLD).text_color(rgb(crate::theme::ACCENT_INK())).child("Configure →"))
                                                .on_click(cx.listener(|this, _, window, cx| {
                                                    this.active_modal = ActiveModal::Invite;
                                                    this.invite_step = InviteStep::AiTeammate;
                                                    this.ai_subtab = AiSubTab::LocalEndpoint;
                                                    window.focus(&this.focus_handle);
                                                    cx.notify();
                                                }))
                                        )
                                        .child(
                                            div()
                                                .id("setting-rtx")
                                                .flex()
                                                .items_center()
                                                .justify_between()
                                                .p_3()
                                                .rounded_xl()
                                                .bg(rgb(crate::theme::ACCENT_SOFT_BG()))
                                                .border_1()
                                                .border_color(rgb(crate::theme::ACCENT_SOFT_BORDER()))
                                                .cursor_pointer()
                                                .hover(|s| s.bg(rgb(crate::theme::ACCENT_SOFT_BG())))
                                                .child(div().text_xs().font_weight(gpui::FontWeight::SEMIBOLD).text_color(rgb(crate::theme::ACCENT_INK())).child("Local GPU Inference"))
                                                .child(div().text_xs().font_weight(gpui::FontWeight::MEDIUM).text_color(rgb(crate::theme::ACCENT_INK())).child(if self.local_gpu_active { "● Active (16GB VRAM)" } else { "○ Inactive" }))
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.local_gpu_active = !this.local_gpu_active;
                                                    cx.notify();
                                                }))
                                        )
                                        .child(
                                            div()
                                                .id("setting-reduced-motion")
                                                .flex()
                                                .items_center()
                                                .justify_between()
                                                .p_3()
                                                .rounded_xl()
                                                .bg(rgb(crate::theme::BG_CARD_SUBTLE()))
                                                .border_1()
                                                .border_color(rgb(crate::theme::BORDER_SUBTLE()))
                                                .cursor_pointer()
                                                .hover(|s| s.bg(rgb(crate::theme::BG_SUBTLE())))
                                                .child(
                                                    div()
                                                        .flex()
                                                        .flex_col()
                                                        .gap_0p5()
                                                        .child(div().text_xs().font_weight(gpui::FontWeight::SEMIBOLD).text_color(rgb(crate::theme::INK_PRIMARY())).child("UI Motion & Animations"))
                                                        .child(div().text_xs().text_color(rgb(crate::theme::INK_MUTED())).child(if self.reduced_motion { "Reduced motion (instant state changes)" } else { "Subtle popup transitions and activity pulse" })),
                                                )
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .font_weight(gpui::FontWeight::SEMIBOLD)
                                                        .text_color(if self.reduced_motion { rgb(crate::theme::INK_SECONDARY()) } else { rgb(crate::theme::ACCENT_INK()) })
                                                        .child(if self.reduced_motion { "○ Reduced" } else { "● Smooth" }),
                                                )
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.reduced_motion = !this.reduced_motion;
                                                    this.persist_ui_prefs();
                                                    this.set_toast(if this.reduced_motion {
                                                        "Reduced UI motion enabled"
                                                    } else {
                                                        "Subtle UI animations enabled"
                                                    });
                                                    cx.notify();
                                                })),
                                        )
                                )
                                .child(
                                    div()
                                        .flex()
                                        .justify_end()
                                        .child(
                                            div()
                                                .id("btn-close-settings")
                                                .px_4()
                                                .py_2()
                                                .rounded_lg()
                                                .bg(rgb(crate::theme::ACCENT_PRIMARY()))
                                                .hover(|s| s.bg(rgb(crate::theme::ACCENT_PRIMARY_HOVER())))
                                                .cursor_pointer()
                                                .text_xs()
                                                .font_weight(gpui::FontWeight::BOLD)
                                                .text_color(rgb(crate::theme::ACCENT_ON_PRIMARY()))
                                                .child("Save & Close")
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.active_modal = ActiveModal::None;
                                                    cx.notify();
                                                }))
                                        )
                                )
                        )
        } else if self.active_modal == ActiveModal::DirectMessagePicker {
            let candidates = self.dm_eligible_participants();
            div()
                .id("modal-backdrop-dm-picker")
                .absolute()
                .inset_0()
                .flex()
                .items_center()
                .justify_center()
                .bg(gpui::rgba(crate::theme::BG_BACKDROP))
                .on_mouse_down(MouseButton::Left, cx.listener(|this, _, window, cx| {
                    this.active_modal = ActiveModal::None;
                    this.active_input_field = ActiveInputField::ChatMessage;
                    let fh = this.composer_editor.read(cx).focus_handle.clone();
                    window.focus(&fh);
                    cx.notify();
                }))
                .child(
                    div()
                        .id("dm-picker-card")
                        .occlude()
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .flex()
                        .flex_col()
                        .w(px(crate::theme::modal_width(vp_w, 500.0)))
                        .max_h(px(crate::theme::modal_max_height(vp_h, 580.0)))
                        .overflow_y_scroll()
                        .p_5()
                        .rounded_2xl()
                        .bg(rgb(crate::theme::BG_ELEVATED()))
                        .border_1()
                        .border_color(rgb(crate::theme::BORDER_SUBTLE()))
                        .shadow_xl()
                        .gap_3()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .gap_0p5()
                                        .child(div().text_sm().font_weight(gpui::FontWeight::BOLD).text_color(rgb(crate::theme::INK_PRIMARY())).child("Direct Message"))
                                        .child(div().text_xs().text_color(rgb(crate::theme::INK_MUTED())).child("People and AI agents you have collaborated with in group rooms"))
                                )
                                .child(
                                    div()
                                        .id("btn-close-dm-picker")
                                        .cursor_pointer()
                                        .px_1p5()
                                        .py_0p5()
                                        .rounded_full()
                                        .hover(|s| s.bg(rgb(crate::theme::BG_SUBTLE())))
                                        .text_xs()
                                        .text_color(rgb(crate::theme::INK_MUTED()))
                                        .child("✕")
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.active_modal = ActiveModal::None;
                                            cx.notify();
                                        }))
                                )
                        )
                        .child(
                            div()
                                .id("dm-picker-list")
                                .flex()
                                .flex_col()
                                .gap_2()
                                .max_h(px(360.0))
                                .overflow_y_scroll()
                                .when(candidates.is_empty(), |box_el| {
                                    box_el.child(
                                        div()
                                            .p_4()
                                            .rounded_xl()
                                            .bg(rgb(crate::theme::BG_CARD_SUBTLE()))
                                            .border_1()
                                            .border_color(rgb(crate::theme::BORDER_SUBTLE()))
                                            .text_xs()
                                            .text_color(rgb(crate::theme::INK_MUTED()))
                                            .child("No group-room interactions yet. Mention or collaborate with a teammate or AI inside a Space first.")
                                    )
                                })
                                .children(candidates.into_iter().enumerate().map(|(idx, cand)| {
                                    let p = cand.participant.clone();
                                    let is_human = p.principal_type == "HUMAN";
                                    let prov_opt = crate::webview::ProviderType::from_str_loose(&p.provider_model)
                                        .or_else(|| crate::webview::ProviderType::from_str_loose(&p.display_name));
                                    let (kind_badge, badge_bg, badge_fg) = if is_human {
                                        ("HUMAN", rgb(crate::theme::BG_SUBTLE()), rgb(crate::theme::INK_SECONDARY()))
                                    } else if prov_opt.is_some() {
                                        ("WEB AI", rgb(crate::theme::STATUS_READY_BG()), rgb(crate::theme::STATUS_READY_INK()))
                                    } else {
                                        ("LOCAL AI", rgb(crate::theme::STATUS_WARN_BG()), rgb(crate::theme::STATUS_WARN_INK()))
                                    };
                                    let status_str = if let Some(pr) = prov_opt {
                                        let auth = self.provider_auth_states.get(pr.as_str()).copied().unwrap_or(ProviderAuthState::Disconnected);
                                        if auth == ProviderAuthState::Authenticated { "Connected".to_string() } else { auth.as_str().to_string() }
                                    } else if p.is_online {
                                        "Online".to_string()
                                    } else {
                                        "Offline".to_string()
                                    };
                                    let initial = p.display_name.chars().next().unwrap_or('?').to_uppercase().to_string();
                                    let target_p = p.clone();
                                    div()
                                        .id(("dm-picker-row", idx))
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .p_2p5()
                                        .rounded_xl()
                                        .bg(rgb(crate::theme::BG_CARD_SUBTLE()))
                                        .border_1()
                                        .border_color(rgb(crate::theme::BORDER_SUBTLE()))
                                        .hover(|s| s.bg(rgb(crate::theme::ACCENT_SOFT_BG())).border_color(rgb(crate::theme::STATUS_READY_BORDER())))
                                        .cursor_pointer()
                                        .child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .gap_2p5()
                                                .child(
                                                    div()
                                                        .flex()
                                                        .items_center()
                                                        .justify_center()
                                                        .size(px(28.0))
                                                        .rounded_full()
                                                        .bg(badge_bg)
                                                        .text_xs()
                                                        .font_weight(gpui::FontWeight::BOLD)
                                                        .text_color(badge_fg)
                                                        .child(if is_human { initial } else { "✦".to_string() })
                                                )
                                                .child(
                                                    div()
                                                        .flex()
                                                        .flex_col()
                                                        .child(
                                                            div()
                                                                .flex()
                                                                .items_center()
                                                                .gap_1p5()
                                                                .child(div().text_xs().font_weight(gpui::FontWeight::BOLD).text_color(rgb(crate::theme::INK_PRIMARY())).child(p.display_name.clone()))
                                                                .child(div().px_1p5().py_0p5().rounded_md().bg(badge_bg).text_xs().font_weight(gpui::FontWeight::BOLD).text_color(badge_fg).child(kind_badge))
                                                        )
                                                        .child(div().text_xs().text_color(rgb(crate::theme::INK_MUTED())).child(format!("{} • Last active in #{}", p.handle, cand.last_room_title)))
                                                )
                                        )
                                        .child(
                                            div()
                                                .text_xs()
                                                .font_weight(gpui::FontWeight::MEDIUM)
                                                .text_color(if status_str == "Connected" || status_str == "Online" { rgb(crate::theme::ACCENT_INK()) } else { rgb(crate::theme::STATUS_WARN_INK()) })
                                                .child(status_str)
                                        )
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.open_or_resume_dm(&target_p, cx);
                                        }))
                                }))
                        )
                )
        } else {
            div().id("empty-modal")
        }
    }

    pub fn render_post_login_modal(&mut self, vp_w: f32, vp_h: f32, cx: &mut Context<Self>) -> impl IntoElement {
        let (prov_id, prov_name) = match &self.post_login_choice_provider {
            Some(pair) => pair.clone(),
            None => return div().id("post-login-empty"),
        };

        let prov_id_yes = prov_id.clone();
        let prov_id_no = prov_id.clone();

        div()
            .id("post-login-modal-backdrop")
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .bg(gpui::rgba(crate::theme::BG_BACKDROP))
            .on_mouse_down(MouseButton::Left, cx.listener(|this, _, window, cx| {
                this.post_login_choice_provider = None;
                this.active_input_field = ActiveInputField::ChatMessage;
                let fh = this.composer_editor.read(cx).focus_handle.clone();
                window.focus(&fh);
                cx.notify();
            }))
            .child(
                div()
                    .id("post-login-card")
                    .occlude()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .flex()
                    .flex_col()
                    .w(px(crate::theme::modal_width(vp_w, 500.0)))
                    .max_h(px(crate::theme::modal_max_height(vp_h, 560.0)))
                    .overflow_y_scroll()
                    .p_6()
                    .rounded_2xl()
                    .bg(rgb(crate::theme::BG_ELEVATED()))
                    .border_1()
                    .border_color(rgb(crate::theme::BORDER_SUBTLE()))
                    .shadow_xl()
                    .gap_4()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .size(px(24.0))
                                            .rounded_full()
                                            .bg(rgb(crate::theme::ACCENT_SOFT_BG()))
                                            .text_xs()
                                            .font_weight(gpui::FontWeight::BOLD)
                                            .text_color(rgb(crate::theme::ACCENT_INK()))
                                            .child("✓")
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_weight(gpui::FontWeight::BOLD)
                                            .text_color(rgb(crate::theme::ACCENT_INK()))
                                            .child(format!("AUTHENTICATION VERIFIED — {}", prov_name.to_uppercase()))
                                    )
                            )
                            .child(
                                div()
                                    .id("btn-close-post-login")
                                    .cursor_pointer()
                                    .px_1p5()
                                    .py_0p5()
                                    .rounded_full()
                                    .hover(|s| s.bg(rgb(crate::theme::BG_SUBTLE())))
                                    .text_xs()
                                    .text_color(rgb(crate::theme::INK_MUTED()))
                                    .child("✕")
                                    .on_click(cx.listener({
                                        let prov_dismiss = prov_id.clone();
                                        move |this, _, _, cx| {
                                            this.provider_visibility_prefs.insert(prov_dismiss.clone(), false);
                                            if let Some(tx) = &this.cmd_tx {
                                                let _ = tx.try_send(BackendCommand::SetBrowserWindowVisibility {
                                                    provider: prov_dismiss.clone(),
                                                    visible: false,
                                                });
                                            }
                                            this.post_login_choice_provider = None;
                                            cx.notify();
                                        }
                                    }))
                            )
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(
                                div()
                                    .text_base()
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_color(rgb(crate::theme::INK_PRIMARY()))
                                    .child("Login successful. What would you like to do with this browser window?")
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(rgb(crate::theme::INK_MUTED()))
                                    .child("Choose whether to keep the browser visible or hide it in the background. Background sessions remain active for AI agent routing.")
                            )
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_3()
                            .pt_2()
                            // Option 1: YES - Hide window
                            .child(
                                div()
                                    .id("btn-choice-hide-window")
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .p_3p5()
                                    .rounded_xl()
                                    .bg(rgb(crate::theme::ACCENT_SOFT_BG()))
                                    .border_1()
                                    .border_color(rgb(crate::theme::STATUS_READY_BORDER()))
                                    .hover(|s| s.bg(rgb(crate::theme::ACCENT_SOFT_BG())))
                                    .cursor_pointer()
                                    .child(
                                        div()
                                            .flex()
                                            .flex_col()
                                            .gap_0p5()
                                            .child(
                                                div()
                                                    .text_sm()
                                                    .font_weight(gpui::FontWeight::BOLD)
                                                    .text_color(rgb(crate::theme::ACCENT_INK()))
                                                    .child("YES — Hide window")
                                            )
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .text_color(rgb(crate::theme::ACCENT_INK()))
                                                    .child("Keep browser process and persistent session alive in background")
                                            )
                                    )
                                    .child(div().text_sm().font_weight(gpui::FontWeight::BOLD).text_color(rgb(crate::theme::ACCENT_INK())).child("➔"))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.provider_visibility_prefs.insert(prov_id_yes.clone(), false);
                                        if let Some(tx) = &this.cmd_tx {
                                            let _ = tx.try_send(BackendCommand::SetBrowserWindowVisibility {
                                                provider: prov_id_yes.clone(),
                                                visible: false,
                                            });
                                        }
                                        this.post_login_choice_provider = None;
                                        cx.notify();
                                    }))
                            )
                            // Option 2: NO - Keep window open
                            .child(
                                div()
                                    .id("btn-choice-keep-window")
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .p_3p5()
                                    .rounded_xl()
                                    .bg(rgb(crate::theme::BG_ELEVATED()))
                                    .border_1()
                                    .border_color(rgb(crate::theme::BORDER_DEFAULT()))
                                    .hover(|s| s.bg(rgb(crate::theme::BG_CARD_SUBTLE())))
                                    .cursor_pointer()
                                    .child(
                                        div()
                                            .flex()
                                            .flex_col()
                                            .gap_0p5()
                                            .child(
                                                div()
                                                    .text_sm()
                                                    .font_weight(gpui::FontWeight::BOLD)
                                                    .text_color(rgb(crate::theme::INK_PRIMARY()))
                                                    .child("NO — Keep window open")
                                            )
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .text_color(rgb(crate::theme::INK_MUTED()))
                                                    .child("Leave WebView visible on screen to inspect provider website")
                                            )
                                    )
                                    .child(div().text_sm().font_weight(gpui::FontWeight::BOLD).text_color(rgb(crate::theme::INK_SUBTLE())).child("➔"))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.provider_visibility_prefs.insert(prov_id_no.clone(), true);
                                        if let Some(tx) = &this.cmd_tx {
                                            let _ = tx.try_send(BackendCommand::SetBrowserWindowVisibility {
                                                provider: prov_id_no.clone(),
                                                visible: true,
                                            });
                                        }
                                        this.post_login_choice_provider = None;
                                        cx.notify();
                                    }))
                            )
                    )
            )
    }

    pub fn render_schedule_modal(&mut self, vp_w: f32, vp_h: f32, cx: &mut Context<Self>) -> impl IntoElement {
        let draft_preview = self.composer_editor.read(cx).text();
        let trimmed_preview = draft_preview.trim().to_string();
        let recipient_summary = if self.everyone_selected {
            "@everyone (All humans & AIs in room)".to_string()
        } else if !self.selected_recipient_ids.is_empty() {
            let names: Vec<String> = self
                .selected_recipient_ids
                .iter()
                .filter_map(|id| self.participants.iter().find(|p| &p.id == id).map(|p| p.display_name.clone()))
                .collect();
            if names.is_empty() { "Selected recipients".into() } else { names.join(", ") }
        } else {
            format!("Room message in #{}", self.active_room)
        };
        let att_count = self.pending_attachments.len();
        let is_queue = self.sched_tab_queue;
        let is_editing = self.editing_schedule_id.is_some();
        let cur_date = self.sched_date.clone();
        let cur_time = self.sched_time.clone();
        let tz_label = local_timezone_label();
        let active_field = self.active_input_field;
        let scheduled_items = self.scheduled_messages.clone();
        let pending_count = scheduled_items.iter().filter(|s| s.status == "PENDING" || s.status == "SENDING").count();

        div()
            .id("schedule-modal-backdrop")
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .bg(gpui::rgba(crate::theme::BG_BACKDROP))
            .on_mouse_down(MouseButton::Left, cx.listener(|this, _, window, cx| {
                this.active_modal = ActiveModal::None;
                this.editing_schedule_id = None;
                this.active_input_field = ActiveInputField::ChatMessage;
                let fh = this.composer_editor.read(cx).focus_handle.clone();
                window.focus(&fh);
                cx.notify();
            }))
            .child(
                div()
                    .id("schedule-modal-card")
                    .occlude()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .flex()
                    .flex_col()
                    .w(px(crate::theme::modal_width(vp_w, 520.0)))
                    .max_h(px(crate::theme::modal_max_height(vp_h, 620.0)))
                    .overflow_y_scroll()
                    .p_5()
                    .rounded_2xl()
                    .bg(rgb(crate::theme::BG_ELEVATED()))
                    .border_1()
                    .border_color(rgb(crate::theme::BORDER_SUBTLE()))
                    .shadow_lg()
                    .gap_4()
                    // Modal Header
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(div().text_base().child("🕒"))
                                    .child(
                                        div()
                                            .text_base()
                                            .font_weight(gpui::FontWeight::BOLD)
                                            .text_color(rgb(crate::theme::INK_PRIMARY()))
                                            .child(if is_editing { "Reschedule Message" } else { "Schedule Message" })
                                    )
                            )
                            .child(
                                div()
                                    .id("btn-close-schedule-modal")
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .size(px(26.0))
                                    .rounded_full()
                                    .hover(|s| s.bg(rgb(crate::theme::BG_SUBTLE())))
                                    .cursor_pointer()
                                    .text_xs()
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_color(rgb(crate::theme::INK_MUTED()))
                                    .child("✕")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.active_modal = ActiveModal::None;
                                        this.editing_schedule_id = None;
                                        this.active_input_field = ActiveInputField::ChatMessage;
                                        cx.notify();
                                    }))
                            )
                    )
                    // Tab bar: Schedule New vs Queue
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .border_b_1()
                            .border_color(rgb(crate::theme::BORDER_SUBTLE()))
                            .pb_2()
                            .child(
                                div()
                                    .id("tab-sched-new")
                                    .px_3()
                                    .py_1()
                                    .rounded_lg()
                                    .cursor_pointer()
                                    .bg(if !is_queue { rgb(crate::theme::ACCENT_PRIMARY()) } else { rgb(crate::theme::BG_SUBTLE()) })
                                    .text_xs()
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_color(if !is_queue { rgb(crate::theme::ACCENT_ON_PRIMARY()) } else { rgb(crate::theme::INK_BODY()) })
                                    .child(if is_editing { "Edit Schedule" } else { "Schedule Delivery" })
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.sched_tab_queue = false;
                                        cx.notify();
                                    }))
                            )
                            .child(
                                div()
                                    .id("tab-sched-queue")
                                    .px_3()
                                    .py_1()
                                    .rounded_lg()
                                    .cursor_pointer()
                                    .bg(if is_queue { rgb(crate::theme::ACCENT_PRIMARY()) } else { rgb(crate::theme::BG_SUBTLE()) })
                                    .text_xs()
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_color(if is_queue { rgb(crate::theme::ACCENT_ON_PRIMARY()) } else { rgb(crate::theme::INK_BODY()) })
                                    .child(format!("Scheduled Queue ({})", pending_count))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.sched_tab_queue = true;
                                        cx.notify();
                                    }))
                            )
                    )
                    .when(!is_queue, |body| {
                        body
                            // Draft Summary Box
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap_1()
                                    .p_3()
                                    .rounded_xl()
                                    .bg(rgb(crate::theme::BG_CARD_SUBTLE()))
                                    .border_1()
                                    .border_color(rgb(crate::theme::BORDER_SUBTLE()))
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .justify_between()
                                            .child(div().text_xs().font_weight(gpui::FontWeight::SEMIBOLD).text_color(rgb(crate::theme::ACCENT_INK())).child(format!("To: {}", recipient_summary)))
                                            .when(att_count > 0, |b| {
                                                b.child(div().text_xs().text_color(rgb(crate::theme::INK_SECONDARY())).child(format!("📎 {} file(s)", att_count)))
                                            })
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(if trimmed_preview.is_empty() { rgb(crate::theme::INK_SUBTLE()) } else { rgb(crate::theme::INK_BODY()) })
                                            .child(if trimmed_preview.is_empty() {
                                                "No message text in composer yet.".to_string()
                                            } else if trimmed_preview.len() > 140 {
                                                format!("{}...", &trimmed_preview[..140])
                                            } else {
                                                trimmed_preview
                                            })
                                    )
                            )
                            // Quick Presets
                            .child(
                                div()
                                    .flex()
                                    .flex_wrap()
                                    .items_center()
                                    .gap_2()
                                    .child(div().text_xs().font_weight(gpui::FontWeight::BOLD).text_color(rgb(crate::theme::INK_MUTED())).child("QUICK:"))
                                    .child(
                                        div()
                                            .id("btn-preset-15m")
                                            .px_2p5()
                                            .py_1()
                                            .rounded_md()
                                            .bg(rgb(crate::theme::BG_SUBTLE()))
                                            .hover(|s| s.bg(rgb(crate::theme::BORDER_SUBTLE())))
                                            .cursor_pointer()
                                            .text_xs()
                                            .text_color(rgb(crate::theme::INK_PRIMARY()))
                                            .child("In 15 min")
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                let (d, t) = default_schedule_date_time(15);
                                                this.sched_date = d;
                                                this.sched_time = t;
                                                cx.notify();
                                            }))
                                    )
                                    .child(
                                        div()
                                            .id("btn-preset-1h")
                                            .px_2p5()
                                            .py_1()
                                            .rounded_md()
                                            .bg(rgb(crate::theme::BG_SUBTLE()))
                                            .hover(|s| s.bg(rgb(crate::theme::BORDER_SUBTLE())))
                                            .cursor_pointer()
                                            .text_xs()
                                            .text_color(rgb(crate::theme::INK_PRIMARY()))
                                            .child("In 1 hour")
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                let (d, t) = default_schedule_date_time(60);
                                                this.sched_date = d;
                                                this.sched_time = t;
                                                cx.notify();
                                            }))
                                    )
                                    .child(
                                        div()
                                            .id("btn-preset-tmrw")
                                            .px_2p5()
                                            .py_1()
                                            .rounded_md()
                                            .bg(rgb(crate::theme::BG_SUBTLE()))
                                            .hover(|s| s.bg(rgb(crate::theme::BORDER_SUBTLE())))
                                            .cursor_pointer()
                                            .text_xs()
                                            .text_color(rgb(crate::theme::INK_PRIMARY()))
                                            .child("Tomorrow 09:00")
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                let tomorrow = chrono::Local::now() + chrono::Duration::days(1);
                                                this.sched_date = tomorrow.format("%Y-%m-%d").to_string();
                                                this.sched_time = "09:00".into();
                                                cx.notify();
                                            }))
                                    )
                            )
                            // Date & Time Inputs
                            .child(
                                div()
                                    .flex()
                                    .gap_3()
                                    .child(
                                        div()
                                            .flex_1()
                                            .flex()
                                            .flex_col()
                                            .gap_1()
                                            .child(div().text_xs().font_weight(gpui::FontWeight::SEMIBOLD).text_color(rgb(crate::theme::INK_BODY())).child("Date (YYYY-MM-DD)"))
                                            .child(
                                                div()
                                                    .id("input-sched-date")
                                                    .px_3()
                                                    .py_2()
                                                    .rounded_lg()
                                                    .border_1()
                                                    .border_color(if active_field == ActiveInputField::ModalScheduleDate { rgb(crate::theme::ACCENT_PRIMARY()) } else { rgb(crate::theme::BORDER_DEFAULT()) })
                                                    .bg(rgb(crate::theme::BG_ELEVATED()))
                                                    .cursor_text()
                                                    .text_sm()
                                                    .text_color(rgb(crate::theme::INK_PRIMARY()))
                                                    .child(cur_date)
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.active_input_field = ActiveInputField::ModalScheduleDate;
                                                        cx.notify();
                                                    }))
                                            )
                                    )
                                    .child(
                                        div()
                                            .flex_1()
                                            .flex()
                                            .flex_col()
                                            .gap_1()
                                            .child(div().text_xs().font_weight(gpui::FontWeight::SEMIBOLD).text_color(rgb(crate::theme::INK_BODY())).child("Time (HH:MM 24h)"))
                                            .child(
                                                div()
                                                    .id("input-sched-time")
                                                    .px_3()
                                                    .py_2()
                                                    .rounded_lg()
                                                    .border_1()
                                                    .border_color(if active_field == ActiveInputField::ModalScheduleTime { rgb(crate::theme::ACCENT_PRIMARY()) } else { rgb(crate::theme::BORDER_DEFAULT()) })
                                                    .bg(rgb(crate::theme::BG_ELEVATED()))
                                                    .cursor_text()
                                                    .text_sm()
                                                    .text_color(rgb(crate::theme::INK_PRIMARY()))
                                                    .child(cur_time)
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.active_input_field = ActiveInputField::ModalScheduleTime;
                                                        cx.notify();
                                                    }))
                                            )
                                    )
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(rgb(crate::theme::INK_MUTED()))
                                    .child(format!("Timezone: {} • Stored persistently in local DB", tz_label))
                            )
                            // Actions
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_end()
                                    .gap_2()
                                    .pt_2()
                                    .child(
                                        div()
                                            .id("btn-cancel-sched")
                                            .px_4()
                                            .py_2()
                                            .rounded_lg()
                                            .border_1()
                                            .border_color(rgb(crate::theme::BORDER_DEFAULT()))
                                            .bg(rgb(crate::theme::BG_ELEVATED()))
                                            .hover(|s| s.bg(rgb(crate::theme::BG_SUBTLE())))
                                            .cursor_pointer()
                                            .text_xs()
                                            .font_weight(gpui::FontWeight::SEMIBOLD)
                                            .text_color(rgb(crate::theme::INK_BODY()))
                                            .child("Cancel")
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.active_modal = ActiveModal::None;
                                                this.editing_schedule_id = None;
                                                this.active_input_field = ActiveInputField::ChatMessage;
                                                cx.notify();
                                            }))
                                    )
                                    .child(
                                        div()
                                            .id("btn-confirm-sched")
                                            .px_4()
                                            .py_2()
                                            .rounded_lg()
                                            .bg(rgb(crate::theme::ACCENT_PRIMARY()))
                                            .hover(|s| s.bg(rgb(crate::theme::ACCENT_PRIMARY_HOVER())))
                                            .cursor_pointer()
                                            .text_xs()
                                            .font_weight(gpui::FontWeight::BOLD)
                                            .text_color(rgb(crate::theme::ACCENT_ON_PRIMARY()))
                                            .child(if is_editing { "Save Schedule Changes" } else { "Confirm Schedule" })
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.confirm_schedule_message(cx);
                                            }))
                                    )
                            )
                    })
                    .when(is_queue, |body| {
                        body.child(
                            div()
                                .id("scheduled-queue-list")
                                .flex()
                                .flex_col()
                                .gap_2()
                                .max_h(px(400.0))
                                .overflow_y_scroll()
                                .child(
                                    if scheduled_items.is_empty() {
                                        div()
                                            .p_6()
                                            .text_center()
                                            .text_xs()
                                            .text_color(rgb(crate::theme::INK_SUBTLE()))
                                            .child("No scheduled messages yet.")
                                            .into_any_element()
                                    } else {
                                        div()
                                            .flex()
                                            .flex_col()
                                            .gap_2()
                                            .children(scheduled_items.into_iter().enumerate().map(|(s_idx, item)| {
                                                let sid_edit = item.id.clone();
                                                let sid_cancel = item.id.clone();
                                                let is_pending = item.status == "PENDING" || item.status == "FAILED";
                                                let status_badge = if item.status == "SENT" && item.delivered_delayed {
                                                    "SENT (DELAYED)"
                                                } else {
                                                    item.status.as_str()
                                                };
                                                let (s_bg, s_fg) = match item.status.as_str() {
                                                    "PENDING" => (rgb(crate::theme::STATUS_WARN_BG()), rgb(crate::theme::STATUS_WARN_INK())),
                                                    "SENT" => (rgb(crate::theme::STATUS_READY_BG()), rgb(crate::theme::ACCENT_INK())),
                                                    "FAILED" => (rgb(crate::theme::STATUS_DANGER_BG()), rgb(crate::theme::STATUS_DANGER_INK())),
                                                    _ => (rgb(crate::theme::BG_SUBTLE()), rgb(crate::theme::INK_SECONDARY())),
                                                };
                                                div()
                                                    .id(("sched-row", s_idx))
                                                    .flex()
                                                    .flex_col()
                                                    .gap_1()
                                                    .p_3()
                                                    .rounded_xl()
                                                    .bg(rgb(crate::theme::BG_CARD_SUBTLE()))
                                                    .border_1()
                                                    .border_color(rgb(crate::theme::BORDER_SUBTLE()))
                                                    .child(
                                                        div()
                                                            .flex()
                                                            .items_center()
                                                            .justify_between()
                                                            .child(div().text_xs().font_weight(gpui::FontWeight::BOLD).text_color(rgb(crate::theme::INK_PRIMARY())).child(format!("#{} • {}", item.room_title, format_local_ms(item.scheduled_at_ms))))
                                                            .child(div().px_1p5().py_0p5().rounded_md().bg(s_bg).text_xs().font_weight(gpui::FontWeight::BOLD).text_color(s_fg).child(status_badge.to_string()))
                                                    )
                                                    .child(div().text_xs().text_color(rgb(crate::theme::INK_BODY())).child(item.content_text.clone()))
                                                    .when(item.everyone_selected || !item.attachments.is_empty(), |r| {
                                                        r.child(
                                                            div()
                                                                .flex()
                                                                .items_center()
                                                                .gap_2()
                                                                .when(item.everyone_selected, |b| b.child(div().text_xs().text_color(rgb(crate::theme::ACCENT_INK())).child("To: @everyone")))
                                                                .when(!item.attachments.is_empty(), |b| b.child(div().text_xs().text_color(rgb(crate::theme::INK_MUTED())).child(format!("📎 {} attachment(s)", item.attachments.len()))))
                                                        )
                                                    })
                                                    .when(is_pending, |r| {
                                                        r.child(
                                                            div()
                                                                .flex()
                                                                .items_center()
                                                                .justify_end()
                                                                .gap_2()
                                                                .pt_1()
                                                                .child(
                                                                    div()
                                                                        .id(("btn-edit-sched", s_idx))
                                                                        .cursor_pointer()
                                                                        .px_2()
                                                                        .py_1()
                                                                        .rounded_md()
                                                                        .bg(rgb(crate::theme::BG_ELEVATED()))
                                                                        .border_1()
                                                                        .border_color(rgb(crate::theme::BORDER_DEFAULT()))
                                                                        .hover(|s| s.bg(rgb(crate::theme::BG_SUBTLE())))
                                                                        .text_xs()
                                                                        .text_color(rgb(crate::theme::INK_BODY()))
                                                                        .child("Edit / Reschedule")
                                                                        .on_click(cx.listener(move |this, _, _, cx| {
                                                                            this.begin_edit_scheduled(&sid_edit, cx);
                                                                        }))
                                                                )
                                                                .child(
                                                                    div()
                                                                        .id(("btn-cancel-sched-item", s_idx))
                                                                        .cursor_pointer()
                                                                        .px_2()
                                                                        .py_1()
                                                                        .rounded_md()
                                                                        .bg(rgb(crate::theme::STATUS_DANGER_BG()))
                                                                        .border_1()
                                                                        .border_color(rgb(crate::theme::STATUS_DANGER_BORDER()))
                                                                        .hover(|s| s.bg(rgb(crate::theme::STATUS_DANGER_BG())))
                                                                        .text_xs()
                                                                        .text_color(rgb(crate::theme::STATUS_DANGER_INK()))
                                                                        .child("Cancel")
                                                                        .on_click(cx.listener(move |this, _, _, cx| {
                                                                            this.cancel_scheduled_item(&sid_cancel, cx);
                                                                        }))
                                                                )
                                                        )
                                                    })
                                            }))
                                            .into_any_element()
                                    }
                                )
                        )
                    })
            )
    }
}

fn cap_pill(
    id: &'static str,
    label: &'static str,
    enabled: bool,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> AnyElement {
    div()
        .id(id)
        .cursor_pointer()
        .px_2()
        .py_1()
        .rounded_md()
        .bg(if enabled { rgb(crate::theme::ACCENT_SOFT_BG()) } else { rgb(crate::theme::BG_SUBTLE()) })
        .border_1()
        .border_color(if enabled { rgb(crate::theme::STATUS_READY_BORDER()) } else { rgb(crate::theme::BORDER_SUBTLE()) })
        .text_xs()
        .font_weight(if enabled { gpui::FontWeight::SEMIBOLD } else { gpui::FontWeight::NORMAL })
        .text_color(if enabled { rgb(crate::theme::ACCENT_INK()) } else { rgb(crate::theme::INK_MUTED()) })
        .child(if enabled { format!("✓ {}", label) } else { label.to_string() })
        .on_click(on_click)
        .into_any_element()
}
