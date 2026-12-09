use crate::webview::types::ProviderType;

pub struct DomExtScripts;

impl DomExtScripts {
    pub fn get_current_url() -> &'static str {
        r#"(function() {
            return JSON.stringify({
                url: window.location.href || "",
                title: document.title || "",
                success: true
            });
        })()"#
    }

    pub fn inspect_upload_capabilities() -> &'static str {
        r#"(function() {
            const inputs = Array.from(document.querySelectorAll('input[type="file"]'));
            const accepts = [];
            for (const inp of inputs) {
                const a = (inp.getAttribute('accept') || '').trim();
                if (a) {
                    for (const part of a.split(',')) {
                        const clean = part.trim();
                        if (clean && !accepts.includes(clean)) accepts.push(clean);
                    }
                }
            }
            return JSON.stringify({
                input_count: inputs.length,
                accept_tokens: accepts,
                has_upload_button: !!document.querySelector('button[aria-label*="Attach" i], button[aria-label*="Upload" i], button[aria-label*="Add" i], button[data-testid*="attach" i], button[data-testid*="upload" i]'),
                success: true
            });
        })()"#
    }

    pub fn click_attach_trigger(provider: ProviderType) -> String {
        let extra = match provider {
            ProviderType::Grok => {
                r#"document.querySelector('button[aria-label*="Attach" i], button[aria-label*="Add image" i], button[aria-label*="Upload" i], form button[type="button"]:has(svg)') "#
            }
            ProviderType::ChatGPT => {
                r#"document.querySelector('button[data-testid*="attach" i], button[aria-label*="Attach" i], button[aria-label*="Add files" i]') "#
            }
            ProviderType::Claude => {
                r#"document.querySelector('button[aria-label*="Upload" i], button[aria-label*="Attach" i], button[data-testid*="file-upload" i]') "#
            }
            ProviderType::Gemini => {
                r#"document.querySelector('button[aria-label*="Upload" i], button[aria-label*="Add files" i], button[aria-label*="Add image" i], button.upload-card-button') "#
            }
            _ => r#"null"#,
        };
        format!(
            r#"(function() {{
                const selectors = [
                    'button[aria-label*="Attach" i]',
                    'button[aria-label*="Upload" i]',
                    'button[aria-label*="Add file" i]',
                    'button[aria-label*="Add image" i]',
                    'button[data-testid*="attach" i]',
                    'button[data-testid*="upload" i]',
                    'label[for*="file" i]'
                ];
                let btn = ({});
                if (!btn) {{
                    for (const sel of selectors) {{
                        const cand = document.querySelector(sel);
                        if (cand && cand.offsetParent !== null) {{ btn = cand; break; }}
                    }}
                }}
                if (!btn) return JSON.stringify({{ clicked: false, error: "No attach button found" }});
                btn.click();
                return JSON.stringify({{ clicked: true, tag: btn.tagName, label: btn.getAttribute("aria-label") || "" }});
            }})()"#,
            extra
        )
    }

    /// Evaluates candidate `<input type="file">` elements on page and marks best match with `data-gc-upload-target="1"`
    /// so CDP `DOM.querySelector` resolves the exact composer upload input safely.
    pub fn mark_best_file_input() -> &'static str {
        r#"(function() {
            const inputs = Array.from(document.querySelectorAll('input[type="file"]'));
            for (const i of inputs) i.removeAttribute('data-gc-upload-target');
            if (inputs.length === 0) {
                return JSON.stringify({ found: false, count: 0 });
            }
            const composer = document.querySelector('form textarea, form [contenteditable="true"], [contenteditable="true"], textarea');
            let best = inputs[0];
            let bestScore = -999;
            for (const inp of inputs) {
                let s = 0;
                const accept = (inp.getAttribute('accept') || '').toLowerCase();
                if (accept.includes('image') || accept.includes('*') || accept === '') s += 5;
                if (inp.multiple) s += 3;
                if (composer) {
                    const form = composer.closest('form');
                    if (form && form.contains(inp)) s += 20;
                    const ir = inp.getBoundingClientRect();
                    const cr = composer.getBoundingClientRect();
                    if (ir.width > 0 || ir.height > 0) s += 2;
                    const dist = Math.abs(ir.top - cr.top);
                    if (dist < 280) s += 8;
                }
                if (s > bestScore) {
                    bestScore = s;
                    best = inp;
                }
            }
            best.setAttribute('data-gc-upload-target', '1');
            return JSON.stringify({
                found: true,
                count: inputs.length,
                accept: best.getAttribute('accept') || '',
                multiple: !!best.multiple
            });
        })()"#
    }

    pub fn dispatch_file_input_events() -> &'static str {
        r#"(function() {
            const inp = document.querySelector('input[type="file"][data-gc-upload-target="1"]') || document.querySelector('input[type="file"]');
            if (!inp) return JSON.stringify({ ok: false, files_count: 0 });
            try {
                inp.dispatchEvent(new Event('input', { bubbles: true, cancelable: true }));
                inp.dispatchEvent(new Event('change', { bubbles: true, cancelable: true }));
            } catch (_) {}
            const names = inp.files ? Array.from(inp.files).map(f => f.name) : [];
            return JSON.stringify({ ok: names.length > 0, files_count: names.length, names: names });
        })()"#
    }

    pub fn paste_file_via_datatransfer(filename: &str, mime_type: &str, base64_data: &str) -> String {
        let name_j = serde_json::to_string(filename).unwrap_or_else(|_| "\"file\"".into());
        let mime_j = serde_json::to_string(mime_type).unwrap_or_else(|_| "\"application/octet-stream\"".into());
        let b64_j = serde_json::to_string(base64_data).unwrap_or_else(|_| "\"\"".into());
        format!(
            r#"(function() {{
                const fname = {};
                const mtype = {};
                const b64 = {};
                const target = document.querySelector('form [contenteditable="true"], form textarea, [contenteditable="true"], textarea');
                if (!target) return JSON.stringify({{ success: false, error: "Composer target not found for paste fallback" }});
                target.focus();
                const bin = atob(b64);
                const bytes = new Uint8Array(bin.length);
                for (let i = 0; i < bin.length; i++) bytes[i] = bin.charCodeAt(i);
                const file = new File([bytes], fname, {{ type: mtype }});
                const dt = new DataTransfer();
                dt.items.add(file);
                let ok = false;
                try {{
                    const pasteEvt = new ClipboardEvent('paste', {{ bubbles: true, cancelable: true, clipboardData: dt }});
                    target.dispatchEvent(pasteEvt);
                    ok = true;
                }} catch (_) {{}}
                try {{
                    const dropTarget = target.closest('form') || target;
                    const dropEvt = new DragEvent('drop', {{ bubbles: true, cancelable: true, dataTransfer: dt }});
                    dropTarget.dispatchEvent(dropEvt);
                    ok = true;
                }} catch (_) {{}}
                return JSON.stringify({{ success: ok }});
            }})()"#,
            name_j, mime_j, b64_j
        )
    }

    /// Clears stale or stuck composer attachment chips and resets file inputs so an old failed/pending
    /// upload never blocks subsequent prompts or duplicates files.
    pub fn clear_composer_attachments(only_stuck: bool) -> String {
        format!(
            r#"(function() {{
                const onlyStuck = {};
                let removed = 0;
                const chips = Array.from(document.querySelectorAll('[data-attachment]'));
                for (const chip of chips) {{
                    const st = (chip.getAttribute('data-state') || '').toLowerCase();
                    const txt = (chip.innerText || '').toLowerCase();
                    const isStuck = st === 'uploading' || st === 'pending' || st === 'error' || st === 'failed' || txt.includes('uploading');
                    if (!onlyStuck || isStuck) {{
                        const rm = chip.querySelector('button[aria-label*="Remove" i], button[aria-label*="Delete" i], button[aria-label*="Close" i]');
                        if (rm) {{
                            rm.click();
                            removed++;
                        }}
                    }}
                }}
                if (!onlyStuck) {{
                    for (const inp of document.querySelectorAll('input[type="file"]')) {{
                        try {{ inp.value = ''; }} catch (_) {{}}
                    }}
                }}
                return JSON.stringify({{ cleared: removed, total_chips_seen: chips.length, success: true }});
            }})()"#,
            only_stuck
        )
    }

    pub fn verify_uploaded_attachments(expected_filenames: &[String], baseline_preview_count: usize) -> String {
        let names_j = serde_json::to_string(expected_filenames).unwrap_or_else(|_| "[]".into());
        format!(
            r#"(function() {{
                const expected = {};
                const baseCount = {};
                const root = document.querySelector('form') || document.querySelector('main') || document.body;
                if (!root) return JSON.stringify({{ verified: false, pending: false, error: "DOM root missing" }});

                // 1. Check explicit upload error alerts / toasts / failed attachment chips
                const errorEls = Array.from(document.querySelectorAll('[role="alert"], [class*="error" i], [class*="toast" i], [data-attachment][data-state="error"], [data-attachment][data-state="failed"]'));
                for (const el of errorEls) {{
                    if (el.hasAttribute && el.hasAttribute('data-attachment')) {{
                        const t = (el.innerText || 'Provider reported upload error on attachment chip').trim();
                        return JSON.stringify({{ verified: false, pending: false, error: t.slice(0, 220) }});
                    }}
                    const t = (el.innerText || '').trim();
                    const low = t.toLowerCase();
                    if (t && t.length < 240 && (low.includes('unsupported') || low.includes('failed to upload') || low.includes('could not upload') || low.includes('file too large') || low.includes('not allowed') || low.includes('upload failed'))) {{
                        return JSON.stringify({{ verified: false, pending: false, error: t }});
                    }}
                }}

                // 2. Check active upload progress spinners & provider-specific uploading states (e.g. Grok data-state="uploading")
                const attChips = Array.from(root.querySelectorAll('[data-attachment]'));
                const chipUploading = attChips.some(el => {{
                    const st = (el.getAttribute('data-state') || '').toLowerCase();
                    const txt = (el.innerText || '').toLowerCase();
                    return st === 'uploading' || st === 'pending' || st === 'processing' || st === 'loading' || /\buploading\b/i.test(txt);
                }});
                const submitWaiting = !!root.querySelector('button[aria-label*="when the upload finishes" i], button[aria-label*="uploading" i][disabled]');
                const uploadBusy = chipUploading || submitWaiting || !!root.querySelector('[aria-busy="true"], progress, [role="progressbar"], [class*="uploading" i], [class*="spinner" i], button[aria-label*="Stop" i][disabled]');

                // 3. Look for uploaded thumbnails/chips/filenames near composer or active form
                const formEl = document.querySelector('form') || document.querySelector('[contenteditable="true"]')?.parentElement?.parentElement || document.body;
                const labelParts = [
                    formEl.innerText || '',
                    ...Array.from(formEl.querySelectorAll('img[alt]')).map(i => i.getAttribute('alt') || ''),
                    ...Array.from(formEl.querySelectorAll('[aria-label]')).map(e => e.getAttribute('aria-label') || '')
                ];
                const formText = labelParts.join(' ').toLowerCase();
                const previewImgs = Array.from(formEl.querySelectorAll('img')).filter(im => {{
                    const w = im.naturalWidth || im.clientWidth || 0;
                    const alt = (im.alt || '').toLowerCase();
                    const src = (im.currentSrc || im.src || '').toLowerCase();
                    return (src.startsWith('blob:') || src.startsWith('data:') || src.includes('assets.') || alt.includes('preview') || alt.includes('upload') || alt.includes('attach') || w >= 28) && !src.includes('avatar') && !alt.includes('avatar');
                }});
                const fileChips = Array.from(formEl.querySelectorAll('[data-attachment], [data-testid*="attachment" i], [data-testid*="file" i], [aria-label*="Remove" i], button[aria-label*="Delete" i], [class*="attachment" i], [class*="file-chip" i], [class*="preview" i]'));

                // Also inspect file inputs' own FileList if not yet cleared by SPA
                const inputFiles = [];
                for (const inp of document.querySelectorAll('input[type="file"]')) {{
                    if (inp.files) {{
                        for (const f of Array.from(inp.files)) inputFiles.push(f.name);
                    }}
                }}

                const matched = [];
                for (const fname of expected) {{
                    const low = fname.toLowerCase();
                    const stem = low.includes('.') ? low.slice(0, low.lastIndexOf('.')) : low;
                    if (formText.includes(low) || (stem.length >= 4 && formText.includes(stem)) || inputFiles.some(x => x.toLowerCase() === low)) {{
                        matched.push(fname);
                    }}
                }}

                const previewDelta = (previewImgs.length + fileChips.length) > baseCount || previewImgs.length > 0 || fileChips.length > 0;
                const verified = !uploadBusy && (matched.length >= expected.length || (previewDelta && expected.length > 0 && matched.length + previewImgs.length + fileChips.length >= expected.length));
                return JSON.stringify({{
                    verified: verified,
                    pending: uploadBusy,
                    matched_filenames: matched,
                    preview_img_count: previewImgs.length,
                    chip_count: fileChips.length,
                    input_file_count: inputFiles.length,
                    error: null
                }});
            }})()"#,
            names_j, baseline_preview_count
        )
    }

    pub fn detect_context_limit_warning() -> &'static str {
        r#"(function() {
            const txt = (document.body?.innerText || '').toLowerCase();
            const hits = [
                'maximum length for this conversation',
                'reached the limit for this conversation',
                'conversation is too long',
                'start a new chat',
                'message limit reached',
                'context length exceeded',
                'too many messages in this chat'
            ];
            for (const h of hits) {
                if (txt.includes(h)) {
                    return JSON.stringify({ limit_hit: true, matched: h });
                }
            }
            return JSON.stringify({ limit_hit: false, matched: null });
        })()"#
    }

    pub fn start_new_chat(provider: ProviderType) -> String {
        let fallback_url = provider.default_url();
        format!(
            r#"(function() {{
                const selectors = [
                    'a[href="/"]',
                    'a[aria-label*="New chat" i]',
                    'button[aria-label*="New chat" i]',
                    'button[aria-label*="New conversation" i]',
                    'button[data-testid*="new-chat" i]',
                    'a[data-testid*="new-chat" i]'
                ];
                for (const sel of selectors) {{
                    const el = document.querySelector(sel);
                    if (el && el.offsetParent !== null) {{
                        el.click();
                        return JSON.stringify({{ clicked: true, url: window.location.href }});
                    }}
                }}
                window.location.assign({});
                return JSON.stringify({{ clicked: false, navigated: true, url: {} }});
            }})()"#,
            serde_json::to_string(fallback_url).unwrap_or_else(|_| "\"about:blank\"".into()),
            serde_json::to_string(fallback_url).unwrap_or_else(|_| "\"about:blank\"".into())
        )
    }
}
