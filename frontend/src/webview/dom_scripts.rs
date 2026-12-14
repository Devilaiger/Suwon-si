//! Safe, controlled DOM interaction templates for AI web agents.
//! No arbitrary JavaScript execution is allowed; only these vetted operations run.

use crate::webview::types::ProviderType;

pub struct DomScripts;

impl DomScripts {
    /// Checks whether the user is on a login/auth page vs an actually authenticated chat UI.
    /// Rejects guest homepage composers, login/OAuth redirects, visible Sign-in CTAs, and challenges.
    pub fn check_login_state(provider: ProviderType) -> String {
        let (auth_hosts_js, login_sel_js, auth_sel_js, input_sel_js, require_marker_on_guest_site) = match provider {
            ProviderType::ChatGPT => (
                "['auth.openai.com', 'auth0.openai.com', 'login.live.com']",
                "button[data-testid=\"login-button\"], button[data-testid=\"signup-button\"], a[href*=\"/login\"], input[name=\"password\"], input[type=\"email\"]",
                "[data-testid=\"profile-button\"], button[aria-label*=\"Open profile\" i], nav a[href^=\"/c/\"], [data-testid=\"accounts-profile-button\"]",
                "#prompt-textarea, textarea, div[contenteditable=\"true\"]",
                true,
            ),
            ProviderType::Claude => (
                "['accounts.google.com']",
                "input[type=\"email\"], input[type=\"password\"], button[data-testid=\"login-btn\"], button[data-testid=\"login-with-google\"]",
                "[data-testid=\"user-menu-button\"], button[aria-label*=\"Account\" i], a[href=\"/recents\"]",
                "div[contenteditable=\"true\"], textarea",
                false,
            ),
            ProviderType::Gemini => (
                "['accounts.google.com']",
                "a[href*=\"accounts.google.com/ServiceLogin\"], a[href*=\"accounts.google.com/InteractiveLogin\"], input[type=\"email\"], input[type=\"password\"]",
                "a[href*=\"accounts.google.com/SignOutOptions\"], button[aria-label*=\"Google Account\" i], a[aria-label*=\"Google Account\" i]",
                "rich-textarea div[contenteditable=\"true\"], textarea, div[contenteditable=\"true\"]",
                true,
            ),
            ProviderType::DeepSeek => (
                "['auth.deepseek.com']",
                "input[type=\"password\"], input[type=\"tel\"], .ds-sign-in, [class*=\"login\" i] input",
                ".ds-icon-button, [class*=\"user-avatar\" i], [class*=\"avatar\" i]",
                "#chat-input, textarea, div[contenteditable=\"true\"]",
                false,
            ),
            ProviderType::Kimi => (
                "[]",
                "input[type=\"password\"], input[type=\"tel\"], [class*=\"login-modal\" i], [class*=\"login-box\" i]",
                "[class*=\"user-info\" i], [class*=\"avatar\" i]",
                "div[contenteditable=\"true\"], textarea",
                false,
            ),
            ProviderType::ZaiGlm => (
                "[]",
                "input[type=\"password\"], input[type=\"tel\"], [class*=\"login-dialog\" i], [class*=\"login-form\" i]",
                "[class*=\"avatar\" i], button[aria-label*=\"profile\" i]",
                "textarea, div[contenteditable=\"true\"]",
                true,
            ),
            ProviderType::Grok => (
                "['accounts.x.ai']",
                "a[href*=\"accounts.x.ai\"], input[type=\"password\"], input[name=\"text\"]",
                "button[aria-label*=\"Account\" i], button[aria-label*=\"Profile\" i], button[aria-label*=\"Menu\" i], [data-testid*=\"user\" i], a[href=\"/library\"], a[href*=\"library\"]",
                "div.ProseMirror[contenteditable=\"true\"], div[contenteditable=\"true\"], textarea",
                true,
            ),
            ProviderType::Mistral => (
                "['auth.mistral.ai']",
                "input[type=\"password\"], input[name=\"password\"], input[type=\"email\"]",
                "[data-testid*=\"user\" i], button[aria-label*=\"Account\" i], [class*=\"avatar\" i]",
                "textarea, div[contenteditable=\"true\"]",
                false,
            ),
            ProviderType::Qwen => (
                "['auth.qwen.ai', 'account.aliyun.com']",
                "input[type=\"password\"], input[type=\"email\"], [class*=\"login\" i] input",
                "[class*=\"avatar\" i], [class*=\"userName\" i], [class*=\"user-info\" i]",
                "textarea, div[contenteditable=\"true\"]",
                true,
            ),
            ProviderType::Perplexity => (
                "[]",
                "input[type=\"email\"], input[type=\"password\"], button[data-testid=\"signin-button\"]",
                "[data-testid=\"user-menu\"], [class*=\"UserAvatar\" i], a[href=\"/settings\"]",
                "textarea, div[contenteditable=\"true\"]",
                true,
            ),
            ProviderType::Genspark => (
                "['login.genspark.ai']",
                "input[type=\"password\"], input[type=\"email\"], [class*=\"login-modal\" i]",
                "a[href*=\"/settings\"], [class*=\"user-avatar\" i], [class*=\"profile\" i]",
                "textarea, div[contenteditable=\"true\"]",
                true,
            ),
            ProviderType::MetaAi => (
                "['auth.meta.com']",
                "input[type=\"password\"], input[name=\"pass\"], input[name=\"email\"]",
                "button[aria-label*=\"Account\" i], button[aria-label*=\"Profile\" i], [aria-label*=\"Your profile\" i]",
                "textarea, div[contenteditable=\"true\"]",
                true,
            ),
        };

        format!(
            r#"
(() => {{
    const href = (window.location.href || '').toLowerCase();
    const title = (document.title || '');
    const titleLower = title.toLowerCase();
    const host = (window.location.hostname || '').toLowerCase();
    const authHosts = {auth_hosts};
    const isAuthUrl = !href || href === 'about:blank'
        || authHosts.some(h => host === h || host.endsWith('.' + h))
        || href.includes('/login')
        || href.includes('/signin')
        || href.includes('/sign-in')
        || href.includes('/sign_in')
        || href.includes('/auth/')
        || href.includes('oauth');

    const bodyText = ((document.body && document.body.innerText) || '').slice(0, 2000).toLowerCase();
    const isChallenge = !!(
        document.querySelector('#challenge-running, #cf-challenge-running, iframe[src*="challenges.cloudflare.com"], iframe[src*="hcaptcha.com"]') ||
        titleLower.includes('just a moment') ||
        titleLower.includes('attention required') ||
        (bodyText.includes('verify you are human') && !document.querySelector({input_sel:?}))
    );

    const hasLoginGate = !!document.querySelector({login_sel:?});
    const loginTitle = titleLower.includes('log in') || titleLower.includes('sign in') || titleLower.includes('login');

    const isVisible = (el) => {{
        if (!el) return false;
        const st = window.getComputedStyle(el);
        if (!st || st.display === 'none' || st.visibility === 'hidden' || st.opacity === '0') return false;
        const r = el.getBoundingClientRect ? el.getBoundingClientRect() : {{ width: 1, height: 1 }};
        return r.width > 0 && r.height > 0;
    }};

    const hasLoginCta = Array.from(document.querySelectorAll('a, button, [role="button"]')).some(el => {{
        if (!isVisible(el)) return false;
        const t = (el.innerText || el.getAttribute('aria-label') || '').trim().toLowerCase().replace(/\s+/g, ' ');
        return t === 'log in' || t === 'sign in' || t === 'sign up' || t === 'login'
            || t === 'sign in / sign up' || t === 'log in / sign up' || t === 'create account'
            || t === 'continue with google' || t === 'continue with email'
            || t === '登录' || t === '立即登录';
    }});

    const hasAuthMarker = Array.from(document.querySelectorAll({auth_sel:?})).some(isVisible);
    const hasInput = Array.from(document.querySelectorAll({input_sel:?})).some(isVisible);

    const inconclusive = isChallenge
        || !href
        || href === 'about:blank'
        || href.startsWith('edge://')
        || href.startsWith('chrome://')
        || (!hasAuthMarker && !hasInput && !hasLoginGate && !hasLoginCta && !isAuthUrl);

    const guestBlocked = ({require_marker} && hasInput && !hasAuthMarker && hasLoginCta);
    const isLoginRequired = !isChallenge && (isAuthUrl || hasLoginGate || guestBlocked || ((loginTitle || hasLoginCta) && !hasAuthMarker));
    const isAuthenticated = !isChallenge && !inconclusive && !isLoginRequired && (hasAuthMarker || (hasInput && !hasLoginCta && !{require_marker}));

    return JSON.stringify({{
        is_login_required: isLoginRequired,
        is_authenticated: isAuthenticated,
        has_input: hasInput,
        has_auth_marker: hasAuthMarker,
        has_login_cta: hasLoginCta,
        is_challenge: isChallenge,
        inconclusive: inconclusive,
        url: window.location.href,
        title: title
    }});
}})()
"#,
            auth_hosts = auth_hosts_js,
            login_sel = login_sel_js,
            auth_sel = auth_sel_js,
            input_sel = input_sel_js,
            require_marker = require_marker_on_guest_site,
        )
    }

