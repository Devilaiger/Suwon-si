use std::path::PathBuf;
use gpui::{prelude::*, *};
use crate::file_preview::{CodeLineKind, DecodedPreview};
use crate::state::GlobalChatApp;
use crate::types::ActiveInputField;

impl GlobalChatApp {
    pub fn render_file_viewer_modal(&mut self, vp_w: f32, vp_h: f32, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(file) = self.viewer_file.clone() else {
            return div().id("file-viewer-empty").into_any_element();
        };
        let is_fullscreen = self.viewer_fullscreen;
        let has_siblings = self.viewer_siblings.len() > 1;
        let zoom_pct = (self.viewer_zoom * 100.0).round() as u32;
        let is_loading = self.viewer_loading;
        let err_opt = self.viewer_error.clone();
        let preview_opt = self.viewer_preview.clone();
        let cached_img = self.viewer_cached_image.clone();
        let search_q = self.viewer_search_query.clone();
        let search_focused = self.active_input_field == ActiveInputField::FileViewerSearch;

        let card = div()
            .id("file-viewer-card")
            .occlude()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .flex()
            .flex_col()
            .when(is_fullscreen, |c| c.size_full())
            .when(!is_fullscreen, |c| {
                c.w(px(crate::theme::modal_width(vp_w, 980.0)))
                    .h(px(crate::theme::modal_max_height(vp_h, 700.0)))
                    .rounded_2xl()
            })
            .bg(rgb(crate::theme::BG_ELEVATED()))
            .border_1()
            .border_color(rgb(crate::theme::BORDER_SUBTLE()))
            .shadow_2xl()
            .overflow_hidden()
            // Top Toolbar
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .px_4()
                    .py_3()
                    .border_b_1()
                    .border_color(rgb(crate::theme::BORDER_SUBTLE()))
                    .bg(rgb(crate::theme::BG_CALLOUT()))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2p5()
                            .child(div().text_base().child(file.icon.clone()))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .child(div().text_sm().font_weight(gpui::FontWeight::BOLD).text_color(rgb(crate::theme::INK_PRIMARY())).child(file.filename.clone()))
                                    .child(div().text_xs().text_color(rgb(crate::theme::INK_MUTED())).child(format!("{} • {} • {}", file.file_type, crate::attachments::format_bytes(file.byte_size), file.mime_type))),
                            ),
                    )
                    .child({
                        let mut controls = div().flex().items_center().gap_1p5();
                        if has_siblings {
                            controls = controls
                                .child(
                                    div()
                                        .id("fv-prev-file")
                                        .cursor_pointer()
                                        .px_2()
                                        .py_1()
                                        .rounded_md()
                                        .bg(rgb(crate::theme::BG_ELEVATED()))
                                        .border_1()
                                        .border_color(rgb(crate::theme::BORDER_DEFAULT()))
                                        .hover(|s| s.bg(rgb(crate::theme::BG_SUBTLE())))
                                        .text_xs()
                                        .child("◀ Prev")
                                        .on_click(cx.listener(|this, _, _, cx| this.step_viewer_sibling(-1, cx))),
                                )
                                .child(
                                    div()
                                        .id("fv-next-file")
                                        .cursor_pointer()
                                        .px_2()
                                        .py_1()
                                        .rounded_md()
                                        .bg(rgb(crate::theme::BG_ELEVATED()))
                                        .border_1()
                                        .border_color(rgb(crate::theme::BORDER_DEFAULT()))
                                        .hover(|s| s.bg(rgb(crate::theme::BG_SUBTLE())))
                                        .text_xs()
                                        .child("Next ▶")
                                        .on_click(cx.listener(|this, _, _, cx| this.step_viewer_sibling(1, cx))),
                                );
                        }

                        if matches!(preview_opt, Some(DecodedPreview::Image { .. } | DecodedPreview::Pdf { .. })) {
                            let is_pdf = matches!(preview_opt, Some(DecodedPreview::Pdf { .. }));
                            let fit_mode = self.viewer_fit_mode;
                            controls = controls
                                .child(
                                    div()
                                        .id("fv-zoom-out")
                                        .cursor_pointer()
                                        .px_2()
                                        .py_1()
                                        .rounded_md()
                                        .bg(rgb(crate::theme::BG_ELEVATED()))
                                        .border_1()
                                        .border_color(rgb(crate::theme::BORDER_DEFAULT()))
                                        .hover(|s| s.bg(rgb(crate::theme::BG_SUBTLE())))
                                        .text_xs()
                                        .child("−")
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.viewer_fit_mode = false;
                                            this.viewer_zoom = (this.viewer_zoom - 0.25).clamp(0.25, 4.0);
                                            if is_pdf {
                                                let pg = this.viewer_pdf_page;
                                                this.reload_viewer_pdf_page(pg, cx);
                                            }
                                            cx.notify();
                                        })),
                                )
                                .child(
                                    div()
                                        .id("fv-zoom-fit")
                                        .cursor_pointer()
                                        .px_2()
                                        .py_1()
                                        .rounded_md()
                                        .bg(if fit_mode { rgb(crate::theme::STATUS_READY_BG()) } else { rgb(crate::theme::BG_ELEVATED()) })
                                        .border_1()
                                        .border_color(if fit_mode { rgb(crate::theme::STATUS_READY_BORDER()) } else { rgb(crate::theme::BORDER_DEFAULT()) })
                                        .text_xs()
                                        .text_color(rgb(crate::theme::INK_PRIMARY()))
                                        .child(if fit_mode { "Fit".to_string() } else { format!("{}%", zoom_pct) })
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.viewer_fit_mode = !this.viewer_fit_mode;
                                            this.viewer_zoom = 1.0;
                                            this.viewer_pan = (0.0, 0.0);
                                            if is_pdf {
                                                let pg = this.viewer_pdf_page;
                                                this.reload_viewer_pdf_page(pg, cx);
                                            }
                                            cx.notify();
                                        })),
                                )
                                .child(
                                    div()
                                        .id("fv-zoom-in")
                                        .cursor_pointer()
                                        .px_2()
                                        .py_1()
                                        .rounded_md()
                                        .bg(rgb(crate::theme::BG_ELEVATED()))
                                        .border_1()
                                        .border_color(rgb(crate::theme::BORDER_DEFAULT()))
                                        .hover(|s| s.bg(rgb(crate::theme::BG_SUBTLE())))
                                        .text_xs()
                                        .child("+")
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.viewer_fit_mode = false;
                                            this.viewer_zoom = (this.viewer_zoom + 0.25).clamp(0.25, 4.0);
                                            if is_pdf {
                                                let pg = this.viewer_pdf_page;
                                                this.reload_viewer_pdf_page(pg, cx);
                                            }
                                            cx.notify();
                                        })),
                                );
                        }

                        if matches!(preview_opt, Some(DecodedPreview::Image { .. })) {
                            controls = controls.child(
                                div()
                                    .id("fv-rotate")
                                    .cursor_pointer()
                                    .px_2()
                                    .py_1()
                                    .rounded_md()
                                    .bg(rgb(crate::theme::BG_ELEVATED()))
                                    .border_1()
                                    .border_color(rgb(crate::theme::BORDER_DEFAULT()))
                                    .hover(|s| s.bg(rgb(crate::theme::BG_SUBTLE())))
                                    .text_xs()
                                    .child("⟳ Rotate")
                                    .on_click(cx.listener(|this, _, _, cx| this.rotate_viewer_image(cx))),
                            );
                        }

                        if let Some(DecodedPreview::TextCode { ref raw_text, .. }) = preview_opt {
                            let copy_payload = raw_text.clone();
                            controls = controls.child(
                                div()
                                    .id("fv-copy-code")
                                    .cursor_pointer()
                                    .px_2()
                                    .py_1()
                                    .rounded_md()
                                    .bg(rgb(crate::theme::BG_ELEVATED()))
                                    .border_1()
                                    .border_color(rgb(crate::theme::BORDER_DEFAULT()))
                                    .hover(|s| s.bg(rgb(crate::theme::BG_SUBTLE())))
                                    .text_xs()
                                    .child("📋 Copy Text")
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        cx.write_to_clipboard(gpui::ClipboardItem::new_string(copy_payload.clone()));
                                        this.toast_message = Some("Copied file text to clipboard".into());
                                        cx.notify();
                                    })),
                            );
                        }

                        let file_dl = file.clone();
                        controls
                            .child(
                                div()
                                    .id("fv-fullscreen")
                                    .cursor_pointer()
                                    .px_2()
                                    .py_1()
                                    .rounded_md()
                                    .bg(rgb(crate::theme::BG_ELEVATED()))
                                    .border_1()
                                    .border_color(rgb(crate::theme::BORDER_DEFAULT()))
                                    .hover(|s| s.bg(rgb(crate::theme::BG_SUBTLE())))
                                    .text_xs()
                                    .child(if is_fullscreen { "🗗 Restore" } else { "⛶ Fullscreen" })
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.viewer_fullscreen = !this.viewer_fullscreen;
                                        cx.notify();
                                    })),
                            )
                            .child(
                                div()
                                    .id("fv-download")
                                    .cursor_pointer()
                                    .px_2p5()
                                    .py_1()
                                    .rounded_md()
                                    .bg(rgb(crate::theme::ACCENT_PRIMARY()))
                                    .hover(|s| s.bg(rgb(crate::theme::ACCENT_PRIMARY_HOVER())))
                                    .text_xs()
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_color(rgb(crate::theme::ACCENT_ON_PRIMARY()))
                                    .child("💾 Save Copy")
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.download_shared_file(&file_dl, cx);
                                    })),
                            )
                            .child(
                                div()
                                    .id("fv-close")
                                    .cursor_pointer()
                                    .size(px(28.0))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .rounded_full()
                                    .hover(|s| s.bg(rgb(crate::theme::BORDER_SUBTLE())))
                                    .text_xs()
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_color(rgb(crate::theme::INK_SECONDARY()))
                                    .child("✕")
                                    .on_click(cx.listener(|this, _, _, cx| this.close_file_viewer(cx))),
                            )
                    }),
            )
            // Body Content
            .child(
                div()
                    .flex_1()
                    .min_h(px(0.0))
                    .flex()
                    .flex_col()
                    .overflow_hidden()
                    .when(is_loading, |b| {
                        b.items_center().justify_center().child(
                            div().text_sm().text_color(rgb(crate::theme::INK_MUTED())).child("Rendering in-app preview..."),
                        )
                    })
                    .when(!is_loading && err_opt.is_some(), |b| {
                        let e = err_opt.clone().unwrap_or_default();
                        b.items_center().justify_center().p_8().child(
                            div()
                                .p_5()
                                .rounded_xl()
                                .bg(rgb(crate::theme::STATUS_DANGER_BG()))
                                .border_1()
                                .border_color(rgb(crate::theme::STATUS_DANGER_BORDER()))
                                .text_sm()
                                .text_color(rgb(crate::theme::STATUS_DANGER_INK()))
                                .child(format!("Preview unavailable: {}", e)),
                        )
                    })
                    .when(!is_loading && err_opt.is_none(), |b| {
                        match preview_opt {
                            Some(DecodedPreview::Image { path, width, height, svg_source, .. }) => {
                                let scaled_w = (width as f32 * self.viewer_zoom).clamp(160.0, 2600.0);
                                let scaled_h = (height as f32 * self.viewer_zoom).clamp(120.0, 2200.0);
                                b.child(
                                    div()
                                        .id("fv-img-scroll")
                                        .flex_1()
                                        .min_h(px(0.0))
                                        .overflow_y_scroll()
                                        .bg(rgb(0x0f172a))
                                        .flex()
                                        .flex_col()
                                        .items_center()
                                        .justify_center()
                                        .p_4()
                                        .on_scroll_wheel(cx.listener(|this, ev: &ScrollWheelEvent, _, cx| {
                                            if ev.modifiers.control {
                                                let dy = match ev.delta {
                                                    ScrollDelta::Pixels(p) => f32::from(p.y),
                                                    ScrollDelta::Lines(l) => l.y * 24.0,
                                                };
                                                this.viewer_fit_mode = false;
                                                this.viewer_zoom = (this.viewer_zoom + dy.signum() * 0.15).clamp(0.25, 4.0);
                                                cx.notify();
                                            }
                                        }))
                                        .child(if let Some(svg_txt) = svg_source {
                                            div()
                                                .flex()
                                                .flex_col()
                                                .gap_2()
                                                .max_w(px(860.0))
                                                .p_4()
                                                .rounded_xl()
                                                .bg(rgb(0x1e293b))
                                                .child(div().text_xs().font_weight(gpui::FontWeight::BOLD).text_color(rgb(crate::theme::STATUS_READY_BORDER())).child("Sanitized SVG Preview (Scripts & external links neutralized)"))
                                                .child(gpui::img(crate::attachments::resolve_existing_local_path(&path)).max_w(px(760.0)).max_h(px(480.0)))
                                                .child(div().text_xs().text_color(rgb(crate::theme::BORDER_STRONG())).child(svg_txt.chars().take(1200).collect::<String>()))
                                                .into_any_element()
                                        } else if let Some(img_arc) = cached_img {
                                            let elem = gpui::img(img_arc);
                                            if self.viewer_fit_mode {
                                                elem.max_w(px(900.0)).max_h(px(560.0)).into_any_element()
                                            } else {
                                                elem.w(px(scaled_w)).h(px(scaled_h)).into_any_element()
                                            }
                                        } else {
                                            let elem = gpui::img(crate::attachments::resolve_existing_local_path(&path));
                                            if self.viewer_fit_mode {
                                                elem.max_w(px(900.0)).max_h(px(560.0)).into_any_element()
                                            } else {
                                                elem.w(px(scaled_w)).h(px(scaled_h)).into_any_element()
                                            }
                                        }),
                                )
                            }
                            Some(DecodedPreview::Pdf { page_count, page_texts, rendered_w, rendered_h, .. }) => {
                                let cur_pg = self.viewer_pdf_page.min(page_count.saturating_sub(1));
                                let cur_text = page_texts.get(cur_pg).cloned().unwrap_or_default();
                                let q_lower = search_q.trim().to_lowercase();
                                let match_pages: Vec<usize> = if q_lower.is_empty() {
                                    Vec::new()
                                } else {
                                    page_texts
                                        .iter()
                                        .enumerate()
                                        .filter(|(_, txt)| txt.to_lowercase().contains(&q_lower))
                                        .map(|(i, _)| i + 1)
                                        .collect()
                                };
                                b.child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .px_4()
                                        .py_2()
                                        .bg(rgb(crate::theme::BG_SUBTLE()))
                                        .border_b_1()
                                        .border_color(rgb(crate::theme::BORDER_SUBTLE()))
                                        .child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .gap_2()
                                                .child(
                                                    div()
                                                        .id("fv-pdf-prev")
                                                        .cursor_pointer()
                                                        .px_2().py_0p5().rounded_md().bg(rgb(crate::theme::BG_ELEVATED())).border_1().border_color(rgb(crate::theme::BORDER_DEFAULT())).text_xs()
                                                        .child("◀")
                                                        .on_click(cx.listener(move |this, _, _, cx| {
                                                            if cur_pg > 0 {
                                                                this.reload_viewer_pdf_page(cur_pg - 1, cx);
                                                            }
                                                        })),
                                                )
                                                .child(div().text_xs().font_weight(gpui::FontWeight::BOLD).text_color(rgb(crate::theme::INK_PRIMARY())).child(format!("Page {} of {}", cur_pg + 1, page_count)))
                                                .child(
                                                    div()
                                                        .id("fv-pdf-next")
                                                        .cursor_pointer()
                                                        .px_2().py_0p5().rounded_md().bg(rgb(crate::theme::BG_ELEVATED())).border_1().border_color(rgb(crate::theme::BORDER_DEFAULT())).text_xs()
                                                        .child("▶")
                                                        .on_click(cx.listener(move |this, _, _, cx| {
                                                            if cur_pg + 1 < page_count {
                                                                this.reload_viewer_pdf_page(cur_pg + 1, cx);
                                                            }
                                                        })),
                                                ),
                                        )
                                        .child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .gap_2()
                                                .child(
                                                    div()
                                                        .id("fv-pdf-search-box")
                                                        .cursor_text()
                                                        .w(px(210.0))
                                                        .px_2p5()
                                                        .py_1()
                                                        .rounded_lg()
                                                        .bg(rgb(crate::theme::BG_ELEVATED()))
                                                        .border_1()
                                                        .border_color(if search_focused { rgb(crate::theme::ACCENT_PRIMARY()) } else { rgb(crate::theme::BORDER_DEFAULT()) })
                                                        .text_xs()
                                                        .text_color(if search_q.is_empty() { rgb(crate::theme::INK_SUBTLE()) } else { rgb(crate::theme::INK_PRIMARY()) })
                                                        .child(if search_q.is_empty() { "Search text in PDF...".into() } else { format!("{}|", search_q) })
                                                        .on_click(cx.listener(|this, _, window, cx| {
                                                            this.active_input_field = ActiveInputField::FileViewerSearch;
                                                            window.focus(&this.focus_handle);
                                                            cx.notify();
                                                        })),
                                                )
                                                .when(!q_lower.is_empty(), |r| {
                                                    r.child(div().text_xs().text_color(rgb(crate::theme::ACCENT_INK())).child(format!("{} page match(es)", match_pages.len())))
                                                })
                                                .when(!cur_text.is_empty(), |r| {
                                                    let t_copy = cur_text.clone();
                                                    r.child(
                                                        div()
                                                            .id("fv-pdf-copy-txt")
                                                            .cursor_pointer()
                                                            .px_2().py_1().rounded_md().bg(rgb(crate::theme::BG_ELEVATED())).border_1().border_color(rgb(crate::theme::BORDER_DEFAULT())).text_xs()
                                                            .child("📋 Copy Page Text")
                                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                                cx.write_to_clipboard(gpui::ClipboardItem::new_string(t_copy.clone()));
                                                                this.toast_message = Some("Copied PDF page text".into());
                                                                cx.notify();
                                                            })),
                                                    )
                                                }),
                                        ),
                                )
                                .child(
                                    div()
                                        .flex_1()
                                        .min_h(px(0.0))
                                        .flex()
                                        .flex_row()
                                        .overflow_hidden()
                                        // Thumbnail / Page Jump Strip
                                        .child(
                                            div()
                                                .id("fv-pdf-thumbs")
                                                .w(px(120.0))
                                                .h_full()
                                                .overflow_y_scroll()
                                                .bg(rgb(crate::theme::BG_CALLOUT()))
                                                .border_r_1()
                                                .border_color(rgb(crate::theme::BORDER_SUBTLE()))
                                                .p_2()
                                                .flex()
                                                .flex_col()
                                                .gap_1p5()
                                                .children((0..page_count).map(|pg_i| {
                                                    let is_cur = pg_i == cur_pg;
                                                    let is_match = match_pages.contains(&(pg_i + 1));
                                                    div()
                                                        .id(("fv-thumb-pg", pg_i))
                                                        .cursor_pointer()
                                                        .px_2()
                                                        .py_1p5()
                                                        .rounded_lg()
                                                        .bg(if is_cur { rgb(crate::theme::ACCENT_SOFT_BG()) } else if is_match { rgb(crate::theme::STATUS_WARN_BG()) } else { rgb(crate::theme::BG_ELEVATED()) })
                                                        .border_1()
                                                        .border_color(if is_cur { rgb(crate::theme::STATUS_READY_BORDER()) } else { rgb(crate::theme::BORDER_SUBTLE()) })
                                                        .text_xs()
                                                        .font_weight(if is_cur { gpui::FontWeight::BOLD } else { gpui::FontWeight::MEDIUM })
                                                        .text_color(rgb(crate::theme::INK_PRIMARY()))
                                                        .child(format!("Page {}", pg_i + 1))
                                                        .on_click(cx.listener(move |this, _, _, cx| {
                                                            this.reload_viewer_pdf_page(pg_i, cx);
                                                        }))
                                                })),
                                        )
                                        // Rendered Page Canvas + Extracted Selectable Text Fallback
                                        .child(
                                            div()
                                                .id("fv-pdf-canvas-scroll")
                                                .flex_1()
                                                .h_full()
                                                .overflow_y_scroll()
                                                .bg(rgb(crate::theme::BG_CALLOUT()))
                                                .p_4()
                                                .flex()
                                                .flex_col()
                                                .items_center()
                                                .gap_4()
                                                .child(if let Some(png_img) = cached_img {
                                                    let elem = gpui::img(png_img).bg(rgb(crate::theme::BG_ELEVATED())).shadow_lg();
                                                    if self.viewer_fit_mode {
                                                        elem.max_w(px(760.0)).into_any_element()
                                                    } else {
                                                        let dw = (rendered_w as f32 * self.viewer_zoom * 0.65).clamp(240.0, 2000.0);
                                                        let dh = (rendered_h as f32 * self.viewer_zoom * 0.65).clamp(300.0, 2800.0);
                                                        elem.w(px(dw)).h(px(dh)).into_any_element()
                                                    }
                                                } else {
                                                    div()
                                                        .w(px(640.0))
                                                        .p_6()
                                                        .rounded_xl()
                                                        .bg(rgb(crate::theme::BG_ELEVATED()))
                                                        .text_sm()
                                                        .text_color(rgb(crate::theme::INK_PRIMARY()))
                                                        .child(if cur_text.is_empty() { "No raster image rendered; extracted text empty.".into() } else { cur_text.clone() })
                                                        .into_any_element()
                                                })
                                                .when(!cur_text.is_empty(), |col| {
                                                    col.child(
                                                        div()
                                                            .w(px(720.0))
                                                            .p_3()
                                                            .rounded_xl()
                                                            .bg(rgb(crate::theme::BG_ELEVATED()))
                                                            .flex()
                                                            .flex_col()
                                                            .gap_1()
                                                            .child(div().text_xs().font_weight(gpui::FontWeight::BOLD).text_color(rgb(crate::theme::INK_MUTED())).child("Extracted Page Text"))
                                                            .child(div().text_xs().text_color(rgb(crate::theme::INK_BODY())).child(cur_text)),
                                                    )
                                                }),
                                        ),
                                )
                            }
                            Some(DecodedPreview::RichDoc { blocks, .. }) => {
                                b.child(
                                    div()
                                        .id("fv-doc-scroll")
                                        .flex_1()
                                        .overflow_y_scroll()
                                        .p_8()
                                        .bg(rgb(crate::theme::BG_SUBTLE()))
                                        .flex()
                                        .flex_col()
                                        .items_center()
                                        .child(
                                            div()
                                                .w(px(760.0))
                                                .p_8()
                                                .rounded_xl()
                                                .bg(rgb(crate::theme::BG_ELEVATED()))
                                                .border_1()
                                                .border_color(rgb(crate::theme::BORDER_SUBTLE()))
                                                .shadow_sm()
                                                .flex()
                                                .flex_col()
                                                .gap_3()
                                                .children(blocks.into_iter().enumerate().map(|(bi, blk)| match blk.kind {
                                                    "heading" => div()
                                                        .id(("fv-doc-h", bi))
                                                        .text_base()
                                                        .font_weight(gpui::FontWeight::BOLD)
                                                        .text_color(rgb(crate::theme::INK_PRIMARY()))
                                                        .child(blk.text)
                                                        .into_any_element(),
                                                    "table" => div()
                                                        .id(("fv-doc-tbl", bi))
                                                        .flex()
                                                        .flex_col()
                                                        .border_1()
                                                        .border_color(rgb(crate::theme::BORDER_DEFAULT()))
                                                        .rounded_lg()
                                                        .overflow_hidden()
                                                        .children(blk.rows.into_iter().map(|r| {
                                                            div()
                                                                .flex()
                                                                .flex_row()
                                                                .border_b_1()
                                                                .border_color(rgb(crate::theme::BORDER_SUBTLE()))
                                                                .children(r.into_iter().map(|cell| {
                                                                    div().flex_1().px_2p5().py_1p5().text_xs().text_color(rgb(crate::theme::INK_BODY())).child(cell)
                                                                }))
                                                        }))
                                                        .into_any_element(),
                                                    _ => div()
                                                        .id(("fv-doc-p", bi))
                                                        .text_sm()
                                                        .text_color(rgb(crate::theme::INK_BODY()))
                                                        .child(blk.text)
                                                        .into_any_element(),
                                                })),
                                        ),
                                )
                            }
                            Some(DecodedPreview::Spreadsheet { sheets, .. }) => {
                                let s_idx = self.viewer_sheet_idx.min(sheets.len().saturating_sub(1));
                                let active_sheet = sheets.get(s_idx).cloned();
                                b.child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap_1p5()
                                        .px_4()
                                        .py_2()
                                        .bg(rgb(crate::theme::BG_SUBTLE()))
                                        .border_b_1()
                                        .border_color(rgb(crate::theme::BORDER_SUBTLE()))
                                        .children(sheets.iter().enumerate().map(|(i, sh)| {
                                            let is_sel = i == s_idx;
                                            div()
                                                .id(("fv-sheet-tab", i))
                                                .cursor_pointer()
                                                .px_3().py_1().rounded_lg()
                                                .bg(if is_sel { rgb(crate::theme::ACCENT_PRIMARY()) } else { rgb(crate::theme::BG_ELEVATED()) })
                                                .text_xs()
                                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                                .text_color(if is_sel { rgb(crate::theme::ACCENT_ON_PRIMARY()) } else { rgb(crate::theme::INK_BODY()) })
                                                .child(sh.name.clone())
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.viewer_sheet_idx = i;
                                                    cx.notify();
                                                }))
                                        })),
                                )
                                .child(
                                    div()
                                        .id("fv-sheet-scroll")
                                        .flex_1()
                                        .overflow_y_scroll()
                                        .p_4()
                                        .bg(rgb(crate::theme::BG_ELEVATED()))
                                        .when_some(active_sheet, |area, sh| {
                                            area.flex().flex_col().children(sh.rows.into_iter().enumerate().map(|(ri, row)| {
                                                let is_hdr = ri == 0;
                                                div()
                                                    .id(("fv-sheet-row", ri))
                                                    .flex()
                                                    .flex_row()
                                                    .bg(if is_hdr { rgb(crate::theme::BG_CALLOUT()) } else if ri % 2 == 0 { rgb(crate::theme::BG_ELEVATED()) } else { rgb(crate::theme::BG_CARD_SUBTLE()) })
                                                    .border_b_1()
                                                    .border_color(rgb(crate::theme::BORDER_SUBTLE()))
                                                    .child(div().w(px(40.0)).px_2().py_1().text_xs().text_color(rgb(crate::theme::INK_SUBTLE())).child(format!("{}", ri + 1)))
                                                    .children(row.into_iter().map(|c| {
                                                        div()
                                                            .flex_1()
                                                            .min_w(px(110.0))
                                                            .px_2p5()
                                                            .py_1()
                                                            .border_l_1()
                                                            .border_color(rgb(crate::theme::BG_SUBTLE()))
                                                            .text_xs()
                                                            .font_weight(if is_hdr { gpui::FontWeight::BOLD } else { gpui::FontWeight::NORMAL })
                                                            .text_color(rgb(crate::theme::INK_PRIMARY()))
                                                            .child(c)
                                                    }))
                                            }))
                                        }),
                                )
                            }
                            Some(DecodedPreview::Presentation { slides, .. }) => {
                                let total = slides.len();
                                let cur = self.viewer_slide_idx.min(total.saturating_sub(1));
                                let slide_opt = slides.get(cur).cloned();
                                b.child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .px_4().py_2().bg(rgb(crate::theme::BG_SUBTLE())).border_b_1().border_color(rgb(crate::theme::BORDER_SUBTLE()))
                                        .child(div().text_xs().font_weight(gpui::FontWeight::BOLD).text_color(rgb(crate::theme::INK_PRIMARY())).child(format!("Slide {} of {}", cur + 1, total.max(1))))
                                        .child(
                                            div().flex().items_center().gap_2()
                                                .child(
                                                    div().id("fv-slide-prev").cursor_pointer().px_2().py_1().rounded_md().bg(rgb(crate::theme::BG_ELEVATED())).border_1().border_color(rgb(crate::theme::BORDER_DEFAULT())).text_xs().child("◀ Prev Slide")
                                                        .on_click(cx.listener(move |this, _, _, cx| {
                                                            if cur > 0 { this.viewer_slide_idx = cur - 1; cx.notify(); }
                                                        })),
                                                )
                                                .child(
                                                    div().id("fv-slide-next").cursor_pointer().px_2().py_1().rounded_md().bg(rgb(crate::theme::BG_ELEVATED())).border_1().border_color(rgb(crate::theme::BORDER_DEFAULT())).text_xs().child("Next Slide ▶")
                                                        .on_click(cx.listener(move |this, _, _, cx| {
                                                            if cur + 1 < total { this.viewer_slide_idx = cur + 1; cx.notify(); }
                                                        })),
                                                ),
                                        ),
                                )
                                .child(
                                    div()
                                        .id("fv-slide-canvas")
                                        .flex_1()
                                        .overflow_y_scroll()
                                        .bg(rgb(crate::theme::BG_SUBTLE()))
                                        .p_8()
                                        .flex()
                                        .flex_col()
                                        .items_center()
                                        .when_some(slide_opt, |area, sl| {
                                            area.child(
                                                div()
                                                    .w(px(760.0))
                                                    .min_h(px(420.0))
                                                    .p_8()
                                                    .rounded_2xl()
                                                    .bg(rgb(crate::theme::BG_ELEVATED()))
                                                    .border_1()
                                                    .border_color(rgb(crate::theme::BORDER_SUBTLE()))
                                                    .shadow_xl()
                                                    .flex()
                                                    .flex_col()
                                                    .gap_3()
                                                    .child(div().text_xl().font_weight(gpui::FontWeight::BOLD).text_color(rgb(crate::theme::INK_PRIMARY())).child(sl.title))
                                                    .children(sl.bullets.into_iter().map(|b_line| {
                                                        div().flex().items_start().gap_2()
                                                            .child(div().text_sm().text_color(rgb(crate::theme::STATUS_READY_INK())).child("•"))
                                                            .child(div().text_sm().text_color(rgb(crate::theme::INK_BODY())).child(b_line))
                                                    }))
                                                    .when(!sl.notes.is_empty(), |box_el| {
                                                        box_el.child(div().mt_4().p_3().rounded_lg().bg(rgb(crate::theme::BG_CALLOUT())).text_xs().text_color(rgb(crate::theme::INK_MUTED())).child(format!("Notes: {}", sl.notes)))
                                                    }),
                                            )
                                        }),
                                )
                            }
                            Some(DecodedPreview::TextCode { language, is_readonly_html, lines, truncated, .. }) => {
                                b.child(
                                    div()
                                        .id("fv-code-scroll")
                                        .flex_1()
                                        .overflow_y_scroll()
                                        .bg(rgb(0x0f172a))
                                        .p_4()
                                        .flex()
                                        .flex_col()
                                        .gap_1()
                                        .when(is_readonly_html || truncated, |col| {
                                            col.child(
                                                div().px_3().py_1p5().mb_2().rounded_lg().bg(rgb(0x1e293b)).text_xs().text_color(rgb(0xfde68a))
                                                    .child(if is_readonly_html {
                                                        format!("Read-Only Sanitized {} Source (Scripts Never Executed)", language)
                                                    } else {
                                                        format!("{} Preview (Truncated to first 512 KB for speed)", language)
                                                    }),
                                            )
                                        })
                                        .children(lines.into_iter().map(|ln| {
                                            let fg = match ln.kind {
                                                CodeLineKind::Comment => rgb(0x64748b),
                                                CodeLineKind::Heading => rgb(0x38bdf8),
                                                CodeLineKind::Keyword => rgb(0xc084fc),
                                                CodeLineKind::KeyValue => rgb(0x34d399),
                                                CodeLineKind::Normal => rgb(0xe2e8f0),
                                            };
                                            div()
                                                .flex()
                                                .flex_row()
                                                .gap_3()
                                                .child(div().w(px(44.0)).text_xs().text_color(rgb(crate::theme::CODE_MUTED)).child(format!("{:>4}", ln.number)))
                                                .child(div().text_xs().text_color(fg).child(ln.text))
                                        })),
                                )
                            }
                            Some(DecodedPreview::Media { kind, format_label, byte_size }) => {
                                let is_playing = self.viewer_media_playing;
                                b.items_center().justify_center().bg(rgb(0x0f172a)).p_8().child(
                                    div()
                                        .w(px(460.0))
                                        .p_6()
                                        .rounded_2xl()
                                        .bg(rgb(0x1e293b))
                                        .border_1()
                                        .border_color(rgb(crate::theme::INK_BODY()))
                                        .flex()
                                        .flex_col()
                                        .items_center()
                                        .gap_4()
                                        .child(div().text_2xl().child(if kind == "AUDIO" { "🎵" } else { "🎬" }))
                                        .child(div().text_sm().font_weight(gpui::FontWeight::BOLD).text_color(rgb(0xffffff)).child(file.filename.clone()))
                                        .child(div().text_xs().text_color(rgb(0x94a3b8)).child(format!("In-App {} • {} • {}", kind, format_label, crate::attachments::format_bytes(byte_size))))
                                        .child(
                                            div().flex().items_center().gap_2()
                                                .child(
                                                    div()
                                                        .id("fv-media-play-btn")
                                                        .cursor_pointer()
                                                        .px_4().py_2().rounded_xl()
                                                        .bg(rgb(0x10b981)).hover(|s| s.bg(rgb(0x059669)))
                                                        .text_xs().font_weight(gpui::FontWeight::BOLD).text_color(rgb(0xffffff))
                                                        .child(if is_playing { "⏸ Pause Playback" } else { "▶ Play In-App" })
                                                        .on_click(cx.listener(|this, _, _, cx| this.toggle_viewer_media_playback(cx))),
                                                )
                                                .child(
                                                    div()
                                                        .id("fv-media-stop-btn")
                                                        .cursor_pointer()
                                                        .px_3().py_2().rounded_xl()
                                                        .bg(rgb(0x334155)).hover(|s| s.bg(rgb(0x475569)))
                                                        .text_xs().text_color(rgb(0xffffff))
                                                        .child("⏹ Stop")
                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                            let _ = crate::file_preview::mci_control("close gc_media");
                                                            this.viewer_media_playing = false;
                                                            cx.notify();
                                                        })),
                                                ),
                                        ),
                                )
                            }
                            Some(DecodedPreview::Archive { entries }) => {
                                b.child(
                                    div()
                                        .id("fv-zip-scroll")
                                        .flex_1()
                                        .overflow_y_scroll()
                                        .p_6()
                                        .flex()
                                        .flex_col()
                                        .gap_1p5()
                                        .child(div().pb_2().text_xs().font_weight(gpui::FontWeight::BOLD).text_color(rgb(crate::theme::ACCENT_INK())).child(format!("Safe Archive Inspection ({} entries — Not Extracted)", entries.len())))
                                        .children(entries.into_iter().enumerate().map(|(i, e)| {
                                            div()
                                                .id(("fv-zip-entry", i))
                                                .flex().items_center().justify_between().px_3().py_1p5().rounded_lg().bg(rgb(crate::theme::BG_CALLOUT())).border_1().border_color(rgb(crate::theme::BORDER_SUBTLE()))
                                                .child(div().text_xs().text_color(rgb(crate::theme::INK_PRIMARY())).child(format!("{} {}", if e.is_dir { "📁" } else { "📄" }, e.name)))
                                                .child(div().text_xs().text_color(rgb(crate::theme::INK_MUTED())).child(crate::attachments::format_bytes(e.uncompressed_size)))
                                        })),
                                )
                            }
                            Some(DecodedPreview::UnsupportedOrBlocked { reason }) => {
                                b.items_center().justify_center().p_8().child(
                                    div().max_w(px(500.0)).p_6().rounded_2xl().bg(rgb(crate::theme::STATUS_WARN_BG())).border_1().border_color(rgb(crate::theme::STATUS_WARN_BORDER())).flex().flex_col().gap_2()
                                        .child(div().text_sm().font_weight(gpui::FontWeight::BOLD).text_color(rgb(crate::theme::STATUS_WARN_INK())).child("Sandboxed File Notice"))
                                        .child(div().text_xs().text_color(rgb(crate::theme::INK_BODY())).child(reason)),
                                )
                            }
                            None => b,
                        }
                    }),
            );

        div()
            .id("file-viewer-backdrop")
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .bg(gpui::rgba(crate::theme::BG_BACKDROP))
            .on_mouse_down(MouseButton::Left, cx.listener(|this, _, window, cx| {
                this.close_file_viewer(cx);
                let fh = this.composer_editor.read(cx).focus_handle.clone();
                window.focus(&fh);
            }))
            .child(card)
            .into_any_element()
    }
}

