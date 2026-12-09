use std::path::Path;
use serde::{Deserialize, Serialize};
use crate::types::ProviderAuthState;
use crate::webview::types::ProviderType;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum VerificationOutcome {
    /// Non-guest provider auth tokens verified AND DOM confirms usable authenticated UI.
    VerifiedUsable,
    /// Login gate present, or required non-guest session tokens are absent.
    DefinitelyUnauthenticated,
    /// Session tokens expired or authenticated cookies redirected back to a login gate.
    SessionExpired,
    /// Transient uncertainty (CDP disconnected, DOM indeterminate/loading, SQLite lock, timeout).
    VerificationInconclusive,
    /// Provider challenge/block/outage (Cloudflare, CAPTCHA, WAF, or error interstitial).
    ProviderUnavailable,
}

impl VerificationOutcome {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::VerifiedUsable => "verified_and_usable",
            Self::DefinitelyUnauthenticated => "definitely_unauthenticated",
            Self::SessionExpired => "session_expired",
            Self::VerificationInconclusive => "verification_inconclusive",
            Self::ProviderUnavailable => "provider_unavailable",
        }
    }

    pub fn to_auth_state(&self) -> ProviderAuthState {
        match self {
            Self::VerifiedUsable => ProviderAuthState::Authenticated,
            Self::DefinitelyUnauthenticated => ProviderAuthState::LoginRequired,
            Self::SessionExpired => ProviderAuthState::SessionExpired,
            Self::VerificationInconclusive => ProviderAuthState::VerificationPending,
            Self::ProviderUnavailable => ProviderAuthState::AuthenticationFailed,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerificationReport {
    pub outcome: VerificationOutcome,
    pub auth_state: ProviderAuthState,
    pub method: &'static str,
    pub session_validity_info: String,
    pub reason: String,
    pub db_locked: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CookieVerificationResult {
    pub state: ProviderAuthState,
    /// True when Chromium/Edge holds an exclusive file lock on the Cookies SQLite file on Windows.
    pub db_locked: bool,
    /// Latest Chromium creation timestamp (`creation_utc` in microseconds since 1601) among unexpired auth cookies.
    pub newest_auth_creation_micros: Option<u64>,
}

pub struct SessionVerifier;

impl SessionVerifier {
    fn host_matches_domain(host_key: &str, allowed_domain: &str) -> bool {
        let h = host_key.trim().trim_start_matches('.').to_ascii_lowercase();
        let d = allowed_domain.trim().trim_start_matches('.').to_ascii_lowercase();
        !h.is_empty() && !d.is_empty() && (h == d || h.ends_with(&format!(".{}", d)))
    }

    fn cookie_name_matches(name: &str, expected: &str) -> bool {
        name == expected
            || (expected.contains("session-token")
                && name.starts_with(expected)
                && name[expected.len()..].starts_with('.'))
    }

    /// Evaluates cookie `(domain, name, is_unexpired)` metadata strictly using exact domain
    /// hierarchy matching and exact/chunked token names without ever accessing raw values.
    pub fn evaluate_cookie_tuples<'a, I>(cookies: I, provider: ProviderType) -> ProviderAuthState
    where
        I: IntoIterator<Item = (&'a str, &'a str, bool)>,
    {
        let expected_tokens = Self::required_auth_tokens(provider);
        let allowed_domains = Self::allowed_cookie_domains(provider);

        let mut found_auth_token = false;
        let mut all_expired = true;

        for (host_key, name, unexpired) in cookies {
            if !allowed_domains.iter().any(|d| Self::host_matches_domain(host_key, d)) {
                continue;
            }
            if expected_tokens.iter().any(|expected| Self::cookie_name_matches(name, expected)) {
                found_auth_token = true;
                if unexpired {
                    all_expired = false;
                }
            }
        }

        if !found_auth_token {
            ProviderAuthState::LoginRequired
        } else if all_expired {
            ProviderAuthState::SessionExpired
        } else {
            ProviderAuthState::Authenticated
        }
    }

    /// Combines strict provider cookie evaluation and live DOM inspection into an explicit
    /// `VerificationReport`. Never turns inconclusive/unavailable/unauthenticated results into
    /// `Authenticated`.
    pub fn evaluate_live_verification(
        provider: ProviderType,
        cookie_state: ProviderAuthState,
        dom_result: Result<serde_json::Value, String>,
    ) -> VerificationReport {
        let dom = match dom_result {
            Ok(v) => v,
            Err(err) => {
                return VerificationReport {
                    outcome: VerificationOutcome::VerificationInconclusive,
                    auth_state: ProviderAuthState::VerificationPending,
                    method: "cdp_dom_eval_error",
                    session_validity_info: format!("cookie={}", cookie_state.as_str()),
                    reason: format!("Live DOM verification inconclusive for {}: {}", provider.as_str(), err),
                    db_locked: false,
                };
            }
        };

        let url = dom.get("url").and_then(|v| v.as_str()).unwrap_or("");
        let has_url_field = dom.get("url").is_some();
        let is_blank_or_internal = has_url_field
            && (url.is_empty()
                || url.eq_ignore_ascii_case("about:blank")
                || url.starts_with("edge://")
                || url.starts_with("chrome://")
                || url.starts_with("data:"));

        let is_challenge = dom.get("is_challenge").and_then(|v| v.as_bool()).unwrap_or(false);
        if is_challenge {
            return VerificationReport {
                outcome: VerificationOutcome::ProviderUnavailable,
                auth_state: ProviderAuthState::AuthenticationFailed,
                method: "cdp_cookies_and_dom",
                session_validity_info: format!("cookie={},challenge=true", cookie_state.as_str()),
                reason: format!("{} is currently gated by a security/CAPTCHA challenge.", provider.display_name()),
                db_locked: false,
            };
        }

        let dom_inconclusive = dom.get("inconclusive").and_then(|v| v.as_bool()).unwrap_or(false);
        if is_blank_or_internal || dom_inconclusive {
            return VerificationReport {
                outcome: VerificationOutcome::VerificationInconclusive,
                auth_state: ProviderAuthState::VerificationPending,
                method: "cdp_cookies_and_dom",
                session_validity_info: format!("cookie={},dom_inconclusive=true", cookie_state.as_str()),
                reason: format!("{} page did not finish loading a verifiable session state.", provider.display_name()),
                db_locked: false,
            };
        }

        let dom_auth = dom.get("is_authenticated").and_then(|v| v.as_bool()).unwrap_or(false);
        let dom_login_req = dom.get("is_login_required").and_then(|v| v.as_bool()).unwrap_or(false);
        let has_login_cta = dom.get("has_login_cta").and_then(|v| v.as_bool()).unwrap_or(false);
        let has_auth_marker = dom.get("has_auth_marker").and_then(|v| v.as_bool()).unwrap_or(dom_auth);

        if dom_login_req || (has_login_cta && !has_auth_marker) {
            let outcome = if matches!(cookie_state, ProviderAuthState::Authenticated | ProviderAuthState::SessionExpired) {
                VerificationOutcome::SessionExpired
            } else {
                VerificationOutcome::DefinitelyUnauthenticated
            };
            return VerificationReport {
                outcome,
                auth_state: outcome.to_auth_state(),
                method: "cdp_cookies_and_dom",
                session_validity_info: format!("cookie={},dom_login_gate=true", cookie_state.as_str()),
                reason: if outcome == VerificationOutcome::SessionExpired {
                    format!("{} session expired or redirected to login.", provider.display_name())
                } else {
                    format!("{} is on a login or signed-out screen.", provider.display_name())
                },
                db_locked: false,
            };
        }

        match cookie_state {
            ProviderAuthState::SessionExpired => VerificationReport {
                outcome: VerificationOutcome::SessionExpired,
                auth_state: ProviderAuthState::SessionExpired,
                method: "cdp_cookies_and_dom",
                session_validity_info: "cookies_expired".into(),
                reason: format!("{} session cookies are expired.", provider.display_name()),
                db_locked: false,
            },
            ProviderAuthState::Authenticated => {
                if dom_auth {
                    VerificationReport {
                        outcome: VerificationOutcome::VerifiedUsable,
                        auth_state: ProviderAuthState::Authenticated,
                        method: "cdp_cookies_and_dom",
                        session_validity_info: "valid_session_cookies_and_authenticated_dom".into(),
                        reason: format!("{} session verified via cookies and authenticated UI.", provider.display_name()),
                        db_locked: false,
                    }
                } else {
                    VerificationReport {
                        outcome: VerificationOutcome::VerificationInconclusive,
                        auth_state: ProviderAuthState::VerificationPending,
                        method: "cdp_cookies_and_dom",
                        session_validity_info: "cookies_present_dom_unconfirmed".into(),
                        reason: format!("{} session UI is not yet confirmed authenticated.", provider.display_name()),
                        db_locked: false,
                    }
                }
            }
            _ => VerificationReport {
                outcome: VerificationOutcome::DefinitelyUnauthenticated,
                auth_state: ProviderAuthState::LoginRequired,
                method: "cdp_cookies_and_dom",
                session_validity_info: format!("no_valid_auth_cookies,dom_auth={}", dom_auth),
                reason: format!("No valid authenticated session cookies found for {}.", provider.display_name()),
                db_locked: false,
            },
        }
    }

    /// Returns the strict authenticated cookie token names for each provider.
    /// Generic analytics, telemetry, CF clearance, device IDs, and anonymous visitor cookies
    /// (such as Genspark's anonymous `session_id` or Grok's `sa-user-id`) are excluded.
    pub fn required_auth_tokens(provider: ProviderType) -> &'static [&'static str] {
        match provider {
            ProviderType::ChatGPT => &["__Secure-next-auth.session-token", "next-auth.session-token", "oa-session"],
            ProviderType::Claude => &["sessionKey", "anthropic-session"],
            ProviderType::Gemini => &["__Secure-1PSID", "__Secure-3PSID", "SAPISID", "SSID", "OSID", "__Secure-OSID"],
            ProviderType::DeepSeek => &["userToken", "HSSO_TOKEN", "ds_session"],
            ProviderType::Kimi => &["kimi-user-token", "kimi_token", "refresh_token", "access_token"],
            ProviderType::ZaiGlm => &["auth_token", "chat_token", "jwt_token", "access_token", "chatglm_token"],
            ProviderType::Grok => &["sso", "sso-rw", "auth_token", "ct0"],
            ProviderType::Mistral => &["mistral-session", "ory_kratos_session", "app_session", "keycloak-token", "auth_token"],
            ProviderType::Qwen => &["login_aliyunid_ticket", "login_aliyunid", "tongyi_sso_ticket", "account_token", "login_ticket"],
            ProviderType::Perplexity => &["__Secure-next-auth.session-token", "next-auth.session-token", "pplx.session-token", "pplx_session"],
            ProviderType::Genspark => &["genspark_session", "auth_token", "gs_session", "user_session"],
            ProviderType::MetaAi => &["c_user", "meta_session", "abra_sess"],
        }
    }

    /// Allowed root domains for the provider's auth cookies to prevent cross-domain token collisions.
    pub fn allowed_cookie_domains(provider: ProviderType) -> &'static [&'static str] {
        match provider {
            ProviderType::ChatGPT => &["chatgpt.com", "openai.com"],
            ProviderType::Claude => &["claude.ai", "anthropic.com"],
            ProviderType::Gemini => &["google.com"],
            ProviderType::DeepSeek => &["deepseek.com"],
            ProviderType::Kimi => &["kimi.com", "kimi.ai", "moonshot.cn"],
            ProviderType::ZaiGlm => &["z.ai", "chatglm.cn", "bigmodel.cn"],
            ProviderType::Grok => &["grok.com", "x.ai", "x.com", "twitter.com"],
            ProviderType::Mistral => &["mistral.ai"],
            ProviderType::Qwen => &["qwen.ai", "aliyun.com"],
            ProviderType::Perplexity => &["perplexity.ai"],
            ProviderType::Genspark => &["genspark.ai"],
            ProviderType::MetaAi => &["meta.ai", "facebook.com", "instagram.com"],
        }
    }

    /// Verifies whether the profile directory contains genuine, unexpired authentication credentials,
    /// explicitly reporting whether the cookie DB is locked by an active browser process.
    pub fn verify_session_detailed(profile_dir: &Path, provider: ProviderType) -> CookieVerificationResult {
        let cookie_paths = [
            profile_dir.join("Default").join("Network").join("Cookies"),
            profile_dir.join("Default").join("Cookies"),
        ];

        let cookie_path = match cookie_paths.into_iter().find(|p| p.exists()) {
            Some(p) => p,
            None => {
                return CookieVerificationResult {
                    state: ProviderAuthState::LoginRequired,
                    db_locked: false,
                    newest_auth_creation_micros: None,
                }
            }
        };

        // Create a unique temporary copy to avoid file-lock contention with running browser processes
        let temp_filename = format!("cookies_verify_{:x}_{:x}.tmp", 
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos(),
            std::process::id()
        );
        let temp_cookie = std::env::temp_dir().join(temp_filename);

        if let Err(err) = std::fs::copy(&cookie_path, &temp_cookie) {
            let locked = err.kind() == std::io::ErrorKind::PermissionDenied
                || matches!(err.raw_os_error(), Some(32) | Some(33) | Some(5));
            return CookieVerificationResult {
                state: if locked {
                    ProviderAuthState::VerificationPending
                } else {
                    ProviderAuthState::LoginRequired
                },
                db_locked: locked,
                newest_auth_creation_micros: None,
            };
        }

        let (auth_state, newest_creation) = Self::inspect_sqlite_cookie_db(&temp_cookie, provider);

        // Always clean up the temporary database copy
        let _ = std::fs::remove_file(&temp_cookie);

        CookieVerificationResult {
            state: auth_state,
            db_locked: false,
            newest_auth_creation_micros: newest_creation,
        }
    }

    /// Verifies whether the profile directory contains genuine, unexpired authentication credentials.
    pub fn verify_session(profile_dir: &Path, provider: ProviderType) -> ProviderAuthState {
        Self::verify_session_detailed(profile_dir, provider).state
    }

    pub fn current_chromium_micros() -> u64 {
        let now_unix_secs = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();
        (now_unix_secs + 11_644_473_600) * 1_000_000
    }

    fn inspect_sqlite_cookie_db(db_path: &Path, provider: ProviderType) -> (ProviderAuthState, Option<u64>) {
        let conn = match rusqlite::Connection::open_with_flags(
            db_path,
            rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
        ) {
            Ok(c) => c,
            Err(_) => return (ProviderAuthState::LoginRequired, None),
        };

        let mut stmt = match conn.prepare("SELECT name, expires_utc, host_key, creation_utc FROM cookies") {
            Ok(s) => s,
            Err(_) => return (ProviderAuthState::LoginRequired, None),
        };

        let mut rows = match stmt.query([]) {
            Ok(r) => r,
            Err(_) => return (ProviderAuthState::LoginRequired, None),
        };

        // Chromium timestamps are stored in microseconds since Jan 1, 1601 UTC.
        // Difference between Windows (1601) and Unix (1970) epoch is 11,644,473,600 seconds.
        let now_chromium_micros = Self::current_chromium_micros();
        let expected_tokens = Self::required_auth_tokens(provider);
        let allowed_domains = Self::allowed_cookie_domains(provider);

        let mut extracted: Vec<(String, String, bool)> = Vec::new();
        let mut newest_valid_creation: Option<u64> = None;

        while let Ok(Some(row)) = rows.next() {
            let name: String = row.get(0).unwrap_or_default();
            let expires_utc: i64 = row.get(1).unwrap_or(0);
            let host_key: String = row.get(2).unwrap_or_default();
            let creation_utc: i64 = row.get(3).unwrap_or(0);
            let unexpired = expires_utc == 0 || (expires_utc as u64) > now_chromium_micros;
            if unexpired
                && allowed_domains.iter().any(|d| Self::host_matches_domain(&host_key, d))
                && expected_tokens.iter().any(|expected| Self::cookie_name_matches(&name, expected))
            {
                let c_u64 = creation_utc.max(0) as u64;
                newest_valid_creation = Some(newest_valid_creation.map_or(c_u64, |prev| prev.max(c_u64)));
            }
            extracted.push((host_key, name, unexpired));
        }

        let state = Self::evaluate_cookie_tuples(
            extracted.iter().map(|(h, n, u)| (h.as_str(), n.as_str(), *u)),
            provider,
        );
        (state, newest_valid_creation)
    }
}