    /// Inspects visible page text, headings, and input readiness.
    pub fn inspect_page() -> &'static str {
        r#"
(() => {
    const headings = Array.from(document.querySelectorAll('h1, h2, h3'))
        .map(h => h.innerText.trim())
        .filter(t => t.length > 0)
        .slice(0, 10);
    const paragraphs = Array.from(document.querySelectorAll('p'))
        .map(p => p.innerText.trim())
        .filter(t => t.length > 0)
        .slice(0, 5);
    const hasInput = !!(
        document.querySelector('textarea') ||
        document.querySelector('div[contenteditable="true"]')
    );
    return JSON.stringify({
        title: document.title,
        url: window.location.href,
        headings: headings,
        sample_text: paragraphs,
        input_ready: hasInput
    });
})()
"#
    }

    /// Locates interactive elements (buttons, inputs, links).
    pub fn locate_interactive() -> &'static str {
        r#"
(() => {
    const buttons = Array.from(document.querySelectorAll('button'))
        .map(b => ({
            tag: 'button',
            text: b.innerText.trim() || b.getAttribute('aria-label') || '',
            id: b.id || '',
            test_id: b.getAttribute('data-testid') || ''
        }))
        .filter(b => b.text.length > 0 || b.test_id.length > 0)
        .slice(0, 15);

    const inputs = Array.from(document.querySelectorAll('input, textarea, div[contenteditable="true"]'))
        .map(i => ({
            tag: i.tagName.toLowerCase(),
            placeholder: i.getAttribute('placeholder') || '',
            id: i.id || '',
            contenteditable: i.getAttribute('contenteditable') === 'true'
        }))
        .slice(0, 5);

    return JSON.stringify({
        buttons: buttons,
        inputs: inputs
    });
})()
"#
    }

    /// Enters the complete prompt verbatim into the prompt input field and verifies readback.
    pub fn type_text(escaped_text: &str, provider: ProviderType) -> String {
        let selector = match provider {
            ProviderType::ChatGPT => "#prompt-textarea, textarea, div[contenteditable=\"true\"]",
            ProviderType::Claude => "div[contenteditable=\"true\"], textarea",
            ProviderType::Gemini => "rich-textarea div[contenteditable=\"true\"], textarea, div[contenteditable=\"true\"]",
            ProviderType::DeepSeek => "#chat-input, textarea, div[contenteditable=\"true\"]",
            ProviderType::Kimi => "div[contenteditable=\"true\"], textarea",
            ProviderType::ZaiGlm => "textarea, div[contenteditable=\"true\"]",
            ProviderType::Grok => "div.ProseMirror[contenteditable=\"true\"], div[contenteditable=\"true\"], textarea",
            ProviderType::Mistral => "textarea, div[contenteditable=\"true\"]",
            ProviderType::Qwen => "textarea, div[contenteditable=\"true\"]",
            ProviderType::Perplexity => "textarea, div[contenteditable=\"true\"]",
            ProviderType::Genspark => "textarea, div[contenteditable=\"true\"]",
            ProviderType::MetaAi => "textarea, div[contenteditable=\"true\"]",
        };

        format!(r#"
(() => {{
    const text = {escaped_text};
    const candidates = Array.from(document.querySelectorAll('{selector}'));
    const input = candidates.find(el => !el.disabled && el.getClientRects().length > 0) || candidates.find(el => !el.disabled) || candidates[0];
    if (!input) {{
        return JSON.stringify({{ success: false, error: "Input field not found" }});
    }}
    input.focus();
    const tag = input.tagName.toLowerCase();
    const norm = (s) => (s || '').replace(/\r\n/g, '\n').trim();
    const normWs = (s) => (s || '').replace(/\s+/g, ' ').trim();
    const expectedNorm = norm(text);
    const expectedWs = normWs(text);

    if (tag === 'textarea' || tag === 'input') {{
        const proto = tag === 'textarea' ? window.HTMLTextAreaElement.prototype : window.HTMLInputElement.prototype;
        const setter = Object.getOwnPropertyDescriptor(proto, 'value')?.set;
        if (setter) {{
            setter.call(input, text);
        }} else {{
            input.value = text;
        }}
        input.dispatchEvent(new InputEvent('input', {{ bubbles: true, inputType: 'insertText', data: text }}));
        input.dispatchEvent(new Event('change', {{ bubbles: true }}));
    }} else {{
        let inserted = false;
        try {{
            const sel = window.getSelection();
            const range = document.createRange();
            range.selectNodeContents(input);
            sel.removeAllRanges();
            sel.addRange(range);
            inserted = document.execCommand('insertText', false, text);
        }} catch (_) {{
            inserted = false;
        }}
        const readAfterExec = normWs(input.innerText || input.textContent || '');
        if (!inserted || (expectedWs.length > 0 && readAfterExec !== expectedWs)) {{
            try {{
                const dt = new DataTransfer();
                dt.setData('text/plain', text);
                input.dispatchEvent(new ClipboardEvent('paste', {{ bubbles: true, cancelable: true, clipboardData: dt }}));
            }} catch (_) {{}}
            const readAfterPaste = normWs(input.innerText || input.textContent || '');
            if (expectedWs.length > 0 && readAfterPaste !== expectedWs) {{
                // Build explicit paragraphs for ProseMirror / TipTap / headless editors without dropping @mentions or newlines
                input.innerHTML = '';
                const lines = text.split('\n');
                for (const line of lines) {{
                    const p = document.createElement('p');
                    if (line.length === 0) {{
                        p.appendChild(document.createElement('br'));
                    }} else {{
                        p.textContent = line;
                    }}
                    input.appendChild(p);
                }}
                input.dispatchEvent(new InputEvent('input', {{ bubbles: true, inputType: 'insertFromPaste', data: text }}));
                input.dispatchEvent(new Event('change', {{ bubbles: true }}));
            }}
        }}
    }}
    const entered = norm(tag === 'textarea' || tag === 'input' ? input.value : (input.innerText || input.textContent));
    return JSON.stringify({{
        success: expectedNorm.length === 0 || entered.length > 0,
        text_length: entered.length,
        expected_length: expectedNorm.length
    }});
}})()
"#)
    }

    /// Submits the active prompt.
    pub fn submit_prompt(provider: ProviderType) -> String {
        let btn_selector = match provider {
            ProviderType::ChatGPT => "button[data-testid=\"send-button\"], button[aria-label=\"Send prompt\"], button[aria-label=\"Send message\"]",
            ProviderType::Claude => "button[aria-label=\"Send Message\"], button[aria-label*=\"Send\" i]",
            ProviderType::Gemini => "button.send-button, button[aria-label=\"Send message\"], button[aria-label*=\"Submit\" i]",
            ProviderType::Grok => "button[data-composer-action=\"send\"], button[aria-label=\"Submit\"], button[type=\"submit\"], button[aria-label*=\"Send\" i]",
            _ => "button[type=\"submit\"], button[aria-label*=\"Send\" i], button[aria-label*=\"Submit\" i]",
        };

        format!(r#"
(() => {{
    const waitingUploadBtn = document.querySelector('button[aria-label*="when the upload finishes" i], [data-attachment][data-state="uploading"], [data-attachment][data-state="pending"]');
    if (waitingUploadBtn) {{
        return JSON.stringify({{ success: false, upload_pending: true, error: "Provider composer has an attachment still uploading; cannot submit cleanly" }});
    }}
    const isBlockedLabel = (b) => {{
        const aria = (b?.getAttribute('aria-label') || '').toLowerCase();
        return aria.includes('when the upload finishes') || aria.includes('uploading');
    }};
    const isEnabled = (b) => b && !b.disabled && b.getAttribute('aria-disabled') !== 'true' && !isBlockedLabel(b);
    const inputs = Array.from(document.querySelectorAll('div[contenteditable="true"], textarea'));
    const input = inputs.find(el => el.getClientRects().length > 0) || inputs[0];
    const form = input ? input.closest('form') : null;
    const scopedBtns = form ? Array.from(form.querySelectorAll('{btn_selector}')) : [];
    const globalBtns = Array.from(document.querySelectorAll('{btn_selector}'));
    const btns = scopedBtns.length > 0 ? scopedBtns : globalBtns;
    const btn = btns.find(b => isEnabled(b) && b.getClientRects().length > 0) || btns.find(isEnabled);
    if (btn) {{
        btn.click();
        return JSON.stringify({{ success: true, method: scopedBtns.length > 0 ? "form_send_button_click" : "button_click" }});
    }}
    if (input) {{
        if (form) {{
            const formBtns = Array.from(form.querySelectorAll('button[type="submit"], button')).filter(isEnabled);
            const sb = formBtns[formBtns.length - 1];
            if (sb) {{
                sb.click();
                return JSON.stringify({{ success: true, method: "form_button_click" }});
            }}
        }}
        input.focus();
        const ev = new KeyboardEvent('keydown', {{
            key: 'Enter',
            code: 'Enter',
            keyCode: 13,
            which: 13,
            bubbles: true,
            cancelable: true
        }});
        input.dispatchEvent(ev);
        return JSON.stringify({{ success: true, method: "enter_key" }});
    }}
    return JSON.stringify({{ success: false, error: "Submit element not found" }});
}})()
"#)
    }

    /// Clicks a target element by CSS selector.
    pub fn click(selector: &str) -> String {
        format!(r#"
(() => {{
    const el = document.querySelector('{selector}');
    if (!el) {{
        return JSON.stringify({{ success: false, error: "Element not found: {selector}" }});
    }}
    el.click();
    return JSON.stringify({{ success: true }});
}})()
"#)
    }

    /// Smoothly scrolls the page up or down.
    pub fn scroll(amount: i32) -> String {
        format!(r#"
(() => {{
    window.scrollBy({{ top: {amount}, behavior: 'smooth' }});
    return JSON.stringify({{ success: true, scroll_y: window.scrollY }});
}})()
"#)
    }

    /// Detects if the page or AI model is currently generating/loading and classifies activity state.
    pub fn detect_loading(provider: ProviderType) -> String {
        let stop_sel = match provider {
            ProviderType::ChatGPT => "button[data-testid=\"stop-button\"], button[aria-label=\"Stop generating\"]",
            ProviderType::Claude => "button[aria-label=\"Stop Response\"], div[data-is-streaming=\"true\"]",
            ProviderType::Gemini => "button[aria-label=\"Stop response\"], .sparkle-generating, mat-progress-bar",
            _ => "button[aria-label*=\"Stop\" i], button[aria-label*=\"Cancel\" i], [data-testid*=\"stop\" i], div[data-is-streaming=\"true\"], .animate-pulse, .loading",
        };
        format!(r#"
(() => {{
    const stopEl = document.querySelector('{stop_sel}');
    const bodyTxt = (document.body?.innerText || '').slice(-1500);
    const searching = !!document.querySelector('[data-testid*="search" i], [class*="searching" i], [aria-label*="Searching" i]') || /\b(Searching|Browsing|DeepSearch)\b/i.test(bodyTxt.slice(-300));
    const thinking = !!document.querySelector('.result-thinking, [data-testid*="thinking" i], [class*="thinking" i]') || /\b(Thinking|Reasoning)\b/i.test(bodyTxt.slice(-300));
    const isGenerating = !!(stopEl || thinking || searching);
    const activity = searching ? 'Searching' : (thinking ? 'Thinking' : (isGenerating ? 'Generating' : 'Completed'));
    return JSON.stringify({{ is_generating: isGenerating, activity_state: activity }});
}})()
"#)
    }

    /// Reads the complete newest assistant turn across all structural blocks (headings, paragraphs, lists, tables, code, math, images, charts/SVGs/canvases, links, quotes).
    pub fn read_newest_response(provider: ProviderType) -> String {
        let grok = provider == ProviderType::Grok;
        let (turn_selector, stop_selector) = match provider {
            ProviderType::ChatGPT => (
                "article[data-testid^=\"conversation-turn-\"], div[data-message-author-role=\"assistant\"], .agent-turn",
                "button[data-testid=\"stop-button\"], button[aria-label=\"Stop generating\"]",
            ),
            ProviderType::Claude => (
                "div[data-testid*=\"assistant\"], div.font-claude-response, div.font-claude-message, div[data-is-streaming]",
                "button[aria-label=\"Stop Response\"], div[data-is-streaming=\"true\"]",
            ),
            ProviderType::Gemini => (
                "model-response, .response-container, message-content",
                "button[aria-label=\"Stop response\"], .sparkle-generating, mat-progress-bar",
            ),
            ProviderType::Grok => (
                "div[data-testid*=\"assistant\" i], div[class*=\"response\" i], div[class*=\"message-bubble\" i], div.response-content-markdown, div.markdown, div.prose",
                "button[aria-label*=\"Stop\" i], button[aria-label*=\"Cancel\" i], [data-testid*=\"stop\" i]",
            ),
            _ => (
                "div[data-message-author-role=\"assistant\"], div[data-testid*=\"assistant\" i], div[class*=\"response\" i], .message-content, div.markdown, div.prose, article",
                "button[aria-label*=\"Stop\" i], button[aria-label*=\"Cancel\" i], [data-testid*=\"stop\" i], div[data-is-streaming=\"true\"]",
            ),
        };

        format!(r#"
(() => {{
    const grok = {grok};
    const grokLimitNotice = '[data-testid="usage-limit-notice"]';
    const grokAnswer = '.response-content-markdown, [data-testid="assistant-message-content"], [data-testid="response-content"]';
    const usageLimitNotices = grok ? Array.from(document.querySelectorAll(grokLimitNotice)).filter(el => {{
        const style = window.getComputedStyle(el);
        return el.getClientRects().length > 0 && style.visibility === 'visible'
            && style.opacity !== '0' && !el.closest('[aria-hidden="true"]');
    }}).map(el => (el.innerText || '').replace(/\s+/g, ' ').trim().slice(0, 300)) : undefined;
    const grokProgress = '.result-thinking, .thinking, .search-status, [role="status"], [data-testid="thinking"], [data-testid$="-thinking" i], [data-testid^="thinking-" i], [data-testid*="search-status" i]';
    const isProgress = el => grok && !!el.closest(grokProgress + ', ' + grokLimitNotice);
    const rawCandidates = Array.from(document.querySelectorAll('{turn_selector}'));
    const filtered = rawCandidates.filter(el => {{
        if (!el || isProgress(el) || el.closest('textarea, [contenteditable="true"], nav, aside, header')) return false;
        const role = (el.getAttribute('data-message-author-role') || '').toLowerCase();
        const tid = (el.getAttribute('data-testid') || '').toLowerCase();
        if (role === 'user' || tid.includes('user-message') || tid === 'user') return false;
        if (el.querySelector && el.querySelector('[data-message-author-role="user"], [data-testid="user-message"]')) {{
            // Container wraps a user turn (e.g. mixed article)
            return false;
        }}
        const visuals = 'img, svg, canvas, table, pre';
        if (grok && el.querySelector(grokLimitNotice)) {{
            const content = el.cloneNode(true);
            content.querySelectorAll(grokLimitNotice).forEach(notice => notice.remove());
            return !!(content.textContent || '').trim() || !!content.querySelector(visuals);
        }}
        const hasVisual = !!el.querySelector(visuals);
        const txt = (el.innerText || '').trim();
        return txt.length > 0 || hasVisual;
    }});

    const stopEl = document.querySelector('{stop_selector}');
    const isGenerating = !!stopEl;

    if (filtered.length === 0) {{
        const searching = !!document.querySelector('[data-testid*="search" i], [class*="searching" i]');
        const thinking = !!document.querySelector('.result-thinking, [data-testid*="thinking" i], [class*="thinking" i]');
        const act = searching ? 'Searching' : (thinking ? 'Thinking' : (isGenerating ? 'Generating' : 'Processing'));
        return JSON.stringify({{ found: false, count: 0, text: "", blocks: [], is_generating: isGenerating || (grok && (thinking || searching)), activity_state: act, usage_limit_notices: usageLimitNotices }});
    }}

    const topTurns = filtered.filter(el => !filtered.some(other => other !== el && other.contains(el)));

    // Promote fragment (.markdown / .prose) to its enclosing single assistant turn container when safe:
    // stop right before any ancestor that encloses a distinct earlier turn, user prompt, or composer!
    let last = topTurns[topTurns.length - 1];
    const earlierTurn = topTurns.slice(0, -1).reverse().find(t => t !== last && !t.contains(last) && !last.contains(t)) || null;
    let probe = last;
    for (let depth = 0; depth < 3 && probe && probe.parentElement; depth++) {{
        const p = probe.parentElement;
        if (!p || p.tagName === 'BODY' || p.tagName === 'MAIN') break;
        if (earlierTurn && p.contains(earlierTurn)) break;
        const hasUserOrComposer = !!p.querySelector('[data-message-author-role="user"], [data-testid*="user" i], textarea, [contenteditable="true"]');
        if (hasUserOrComposer) break;
        const hasUserStyledSibling = Array.from(p.children).some(ch =>
            ch !== probe && !ch.contains(probe)
            && /\b(user|human|items-end|justify-end|ml-auto)\b/i.test((ch.className || '') + ' ' + (ch.getAttribute('data-testid') || ''))
        );
        if (hasUserStyledSibling) break;
        const pCls = ((p.className || '') + ' ' + (p.getAttribute('data-testid') || '')).toLowerCase();
        const looksTurn = /(assistant|response|turn|bubble|message|answer)/.test(pCls);
        if (!looksTurn) break;
        probe = p;
    }}
    last = probe;

    const actText = (last.innerText || '').slice(0, 300);
    const hasSearch = !!last.querySelector('[data-testid*="search" i], [class*="search-status" i]') || /\bSearching\b/i.test(actText);
    const hasThink = !!last.querySelector('[data-testid*="thinking" i], [class*="thinking" i], .result-thinking') || (isGenerating && /\bThinking\b/i.test(actText));
    const activityState = hasSearch && isGenerating ? 'Searching' : (hasThink && isGenerating ? 'Thinking' : (isGenerating ? 'Generating' : 'Completed'));

    const blocks = [];
    const visited = new WeakSet();

    const isUiNoise = (el) => {{
        if (!el || el.nodeType !== 1) return false;
        const tag = el.tagName.toLowerCase();
        if (tag === 'script' || tag === 'style' || tag === 'noscript' || tag === 'textarea' || tag === 'button') return true;
        if (isProgress(el)) return true;
        if (el.getAttribute('role') === 'toolbar') return true;
        if (el.classList && (el.classList.contains('katex-html') || el.classList.contains('sr-only'))) return true;
        const cs = window.getComputedStyle ? window.getComputedStyle(el) : null;
        if (cs && (cs.display === 'none' || cs.visibility === 'hidden')) return true;
        return false;
    }};

    const inlineText = (node) => {{
        if (!node) return '';
        if (node.nodeType === 3) return node.textContent || '';
        if (node.nodeType !== 1 || isUiNoise(node)) return '';
        const tag = node.tagName.toLowerCase();
        if (tag === 'br') return '\n';
        if (tag === 'a') {{
            const href = node.getAttribute('href') || '';
            const lbl = (node.innerText || node.textContent || '').trim();
            if (href && /^https?:\/\//i.test(href) && lbl) return `[${{lbl}}](${{href}})`;
            return lbl;
        }}
        if (node.classList && (node.classList.contains('katex') || node.classList.contains('mjx-container'))) {{
            const ann = node.querySelector('annotation[encoding*="tex" i]');
            const tex = ann ? (ann.textContent || '').trim() : (node.getAttribute('data-math') || '');
            return tex ? `$${{tex}}$` : (node.textContent || '').trim();
        }}
        let out = '';
        for (const ch of node.childNodes) {{
            out += inlineText(ch);
        }}
        return out;
    }};

    const collect = (el) => {{
        if (!el || el.nodeType !== 1 || visited.has(el) || isUiNoise(el)) return;
        const tag = el.tagName.toLowerCase();

        if (/^h[1-6]$/.test(tag)) {{
            visited.add(el);
            const t = (el.innerText || inlineText(el) || '').trim();
            if (t && !(grok && /^grok$/i.test(t) && !el.closest(grokAnswer))) {{
                blocks.push({{ type: 'heading', level: parseInt(tag.slice(1), 10) || 2, text: t }});
            }}
            return;
        }}

        if (tag === 'pre') {{
            visited.add(el);
            const codeEl = el.querySelector('code') || el;
            const cls = (codeEl.className || '') + ' ' + (el.className || '');
            const langMatch = cls.match(/(?:language-|lang-)([a-zA-Z0-9_+#-]+)/i);
            let language = langMatch ? langMatch[1] : null;
            if (!language && el.previousElementSibling) {{
                const prevTxt = (el.previousElementSibling.innerText || '').trim().split(/\s+/)[0] || '';
                if (/^[a-z0-9_+#-]{{1,18}}$/i.test(prevTxt) && !/^copy$/i.test(prevTxt)) {{
                    language = prevTxt.toLowerCase();
                }}
            }}
            const code = (codeEl.innerText || codeEl.textContent || '').replace(/\n?Copy code\s*$/i, '').replace(/\u00a0/g, ' ');
            if (code.trim().length > 0) {{
                blocks.push({{ type: 'code', language, code }});
            }}
            return;
        }}

        if (tag === 'table') {{
            visited.add(el);
            const trs = Array.from(el.querySelectorAll('tr'));
            let headers = [];
            const rows = [];
            const theadTrs = Array.from(el.querySelectorAll('thead tr'));
            if (theadTrs.length > 0) {{
                headers = Array.from(theadTrs[0].querySelectorAll('th, td')).map(c => (c.innerText || c.textContent || '').trim());
            }}
            for (const tr of trs) {{
                if (theadTrs.includes(tr)) continue;
                const cells = Array.from(tr.querySelectorAll('th, td')).map(c => (c.innerText || c.textContent || '').trim());
                if (headers.length === 0 && tr.querySelector('th')) {{
                    headers = cells;
                }} else if (cells.length > 0) {{
                    rows.push(cells);
                }}
            }}
            if (headers.length === 0 && rows.length > 0) {{
                headers = rows.shift();
            }}
            if (headers.length > 0 || rows.length > 0) {{
                blocks.push({{ type: 'table', headers, rows }});
            }}
            return;
        }}

        if (tag === 'ul' || tag === 'ol') {{
            visited.add(el);
            const ordered = tag === 'ol';
            const items = Array.from(el.children)
                .filter(c => c.tagName && c.tagName.toLowerCase() === 'li')
                .map(li => (li.innerText || inlineText(li) || '').trim())
                .filter(Boolean);
            if (items.length > 0) blocks.push({{ type: 'list', ordered, items }});
            return;
        }}

        if (tag === 'blockquote') {{
            visited.add(el);
            const t = (el.innerText || inlineText(el) || '').trim();
            if (t) blocks.push({{ type: 'quote', text: t }});
            return;
        }}

        if ((el.classList && (el.classList.contains('katex-display') || el.classList.contains('katex') || el.classList.contains('mjx-container'))) || tag === 'math') {{
            visited.add(el);
            const ann = el.querySelector('annotation[encoding*="tex" i]');
            const latex = (ann ? ann.textContent : (el.getAttribute('data-math') || el.textContent || '')).trim();
            if (latex) blocks.push({{ type: 'math', latex, display: el.classList?.contains('katex-display') || true }});
            return;
        }}

        if (tag === 'canvas') {{
            visited.add(el);
            let dataUrl = null;
            try {{ dataUrl = el.toDataURL('image/png'); }} catch (_) {{ dataUrl = null; }}
            const title = el.getAttribute('aria-label') || el.getAttribute('title') || (el.parentElement?.querySelector('figcaption, [class*="title" i]')?.innerText || '').trim() || null;
            blocks.push({{
                type: 'chart',
                kind: 'canvas',
                title,
                summary: `${{title || 'Rendered Canvas Chart'}} (${{el.width || 0}}x${{el.height || 0}})`,
                data_url: dataUrl,
                raw_svg_text: null
            }});
            return;
        }}

        if (tag === 'svg') {{
            visited.add(el);
            const rect = el.getBoundingClientRect ? el.getBoundingClientRect() : {{ width: 0, height: 0 }};
            const shapes = el.querySelectorAll('path, rect, circle, line, polygon, polyline').length;
            if ((rect.width >= 60 && rect.height >= 40) || shapes >= 5) {{
                const labels = Array.from(el.querySelectorAll('text, title')).map(t => (t.textContent || '').trim()).filter(Boolean);
                let dataUrl = null;
                let rawSvg = null;
                try {{
                    rawSvg = new XMLSerializer().serializeToString(el);
                    dataUrl = 'data:image/svg+xml;charset=utf-8,' + encodeURIComponent(rawSvg);
                }} catch (_) {{}}
                const title = el.querySelector('title')?.textContent?.trim() || el.getAttribute('aria-label') || null;
                const summary = labels.length > 0 ? `${{title || 'SVG Chart'}}: ${{labels.slice(0, 12).join(' | ')}}` : `${{title || 'Vector Graphic / Chart'}} (${{Math.round(rect.width)}}x${{Math.round(rect.height)}})`;
                blocks.push({{ type: 'chart', kind: 'svg', title, summary, data_url: dataUrl, raw_svg_text: rawSvg }});
            }}
            return;
        }}

        if (tag === 'img') {{
            visited.add(el);
            const src = el.getAttribute('src') || el.currentSrc || '';
            const rect = el.getBoundingClientRect ? el.getBoundingClientRect() : {{ width: 0, height: 0 }};
            const w = Math.max(el.naturalWidth || 0, el.width || 0, Math.round(rect.width || 0));
            const h = Math.max(el.naturalHeight || 0, el.height || 0, Math.round(rect.height || 0));
            if (src && (w >= 48 || h >= 48 || el.closest('figure, .image, [class*="media" i]'))) {{
                const alt = el.getAttribute('alt') || null;
                const caption = (el.closest('figure')?.querySelector('figcaption')?.innerText || '').trim() || null;
                blocks.push({{ type: 'image', src, alt, caption, width: w || null, height: h || null }});
            }}
            return;
        }}

        const blockChildren = Array.from(el.children).filter(c => {{
            const ct = c.tagName ? c.tagName.toLowerCase() : '';
            const isMathNode = ct === 'math' || (c.classList && (c.classList.contains('katex') || c.classList.contains('katex-display') || c.classList.contains('mjx-container')));
            return !isUiNoise(c) && (isMathNode || ['div','section','article','p','h1','h2','h3','h4','h5','h6','pre','table','ul','ol','blockquote','figure','canvas','svg','img'].includes(ct));
        }});

        if (tag === 'p' || blockChildren.length === 0) {{
            visited.add(el);
            const t = (inlineText(el) || (!grok && el.innerText) || '').replace(/\n{{3,}}/g, '\n\n').trim();
            if (t && !/^(Copy|Copy code|Share|Regenerate|Like|Dislike)$/i.test(t)) {{
                // Check for pure math delimited paragraph like $$...$$
                if (/^\$\$[\s\S]+\$\$$/.test(t)) {{
                    blocks.push({{ type: 'math', latex: t.slice(2, -2).trim(), display: true }});
                }} else {{
                    blocks.push({{ type: 'paragraph', text: t }});
                }}
            }}
            return;
        }}

        for (const child of el.children) {{
            collect(child);
        }}
    }};

    collect(last);

    const renderedParts = blocks.map(b => {{
        switch (b.type) {{
            case 'heading': return `${{'#'.repeat(Math.min(6, Math.max(1, b.level)))}} ${{b.text}}`;
            case 'paragraph': return b.text;
            case 'list': return b.items.map((it, i) => b.ordered ? `${{i + 1}}. ${{it}}` : `- ${{it}}`).join('\n');
            case 'table': {{
                const hdr = b.headers || [];
                const hLine = '| ' + hdr.join(' | ') + ' |';
                const sLine = '| ' + hdr.map(() => '---').join(' | ') + ' |';
                const rLines = (b.rows || []).map(r => '| ' + r.join(' | ') + ' |');
                return [hLine, sLine, ...rLines].join('\n');
            }}
            case 'code': return '```' + (b.language || '') + '\n' + b.code.trimEnd() + '\n```';
            case 'math': return '$$\n' + b.latex + '\n$$';
            case 'quote': return b.text.split('\n').map(l => '> ' + l).join('\n');
            case 'image': return `![${{b.alt || 'Image'}}](${{b.src}})`;
            case 'chart': return `[Visual (${{b.kind}}): ${{b.summary}}]`;
            default: return b.fallback_text || b.text || '';
        }}
    }}).filter(Boolean);

    const fullText = renderedParts.length > 0 ? renderedParts.join('\n\n') : (grok ? '' : (last.innerText || '').trim());
    if (grok && !last.matches(grokAnswer) && !last.querySelector(grokAnswer) &&
        /^(?:(?:#+\s*)?grok\s*)?(?:(?:thinking|reasoning|searching|processing|generating)(?:\s*[.…]+)?\s*)?$/i.test(fullText)) {{
        const phase = hasSearch ? 'Searching' : (hasThink || /thinking|reasoning/i.test(fullText) ? 'Thinking' : activityState);
        return JSON.stringify({{ found: false, count: 0, text: "", blocks: [], is_generating: isGenerating || hasThink || hasSearch, activity_state: phase, usage_limit_notices: usageLimitNotices }});
    }}

    return JSON.stringify({{
        found: fullText.length > 0 || blocks.length > 0,
        count: topTurns.length,
        text: fullText,
        blocks,
        is_generating: isGenerating,
        activity_state: activityState,
        usage_limit_notices: usageLimitNotices
    }});
}})()
"#)
    }
}

