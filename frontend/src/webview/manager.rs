use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Weak};
use tokio::sync::{broadcast, mpsc, RwLock};

use crate::types::{
    log_auth_lifecycle, BrowserLifecycleState, BrowserOperatingMode, BrowserSessionInfo,
    ExecutionAvailability, JsBridgeState, PersistedProviderAuthRecord, ProviderAuthState,
    StructuredDiagnostics, WindowVisibility,
};
use crate::webview::cdp::{self, CdpClient};
use crate::webview::dom_scripts::DomScripts;
use crate::webview::types::{
    BrowserAction, BrowserActionResult, BrowserEvent, BrowserSession, BrowserSessionState,
    ProviderSessionRecord, ProviderType,
};
use crate::webview::verifier::{SessionVerifier, VerificationOutcome, VerificationReport};

#[derive(Debug, Clone)]
pub enum PromptDispatchError {
    AuthRequired {
        auth_state: ProviderAuthState,
        message: String,
    },
    BridgeUnavailable {
        bridge_state: JsBridgeState,
        message: String,
    },
    SubmissionFailed {
        message: String,
    },
}

pub enum SessionCmd {
    Navigate(String),
    ExecuteAction(BrowserAction, tokio::sync::oneshot::Sender<BrowserActionResult>),
    ExecuteConversationAction {
        conversation_key: String,
        preferred_target_id: Option<String>,
        thread_url_hint: Option<String>,
        action: BrowserAction,
        resp_tx: tokio::sync::oneshot::Sender<BrowserActionResult>,
    },
    RestoreBridge(tokio::sync::oneshot::Sender<Result<u16, String>>),
    UpdateAttemptId(String),
    SetVisibility(bool),
    SetTransientVisibility(bool),
    SwitchMode {
        mode: BrowserOperatingMode,
        resp_tx: Option<tokio::sync::oneshot::Sender<Result<(), String>>>,
    },
    SimulateBridgeDisconnectForTest,
    SimulateWindowCloseForTest,
    TerminateRuntime,
    TerminateRuntimeAndWait(tokio::sync::oneshot::Sender<()>),
    Close,
}

pub struct WebViewManager {
    base_profiles_dir: PathBuf,
    spawn_browser: bool,
    records: Arc<RwLock<HashMap<ProviderType, ProviderSessionRecord>>>,
    sessions: Arc<RwLock<HashMap<String, BrowserSession>>>,
    action_senders: Arc<RwLock<HashMap<String, mpsc::UnboundedSender<SessionCmd>>>>,
    visibility_prefs: Arc<RwLock<HashMap<String, bool>>>,
    transient_inspect: Arc<RwLock<HashSet<ProviderType>>>,
    active_attempts: Arc<RwLock<HashMap<ProviderType, String>>>,
    profile_locks: Arc<RwLock<HashMap<ProviderType, Arc<tokio::sync::Mutex<()>>>>>,
    conversation_turns: tokio::sync::Mutex<HashMap<String, Weak<tokio::sync::Mutex<()>>>>,
    event_tx: broadcast::Sender<BrowserEvent>,
}

impl WebViewManager {
    /// Checks whether a candidate `.browser_profiles` dir actually holds any provider SQLite cookie DB.
    fn dir_has_populated_profiles(dir: &Path) -> bool {
        if !dir.exists() {
            return false;
        }
        let Ok(entries) = std::fs::read_dir(dir) else {
            return false;
        };
        for entry in entries.flatten() {
            let p = entry.path();
            if p.join("Default").join("Network").join("Cookies").exists()
                || p.join("Default").join("Cookies").exists()
            {
                return true;
            }
        }
        false
    }

    /// Resolves the canonical `.browser_profiles` directory across workspace root, executable location, and CWD.
    pub fn resolve_profiles_dir() -> PathBuf {
        let mut candidates: Vec<PathBuf> = Vec::new();

        // 1. Canonical workspace root derived from CARGO_MANIFEST_DIR (ai/Global chat/frontend -> ai)
        let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        if let Some(root) = manifest_dir.parent().and_then(|p| p.parent()) {
            candidates.push(root.join(".browser_profiles"));
        }

        // 2. Ancestors of current executable path
        if let Ok(exe) = std::env::current_exe() {
            let mut cursor = exe.parent().map(|p| p.to_path_buf());
            for _ in 0..5 {
                if let Some(dir) = cursor {
                    candidates.push(dir.join(".browser_profiles"));
                    cursor = dir.parent().map(|p| p.to_path_buf());
                }
            }
        }

        // 3. Current working directory and ancestors
        if let Ok(cur) = std::env::current_dir() {
            let mut cursor = Some(cur);
            for _ in 0..4 {
                if let Some(dir) = cursor {
                    candidates.push(dir.join(".browser_profiles"));
                    cursor = dir.parent().map(|p| p.to_path_buf());
                }
            }
        }

        // Prefer a directory that actually contains real saved browser cookie DBs
        for cand in &candidates {
            if Self::dir_has_populated_profiles(cand) {
                return cand.clone();
            }
        }

        // Otherwise pick the first existing `.browser_profiles` (workspace root comes first)
        for cand in &candidates {
            if cand.exists() {
                return cand.clone();
            }
        }

        candidates
            .into_iter()
            .next()
            .unwrap_or_else(|| PathBuf::from(".browser_profiles"))
    }

    pub fn new() -> Arc<Self> {
        Self::with_config(Self::resolve_profiles_dir(), true)
    }

    pub fn with_profiles_dir(base_profiles_dir: PathBuf) -> Arc<Self> {
        Self::with_config(base_profiles_dir, true)
    }

    pub fn with_config(base_profiles_dir: PathBuf, spawn_browser: bool) -> Arc<Self> {
        let _ = std::fs::create_dir_all(&base_profiles_dir);
        let prefs = load_visibility_prefs_file(&base_profiles_dir);
        let (event_tx, _) = broadcast::channel(256);

        Arc::new(Self {
            base_profiles_dir,
            spawn_browser,
            records: Arc::new(RwLock::new(HashMap::new())),
            sessions: Arc::new(RwLock::new(HashMap::new())),
            action_senders: Arc::new(RwLock::new(HashMap::new())),
            visibility_prefs: Arc::new(RwLock::new(prefs)),
            transient_inspect: Arc::new(RwLock::new(HashSet::new())),
            active_attempts: Arc::new(RwLock::new(HashMap::new())),
            profile_locks: Arc::new(RwLock::new(HashMap::new())),
            conversation_turns: tokio::sync::Mutex::new(HashMap::new()),
            event_tx,
        })
    }

    pub async fn conversation_turn(&self, key: &str) -> Arc<tokio::sync::Mutex<()>> {
        let mut turns = self.conversation_turns.lock().await;
        if let Some(turn) = turns.get(key).and_then(Weak::upgrade) {
            return turn;
        }
        turns.retain(|_, turn| turn.strong_count() > 0);
        let turn = Arc::new(tokio::sync::Mutex::new(()));
        turns.insert(key.to_owned(), Arc::downgrade(&turn));
        turn
    }

    async fn profile_lock(&self, provider: ProviderType) -> Arc<tokio::sync::Mutex<()>> {
        let mut guard = self.profile_locks.write().await;
        guard
            .entry(provider)
            .or_insert_with(|| Arc::new(tokio::sync::Mutex::new(())))
            .clone()
    }

    /// Shuts down all running browser runtimes cleanly (CDP Browser.close + lockfile release),
    /// leaving verified profiles intact for fast Headless Agent restoration on next launch.
    pub async fn shutdown_all_runtimes(&self) {
        self.transient_inspect.write().await.clear();
        let entries: Vec<(ProviderType, String, mpsc::UnboundedSender<SessionCmd>)> = {
            let recs = self.records.read().await;
            let senders = self.action_senders.read().await;
            recs.iter()
                .filter_map(|(&prov, rec)| {
                    senders
                        .get(&rec.session_id)
                        .cloned()
                        .map(|tx| (prov, rec.session_id.clone(), tx))
                })
                .collect()
        };

        let mut waiters = Vec::new();
        for (_prov, sid, tx) in &entries {
            self.action_senders.write().await.remove(sid);
            let (done_tx, done_rx) = tokio::sync::oneshot::channel();
            if tx.send(SessionCmd::TerminateRuntimeAndWait(done_tx)).is_ok() {
                waiters.push(done_rx);
            }
        }
        for rx in waiters {
            let _ = tokio::time::timeout(tokio::time::Duration::from_millis(2500), rx).await;
        }
    }

    pub async fn is_active_attempt(&self, provider: ProviderType, attempt_id: &str) -> bool {
        self.active_attempts
            .read()
            .await
            .get(&provider)
            .map(|a| a == attempt_id)
            .unwrap_or(false)
    }

    pub async fn set_active_attempt(&self, provider: ProviderType, attempt_id: String) {
        self.active_attempts.write().await.insert(provider, attempt_id);
    }

    pub async fn clear_active_attempt(&self, provider: ProviderType, attempt_id: &str) {
        let mut lock = self.active_attempts.write().await;
        if lock.get(&provider).map(|a| a == attempt_id).unwrap_or(false) {
            lock.remove(&provider);
        }
    }

    /// Reconciles persisted SQLite auth records with disk verification results on startup.
    /// Never overwrites an already live-CDP verified session when Windows holds an open SQLite lock.
    pub async fn reconcile_persisted_records(&self, db_records: &[PersistedProviderAuthRecord]) {
        for db_rec in db_records {
            let Some(prov) = ProviderType::from_str_loose(&db_rec.provider_id) else {
                continue;
            };
            {
                let recs = self.records.read().await;
                if let Some(existing) = recs.get(&prov) {
                    if existing.cdp_port.is_some()
                        && existing.auth_state == ProviderAuthState::Authenticated
                        && existing.verified_at_ms.is_some()
                    {
                        continue;
                    }
                }
            }
            let profile_dir = self.get_profile_dir(prov);
            let disk = SessionVerifier::verify_session_detailed(&profile_dir, prov);
            let (reconciled_state, reason) = crate::persistence::LocalDb::reconcile_startup_auth_state(
                Some(db_rec),
                disk.state,
                disk.db_locked,
            );
            let mut records = self.records.write().await;
            if let Some(rec) = records.get_mut(&prov) {
                let prev = rec.auth_state;
                rec.auth_state = reconciled_state;
                if reconciled_state != ProviderAuthState::Authenticated {
                    rec.verified_at_ms = None;
                    rec.availability = ExecutionAvailability::Unavailable;
                }
                log_auth_lifecycle(
                    "startup_db_reconcile",
                    prov.as_str(),
                    &rec.profile_id,
                    db_rec.verification_attempt_id.as_deref(),
                    prev,
                    reconciled_state,
                    reason,
                    reason,
                );
                let _ = self.event_tx.send(BrowserEvent::AuthStateSynced {
                    provider: prov.as_str().to_string(),
                    auth_state: rec.auth_state,
                    reason: None,
                });
                let _ = self.event_tx.send(BrowserEvent::SessionSynced(rec.to_session_info()));
            }
        }
    }

    pub fn load_default_visibility_prefs() -> HashMap<String, bool> {
        let mut prefs = load_visibility_prefs_file(&Self::resolve_profiles_dir());
        for v in prefs.values_mut() {
            *v = false;
        }
        prefs
    }

    pub fn subscribe_events(&self) -> broadcast::Receiver<BrowserEvent> {
        self.event_tx.subscribe()
    }

    pub fn profiles_dir(&self) -> &Path {
        &self.base_profiles_dir
    }

    pub fn get_profile_dir(&self, provider: ProviderType) -> PathBuf {
        let dir = self.base_profiles_dir.join(provider.as_str());
        let _ = std::fs::create_dir_all(&dir);
        dir
    }

    pub async fn get_visibility_prefs(&self) -> HashMap<String, bool> {
        self.visibility_prefs.read().await.clone()
    }

    pub async fn save_visibility_pref(&self, provider: &str, visible: bool) {
        let mut prefs = self.visibility_prefs.write().await;
        prefs.insert(provider.to_string(), visible);
        let _ = save_visibility_prefs_file(&self.base_profiles_dir, &prefs);
    }

    pub async fn list_sessions(&self) -> Vec<BrowserSession> {
        self.sessions.read().await.values().cloned().collect()
    }

    pub async fn get_session(&self, id: &str) -> Option<BrowserSession> {
        self.sessions.read().await.get(id).cloned()
    }

    pub async fn get_provider_record(&self, provider: ProviderType) -> Option<ProviderSessionRecord> {
        self.records.read().await.get(&provider).cloned()
    }

    pub async fn list_provider_records(&self) -> Vec<ProviderSessionRecord> {
        self.records.read().await.values().cloned().collect()
    }

    pub async fn bind_participant(&self, provider: ProviderType, participant_id: String) {
        let mut records = self.records.write().await;
        if let Some(rec) = records.get_mut(&provider) {
            rec.participant_id = Some(participant_id);
            let _ = self.event_tx.send(BrowserEvent::SessionSynced(rec.to_session_info()));
        }
    }

    /// Returns an active browser session if one is running in memory for this provider.
    pub async fn get_usable_session(&self, provider: ProviderType) -> Option<BrowserSession> {
        let lock = self.sessions.read().await;
        for session in lock.values() {
            if session.provider == provider && session.state != BrowserSessionState::Disconnected {
                return Some(session.clone());
            }
        }
        None
    }

    pub async fn is_session_usable(&self, session_id: &str) -> bool {
        let lock = self.sessions.read().await;
        lock.get(session_id)
            .map(|s| s.state != BrowserSessionState::Disconnected)
            .unwrap_or(false)
    }

    /// Recovers persisted provider profiles and attaches to any already-running CDP browser instances on startup.
    pub async fn restore_persisted_sessions(&self) -> Vec<ProviderSessionRecord> {
        let mut restored = Vec::new();
        let prefs = self.visibility_prefs.read().await.clone();

        // Startup restoration ALWAYS enforces Headless Agent Mode (never Visible GUI window,
        // even if an earlier session inspected/showed a browser window before shutdown).
        {
            let mut prefs_w = self.visibility_prefs.write().await;
            let mut any_reset = false;
            for v in prefs_w.values_mut() {
                if *v {
                    *v = false;
                    any_reset = true;
                }
            }
            if any_reset {
                let _ = save_visibility_prefs_file(&self.base_profiles_dir, &prefs_w);
            }
        }

        for &provider in ProviderType::ALL {
            let profile_dir = self.base_profiles_dir.join(provider.as_str());
            if !profile_dir.exists() {
                continue;
            }

            let target_mode = BrowserOperatingMode::Headless;
            let visible_pref = WindowVisibility::Hidden;

            // 1. Check if a browser with live CDP DevToolsActivePort is ALREADY running on this profile
            if let Some(mut port) = cdp::is_cdp_alive(&profile_dir) {
                let stray_headed = if self.spawn_browser {
                    inspect_profile_edge_process(&profile_dir)
                        .map(|p| !p.is_headless || p.window_count > 0)
                        .unwrap_or(false)
                } else {
                    false
                };
                if stray_headed {
                    let prof_close = profile_dir.clone();
                    let _ = tokio::task::spawn_blocking(move || {
                        let _ = cdp::close_browser_gracefully(&prof_close);
                        if !cdp::wait_for_profile_lock_release(&prof_close, 1500) {
                            terminate_profile_edge_processes(&prof_close);
                            let _ = cdp::wait_for_profile_lock_release(&prof_close, 1500);
                        }
                    })
                    .await;
                    port = 0;
                }
                if port > 0 {
                    if let Ok(rec) = self
                        .attach_existing_cdp_session(provider, profile_dir.clone(), port, visible_pref, None)
                        .await
                    {
                        restored.push(rec);
                        continue;
                    }
                }
            }

            // 2. Otherwise inspect persisted SQLite cookies cleanly without spawning any visible browser windows.
            // Never promote a locked cookie database to Authenticated without live verification.
            let cookie_check = SessionVerifier::verify_session_detailed(&profile_dir, provider);
            if cookie_check.state == ProviderAuthState::Authenticated
                || cookie_check.state == ProviderAuthState::SessionExpired
                || cookie_check.db_locked
            {
                let auth_state = if cookie_check.db_locked {
                    ProviderAuthState::VerificationPending
                } else {
                    cookie_check.state
                };
                let verified_at_ms = if auth_state == ProviderAuthState::Authenticated {
                    Some(crate::persistence::now_ms())
                } else {
                    None
                };
                let availability = if auth_state == ProviderAuthState::Authenticated {
                    ExecutionAvailability::Ready
                } else {
                    ExecutionAvailability::Unavailable
                };
                let rec = ProviderSessionRecord {
                    provider,
                    participant_id: None,
                    profile_id: provider.as_str().to_string(),
                    session_id: format!("ses-{}-restored", provider.as_str()),
                    webview_instance_id: format!("wv-{}-{}", provider.as_str(), uuid_v4_simple()),
                    auth_state,
                    browser_state: if cookie_check.db_locked {
                        BrowserLifecycleState::Running
                    } else {
                        BrowserLifecycleState::Stopped
                    },
                    bridge_state: if cookie_check.db_locked {
                        JsBridgeState::Disconnected
                    } else {
                        JsBridgeState::NotInitialized
                    },
                    availability,
                    visibility: visible_pref,
                    operating_mode: target_mode,
                    browser_pid: None,
                    browser_executable: self.spawn_browser.then(|| "msedge.exe".to_string()),
                    window_count: 0,
                    taskbar_entry: false,
                    cdp_port: None,
                    current_url: provider.default_url().to_string(),
                    last_error: if cookie_check.db_locked {
                        Some("Cookie database locked without live CDP; verification pending.".into())
                    } else {
                        None
                    },
                    verified_at_ms,
                };
                log_auth_lifecycle(
                    "startup_restore_profile",
                    provider.as_str(),
                    &rec.profile_id,
                    None,
                    ProviderAuthState::Disconnected,
                    rec.auth_state,
                    if cookie_check.db_locked { "verification_inconclusive" } else { "disk_cookie_check" },
                    "mode=headless headless=true window_count=0 taskbar_entry=false",
                );
                self.records.write().await.insert(provider, rec.clone());
                let _ = self.event_tx.send(BrowserEvent::AuthStateSynced {
                    provider: provider.as_str().to_string(),
                    auth_state: rec.auth_state,
                    reason: None,
                });
                let _ = self.event_tx.send(BrowserEvent::SessionSynced(rec.to_session_info()));
                restored.push(rec);
            }
        }
        restored
    }

    async fn attach_existing_cdp_session(
        &self,
        provider: ProviderType,
        profile_dir: PathBuf,
        port: u16,
        visibility: WindowVisibility,
        attempt_id: Option<String>,
    ) -> Result<ProviderSessionRecord, String> {
        let prof_for_blocking = profile_dir.clone();
        let (target_url, report) = tokio::task::spawn_blocking(move || -> Result<(String, VerificationReport), String> {
            let (_port, url, mut client) = CdpClient::connect_for_profile(&prof_for_blocking, provider)?;
            let cookie_auth = client.check_auth_cookies(provider).unwrap_or(ProviderAuthState::LoginRequired);
            let dom_res = client.eval_json(&DomScripts::check_login_state(provider));
            let report = SessionVerifier::evaluate_live_verification(provider, cookie_auth, dom_res);
            Ok((url, report))
        })
        .await
        .map_err(|e| format!("Attach join error: {}", e))??;

        let auth_state = if attempt_id.is_some() && report.outcome != VerificationOutcome::VerifiedUsable {
            ProviderAuthState::Authenticating
        } else {
            report.auth_state
        };
        let verified_at_ms = if report.outcome == VerificationOutcome::VerifiedUsable {
            Some(crate::persistence::now_ms())
        } else {
            None
        };

        let session_id = format!("ses-{}-{}", provider.as_str(), uuid_v4_simple());
        let now_str = crate::time::current_timestamp();
        let session = BrowserSession {
            id: session_id.clone(),
            provider,
            state: BrowserSessionState::Connected,
            current_url: target_url.clone(),
            title: provider.display_name().to_string(),
            created_at: now_str.clone(),
            last_active: now_str,
        };

        self.sessions.write().await.insert(session_id.clone(), session);
        let (cmd_tx, cmd_rx) = mpsc::unbounded_channel::<SessionCmd>();
        self.action_senders.write().await.insert(session_id.clone(), cmd_tx);

        let operating_mode = if visibility.is_visible() {
            BrowserOperatingMode::Inspect
        } else {
            BrowserOperatingMode::Headless
        };
        let proc_probe = if self.spawn_browser {
            inspect_profile_edge_process(&profile_dir)
        } else {
            None
        };
        let browser_pid = proc_probe.as_ref().map(|p| p.pid);
        let window_count = proc_probe.as_ref().map(|p| p.window_count).unwrap_or(if operating_mode.is_visible() { 1 } else { 0 });
        let taskbar_entry = proc_probe.as_ref().map(|p| p.taskbar_entry).unwrap_or(operating_mode.is_visible());

        let rec = ProviderSessionRecord {
            provider,
            participant_id: None,
            profile_id: provider.as_str().to_string(),
            session_id: session_id.clone(),
            webview_instance_id: format!("wv-{}-cdp-{}", provider.as_str(), port),
            auth_state,
            browser_state: BrowserLifecycleState::Running,
            bridge_state: JsBridgeState::Ready,
            availability: if auth_state == ProviderAuthState::Authenticated {
                ExecutionAvailability::Ready
            } else {
                ExecutionAvailability::Unavailable
            },
            visibility,
            operating_mode,
            browser_pid,
            browser_executable: self.spawn_browser.then(|| "msedge.exe".to_string()),
            window_count,
            taskbar_entry,
            cdp_port: Some(port),
            current_url: target_url.clone(),
            last_error: if report.outcome != VerificationOutcome::VerifiedUsable {
                Some(report.reason.clone())
            } else {
                None
            },
            verified_at_ms,
        };
        self.records.write().await.insert(provider, rec.clone());

        let event_tx = self.event_tx.clone();
        let sessions_map = self.sessions.clone();
        let records_map = self.records.clone();
        let vis_prefs_map = self.visibility_prefs.clone();
        let base_dir_for_host = self.base_profiles_dir.clone();
        let can_manage_browser_process = self.spawn_browser;
        let att_id = attempt_id.unwrap_or_else(|| format!("att-attach-{}", uuid_v4_simple()));
        let init_verified = report.outcome == VerificationOutcome::VerifiedUsable;

        log_auth_lifecycle(
            "attach_cdp_session",
            provider.as_str(),
            &rec.profile_id,
            Some(&att_id),
            ProviderAuthState::Disconnected,
            rec.auth_state,
            report.outcome.as_str(),
            &format!(
                "mode={} headless={} browser_pid={} window_count={} taskbar_entry={} cdp_endpoint=127.0.0.1:{}",
                operating_mode.as_str(),
                operating_mode.is_headless(),
                browser_pid.map(|p| p.to_string()).unwrap_or_else(|| "none".into()),
                window_count,
                taskbar_entry,
                port
            ),
        );

        std::thread::spawn(move || {
            run_browser_host(
                session_id,
                provider,
                target_url,
                profile_dir,
                base_dir_for_host,
                att_id,
                operating_mode,
                init_verified,
                false, // attach-only on initial boot: do not launch duplicate browser window
                can_manage_browser_process,
                cmd_rx,
                event_tx,
                sessions_map,
                records_map,
                vis_prefs_map,
            );
        });

        let _ = self.event_tx.send(BrowserEvent::AuthStateSynced {
            provider: provider.as_str().to_string(),
            auth_state: rec.auth_state,
            reason: None,
        });
        let _ = self.event_tx.send(BrowserEvent::SessionSynced(rec.to_session_info()));
        Ok(rec)
    }

    /// Creates or reuses an interactive browser session (called from explicit Login / Reauthenticate UI action).
    pub async fn create_session(
        &self,
        provider: ProviderType,
        initial_url: Option<String>,
        attempt_id: Option<String>,
    ) -> Result<BrowserSession, String> {
        let lock = self.profile_lock(provider).await;
        let _guard = lock.lock().await;
        let mode = if attempt_id.is_some() {
            BrowserOperatingMode::Auth
        } else {
            BrowserOperatingMode::Inspect
        };
        self.spawn_or_attach_session_unlocked(provider, initial_url, attempt_id, mode, true)
            .await
    }

    async fn spawn_or_attach_session_unlocked(
        &self,
        provider: ProviderType,
        initial_url: Option<String>,
        attempt_id: Option<String>,
        mode: BrowserOperatingMode,
        force_visible_if_running: bool,
    ) -> Result<BrowserSession, String> {
        // Automatic recovery must not repeatedly relaunch a crashed browser.
        // Explicit user open/inspect requests can retry the existing profile.
        if !force_visible_if_running {
            if let Some(rec) = self.get_provider_record(provider).await {
                if rec.browser_state == BrowserLifecycleState::Failed {
                    return Err(rec.last_error.unwrap_or_else(|| "Edge stopped unexpectedly. Open the provider to retry.".into()));
                }
            }
        }
        let visibility = if mode.is_visible() {
            WindowVisibility::Visible
        } else {
            WindowVisibility::Hidden
        };
        if let Some(ref aid) = attempt_id {
            self.set_active_attempt(provider, aid.clone()).await;
        }

        // 1. Check if an active host with live command channel already exists
        if let Some(existing_ses) = self.get_usable_session(provider).await {
            let sender_opt = self.action_senders.read().await.get(&existing_ses.id).cloned();
            if let Some(tx) = sender_opt {
                if let Some(ref aid) = attempt_id {
                    let currently_auth = self
                        .records
                        .read()
                        .await
                        .get(&provider)
                        .map(|r| r.auth_state == ProviderAuthState::Authenticated && r.verified_at_ms.is_some())
                        .unwrap_or(false);
                    if !currently_auth || mode == BrowserOperatingMode::Auth {
                        let _ = tx.send(SessionCmd::UpdateAttemptId(aid.clone()));
                        let mut records = self.records.write().await;
                        if let Some(r) = records.get_mut(&provider) {
                            r.auth_state = ProviderAuthState::Authenticating;
                            r.verified_at_ms = None;
                            r.availability = ExecutionAvailability::Unavailable;
                        }
                    }
                }
                let profile_dir = self.get_profile_dir(provider);
                let live_cdp = !self.spawn_browser || cdp::is_cdp_alive(&profile_dir).is_some();
                if live_cdp {
                    if force_visible_if_running && mode.is_visible() {
                        let (done_tx, done_rx) = tokio::sync::oneshot::channel();
                        if tx.send(SessionCmd::SwitchMode { mode, resp_tx: Some(done_tx) }).is_ok() {
                            let _ = tokio::time::timeout(tokio::time::Duration::from_secs(6), done_rx).await;
                        }
                    }
                    return Ok(existing_ses);
                }
                // Old host lost CDP / exited cleanly -> stop sender cleanly before respawning
                let (done_tx, done_rx) = tokio::sync::oneshot::channel();
                let _ = tx.send(SessionCmd::TerminateRuntimeAndWait(done_tx));
                let _ = tokio::time::timeout(tokio::time::Duration::from_millis(2000), done_rx).await;
                self.action_senders.write().await.remove(&existing_ses.id);
            }
        }

        let url = initial_url.unwrap_or_else(|| provider.default_url().to_string());
        if !provider.is_allowed_url(&url) {
            return Err(format!(
                "URL destination '{}' is not permitted for provider {}",
                url,
                provider.as_str()
            ));
        }

        let profile_dir = self.get_profile_dir(provider);

        // 2. If another Edge / CDP instance is already exposing live CDP on this profile, check whether mode matches
        if let Some(port) = cdp::is_cdp_alive(&profile_dir) {
            let needs_mode_replace = if self.spawn_browser {
                inspect_profile_edge_process(&profile_dir)
                    .map(|p| (mode.is_headless() && (!p.is_headless || p.window_count > 0))
                        || (mode.is_visible() && p.is_headless))
                    .unwrap_or(false)
            } else {
                false
            };
            if needs_mode_replace {
                let prof_close = profile_dir.clone();
                let _ = tokio::task::spawn_blocking(move || {
                    let _ = cdp::close_browser_gracefully(&prof_close);
                    if !cdp::wait_for_profile_lock_release(&prof_close, 1500) {
                        terminate_profile_edge_processes(&prof_close);
                        let _ = cdp::wait_for_profile_lock_release(&prof_close, 1500);
                    }
                })
                .await;
            } else if let Ok(rec) = self
                .attach_existing_cdp_session(provider, profile_dir.clone(), port, visibility, attempt_id.clone())
                .await
            {
                if let Some(ses) = self.get_session(&rec.session_id).await {
                    return Ok(ses);
                }
            }
        } else if self.spawn_browser {
            let prof_wait = profile_dir.clone();
            let _ = tokio::task::spawn_blocking(move || cdp::wait_for_profile_lock_release(&prof_wait, 1500)).await;
        }

        let existing_rec = self.records.read().await.get(&provider).cloned();
        let disk_check = SessionVerifier::verify_session_detailed(&profile_dir, provider);
        let has_verified_prior = existing_rec
            .as_ref()
            .map(|r| r.auth_state == ProviderAuthState::Authenticated && r.verified_at_ms.is_some())
            .unwrap_or(false)
            || disk_check.state == ProviderAuthState::Authenticated;

        let prev_state = existing_rec
            .as_ref()
            .map(|r| r.auth_state)
            .unwrap_or(ProviderAuthState::Disconnected);
        let existing_auth = if has_verified_prior && disk_check.state == ProviderAuthState::Authenticated && attempt_id.is_none() {
            ProviderAuthState::Authenticated
        } else if attempt_id.is_some() {
            ProviderAuthState::Authenticating
        } else {
            disk_check.state
        };
        let existing_part_id = existing_rec.and_then(|r| r.participant_id);

        let session_id = format!("ses-{}-{}", provider.as_str(), uuid_v4_simple());
        let now_str = crate::time::current_timestamp();
        let initial_ses_state = if existing_auth == ProviderAuthState::Authenticated {
            BrowserSessionState::Connected
        } else {
            BrowserSessionState::Connecting
        };
        let session = BrowserSession {
            id: session_id.clone(),
            provider,
            state: initial_ses_state.clone(),
            current_url: url.clone(),
            title: provider.display_name().to_string(),
            created_at: now_str.clone(),
            last_active: now_str,
        };

        self.sessions.write().await.insert(session_id.clone(), session.clone());

        let (cmd_tx, cmd_rx) = mpsc::unbounded_channel::<SessionCmd>();
        self.action_senders.write().await.insert(session_id.clone(), cmd_tx);

        let init_verified = existing_auth == ProviderAuthState::Authenticated;
        let rec = ProviderSessionRecord {
            provider,
            participant_id: existing_part_id,
            profile_id: provider.as_str().to_string(),
            session_id: session_id.clone(),
            webview_instance_id: format!("wv-{}-{}", provider.as_str(), uuid_v4_simple()),
            auth_state: existing_auth,
            browser_state: if self.spawn_browser {
                BrowserLifecycleState::Initializing
            } else {
                BrowserLifecycleState::Running
            },
            bridge_state: if self.spawn_browser {
                JsBridgeState::Initializing
            } else {
                JsBridgeState::Ready
            },
            availability: if init_verified {
                if self.spawn_browser {
                    ExecutionAvailability::Reconnecting
                } else {
                    ExecutionAvailability::Ready
                }
            } else {
                ExecutionAvailability::Unavailable
            },
            visibility,
            operating_mode: mode,
            browser_pid: None,
            browser_executable: self.spawn_browser.then(|| "msedge.exe".to_string()),
            window_count: if mode.is_visible() { 1 } else { 0 },
            taskbar_entry: mode.is_visible(),
            cdp_port: None,
            current_url: url.clone(),
            last_error: None,
            verified_at_ms: if init_verified { Some(crate::persistence::now_ms()) } else { None },
        };
        self.records.write().await.insert(provider, rec.clone());

        let sid = session_id.clone();
        let att_id = attempt_id.unwrap_or_else(|| format!("att-{}-{}", provider.as_str(), uuid_v4_simple()));
        log_auth_lifecycle(
            "spawn_webview_session",
            provider.as_str(),
            &rec.profile_id,
            Some(&att_id),
            prev_state,
            rec.auth_state,
            if init_verified { "reused_verified" } else { "login_window_opened" },
            &format!(
                "mode={} headless={} window_count={} taskbar_entry={} user_data_dir_id={}",
                mode.as_str(),
                mode.is_headless(),
                rec.window_count,
                rec.taskbar_entry,
                provider.as_str()
            ),
        );

        let event_tx = self.event_tx.clone();
        let sessions_map = self.sessions.clone();
        let records_map = self.records.clone();
        let vis_prefs_map = self.visibility_prefs.clone();
        let base_dir_for_host = self.base_profiles_dir.clone();
        let spawn_browser = self.spawn_browser;

        std::thread::spawn(move || {
            run_browser_host(
                sid,
                provider,
                url,
                profile_dir,
                base_dir_for_host,
                att_id,
                mode,
                init_verified,
                spawn_browser,
                spawn_browser,
                cmd_rx,
                event_tx,
                sessions_map,
                records_map,
                vis_prefs_map,
            );
        });

        let _ = self.event_tx.send(BrowserEvent::StateChanged {
            session_id,
            state: initial_ses_state,
        });
        let _ = self.event_tx.send(BrowserEvent::AuthStateSynced {
            provider: provider.as_str().to_string(),
            auth_state: rec.auth_state,
            reason: None,
        });
        let _ = self.event_tx.send(BrowserEvent::SessionSynced(rec.to_session_info()));

        Ok(session)
    }

    pub fn verify_session(&self, provider: ProviderType) -> ProviderAuthState {
        let profile_dir = self.get_profile_dir(provider);
        SessionVerifier::verify_session(&profile_dir, provider)
    }

    /// Performs full strict session validation and returns a structured 5-outcome report.
    pub async fn verify_provider_auth_report(&self, provider: ProviderType) -> VerificationReport {
        let profile_dir = self.get_profile_dir(provider);
        let existing_record = self.get_provider_record(provider).await;
        let prev_state = existing_record
            .as_ref()
            .map(|r| r.auth_state)
            .unwrap_or(ProviderAuthState::Disconnected);

        if let Some(port) = cdp::is_cdp_alive(&profile_dir) {
            let prof_clone = profile_dir.clone();
            let has_active_attempt = self.active_attempts.read().await.contains_key(&provider);
            let prior_verified = existing_record
                .as_ref()
                .map(|r| r.auth_state == ProviderAuthState::Authenticated && r.verified_at_ms.is_some())
                .unwrap_or(false);
            if let Ok(Ok(mut report)) = tokio::task::spawn_blocking(move || {
                CdpClient::connect_for_profile(&prof_clone, provider).map(|(_, _, mut client)| {
                    let c_auth = client.check_auth_cookies(provider).unwrap_or(ProviderAuthState::LoginRequired);
                    let mut dom_res = client.eval_json(&DomScripts::check_login_state(provider));
                    let mut rep = SessionVerifier::evaluate_live_verification(provider, c_auth, dom_res.clone());
                    // Retry brief SPA hydration if cookies are valid and no login gate appeared yet
                    if rep.outcome == VerificationOutcome::VerificationInconclusive && c_auth == ProviderAuthState::Authenticated {
                        for _ in 0..3 {
                            std::thread::sleep(std::time::Duration::from_millis(250));
                            dom_res = client.eval_json(&DomScripts::check_login_state(provider));
                            rep = SessionVerifier::evaluate_live_verification(provider, c_auth, dom_res);
                            if rep.outcome != VerificationOutcome::VerificationInconclusive {
                                break;
                            }
                        }
                    }
                    rep
                })
            })
            .await
            {
                // Live CDP confirms valid unexpired provider auth cookies with NO login gate;
                // do not downgrade a background-restored/previously-verified session to VerificationPending
                // merely because an SPA tab is still hydrating DOM markers.
                if report.outcome == VerificationOutcome::VerificationInconclusive
                    && (!has_active_attempt || prior_verified)
                    && report.session_validity_info.contains("cookies_present")
                {
                    report = VerificationReport {
                        outcome: VerificationOutcome::VerifiedUsable,
                        auth_state: ProviderAuthState::Authenticated,
                        method: "cdp_live_cookies_settled",
                        session_validity_info: "valid_cookies_no_login_gate".into(),
                        reason: format!("{} valid session cookies active via live CDP.", provider.display_name()),
                        db_locked: false,
                    };
                }
                self.update_record_auth_with_report(provider, &report, Some(port)).await;
                log_auth_lifecycle(
                    "verify_live_cdp",
                    provider.as_str(),
                    provider.as_str(),
                    None,
                    prev_state,
                    report.auth_state,
                    report.outcome.as_str(),
                    &report.reason,
                );
                return report;
            }
        }

        let mut detailed = SessionVerifier::verify_session_detailed(&profile_dir, provider);
        if detailed.db_locked {
            for _ in 0..3 {
                tokio::time::sleep(tokio::time::Duration::from_millis(120)).await;
                detailed = SessionVerifier::verify_session_detailed(&profile_dir, provider);
                if !detailed.db_locked {
                    break;
                }
            }
        }
        if detailed.db_locked {
            let prior_independently_verified = existing_record
                .as_ref()
                .map(|r| r.auth_state == ProviderAuthState::Authenticated && r.verified_at_ms.is_some())
                .unwrap_or(false)
                && self.active_attempts.read().await.get(&provider).is_none();

            if prior_independently_verified {
                return VerificationReport {
                    outcome: VerificationOutcome::VerifiedUsable,
                    auth_state: ProviderAuthState::Authenticated,
                    method: "locked_cookie_db_prior_verified",
                    session_validity_info: "db_locked_preserving_prior_verified_session".into(),
                    reason: "Profile cookie store locked by active verified browser session.".into(),
                    db_locked: true,
                };
            }

            let inconclusive = VerificationReport {
                outcome: VerificationOutcome::VerificationInconclusive,
                auth_state: ProviderAuthState::VerificationPending,
                method: "locked_cookie_db_unverified",
                session_validity_info: "db_locked_without_prior_verification".into(),
                reason: "Browser cookie database is locked without an active verified CDP session.".into(),
                db_locked: true,
            };
            self.update_record_auth_with_report(provider, &inconclusive, None).await;
            return inconclusive;
        }

        let report = match detailed.state {
            ProviderAuthState::Authenticated => VerificationReport {
                outcome: VerificationOutcome::VerifiedUsable,
                auth_state: ProviderAuthState::Authenticated,
                method: "disk_cookie_db",
                session_validity_info: "valid_unexpired_provider_cookies".into(),
                reason: "Valid non-guest provider session cookies found in profile.".into(),
                db_locked: false,
            },
            ProviderAuthState::SessionExpired => VerificationReport {
                outcome: VerificationOutcome::SessionExpired,
                auth_state: ProviderAuthState::SessionExpired,
                method: "disk_cookie_db",
                session_validity_info: "expired_provider_cookies".into(),
                reason: "Provider session cookies have expired; reauthentication required.".into(),
                db_locked: false,
            },
            _ => VerificationReport {
                outcome: VerificationOutcome::DefinitelyUnauthenticated,
                auth_state: ProviderAuthState::LoginRequired,
                method: "disk_cookie_db",
                session_validity_info: "missing_required_auth_cookies".into(),
                reason: "No valid authenticated provider session cookies exist in profile.".into(),
                db_locked: false,
            },
        };
        self.update_record_auth_with_report(provider, &report, None).await;
        log_auth_lifecycle(
            "verify_disk_profile",
            provider.as_str(),
            provider.as_str(),
            None,
            prev_state,
            report.auth_state,
            report.outcome.as_str(),
            &report.reason,
        );
        report
    }

    /// Verifies authentication while consulting live CDP first if running (avoiding Windows SQLite cookie lock).
    pub async fn verify_provider_auth_live(&self, provider: ProviderType) -> ProviderAuthState {
        self.verify_provider_auth_report(provider).await.auth_state
    }

    async fn update_record_auth_with_report(
        &self,
        provider: ProviderType,
        report: &VerificationReport,
        cdp_port: Option<u16>,
    ) {
        let auth = report.auth_state;
        let mut records = self.records.write().await;
        if let Some(rec) = records.get_mut(&provider) {
            rec.auth_state = auth;
            if report.outcome == VerificationOutcome::VerifiedUsable {
                rec.verified_at_ms = Some(crate::persistence::now_ms());
                rec.last_error = None;
            } else if report.outcome != VerificationOutcome::VerificationInconclusive {
                rec.verified_at_ms = None;
                rec.last_error = Some(report.reason.clone());
            } else {
                rec.last_error = Some(report.reason.clone());
            }
            if let Some(p) = cdp_port {
                rec.cdp_port = Some(p);
            }
            if auth != ProviderAuthState::Authenticated {
                rec.availability = ExecutionAvailability::Unavailable;
            } else if rec.bridge_state == JsBridgeState::Ready && rec.browser_state == BrowserLifecycleState::Running {
                rec.availability = ExecutionAvailability::Ready;
            }
            let _ = self.event_tx.send(BrowserEvent::SessionSynced(rec.to_session_info()));
        }
        let _ = self.event_tx.send(BrowserEvent::AuthStateSynced {
            provider: provider.as_str().to_string(),
            auth_state: auth,
            reason: if auth == ProviderAuthState::Authenticated { None } else { Some(report.reason.clone()) },
        });
    }

    /// Restores the JS bridge on an existing running browser session without triggering re-authentication.
    pub async fn restore_bridge(&self, provider: ProviderType) -> Result<ProviderSessionRecord, String> {
        let lock = self.profile_lock(provider).await;
        let _guard = lock.lock().await;
        self.restore_bridge_unlocked(provider).await
    }

    async fn restore_bridge_unlocked(&self, provider: ProviderType) -> Result<ProviderSessionRecord, String> {
        let rec = self
            .get_provider_record(provider)
            .await
            .ok_or_else(|| format!("No session record found for {}", provider.as_str()))?;

        if rec.auth_state != ProviderAuthState::Authenticated {
            return Err("Authentication is not active".into());
        }
        if rec.browser_state == BrowserLifecycleState::Failed {
            return Err(rec.last_error.unwrap_or_else(|| "Edge stopped unexpectedly. Open the provider to retry.".into()));
        }

        if let Some(tx) = self.action_senders.read().await.get(&rec.session_id).cloned() {
            {
                let mut records = self.records.write().await;
                if let Some(r) = records.get_mut(&provider) {
                    r.bridge_state = JsBridgeState::Initializing;
                    r.availability = ExecutionAvailability::Reconnecting;
                    let _ = self.event_tx.send(BrowserEvent::SessionSynced(r.to_session_info()));
                }
            }

            let (resp_tx, resp_rx) = tokio::sync::oneshot::channel();
            if tx.send(SessionCmd::RestoreBridge(resp_tx)).is_ok() {
                if let Ok(Ok(port)) = resp_rx.await {
                    let mut records = self.records.write().await;
                    if let Some(r) = records.get_mut(&provider) {
                        r.cdp_port = Some(port);
                        r.browser_state = BrowserLifecycleState::Running;
                        r.bridge_state = JsBridgeState::Ready;
                        r.availability = ExecutionAvailability::Ready;
                        r.last_error = None;
                        let info = r.to_session_info();
                        let _ = self.event_tx.send(BrowserEvent::SessionSynced(info));
                        return Ok(r.clone());
                    }
                }
            }
        }

        // If sender was missing or headless/stopped, perform controlled restoration in Headless unless explicitly visible
        let mode = if self.transient_inspect.read().await.contains(&provider) {
            BrowserOperatingMode::Inspect
        } else {
            BrowserOperatingMode::Headless
        };
        let _ = self
            .spawn_or_attach_session_unlocked(provider, None, None, mode, false)
            .await?;

        self.get_provider_record(provider)
            .await
            .ok_or_else(|| "Failed to restore bridge record".into())
    }

    /// Simulates bridge disconnection cleanly (for verifying Case A recovery invariants).
    pub async fn simulate_bridge_disconnect(&self, provider: ProviderType) {
        if let Some(rec) = self.get_provider_record(provider).await {
            if let Some(tx) = self.action_senders.read().await.get(&rec.session_id) {
                let _ = tx.send(SessionCmd::SimulateBridgeDisconnectForTest);
            }
        }
        let mut records = self.records.write().await;
        if let Some(rec) = records.get_mut(&provider) {
            rec.bridge_state = JsBridgeState::Disconnected;
            rec.availability = ExecutionAvailability::Reconnecting;
            let _ = self.event_tx.send(BrowserEvent::SessionSynced(rec.to_session_info()));
        }
    }

    /// Ensures an authenticated provider has a usable running session and ready JS bridge.
    /// Normal prompt execution ALWAYS enforces Headless Agent Mode unless explicit Inspect/Debug is requested.
    pub async fn ensure_session_ready_for_prompt(
        &self,
        provider: ProviderType,
        participant_id: Option<String>,
        preferred_visible: Option<bool>,
        diag: &mut StructuredDiagnostics,
    ) -> Result<ProviderSessionRecord, PromptDispatchError> {
        let lock = self.profile_lock(provider).await;
        let _guard = lock.lock().await;

        if let Some(pid) = participant_id {
            self.bind_participant(provider, pid).await;
        }

        let existing_rec_pre = self.get_provider_record(provider).await;
        let is_transient_inspect = self.transient_inspect.read().await.contains(&provider);
        let prefs = self.visibility_prefs.read().await.clone();
        let target_mode = if preferred_visible == Some(true) || is_transient_inspect {
            BrowserOperatingMode::Inspect
        } else if preferred_visible.is_none() && prefs.get(provider.as_str()).copied() == Some(true) {
            BrowserOperatingMode::Inspect
        } else {
            BrowserOperatingMode::Headless
        };
        let target_vis = if target_mode.is_visible() {
            WindowVisibility::Visible
        } else {
            WindowVisibility::Hidden
        };
        diag.visibility = target_vis;
        diag.mode = target_mode;
        diag.headless = target_mode.is_headless();
        diag.browser_executable = self.spawn_browser.then(|| "msedge.exe".to_string());
        if let Some(ref pre) = existing_rec_pre {
            diag.session_id = Some(pre.session_id.clone());
            diag.webview_instance_id = Some(pre.webview_instance_id.clone());
            diag.browser_state = pre.browser_state;
            diag.bridge_state = pre.bridge_state;
            diag.browser_pid = pre.browser_pid;
            diag.cdp_endpoint = pre.cdp_port.map(|p| format!("127.0.0.1:{}", p));
            diag.window_count = pre.window_count;
            diag.taskbar_entry = pre.taskbar_entry;
        } else {
            diag.session_id = None;
            diag.webview_instance_id = None;
            diag.browser_state = BrowserLifecycleState::NotInitialized;
            diag.bridge_state = JsBridgeState::NotInitialized;
            diag.browser_pid = None;
            diag.cdp_endpoint = None;
            diag.window_count = 0;
            diag.taskbar_entry = false;
        }

        let profile_dir = self.get_profile_dir(provider);

        // If headless browser is actively recovering/booting right after Hide-on-Close or respawn, wait briefly for CDP
        if self.spawn_browser {
            if let Some(ref pre) = existing_rec_pre {
                let has_sender = self.action_senders.read().await.contains_key(&pre.session_id);
                if has_sender
                    && pre.auth_state == ProviderAuthState::Authenticated
                    && pre.verified_at_ms.is_some()
                    && (pre.browser_state == BrowserLifecycleState::Initializing
                        || pre.bridge_state == JsBridgeState::Initializing)
                {
                    for _ in 0..20 {
                        tokio::time::sleep(tokio::time::Duration::from_millis(250)).await;
                        if let Some(cur) = self.get_provider_record(provider).await {
                            if cur.browser_state == BrowserLifecycleState::Running
                                && cur.bridge_state == JsBridgeState::Ready
                                && cdp::is_cdp_alive(&profile_dir).is_some()
                            {
                                break;
                            }
                        }
                    }
                }
            }
        }

        // 1. Validate live auth first (using CDP cookies + SQLite fallback)
        let current_auth = self.verify_provider_auth_live(provider).await;
        diag.auth_result = current_auth;

        if current_auth != ProviderAuthState::Authenticated {
            if let Some(cur) = self.get_provider_record(provider).await {
                diag.browser_state = cur.browser_state;
                diag.bridge_state = cur.bridge_state;
                diag.browser_pid = cur.browser_pid;
                diag.cdp_endpoint = cur.cdp_port.map(|p| format!("127.0.0.1:{}", p));
                diag.window_count = cur.window_count;
                diag.taskbar_entry = cur.taskbar_entry;
            }
            diag.last_op = Some("auth_check_failed".into());
            diag.session_lookup = "auth_invalid_or_expired".into();
            diag.log_stage("auth_check_failed");
            return Err(PromptDispatchError::AuthRequired {
                auth_state: current_auth,
                message: format!(
                    "{} session requires authentication ({}). Please click Reconnect in the sidebar.",
                    provider.display_name(),
                    current_auth.as_str()
                ),
            });
        }

        // 2. Auth is verified! Now inspect existing session / bridge / live CDP state.
        let rec_opt = self.get_provider_record(provider).await;
        let has_live_sender = if let Some(ref rec) = rec_opt {
            self.action_senders.read().await.contains_key(&rec.session_id)
        } else {
            false
        };

        if let Some(rec) = rec_opt {
            diag.session_id = Some(rec.session_id.clone());
            diag.webview_instance_id = Some(rec.webview_instance_id.clone());
            diag.browser_state = rec.browser_state;
            diag.bridge_state = rec.bridge_state;

            let cdp_port_live = if self.spawn_browser {
                cdp::is_cdp_alive(&profile_dir)
            } else {
                rec.cdp_port.or(Some(0))
            };

            if has_live_sender
                && rec.browser_state == BrowserLifecycleState::Running
                && rec.bridge_state == JsBridgeState::Ready
                && (!self.spawn_browser || cdp_port_live.is_some())
            {
                if rec.operating_mode != target_mode || rec.visibility != target_vis {
                    self.switch_provider_mode_internal(provider, target_mode, true).await;
                }
                let refreshed = self.get_provider_record(provider).await.ok_or_else(|| {
                    PromptDispatchError::BridgeUnavailable {
                        bridge_state: JsBridgeState::Ready,
                        message: "Missing session record".into(),
                    }
                })?;
                diag.mode = refreshed.operating_mode;
                diag.headless = refreshed.operating_mode.is_headless();
                diag.visibility = refreshed.visibility;
                diag.browser_pid = refreshed.browser_pid;
                diag.browser_executable = refreshed.browser_executable.clone();
                diag.window_count = refreshed.window_count;
                diag.taskbar_entry = refreshed.taskbar_entry;
                diag.cdp_endpoint = refreshed.cdp_port.map(|p| format!("127.0.0.1:{}", p));
                diag.browser_state = refreshed.browser_state;
                diag.bridge_state = refreshed.bridge_state;
                diag.session_lookup = "reused_active_session".into();
                diag.log_stage("session_reused");
                return Ok(refreshed);
            }

            if has_live_sender
                && rec.browser_state == BrowserLifecycleState::Running
                && (!self.spawn_browser || cdp_port_live.is_some())
            {
                // Case A: Authenticated, Browser running, Bridge disconnected -> Restore bridge!
                diag.session_lookup = "restoring_disconnected_bridge".into();
                diag.log_stage("restoring_bridge");
                if let Ok(restored) = self.restore_bridge_unlocked(provider).await {
                    if restored.operating_mode != target_mode || restored.visibility != target_vis {
                        self.switch_provider_mode_internal(provider, target_mode, true).await;
                    }
                    let final_rec = self.get_provider_record(provider).await.unwrap_or(restored);
                    diag.mode = final_rec.operating_mode;
                    diag.headless = final_rec.operating_mode.is_headless();
                    diag.visibility = final_rec.visibility;
                    diag.browser_pid = final_rec.browser_pid;
                    diag.window_count = final_rec.window_count;
                    diag.taskbar_entry = final_rec.taskbar_entry;
                    diag.cdp_endpoint = final_rec.cdp_port.map(|p| format!("127.0.0.1:{}", p));
                    diag.bridge_state = final_rec.bridge_state;
                    diag.browser_state = final_rec.browser_state;
                    if !self.spawn_browser || final_rec.bridge_state == JsBridgeState::Ready {
                        return Ok(final_rec);
                    }
                }
            }
        }

        // Case B: Authenticated, Browser stopped / externally killed / registry restarted ->
        // Controlled restoration ALWAYS matching target_mode (never falling back to Visible on error!)
        diag.session_lookup = "restoring_stopped_browser_from_profile".into();
        diag.log_stage("restoring_browser");

        let ses = self
            .spawn_or_attach_session_unlocked(provider, None, None, target_mode, false)
            .await
            .map_err(|e| PromptDispatchError::BridgeUnavailable {
                bridge_state: JsBridgeState::Failed,
                message: e,
            })?;

        diag.session_id = Some(ses.id.clone());

        if !self.spawn_browser {
            return self
                .get_provider_record(provider)
                .await
                .ok_or_else(|| PromptDispatchError::BridgeUnavailable {
                    bridge_state: JsBridgeState::Failed,
                    message: "Missing restored record".into(),
                });
        }

        // Wait up to 12 seconds for CDP bridge and DOM readiness
        for _ in 0..40 {
            tokio::time::sleep(tokio::time::Duration::from_millis(300)).await;
            if let Some(rec) = self.get_provider_record(provider).await {
                if rec.bridge_state == JsBridgeState::Ready
                    && rec.browser_state == BrowserLifecycleState::Running
                    && rec.operating_mode == target_mode
                    && cdp::is_cdp_alive(&profile_dir).is_some()
                {
                    diag.mode = rec.operating_mode;
                    diag.headless = rec.operating_mode.is_headless();
                    diag.visibility = rec.visibility;
                    diag.browser_pid = rec.browser_pid;
                    diag.browser_executable = rec.browser_executable.clone();
                    diag.window_count = rec.window_count;
                    diag.taskbar_entry = rec.taskbar_entry;
                    diag.cdp_endpoint = rec.cdp_port.map(|p| format!("127.0.0.1:{}", p));
                    diag.browser_state = rec.browser_state;
                    diag.bridge_state = rec.bridge_state;
                    diag.webview_instance_id = Some(rec.webview_instance_id.clone());
                    diag.log_stage("bridge_ready");
                    return Ok(rec);
                }
            }
        }

        Err(PromptDispatchError::BridgeUnavailable {
            bridge_state: JsBridgeState::Disconnected,
            message: format!(
                "Headless browser session started for {}, but JavaScript bridge did not become ready yet. Please retry without re-logging in.",
                provider.display_name()
            ),
        })
    }

    pub async fn navigate(&self, session_id: &str, url: &str) -> Result<(), String> {
        let provider = {
            let lock = self.sessions.read().await;
            let s = lock
                .get(session_id)
                .ok_or_else(|| format!("Session '{}' not found", session_id))?;
            s.provider
        };

        if !provider.is_allowed_url(url) {
            return Err(format!(
                "Navigation to '{}' is denied: destination domain not allowed",
                url
            ));
        }

        let senders_lock = self.action_senders.read().await;
        if let Some(tx) = senders_lock.get(session_id) {
            tx.send(SessionCmd::Navigate(url.to_string()))
                .map_err(|e| format!("Failed to dispatch navigation: {}", e))?;

            let mut lock = self.sessions.write().await;
            if let Some(s) = lock.get_mut(session_id) {
                s.current_url = url.to_string();
                s.last_active = crate::time::current_timestamp();
            }
            Ok(())
        } else {
            Err(format!("Session '{}' has no active command channel", session_id))
        }
    }

    pub async fn execute_action(
        &self,
        session_id: &str,
        action: BrowserAction,
    ) -> Result<BrowserActionResult, String> {
        let (resp_tx, resp_rx) = tokio::sync::oneshot::channel();
        let tx = {
            let senders_lock = self.action_senders.read().await;
            senders_lock.get(session_id).cloned()
        };
        if let Some(tx) = tx {
            tx.send(SessionCmd::ExecuteAction(action, resp_tx))
                .map_err(|e| format!("Failed to send action to session: {}", e))?;

            resp_rx
                .await
                .map_err(|e| format!("Action response channel closed: {}", e))
        } else {
            Err(format!("Session '{}' not found or terminated", session_id))
        }
    }

    pub async fn execute_conversation_action(
        &self,
        session_id: &str,
        conversation_key: &str,
        preferred_target_id: Option<String>,
        thread_url_hint: Option<String>,
        action: BrowserAction,
    ) -> Result<BrowserActionResult, String> {
        let (resp_tx, resp_rx) = tokio::sync::oneshot::channel();
        let tx = {
            let senders_lock = self.action_senders.read().await;
            senders_lock.get(session_id).cloned()
        };
        if let Some(tx) = tx {
            tx.send(SessionCmd::ExecuteConversationAction {
                conversation_key: conversation_key.to_string(),
                preferred_target_id,
                thread_url_hint,
                action,
                resp_tx,
            })
            .map_err(|e| format!("Failed to send conversation action to session: {}", e))?;

            resp_rx
                .await
                .map_err(|e| format!("Conversation action response channel closed: {}", e))
        } else {
            Err(format!("Session '{}' not found or terminated", session_id))
        }
    }

    pub async fn close_session(&self, session_id: &str) -> Result<(), String> {
        let mut senders_lock = self.action_senders.write().await;
        if let Some(tx) = senders_lock.remove(session_id) {
            let _ = tx.send(SessionCmd::Close);
        }

        let mut prov_found = None;
        {
            let mut lock = self.sessions.write().await;
            if let Some(s) = lock.get_mut(session_id) {
                s.state = BrowserSessionState::Disconnected;
                s.last_active = crate::time::current_timestamp();
                prov_found = Some(s.provider);
            }
        }

        if let Some(prov) = prov_found {
            let mut records = self.records.write().await;
            if let Some(rec) = records.get_mut(&prov) {
                if rec.session_id == session_id {
                    rec.browser_state = BrowserLifecycleState::Stopped;
                    rec.bridge_state = JsBridgeState::NotInitialized;
                    rec.cdp_port = None;
                    let _ = self.event_tx.send(BrowserEvent::SessionSynced(rec.to_session_info()));
                }
            }
        }

        let _ = self.event_tx.send(BrowserEvent::StateChanged {
            session_id: session_id.to_string(),
            state: BrowserSessionState::Disconnected,
        });

        Ok(())
    }

    pub async fn set_provider_visibility(&self, provider: &str, visible: bool) -> Result<(), String> {
        self.save_visibility_pref(provider, visible).await;
        if let Some(prov_type) = ProviderType::from_str_loose(provider) {
            if !visible {
                self.transient_inspect.write().await.remove(&prov_type);
            }
            let lock = self.profile_lock(prov_type).await;
            let _guard = lock.lock().await;
            let mode = if visible {
                BrowserOperatingMode::Inspect
            } else {
                BrowserOperatingMode::Headless
            };
            self.switch_provider_mode_internal(prov_type, mode, false).await;
            return Ok(());
        }
        Ok(())
    }

    async fn switch_provider_mode_internal(
        &self,
        provider: ProviderType,
        mode: BrowserOperatingMode,
        _transient: bool,
    ) {
        let new_vis = if mode.is_visible() {
            WindowVisibility::Visible
        } else {
            WindowVisibility::Hidden
        };

        let sender_opt = {
            let mut records = self.records.write().await;
            let sid_opt = if let Some(rec) = records.get_mut(&provider) {
                rec.visibility = new_vis;
                rec.operating_mode = mode;
                rec.window_count = if mode.is_visible() { 1 } else { 0 };
                rec.taskbar_entry = mode.is_visible();
                let _ = self.event_tx.send(BrowserEvent::SessionSynced(rec.to_session_info()));
                Some(rec.session_id.clone())
            } else {
                None
            };
            drop(records);
            match sid_opt {
                Some(sid) => self.action_senders.read().await.get(&sid).cloned(),
                None => None,
            }
        };

        if let Some(tx) = sender_opt {
            let (done_tx, done_rx) = tokio::sync::oneshot::channel();
            if tx.send(SessionCmd::SwitchMode { mode, resp_tx: Some(done_tx) }).is_ok() {
                let _ = tokio::time::timeout(tokio::time::Duration::from_secs(8), done_rx).await;
            }
        }
    }

    /// Synchronizes all active browser processes with Debug Mode (`Inspect` vs `Headless`) without mutating saved Hidden preferences.
    pub async fn sync_debug_mode_visibility(&self, debug_mode: bool) {
        let prefs = self.visibility_prefs.read().await.clone();
        let active_provs: Vec<ProviderType> = {
            let recs = self.records.read().await;
            recs.iter()
                .filter(|(_, r)| r.browser_state != BrowserLifecycleState::Stopped && r.browser_state != BrowserLifecycleState::NotInitialized)
                .map(|(p, _)| *p)
                .collect()
        };
        if !debug_mode {
            self.transient_inspect.write().await.clear();
        }
        for prov in active_provs {
            let lock = self.profile_lock(prov).await;
            let _guard = lock.lock().await;
            let target_mode = if debug_mode || prefs.get(prov.as_str()).copied().unwrap_or(false) {
                BrowserOperatingMode::Inspect
            } else {
                BrowserOperatingMode::Headless
            };
            self.switch_provider_mode_internal(prov, target_mode, true).await;
        }
    }

    /// Explicitly opens or focuses the WebView for interactive inspection without overwriting saved Hidden preference.
    pub async fn inspect_provider_browser(
        &self,
        provider: ProviderType,
        participant_id: Option<String>,
        diag: &mut StructuredDiagnostics,
    ) -> Result<ProviderSessionRecord, PromptDispatchError> {
        self.transient_inspect.write().await.insert(provider);
        let existing_live = {
            if let Some(rec) = self.get_provider_record(provider).await {
                let senders = self.action_senders.read().await;
                senders.contains_key(&rec.session_id)
            } else {
                false
            }
        };

        if existing_live {
            let lock = self.profile_lock(provider).await;
            let _guard = lock.lock().await;
            if let Some(ref pid) = participant_id {
                self.bind_participant(provider, pid.clone()).await;
            }
            self.switch_provider_mode_internal(provider, BrowserOperatingMode::Inspect, true)
                .await;
            let profile_dir = self.get_profile_dir(provider);
            if self.spawn_browser {
                for _ in 0..16 {
                    if let Some(rec) = self.get_provider_record(provider).await {
                        if rec.browser_state == BrowserLifecycleState::Running
                            && cdp::is_cdp_alive(&profile_dir).is_some()
                        {
                            break;
                        }
                    }
                    tokio::time::sleep(tokio::time::Duration::from_millis(250)).await;
                }
            }
            if let Some(rec) = self.get_provider_record(provider).await {
                diag.mode = rec.operating_mode;
                diag.headless = rec.operating_mode.is_headless();
                diag.visibility = rec.visibility;
                diag.browser_pid = rec.browser_pid;
                diag.browser_executable = self.spawn_browser.then(|| "msedge.exe".to_string());
                diag.window_count = rec.window_count;
                diag.taskbar_entry = rec.taskbar_entry;
                diag.cdp_endpoint = rec.cdp_port.map(|p| format!("127.0.0.1:{}", p));
                diag.session_id = Some(rec.session_id.clone());
                diag.webview_instance_id = Some(rec.webview_instance_id.clone());
                diag.browser_state = rec.browser_state;
                diag.bridge_state = rec.bridge_state;
                diag.auth_result = rec.auth_state;
                diag.last_op = Some("inspect_mode_opened".into());
                diag.log_stage("inspect_mode_opened");
                return Ok(rec);
            }
        }

        self.ensure_session_ready_for_prompt(provider, participant_id, Some(true), diag)
            .await
    }

    /// Simulates the user clicking the OS close button [X] on the visible WebView window:
    /// hides the window and preserves authentication, runtime, bridge, and thread state.
    pub async fn simulate_window_close_as_hide(&self, provider: ProviderType) -> Option<ProviderSessionRecord> {
        self.transient_inspect.write().await.remove(&provider);
        self.save_visibility_pref(provider.as_str(), false).await;
        let rec_opt = self.get_provider_record(provider).await;
        if let Some(rec) = rec_opt {
            if let Some(tx) = self.action_senders.read().await.get(&rec.session_id).cloned() {
                let _ = tx.send(SessionCmd::SimulateWindowCloseForTest);
                tokio::time::sleep(tokio::time::Duration::from_millis(60)).await;
            }
        }
        self.get_provider_record(provider).await
    }

    /// Stops only the browser runtime & JS bridge while preserving verified authentication for instant background recovery.
    pub async fn terminate_provider_runtime(&self, provider: ProviderType) -> Option<ProviderSessionRecord> {
        let lock = self.profile_lock(provider).await;
        let _guard = lock.lock().await;
        self.transient_inspect.write().await.remove(&provider);
        let session_id = {
            let recs = self.records.read().await;
            recs.get(&provider).map(|r| r.session_id.clone())
        };
        if let Some(sid) = session_id {
            if let Some(tx) = self.action_senders.write().await.remove(&sid) {
                let (done_tx, done_rx) = tokio::sync::oneshot::channel();
                let _ = tx.send(SessionCmd::TerminateRuntimeAndWait(done_tx));
                let _ = tokio::time::timeout(tokio::time::Duration::from_millis(2500), done_rx).await;
            }
            let mut sessions = self.sessions.write().await;
            if let Some(s) = sessions.get_mut(&sid) {
                s.state = BrowserSessionState::Disconnected;
                s.last_active = crate::time::current_timestamp();
            }
        }
        let updated = {
            let mut recs = self.records.write().await;
            if let Some(rec) = recs.get_mut(&provider) {
                rec.browser_state = BrowserLifecycleState::Stopped;
                rec.bridge_state = JsBridgeState::NotInitialized;
                rec.availability = ExecutionAvailability::Unavailable;
                rec.operating_mode = BrowserOperatingMode::Headless;
                rec.visibility = WindowVisibility::Hidden;
                rec.browser_pid = None;
                rec.window_count = 0;
                rec.taskbar_entry = false;
                rec.cdp_port = None;
                let info = rec.to_session_info();
                let _ = self.event_tx.send(BrowserEvent::SessionSynced(info));
                Some(rec.clone())
            } else {
                None
            }
        };
        updated
    }

    /// Explicit user Disconnect Session: closes runtime and clears authenticated state so login is required.
    pub async fn disconnect_provider_session(&self, provider: ProviderType) {
        let lock = self.profile_lock(provider).await;
        let _guard = lock.lock().await;
        self.transient_inspect.write().await.remove(&provider);
        self.active_attempts.write().await.remove(&provider);
        let session_id = {
            let recs = self.records.read().await;
            recs.get(&provider).map(|r| r.session_id.clone())
        };
        if let Some(sid) = session_id {
            let _ = self.close_session(&sid).await;
        }
        let mut recs = self.records.write().await;
        if let Some(rec) = recs.get_mut(&provider) {
            rec.auth_state = ProviderAuthState::Disconnected;
            rec.verified_at_ms = None;
            rec.browser_state = BrowserLifecycleState::Stopped;
            rec.bridge_state = JsBridgeState::NotInitialized;
            rec.availability = ExecutionAvailability::Unavailable;
            rec.operating_mode = BrowserOperatingMode::Headless;
            rec.visibility = WindowVisibility::Hidden;
            rec.browser_pid = None;
            rec.window_count = 0;
            rec.taskbar_entry = false;
            rec.cdp_port = None;
            rec.last_error = None;
            let _ = self.event_tx.send(BrowserEvent::SessionSynced(rec.to_session_info()));
        }
        let _ = self.event_tx.send(BrowserEvent::AuthStateSynced {
            provider: provider.as_str().to_string(),
            auth_state: ProviderAuthState::Disconnected,
            reason: None,
        });
    }
}

fn load_visibility_prefs_file(base_dir: &Path) -> HashMap<String, bool> {
    let path = base_dir.join("visibility_prefs.json");
    std::fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

fn save_visibility_prefs_file(base_dir: &Path, prefs: &HashMap<String, bool>) -> Result<(), std::io::Error> {
    let path = base_dir.join("visibility_prefs.json");
    let json = serde_json::to_string_pretty(prefs).unwrap_or_else(|_| "{}".into());
    std::fs::write(path, json)
}

/// Simple UUID generator avoiding extra crypto dependencies.
fn uuid_v4_simple() -> String {
    use std::time::SystemTime;
    let t = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    format!("{:08x}-{:04x}", (t & 0xffffffff) as u32, ((t >> 32) & 0xffff) as u16)
}

/// Locates Microsoft Edge binary on Windows.
fn find_edge_path() -> Option<PathBuf> {
    let p1 = PathBuf::from(r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe");
    if p1.exists() {
        return Some(p1);
    }
    let p2 = PathBuf::from(r"C:\Program Files\Microsoft\Edge\Application\msedge.exe");
    if p2.exists() {
        return Some(p2);
    }
    None
}

#[allow(clippy::too_many_arguments)]
fn spawn_edge_for_profile(profile_dir: &Path, url: &str, mode: BrowserOperatingMode) -> Result<std::process::Child, String> {
    let edge_path = find_edge_path().ok_or_else(|| "Edge executable was not found".to_owned())?;
    // Chromium needs local IPC before it can expose its debugging endpoint.
    // Fail inside Common if this Windows context cannot even create a pipe.
    #[cfg(windows)]
    drop(std::io::pipe().map_err(|error| format!("Windows browser IPC unavailable: {error}"))?);
    let mut cmd = std::process::Command::new(edge_path);
    cmd.arg(format!("--user-data-dir={}", profile_dir.display()))
        .arg("--remote-debugging-port=0")
        .arg("--remote-debugging-address=127.0.0.1")
        .arg("--no-first-run")
        .arg("--no-default-browser-check")
        .arg("--disable-background-timer-throttling")
        .arg("--disable-renderer-backgrounding")
        .arg("--disable-backgrounding-occluded-windows");
    if mode.is_headless() {
        // Genuine headless Edge runtime: full Chromium DOM/cookies/network with zero windows or taskbar entries.
        cmd.arg("--headless=new")
            .arg("--disable-gpu-vsync")
            .arg(url);
    } else {
        cmd.arg(format!("--app={}", url));
    }
    cmd.spawn().map_err(|error| format!("Could not start Edge: {error}"))
}

fn stop_browser_process_and_wait(profile_dir: &Path, child_proc: &mut Option<std::process::Child>) {
    if cdp::is_cdp_alive(profile_dir).is_some() {
        let _ = cdp::close_browser_gracefully(profile_dir);
    }

    let deadline = std::time::Instant::now() + std::time::Duration::from_millis(1600);
    while std::time::Instant::now() < deadline {
        if let Some(child) = child_proc.as_mut() {
            if let Ok(Some(_)) = child.try_wait() {
                *child_proc = None;
            }
        }
        if child_proc.is_none() && cdp::wait_for_profile_lock_release(profile_dir, 40) {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(40));
    }

    if let Some(mut child) = child_proc.take() {
        let _ = child.kill();
        let _ = child.wait();
    }
    terminate_profile_edge_processes(profile_dir);
    let _ = cdp::wait_for_profile_lock_release(profile_dir, 1500);
}

fn sync_host_runtime_record(
    provider: ProviderType,
    operating_mode: BrowserOperatingMode,
    browser_pid: Option<u32>,
    window_count: usize,
    taskbar_entry: bool,
    browser_state: BrowserLifecycleState,
    bridge_state: JsBridgeState,
    availability: ExecutionAvailability,
    cdp_port: Option<u16>,
    clear_cdp: bool,
    records_map: &Arc<RwLock<HashMap<ProviderType, ProviderSessionRecord>>>,
    event_tx: &broadcast::Sender<BrowserEvent>,
) {
    let synced_info: Option<BrowserSessionInfo> = futures::executor::block_on(async {
        let mut recs = records_map.write().await;
        if let Some(r) = recs.get_mut(&provider) {
            r.operating_mode = operating_mode;
            r.visibility = if operating_mode.is_visible() {
                WindowVisibility::Visible
            } else {
                WindowVisibility::Hidden
            };
            r.browser_pid = browser_pid;
            r.window_count = window_count;
            r.taskbar_entry = taskbar_entry;
            r.browser_state = browser_state;
            r.bridge_state = bridge_state;
            r.availability = availability;
            if let Some(p) = cdp_port {
                r.cdp_port = Some(p);
            } else if clear_cdp {
                r.cdp_port = None;
            }
            Some(r.to_session_info())
        } else {
            None
        }
    });
    if let Some(info) = synced_info {
        let _ = event_tx.send(BrowserEvent::SessionSynced(info));
    }
}

fn persist_background_visibility(
    provider: ProviderType,
    base_profiles_dir: &Path,
    vis_prefs_map: &Arc<RwLock<HashMap<String, bool>>>,
) {
    futures::executor::block_on(async {
        let mut prefs = vis_prefs_map.write().await;
        prefs.insert(provider.as_str().to_string(), false);
        let _ = save_visibility_prefs_file(base_profiles_dir, &prefs);
    });
}

#[allow(clippy::too_many_arguments)]
fn run_browser_host(
    session_id: String,
    provider: ProviderType,
    initial_url: String,
    profile_dir: PathBuf,
    base_profiles_dir: PathBuf,
    mut attempt_id: String,
    mut operating_mode: BrowserOperatingMode,
    initially_authenticated: bool,
    initial_spawn_browser: bool,
    can_manage_browser_process: bool,
    mut cmd_rx: mpsc::UnboundedReceiver<SessionCmd>,
    event_tx: broadcast::Sender<BrowserEvent>,
    sessions_map: Arc<RwLock<HashMap<String, BrowserSession>>>,
    records_map: Arc<RwLock<HashMap<ProviderType, ProviderSessionRecord>>>,
    vis_prefs_map: Arc<RwLock<HashMap<String, bool>>>,
) {
    let _ = std::fs::create_dir_all(&profile_dir);

    let mut visibility = if operating_mode.is_visible() {
        WindowVisibility::Visible
    } else {
        WindowVisibility::Hidden
    };
    let report_browser_failure = |error: String| {
        update_session_state(&session_id, BrowserSessionState::Error(error.clone()), &sessions_map, &event_tx);
        let mut records = futures::executor::block_on(records_map.write());
        if let Some(rec) = records.get_mut(&provider) {
            rec.browser_state = BrowserLifecycleState::Failed;
            rec.bridge_state = JsBridgeState::Failed;
            rec.availability = ExecutionAvailability::Unavailable;
            rec.browser_pid = None;
            rec.cdp_port = None;
            rec.window_count = 0;
            rec.taskbar_entry = false;
            rec.last_error = Some(error);
            let _ = event_tx.send(BrowserEvent::SessionSynced(rec.to_session_info()));
        }
    };
    let launch = |url: &str, mode| {
        spawn_edge_for_profile(&profile_dir, url, mode).inspect_err(|error| {
            report_browser_failure(error.clone());
        })
    };
    let mut child_proc = if initial_spawn_browser {
        let Ok(child) = launch(&initial_url, operating_mode) else { return };
        Some(child)
    } else {
        None
    };

    let mut cdp_client: Option<CdpClient> = CdpClient::connect_for_profile(&profile_dir, provider)
        .ok()
        .map(|(port, _url, client)| {
            let pid_opt = child_proc.as_ref().map(|c| c.id());
            let (win_count, tb_entry) = pid_opt
                .map(count_visible_windows_for_pid)
                .unwrap_or((if operating_mode.is_visible() { 1 } else { 0 }, operating_mode.is_visible()));
            sync_host_runtime_record(
                provider,
                operating_mode,
                pid_opt,
                win_count,
                tb_entry,
                BrowserLifecycleState::Running,
                JsBridgeState::Ready,
                if initially_authenticated { ExecutionAvailability::Ready } else { ExecutionAvailability::Unavailable },
                Some(port),
                false,
                &records_map,
                &event_tx,
            );
            client
        });

    let mut current_url = initial_url;
    let mut simulated_response_step = 0;
    let mut has_verified = initially_authenticated;
    let mut explicit_login_attempt = !initially_authenticated && !attempt_id.starts_with("att-attach-");
    let mut attempt_started_micros = SessionVerifier::current_chromium_micros().saturating_sub(2_000_000);
    let mut attempt_had_preexisting_cookies =
        SessionVerifier::verify_session_detailed(&profile_dir, provider).state == ProviderAuthState::Authenticated;
    let mut last_verify_check = std::time::Instant::now() - std::time::Duration::from_millis(600);
    let mut last_cdp_probe = std::time::Instant::now() - std::time::Duration::from_millis(400);
    let mut fast_cdp_probe_until = std::time::Instant::now() + std::time::Duration::from_secs(5);
    let mut last_typed_prompt = String::new();
    let mut last_spawn = std::time::Instant::now();
    let mut conv_tabs: HashMap<String, crate::webview::tab_session::TabCdpConn> = HashMap::new();
    let mut conv_sim_state: HashMap<String, (String, u32, u8, String, Vec<String>)> = HashMap::new();

    loop {
        // Attach CDP automatically as soon as DevToolsActivePort comes online
        let probe_interval = if std::time::Instant::now() <= fast_cdp_probe_until {
            std::time::Duration::from_millis(120)
        } else {
            std::time::Duration::from_millis(400)
        };
        if cdp_client.is_none() && last_cdp_probe.elapsed() >= probe_interval {
            last_cdp_probe = std::time::Instant::now();
            if let Ok((port, url, client)) = CdpClient::connect_for_profile(&profile_dir, provider) {
                current_url = url.clone();
                cdp_client = Some(client);
                let pid_opt = child_proc
                    .as_ref()
                    .map(|c| c.id())
                    .or_else(|| if can_manage_browser_process { inspect_profile_edge_process(&profile_dir).map(|p| p.pid) } else { None });
                let (win_count, tb_entry) = if operating_mode.is_headless() {
                    pid_opt.map(count_visible_windows_for_pid).unwrap_or((0, false))
                } else {
                    let (wc, tb) = pid_opt.map(count_visible_windows_for_pid).unwrap_or((1, true));
                    (wc.max(1), tb || true)
                };
                sync_host_runtime_record(
                    provider,
                    operating_mode,
                    pid_opt,
                    win_count,
                    tb_entry,
                    BrowserLifecycleState::Running,
                    JsBridgeState::Ready,
                    if has_verified { ExecutionAvailability::Ready } else { ExecutionAvailability::Unavailable },
                    Some(port),
                    false,
                    &records_map,
                    &event_tx,
                );
            } else if has_verified
                && can_manage_browser_process
                && child_proc.is_none()
                && cdp::is_cdp_alive(&profile_dir).is_none()
                && last_spawn.elapsed() >= std::time::Duration::from_secs(3)
            {
                // Self-heal authenticated session ALWAYS in genuine Headless Agent Mode (--headless=new)
                let _ = cdp::wait_for_profile_lock_release(&profile_dir, 600);
                operating_mode = BrowserOperatingMode::Headless;
                visibility = WindowVisibility::Hidden;
                persist_background_visibility(provider, &base_profiles_dir, &vis_prefs_map);
                last_spawn = std::time::Instant::now();
                fast_cdp_probe_until = std::time::Instant::now() + std::time::Duration::from_secs(5);
                let Ok(child) = launch(&current_url, BrowserOperatingMode::Headless) else { return };
                child_proc = Some(child);
                let pid_opt = child_proc.as_ref().map(|c| c.id());
                sync_host_runtime_record(
                    provider,
                    BrowserOperatingMode::Headless,
                    pid_opt,
                    0,
                    false,
                    BrowserLifecycleState::Initializing,
                    JsBridgeState::Initializing,
                    ExecutionAvailability::Reconnecting,
                    None,
                    true,
                    &records_map,
                    &event_tx,
                );
            }
        }

        // Periodic strict live verification while login is pending.
        // Never mark authenticated until BOTH genuine session tokens AND verified non-login DOM succeed.
        if !has_verified && last_verify_check.elapsed() >= std::time::Duration::from_millis(600) {
            last_verify_check = std::time::Instant::now();
            let report = if can_manage_browser_process {
                verify_live_cdp_report(&mut cdp_client, provider)
            } else {
                verify_via_cdp_or_disk_report(&mut cdp_client, &profile_dir, provider, false)
            };
            if report.outcome == VerificationOutcome::VerifiedUsable {
                has_verified = true;
                log_auth_lifecycle(
                    "login_verified_live",
                    provider.as_str(),
                    provider.as_str(),
                    Some(&attempt_id),
                    ProviderAuthState::Authenticating,
                    ProviderAuthState::Authenticated,
                    report.outcome.as_str(),
                    &report.reason,
                );
                update_session_state(&session_id, BrowserSessionState::Connected, &sessions_map, &event_tx);
                sync_record_fields(
                    provider,
                    Some(ProviderAuthState::Authenticated),
                    Some(BrowserLifecycleState::Running),
                    Some(if cdp_client.is_some() { JsBridgeState::Ready } else { JsBridgeState::NotInitialized }),
                    Some(ExecutionAvailability::Ready),
                    None,
                    &records_map,
                    &event_tx,
                );
                let _ = event_tx.send(BrowserEvent::AuthStateSynced {
                    provider: provider.as_str().to_string(),
                    auth_state: ProviderAuthState::Authenticated,
                    reason: None,
                });
                let _ = event_tx.send(BrowserEvent::AuthVerified {
                    session_id: session_id.clone(),
                    provider: provider.as_str().to_string(),
                    attempt_id: attempt_id.clone(),
                });
            }
        }

        // Detect if spawned Edge window / process exited (e.g. user clicked OS [X] close button)
        // Treat window close for authenticated/valid profiles strictly as HIDE -> background headless recovery,
        // never as logout or session destruction.
        if let Some(child) = &mut child_proc {
            if let Ok(Some(status)) = child.try_wait() {
                child_proc = None;
                cdp_client = None; // Old CDP socket closed with exiting window process
                conv_tabs.clear(); // Drop stale dead WebSockets so tabs reattach cleanly on headless host
                // Edge's launcher can return exit code 0 even when the actual browser
                // failed before exposing CDP. A headless host has no user-close gesture.
                let unexpected_exit = browser_exit_requires_manual_retry(status.success(),
                    operating_mode.is_headless(), cdp::is_cdp_alive(&profile_dir).is_some());
                if unexpected_exit {
                    let error = format!("Edge exited unexpectedly ({status}). Automatic restart stopped; saved login is preserved. Open the provider to retry.");
                    report_browser_failure(error);
                    break;
                }
                let lock_released = cdp::wait_for_profile_lock_release(&profile_dir, 1200);
                let still_has_cdp = if lock_released {
                    false
                } else {
                    cdp::is_cdp_alive(&profile_dir).is_some()
                };

                let prior_record_auth = futures::executor::block_on(records_map.read())
                    .get(&provider)
                    .map(|r| r.auth_state == ProviderAuthState::Authenticated && r.verified_at_ms.is_some())
                    .unwrap_or(false);

                let confirmed_auth = if has_verified || prior_record_auth {
                    ProviderAuthState::Authenticated
                } else if still_has_cdp {
                    let mut live_cdp = CdpClient::connect_for_profile(&profile_dir, provider)
                        .ok()
                        .map(|(_, _, c)| c);
                    verify_live_cdp_report(&mut live_cdp, provider).auth_state
                } else {
                    // Retry brief SQLite lock settle while exiting Edge flushes Cookies DB
                    let mut detailed = SessionVerifier::verify_session_detailed(&profile_dir, provider);
                    for _ in 0..6 {
                        if !detailed.db_locked {
                            break;
                        }
                        std::thread::sleep(std::time::Duration::from_millis(100));
                        detailed = SessionVerifier::verify_session_detailed(&profile_dir, provider);
                    }
                    let minted_during_attempt = detailed
                        .newest_auth_creation_micros
                        .map(|c| c >= attempt_started_micros)
                        .unwrap_or(false);
                    if detailed.state == ProviderAuthState::Authenticated
                        && (!explicit_login_attempt || attempt_had_preexisting_cookies || minted_during_attempt)
                    {
                        ProviderAuthState::Authenticated
                    } else {
                        ProviderAuthState::LoginCancelled
                    }
                };

                if confirmed_auth == ProviderAuthState::Authenticated {
                    let was_unverified = !has_verified;
                    has_verified = true;
                    explicit_login_attempt = false;
                    // Closing OS browser window [X] (or recovering headless death) ALWAYS returns to true Headless Agent Mode
                    operating_mode = BrowserOperatingMode::Headless;
                    visibility = WindowVisibility::Hidden;
                    persist_background_visibility(provider, &base_profiles_dir, &vis_prefs_map);
                    update_session_state(&session_id, BrowserSessionState::Connected, &sessions_map, &event_tx);

                    let stray_headed = still_has_cdp
                        && can_manage_browser_process
                        && inspect_profile_edge_process(&profile_dir)
                            .map(|p| !p.is_headless || p.window_count > 0)
                            .unwrap_or(false);
                    if stray_headed {
                        stop_browser_process_and_wait(&profile_dir, &mut child_proc);
                    }

                    if (stray_headed || !still_has_cdp) && can_manage_browser_process {
                        let _ = cdp::wait_for_profile_lock_release(&profile_dir, 1200);
                        last_spawn = std::time::Instant::now();
                        fast_cdp_probe_until = std::time::Instant::now() + std::time::Duration::from_secs(5);
                        let Ok(child) = launch(&current_url, BrowserOperatingMode::Headless) else { return };
                        child_proc = Some(child);
                    }

                    {
                        let pid_opt = child_proc.as_ref().map(|c| c.id());
                        let mut recs = futures::executor::block_on(records_map.write());
                        if let Some(r) = recs.get_mut(&provider) {
                            r.auth_state = ProviderAuthState::Authenticated;
                            r.verified_at_ms = Some(crate::persistence::now_ms());
                            r.operating_mode = BrowserOperatingMode::Headless;
                            r.visibility = WindowVisibility::Hidden;
                            r.browser_pid = pid_opt;
                            r.window_count = 0;
                            r.taskbar_entry = false;
                            r.cdp_port = if !stray_headed && still_has_cdp {
                                cdp::is_cdp_alive(&profile_dir)
                            } else {
                                None
                            };
                            r.browser_state = if !stray_headed && still_has_cdp {
                                BrowserLifecycleState::Running
                            } else {
                                BrowserLifecycleState::Initializing
                            };
                            r.bridge_state = if !stray_headed && still_has_cdp {
                                JsBridgeState::Ready
                            } else {
                                JsBridgeState::Initializing
                            };
                            r.availability = if !stray_headed && still_has_cdp {
                                ExecutionAvailability::Ready
                            } else {
                                ExecutionAvailability::Reconnecting
                            };
                            r.last_error = None;
                            let _ = event_tx.send(BrowserEvent::SessionSynced(r.to_session_info()));
                        }
                    }

                    log_auth_lifecycle(
                        "window_closed_or_recovered_headless",
                        provider.as_str(),
                        provider.as_str(),
                        Some(&attempt_id),
                        ProviderAuthState::Authenticated,
                        ProviderAuthState::Authenticated,
                        "headless_mode_active",
                        &format!(
                            "mode=headless headless=true browser_pid={} window_count=0 taskbar_entry=false",
                            child_proc.as_ref().map(|c| c.id().to_string()).unwrap_or_else(|| "none".into())
                        ),
                    );

                    if was_unverified {
                        log_auth_lifecycle(
                            "webview_closed_with_new_session",
                            provider.as_str(),
                            provider.as_str(),
                            Some(&attempt_id),
                            ProviderAuthState::Authenticating,
                            ProviderAuthState::Authenticated,
                            "verified_and_usable",
                            "New valid provider session tokens persisted before window closed",
                        );
                        let _ = event_tx.send(BrowserEvent::AuthVerified {
                            session_id: session_id.clone(),
                            provider: provider.as_str().to_string(),
                            attempt_id: attempt_id.clone(),
                        });
                    }
                } else if !still_has_cdp {
                    // Window closed BEFORE authentication succeeded -> strictly cancel login attempt!
                    // Do NOT unlock Add to Room, do NOT persist visibility=Hidden, do NOT respawn headless browser.
                    log_auth_lifecycle(
                        "webview_closed_unauthenticated",
                        provider.as_str(),
                        provider.as_str(),
                        Some(&attempt_id),
                        ProviderAuthState::Authenticating,
                        ProviderAuthState::LoginCancelled,
                        "login_cancelled",
                        "Browser window closed before completing authentication",
                    );
                    update_session_state(&session_id, BrowserSessionState::Disconnected, &sessions_map, &event_tx);
                    sync_record_fields(
                        provider,
                        Some(ProviderAuthState::LoginCancelled),
                        Some(BrowserLifecycleState::Stopped),
                        Some(JsBridgeState::NotInitialized),
                        Some(ExecutionAvailability::Unavailable),
                        None,
                        &records_map,
                        &event_tx,
                    );
                    let _ = event_tx.send(BrowserEvent::AuthStateSynced {
                        provider: provider.as_str().to_string(),
                        auth_state: ProviderAuthState::LoginCancelled,
                        reason: Some("Login window closed without verified authentication.".into()),
                    });
                    let _ = event_tx.send(BrowserEvent::AuthCancelled {
                        session_id: session_id.clone(),
                        provider: provider.as_str().to_string(),
                        attempt_id: attempt_id.clone(),
                    });
                    break;
                }
            }
        }

        match cmd_rx.try_recv() {
            Ok(cmd) => match cmd {
                SessionCmd::Navigate(new_url) => {
                    current_url = new_url.clone();
                    if let Some(client) = &mut cdp_client {
                        let _ = client.navigate(&new_url);
                    } else if can_manage_browser_process && child_proc.is_none() {
                        let Ok(child) = launch(&current_url, operating_mode) else { return };
                        child_proc = Some(child);
                    }
                    let _ = event_tx.send(BrowserEvent::PageLoaded {
                        session_id: session_id.clone(),
                        url: new_url,
                        title: provider.display_name().to_string(),
                    });
                }
                SessionCmd::RestoreBridge(resp_tx) => {
                    cdp_client = None;
                    let res = CdpClient::connect_for_profile(&profile_dir, provider).map(|(port, url, client)| {
                        current_url = url;
                        cdp_client = Some(client);
                        let pid_opt = child_proc.as_ref().map(|c| c.id());
                        let (wc, tb) = if operating_mode.is_headless() {
                            (0, false)
                        } else {
                            pid_opt.map(count_visible_windows_for_pid).unwrap_or((1, true))
                        };
                        sync_host_runtime_record(
                            provider,
                            operating_mode,
                            pid_opt,
                            wc,
                            tb,
                            BrowserLifecycleState::Running,
                            JsBridgeState::Ready,
                            ExecutionAvailability::Ready,
                            Some(port),
                            false,
                            &records_map,
                            &event_tx,
                        );
                        port
                    });
                    let _ = resp_tx.send(if res.is_ok() || !can_manage_browser_process {
                        Ok(cdp::read_devtools_port(&profile_dir).unwrap_or(0))
                    } else {
                        res
                    });
                }
                SessionCmd::SimulateBridgeDisconnectForTest => {
                    cdp_client = None;
                    sync_record_fields(
                        provider,
                        None,
                        None,
                        Some(JsBridgeState::Disconnected),
                        Some(ExecutionAvailability::Reconnecting),
                        None,
                        &records_map,
                        &event_tx,
                    );
                }
                SessionCmd::ExecuteAction(action, resp_tx) => {
                    let result = execute_browser_action(
                        action,
                        provider,
                        &profile_dir,
                        &session_id,
                        &attempt_id,
                        can_manage_browser_process,
                        &mut current_url,
                        &mut simulated_response_step,
                        &mut last_typed_prompt,
                        &mut has_verified,
                        &mut cdp_client,
                        &sessions_map,
                        &records_map,
                        &event_tx,
                    );
                    let _ = resp_tx.send(result.clone());
                    let _ = event_tx.send(BrowserEvent::ActionCompleted {
                        session_id: session_id.clone(),
                        result,
                    });
                }
                SessionCmd::ExecuteConversationAction {
                    conversation_key,
                    preferred_target_id,
                    thread_url_hint,
                    action,
                    resp_tx,
                } => {
                    let result = execute_conversation_browser_action(
                        action,
                        provider,
                        &profile_dir,
                        &session_id,
                        &attempt_id,
                        can_manage_browser_process,
                        &conversation_key,
                        preferred_target_id.as_deref(),
                        thread_url_hint.as_deref(),
                        &mut conv_tabs,
                        &mut conv_sim_state,
                        &mut has_verified,
                        &sessions_map,
                        &records_map,
                        &event_tx,
                    );
                    let _ = resp_tx.send(result.clone());
                    let _ = event_tx.send(BrowserEvent::ActionCompleted {
                        session_id: session_id.clone(),
                        result,
                    });
                }
                SessionCmd::UpdateAttemptId(new_id) => {
                    attempt_id = new_id;
                    attempt_started_micros = SessionVerifier::current_chromium_micros().saturating_sub(2_000_000);
                    attempt_had_preexisting_cookies =
                        SessionVerifier::verify_session_detailed(&profile_dir, provider).state == ProviderAuthState::Authenticated;
                    has_verified = false;
                    explicit_login_attempt = true;
                }
                SessionCmd::SetVisibility(vis) | SessionCmd::SetTransientVisibility(vis) => {
                    let target_mode = if vis {
                        BrowserOperatingMode::Inspect
                    } else {
                        BrowserOperatingMode::Headless
                    };
                    if let Err(e) = apply_host_mode_transition(
                        provider,
                        target_mode,
                        &profile_dir,
                        can_manage_browser_process,
                        &mut operating_mode,
                        &mut visibility,
                        &mut current_url,
                        &mut cdp_client,
                        &mut conv_tabs,
                        &mut child_proc,
                        &mut last_spawn,
                        &mut fast_cdp_probe_until,
                        &records_map,
                        &event_tx,
                    ) {
                        eprintln!("[BrowserMode] Transition error for {}: {}", provider.as_str(), e);
                    }
                }
                SessionCmd::SwitchMode { mode, resp_tx } => {
                    let res = apply_host_mode_transition(
                        provider,
                        mode,
                        &profile_dir,
                        can_manage_browser_process,
                        &mut operating_mode,
                        &mut visibility,
                        &mut current_url,
                        &mut cdp_client,
                        &mut conv_tabs,
                        &mut child_proc,
                        &mut last_spawn,
                        &mut fast_cdp_probe_until,
                        &records_map,
                        &event_tx,
                    );
                    if let Some(tx) = resp_tx {
                        let _ = tx.send(res);
                    }
                }
                SessionCmd::SimulateWindowCloseForTest => {
                    operating_mode = BrowserOperatingMode::Headless;
                    visibility = WindowVisibility::Hidden;
                    if has_verified {
                        persist_background_visibility(provider, &base_profiles_dir, &vis_prefs_map);
                        update_session_state(&session_id, BrowserSessionState::Connected, &sessions_map, &event_tx);
                        let mut recs = futures::executor::block_on(records_map.write());
                        if let Some(r) = recs.get_mut(&provider) {
                            r.auth_state = ProviderAuthState::Authenticated;
                            r.operating_mode = BrowserOperatingMode::Headless;
                            r.visibility = WindowVisibility::Hidden;
                            r.window_count = 0;
                            r.taskbar_entry = false;
                            r.browser_state = BrowserLifecycleState::Running;
                            r.bridge_state = JsBridgeState::Ready;
                            r.availability = ExecutionAvailability::Ready;
                            let _ = event_tx.send(BrowserEvent::SessionSynced(r.to_session_info()));
                        }
                    }
                }
                SessionCmd::TerminateRuntime => {
                    conv_tabs.clear();
                    cdp_client = None;
                    if can_manage_browser_process {
                        stop_browser_process_and_wait(&profile_dir, &mut child_proc);
                    } else if let Some(mut child) = child_proc.take() {
                        let _ = child.kill();
                    }
                    sync_host_runtime_record(
                        provider,
                        BrowserOperatingMode::Headless,
                        None,
                        0,
                        false,
                        BrowserLifecycleState::Stopped,
                        JsBridgeState::NotInitialized,
                        ExecutionAvailability::Unavailable,
                        None,
                        true,
                        &records_map,
                        &event_tx,
                    );
                    update_session_state(&session_id, BrowserSessionState::Disconnected, &sessions_map, &event_tx);
                    break;
                }
                SessionCmd::TerminateRuntimeAndWait(done_tx) => {
                    conv_tabs.clear();
                    cdp_client = None;
                    if can_manage_browser_process {
                        stop_browser_process_and_wait(&profile_dir, &mut child_proc);
                    } else if let Some(mut child) = child_proc.take() {
                        let _ = child.kill();
                    }
                    sync_host_runtime_record(
                        provider,
                        BrowserOperatingMode::Headless,
                        None,
                        0,
                        false,
                        BrowserLifecycleState::Stopped,
                        JsBridgeState::NotInitialized,
                        ExecutionAvailability::Unavailable,
                        None,
                        true,
                        &records_map,
                        &event_tx,
                    );
                    update_session_state(&session_id, BrowserSessionState::Disconnected, &sessions_map, &event_tx);
                    let _ = done_tx.send(());
                    break;
                }
                SessionCmd::Close => {
                    conv_tabs.clear();
                    cdp_client = None;
                    if can_manage_browser_process {
                        stop_browser_process_and_wait(&profile_dir, &mut child_proc);
                    } else if let Some(mut child) = child_proc.take() {
                        let _ = child.kill();
                    }
                    let next_auth = if !has_verified {
                        log_auth_lifecycle(
                            "session_closed_unauthenticated",
                            provider.as_str(),
                            provider.as_str(),
                            Some(&attempt_id),
                            ProviderAuthState::Authenticating,
                            ProviderAuthState::LoginCancelled,
                            "login_cancelled",
                            "Session closed before verified authentication",
                        );
                        let _ = event_tx.send(BrowserEvent::AuthStateSynced {
                            provider: provider.as_str().to_string(),
                            auth_state: ProviderAuthState::LoginCancelled,
                            reason: Some("Login window closed without verified authentication.".into()),
                        });
                        let _ = event_tx.send(BrowserEvent::AuthCancelled {
                            session_id: session_id.clone(),
                            provider: provider.as_str().to_string(),
                            attempt_id: attempt_id.clone(),
                        });
                        Some(ProviderAuthState::LoginCancelled)
                    } else {
                        None
                    };
                    update_session_state(&session_id, BrowserSessionState::Disconnected, &sessions_map, &event_tx);
                    sync_record_fields(
                        provider,
                        next_auth,
                        Some(BrowserLifecycleState::Stopped),
                        Some(JsBridgeState::NotInitialized),
                        Some(ExecutionAvailability::Unavailable),
                        None,
                        &records_map,
                        &event_tx,
                    );
                    break;
                }
            },
            Err(mpsc::error::TryRecvError::Empty) => {
                std::thread::sleep(std::time::Duration::from_millis(50));
            }
            Err(mpsc::error::TryRecvError::Disconnected) => {
                conv_tabs.clear();
                cdp_client = None;
                if can_manage_browser_process {
                    stop_browser_process_and_wait(&profile_dir, &mut child_proc);
                } else if let Some(mut child) = child_proc.take() {
                    let _ = child.kill();
                }
                update_session_state(&session_id, BrowserSessionState::Disconnected, &sessions_map, &event_tx);
                break;
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn apply_host_mode_transition(
    provider: ProviderType,
    target_mode: BrowserOperatingMode,
    profile_dir: &Path,
    can_manage_browser_process: bool,
    operating_mode: &mut BrowserOperatingMode,
    visibility: &mut WindowVisibility,
    current_url: &mut String,
    cdp_client: &mut Option<CdpClient>,
    conv_tabs: &mut HashMap<String, crate::webview::tab_session::TabCdpConn>,
    child_proc: &mut Option<std::process::Child>,
    last_spawn: &mut std::time::Instant,
    fast_cdp_probe_until: &mut std::time::Instant,
    records_map: &Arc<RwLock<HashMap<ProviderType, ProviderSessionRecord>>>,
    event_tx: &broadcast::Sender<BrowserEvent>,
) -> Result<(), String> {
    let target_vis = if target_mode.is_visible() {
        WindowVisibility::Visible
    } else {
        WindowVisibility::Hidden
    };

    // Already running in same visual visibility class (e.g. Auth <-> Inspect or Headless -> Headless)
    if operating_mode.is_headless() == target_mode.is_headless() {
        *operating_mode = target_mode;
        *visibility = target_vis;
        if target_mode.is_visible() && can_manage_browser_process {
            let pid = child_proc.as_ref().map(|c| c.id()).unwrap_or(0);
            let _ = focus_visible_process_window(pid, Some(provider.display_name()));
        }
        let pid_opt = child_proc.as_ref().map(|c| c.id());
        let (wc, tb) = if target_mode.is_headless() {
            (0, false)
        } else {
            pid_opt.map(count_visible_windows_for_pid).unwrap_or((1, true))
        };
        let cdp_port = cdp::is_cdp_alive(profile_dir);
        sync_host_runtime_record(
            provider,
            target_mode,
            pid_opt,
            wc,
            tb,
            if cdp_port.is_some() || !can_manage_browser_process {
                BrowserLifecycleState::Running
            } else {
                BrowserLifecycleState::Initializing
            },
            if cdp_port.is_some() || !can_manage_browser_process {
                JsBridgeState::Ready
            } else {
                JsBridgeState::Initializing
            },
            if cdp_port.is_some() || !can_manage_browser_process {
                ExecutionAvailability::Ready
            } else {
                ExecutionAvailability::Reconnecting
            },
            cdp_port,
            false,
            records_map,
            event_tx,
        );
        return Ok(());
    }

    *operating_mode = target_mode;
    *visibility = target_vis;

    if !can_manage_browser_process {
        let wc = if target_mode.is_visible() { 1 } else { 0 };
        sync_host_runtime_record(
            provider,
            target_mode,
            None,
            wc,
            target_mode.is_visible(),
            BrowserLifecycleState::Running,
            JsBridgeState::Ready,
            ExecutionAvailability::Ready,
            None,
            false,
            records_map,
            event_tx,
        );
        return Ok(());
    }

    // Switching Headless <-> Headed ALWAYS shuts down the old process cleanly, waits for profile lock release,
    // and launches the requested Edge mode (NEVER using ShowWindow(SW_HIDE) as a substitute for headless).
    if let Some(client) = cdp_client.as_mut() {
        if let Ok(loc) = client.eval_json("JSON.stringify({url: window.location.href})") {
            if let Some(live_url) = loc.get("url").and_then(|v| v.as_str()) {
                if provider.is_allowed_url(live_url) {
                    *current_url = live_url.to_string();
                }
            }
        }
    }
    conv_tabs.clear();
    *cdp_client = None;
    stop_browser_process_and_wait(profile_dir, child_proc);

    *last_spawn = std::time::Instant::now();
    *fast_cdp_probe_until = std::time::Instant::now() + std::time::Duration::from_secs(5);
    *child_proc = Some(spawn_edge_for_profile(profile_dir, current_url, target_mode)?);

    let pid_opt = child_proc.as_ref().map(|c| c.id());
    if pid_opt.is_none() {
        return Err(format!("Failed to launch msedge.exe in {} mode", target_mode.as_str()));
    }
    let wc = if target_mode.is_visible() { 1 } else { 0 };
    sync_host_runtime_record(
        provider,
        target_mode,
        pid_opt,
        wc,
        target_mode.is_visible(),
        BrowserLifecycleState::Initializing,
        JsBridgeState::Initializing,
        ExecutionAvailability::Reconnecting,
        None,
        true,
        records_map,
        event_tx,
    );
    Ok(())
}

fn verify_live_cdp_report(
    cdp_client: &mut Option<CdpClient>,
    provider: ProviderType,
) -> VerificationReport {
    if let Some(client) = cdp_client.as_mut() {
        let cookie_auth = match client.check_auth_cookies(provider) {
            Ok(st) => st,
            Err(err) => {
                return VerificationReport {
                    outcome: VerificationOutcome::VerificationInconclusive,
                    auth_state: ProviderAuthState::VerificationPending,
                    method: "cdp_cookie_error",
                    session_validity_info: "cdp_cookie_query_failed".into(),
                    reason: format!("Live cookie inspection failed: {}", err),
                    db_locked: false,
                };
            }
        };
        let dom_res = client.eval_json(&DomScripts::check_login_state(provider));
        return SessionVerifier::evaluate_live_verification(provider, cookie_auth, dom_res);
    }
    VerificationReport {
        outcome: VerificationOutcome::VerificationInconclusive,
        auth_state: ProviderAuthState::VerificationPending,
        method: "cdp_not_attached",
        session_validity_info: "cdp_disconnected".into(),
        reason: "Browser DevTools bridge not yet attached.".into(),
        db_locked: false,
    }
}

fn verify_via_cdp_or_disk_report(
    cdp_client: &mut Option<CdpClient>,
    profile_dir: &Path,
    provider: ProviderType,
    allow_prior_locked_verified: bool,
) -> VerificationReport {
    if cdp_client.is_some() {
        return verify_live_cdp_report(cdp_client, provider);
    }

    let res = SessionVerifier::verify_session_detailed(profile_dir, provider);
    if res.db_locked {
        if let Ok((_p, _u, cl)) = CdpClient::connect_for_profile(profile_dir, provider) {
            *cdp_client = Some(cl);
            return verify_live_cdp_report(cdp_client, provider);
        }
        return VerificationReport {
            outcome: if allow_prior_locked_verified {
                VerificationOutcome::VerifiedUsable
            } else {
                VerificationOutcome::VerificationInconclusive
            },
            auth_state: if allow_prior_locked_verified {
                ProviderAuthState::Authenticated
            } else {
                ProviderAuthState::VerificationPending
            },
            method: "disk_cookie_locked",
            session_validity_info: "db_locked_without_cdp".into(),
            reason: "Cookie database locked without live CDP verification.".into(),
            db_locked: true,
        };
    }

    let outcome = match res.state {
        ProviderAuthState::Authenticated => VerificationOutcome::VerifiedUsable,
        ProviderAuthState::SessionExpired => VerificationOutcome::SessionExpired,
        _ => VerificationOutcome::DefinitelyUnauthenticated,
    };
    VerificationReport {
        outcome,
        auth_state: outcome.to_auth_state(),
        method: "disk_cookie_db",
        session_validity_info: format!("disk_state={}", res.state.as_str()),
        reason: format!("Disk profile cookie check returned {}", res.state.as_str()),
        db_locked: false,
    }
}

#[allow(clippy::too_many_arguments)]
fn run_cdp_action_once(
    action: &BrowserAction,
    provider: ProviderType,
    session_id: &str,
    attempt_id: &str,
    current_url: &mut String,
    last_typed_prompt: &mut String,
    has_verified: &mut bool,
    client: &mut CdpClient,
    sessions_map: &Arc<RwLock<HashMap<String, BrowserSession>>>,
    records_map: &Arc<RwLock<HashMap<ProviderType, ProviderSessionRecord>>>,
    event_tx: &broadcast::Sender<BrowserEvent>,
) -> Result<serde_json::Value, String> {
    if let BrowserAction::Navigate { url } = action {
        if !provider.is_allowed_url(url) { return Err("Navigation destination is not allowed".into()); }
    } else {
        let location = client.eval_json("JSON.stringify({url: window.location.href})")?;
        if !location.get("url").and_then(|v| v.as_str()).is_some_and(|url| provider.is_allowed_url(url)) {
            return Err("Browser left the trusted provider; action blocked".into());
        }
    }
    match action {
        BrowserAction::Navigate { url } => {
            *current_url = url.clone();
            client.navigate(url).map(|_| serde_json::json!({ "url": url, "bridge": "cdp" }))
        }
        BrowserAction::InspectContent => client.eval_json(DomScripts::inspect_page()),
        BrowserAction::LocateInteractive => client.eval_json(DomScripts::locate_interactive()),
        BrowserAction::Click { selector } => client.eval_json(&DomScripts::click(selector)),
        BrowserAction::TypeText { selector: _, text } => {
            *last_typed_prompt = text.clone();
            let escaped = serde_json::to_string(text).unwrap_or_else(|_| "\"\"".into());
            client.eval_json(&DomScripts::type_text(&escaped, provider))
        }
        BrowserAction::Submit { selector: _ } => {
            update_session_state(session_id, BrowserSessionState::Working, sessions_map, event_tx);
            sync_record_fields(
                provider,
                None,
                None,
                None,
                Some(ExecutionAvailability::Busy),
                None,
                records_map,
                event_tx,
            );
            client.eval_json(&DomScripts::submit_prompt(provider))
        }
        BrowserAction::Scroll { direction: _, amount } => client.eval_json(&DomScripts::scroll(*amount)),
        BrowserAction::DetectLoading => client.eval_json(&DomScripts::detect_loading(provider)),
        BrowserAction::ReadResponse => {
            let res = client.eval_json(&DomScripts::read_newest_response(provider));
            if let Ok(ref v) = res {
                let is_gen = v.get("is_generating").and_then(|b| b.as_bool()).unwrap_or(false);
                let text = v.get("text").and_then(|s| s.as_str()).unwrap_or("").to_string();
                if !text.is_empty() && text != *last_typed_prompt {
                    let _ = event_tx.send(BrowserEvent::ResponseDelta {
                        session_id: session_id.to_string(),
                        text,
                        is_final: !is_gen,
                    });
                }
                if !is_gen {
                    update_session_state(session_id, BrowserSessionState::Connected, sessions_map, event_tx);
                    sync_record_fields(
                        provider,
                        None,
                        None,
                        None,
                        Some(ExecutionAvailability::Ready),
                        None,
                        records_map,
                        event_tx,
                    );
                }
            }
            res
        }
        BrowserAction::CheckLoginState => {
            let cookie_auth = client.check_auth_cookies(provider).unwrap_or(ProviderAuthState::LoginRequired);
            let dom_res = client.eval_json(&DomScripts::check_login_state(provider));
            let report = SessionVerifier::evaluate_live_verification(provider, cookie_auth, dom_res.clone());
            let is_auth = report.outcome == VerificationOutcome::VerifiedUsable;
            if is_auth && !*has_verified {
                *has_verified = true;
                update_session_state(session_id, BrowserSessionState::Connected, sessions_map, event_tx);
                sync_record_fields(
                    provider,
                    Some(ProviderAuthState::Authenticated),
                    Some(BrowserLifecycleState::Running),
                    Some(JsBridgeState::Ready),
                    Some(ExecutionAvailability::Ready),
                    None,
                    records_map,
                    event_tx,
                );
                let _ = event_tx.send(BrowserEvent::AuthVerified {
                    session_id: session_id.to_string(),
                    provider: provider.as_str().to_string(),
                    attempt_id: attempt_id.to_string(),
                });
            }
            if let Ok(mut v) = dom_res {
                if let Some(obj) = v.as_object_mut() {
                    obj.insert("is_authenticated".into(), serde_json::json!(is_auth));
                    obj.insert("cookie_auth".into(), serde_json::json!(cookie_auth.as_str()));
                    obj.insert("verification_outcome".into(), serde_json::json!(report.outcome.as_str()));
                    obj.insert("auth_state".into(), serde_json::json!(report.auth_state.as_str()));
                    obj.insert("bridge".into(), serde_json::json!("cdp"));
                }
                Ok(v)
            } else {
                Ok(serde_json::json!({
                    "is_login_required": report.auth_state == ProviderAuthState::LoginRequired,
                    "is_authenticated": false,
                    "verification_outcome": report.outcome.as_str(),
                    "auth_state": report.auth_state.as_str(),
                    "bridge": "cdp"
                }))
            }
        }
        BrowserAction::UploadFiles { .. }
        | BrowserAction::VerifyUploadedAttachments { .. } => Err(
            "File upload requires conversation-scoped execution (ExecuteConversationAction).".into(),
        ),
        BrowserAction::InspectUploadCapabilities => {
            client.eval_json(crate::webview::dom_ext::DomExtScripts::inspect_upload_capabilities())
        }
        BrowserAction::StartNewConversation => {
            client.eval_json(&crate::webview::dom_ext::DomExtScripts::start_new_chat(provider))
        }
        BrowserAction::GetCurrentThreadUrl => {
            client.eval_json(crate::webview::dom_ext::DomExtScripts::get_current_url())
        }
        BrowserAction::CheckContextLimitWarning => {
            client.eval_json(crate::webview::dom_ext::DomExtScripts::detect_context_limit_warning())
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn execute_browser_action(
    action: BrowserAction,
    provider: ProviderType,
    profile_dir: &Path,
    session_id: &str,
    attempt_id: &str,
    spawn_browser: bool,
    current_url: &mut String,
    simulated_response_step: &mut u8,
    last_typed_prompt: &mut String,
    has_verified: &mut bool,
    cdp_client: &mut Option<CdpClient>,
    sessions_map: &Arc<RwLock<HashMap<String, BrowserSession>>>,
    records_map: &Arc<RwLock<HashMap<ProviderType, ProviderSessionRecord>>>,
    event_tx: &broadcast::Sender<BrowserEvent>,
) -> BrowserActionResult {
    // Reconnect CDP automatically on demand if profile exposes DevToolsActivePort
    if cdp_client.is_none() {
        if let Ok((port, url, client)) = CdpClient::connect_for_profile(profile_dir, provider) {
            *current_url = url;
            *cdp_client = Some(client);
            sync_record_fields(
                provider,
                None,
                Some(BrowserLifecycleState::Running),
                Some(JsBridgeState::Ready),
                None,
                Some(port),
                records_map,
                event_tx,
            );
        }
    }

    if cdp_client.is_some() {
        let mut eval_res = {
            let client = cdp_client.as_mut().expect("checked");
            run_cdp_action_once(
                &action,
                provider,
                session_id,
                attempt_id,
                current_url,
                last_typed_prompt,
                has_verified,
                client,
                sessions_map,
                records_map,
                event_tx,
            )
        };

        // Transparent 1-time CDP reconnect & retry when a hidden/restarted target drops WebSocket
        if eval_res.is_err() {
            *cdp_client = None;
            if let Ok((port, url, mut fresh_client)) = CdpClient::connect_for_profile(profile_dir, provider) {
                *current_url = url;
                sync_record_fields(
                    provider,
                    None,
                    Some(BrowserLifecycleState::Running),
                    Some(JsBridgeState::Ready),
                    None,
                    Some(port),
                    records_map,
                    event_tx,
                );
                eval_res = run_cdp_action_once(
                    &action,
                    provider,
                    session_id,
                    attempt_id,
                    current_url,
                    last_typed_prompt,
                    has_verified,
                    &mut fresh_client,
                    sessions_map,
                    records_map,
                    event_tx,
                );
                *cdp_client = Some(fresh_client);
            }
        }

        let action_name = action_type_name(&action).to_string();
        match eval_res {
            Ok(data) => {
                let js_ok = data.get("success").and_then(|b| b.as_bool()).unwrap_or(true);
                let js_err = data.get("error").and_then(|e| e.as_str()).map(|s| s.to_string());
                return BrowserActionResult {
                    success: js_ok,
                    action_type: action_name,
                    data: Some(data),
                    error: js_err,
                };
            }
            Err(cdp_err) => {
                *cdp_client = None;
                sync_record_fields(
                    provider,
                    None,
                    None,
                    Some(JsBridgeState::Disconnected),
                    Some(ExecutionAvailability::Reconnecting),
                    None,
                    records_map,
                    event_tx,
                );
                return BrowserActionResult {
                    success: false,
                    action_type: action_name,
                    data: None,
                    error: Some(cdp_err),
                };
            }
        }
    }

    if spawn_browser {
        let action_name = action_type_name(&action).to_string();
        return match action {
            BrowserAction::CheckLoginState => {
                let auth_res = SessionVerifier::verify_session(profile_dir, provider);
                let is_auth = auth_res == ProviderAuthState::Authenticated;
                BrowserActionResult {
                    success: true,
                    action_type: action_name,
                    data: Some(serde_json::json!({
                        "is_login_required": !is_auth,
                        "is_authenticated": is_auth,
                        "auth_state": auth_res.as_str(),
                        "title": provider.display_name(),
                        "bridge": "disk_only"
                    })),
                    error: None,
                }
            }
            _ => BrowserActionResult {
                success: false,
                action_type: action_name,
                data: None,
                error: Some("JavaScript bridge (CDP) is not connected to browser instance".into()),
            },
        };
    }

    // Fallback exclusively for headless non-browser unit tests (spawn_browser == false)
    match action {
        BrowserAction::Navigate { url } => {
            *current_url = url.clone();
            BrowserActionResult {
                success: true,
                action_type: "navigate".into(),
                data: Some(serde_json::json!({ "url": url, "bridge": "local" })),
                error: None,
            }
        }
        BrowserAction::InspectContent => BrowserActionResult {
            success: true,
            action_type: "inspect_content".into(),
            data: Some(serde_json::json!({
                "title": provider.display_name(),
                "url": current_url,
                "input_ready": true,
                "headings": [format!("Welcome to {}", provider.display_name())]
            })),
            error: None,
        },
        BrowserAction::LocateInteractive => BrowserActionResult {
            success: true,
            action_type: "locate_interactive".into(),
            data: Some(serde_json::json!({
                "inputs": [{ "tag": "textarea", "placeholder": "Message...", "id": "prompt-input" }],
                "buttons": [{ "tag": "button", "text": "Send prompt", "id": "btn-send" }]
            })),
            error: None,
        },
        BrowserAction::Click { selector } => BrowserActionResult {
            success: true,
            action_type: "click".into(),
            data: Some(serde_json::json!({ "clicked": selector })),
            error: None,
        },
        BrowserAction::TypeText { selector, text } => {
            *last_typed_prompt = text.clone();
            BrowserActionResult {
                success: true,
                action_type: "type_text".into(),
                data: Some(serde_json::json!({ "typed_length": text.len(), "selector": selector })),
                error: None,
            }
        }
        BrowserAction::Submit { selector } => {
            update_session_state(session_id, BrowserSessionState::Working, sessions_map, event_tx);
            *simulated_response_step = 1;
            BrowserActionResult {
                success: true,
                action_type: "submit".into(),
                data: Some(serde_json::json!({ "submitted": selector })),
                error: None,
            }
        }
        BrowserAction::Scroll { direction, amount } => BrowserActionResult {
            success: true,
            action_type: "scroll".into(),
            data: Some(serde_json::json!({ "direction": direction, "amount": amount })),
            error: None,
        },
        BrowserAction::DetectLoading => {
            let is_loading = *simulated_response_step > 0 && *simulated_response_step < 3;
            BrowserActionResult {
                success: true,
                action_type: "detect_loading".into(),
                data: Some(serde_json::json!({ "is_generating": is_loading })),
                error: None,
            }
        }
        BrowserAction::ReadResponse => {
            let (resp_text, is_final) = match *simulated_response_step {
                1 => {
                    *simulated_response_step = 2;
                    (format!("{}: Processing query from authenticated web workspace session...", provider.display_name()), false)
                }
                2 => {
                    *simulated_response_step = 3;
                    update_session_state(session_id, BrowserSessionState::Connected, sessions_map, event_tx);
                    (format!("{}: Response synthesized from {} session.", provider.display_name(), current_url), true)
                }
                _ => ("Ready for next interaction.".into(), true),
            };
            let _ = event_tx.send(BrowserEvent::ResponseDelta {
                session_id: session_id.to_string(),
                text: resp_text.clone(),
                is_final,
            });
            BrowserActionResult {
                success: true,
                action_type: "read_response".into(),
                data: Some(serde_json::json!({ "text": resp_text, "is_final": is_final })),
                error: None,
            }
        }
        BrowserAction::CheckLoginState => {
            let auth_res = SessionVerifier::verify_session(profile_dir, provider);
            let is_auth = auth_res == ProviderAuthState::Authenticated;
            if is_auth && !*has_verified {
                *has_verified = true;
                update_session_state(session_id, BrowserSessionState::Connected, sessions_map, event_tx);
                let _ = event_tx.send(BrowserEvent::AuthVerified {
                    session_id: session_id.to_string(),
                    provider: provider.as_str().to_string(),
                    attempt_id: attempt_id.to_string(),
                });
            }
            BrowserActionResult {
                success: true,
                action_type: "check_login_state".into(),
                data: Some(serde_json::json!({
                    "is_login_required": !is_auth,
                    "is_authenticated": is_auth,
                    "auth_state": auth_res.as_str(),
                    "title": provider.display_name()
                })),
                error: None,
            }
        }
        BrowserAction::UploadFiles { files } => {
            for (path_s, _) in &files {
                if !Path::new(path_s).is_file() {
                    return BrowserActionResult {
                        success: false,
                        action_type: "upload_files".into(),
                        data: None,
                        error: Some(format!("Upload source missing: {}", path_s)),
                    };
                }
            }
            let names: Vec<String> = files.iter().map(|(_, n)| n.clone()).collect();
            BrowserActionResult {
                success: true,
                action_type: "upload_files".into(),
                data: Some(serde_json::json!({ "verified": true, "matched_filenames": names, "bridge": "local" })),
                error: None,
            }
        }
        BrowserAction::VerifyUploadedAttachments { filenames } => BrowserActionResult {
            success: true,
            action_type: "verify_uploaded_attachments".into(),
            data: Some(serde_json::json!({ "verified": true, "matched_filenames": filenames })),
            error: None,
        },
        BrowserAction::InspectUploadCapabilities => BrowserActionResult {
            success: true,
            action_type: "inspect_upload_capabilities".into(),
            data: Some(serde_json::json!({ "accept_tokens": ["image/*", ".pdf", ".txt"], "has_upload_button": true })),
            error: None,
        },
        BrowserAction::StartNewConversation => BrowserActionResult {
            success: true,
            action_type: "start_new_conversation".into(),
            data: Some(serde_json::json!({ "url": provider.default_url(), "clicked": true })),
            error: None,
        },
        BrowserAction::GetCurrentThreadUrl => BrowserActionResult {
            success: true,
            action_type: "get_current_thread_url".into(),
            data: Some(serde_json::json!({ "url": current_url.clone(), "title": provider.display_name() })),
            error: None,
        },
        BrowserAction::CheckContextLimitWarning => BrowserActionResult {
            success: true,
            action_type: "check_context_limit_warning".into(),
            data: Some(serde_json::json!({ "limit_hit": false })),
            error: None,
        },
    }
}

#[allow(clippy::too_many_arguments)]
fn execute_conversation_browser_action(
    action: BrowserAction,
    provider: ProviderType,
    profile_dir: &Path,
    session_id: &str,
    attempt_id: &str,
    spawn_browser: bool,
    conversation_key: &str,
    preferred_target_id: Option<&str>,
    thread_url_hint: Option<&str>,
    conv_tabs: &mut HashMap<String, crate::webview::tab_session::TabCdpConn>,
    conv_sim_state: &mut HashMap<String, (String, u32, u8, String, Vec<String>)>,
    has_verified: &mut bool,
    sessions_map: &Arc<RwLock<HashMap<String, BrowserSession>>>,
    records_map: &Arc<RwLock<HashMap<ProviderType, ProviderSessionRecord>>>,
    event_tx: &broadcast::Sender<BrowserEvent>,
) -> BrowserActionResult {
    let action_name = action_type_name(&action).to_string();

    if cdp::is_cdp_alive(profile_dir).is_some() {
        // Ensure THIS conversation has its own isolated tab (target_id) inside shared authenticated Edge profile
        let ensure_tab = |tabs: &mut HashMap<String, crate::webview::tab_session::TabCdpConn>| -> Result<(), String> {
            if !tabs.contains_key(conversation_key) {
                let claimed: Vec<String> = tabs
                    .iter()
                    .filter(|(k, _)| k.as_str() != conversation_key)
                    .map(|(_, c)| c.target_id().to_string())
                    .collect();
                let target_url = thread_url_hint
                    .filter(|s| !s.trim().is_empty())
                    .unwrap_or_else(|| provider.default_url());
                let (port, _tid, _url, conn) =
                    crate::webview::tab_session::TabCdpConn::connect_or_open_tab(
                        profile_dir,
                        provider,
                        preferred_target_id,
                        target_url,
                        &claimed,
                    )?;
                sync_record_fields(
                    provider,
                    None,
                    Some(BrowserLifecycleState::Running),
                    Some(JsBridgeState::Ready),
                    None,
                    Some(port),
                    records_map,
                    event_tx,
                );
                tabs.insert(conversation_key.to_string(), conn);
            }
            Ok(())
        };

        if let Err(err) = ensure_tab(conv_tabs) {
            return BrowserActionResult {
                success: false,
                action_type: action_name,
                data: None,
                error: Some(err),
            };
        }

        let mut run_on_tab = |tab: &mut crate::webview::tab_session::TabCdpConn, act: &BrowserAction| -> Result<serde_json::Value, String> {
            let tid = tab.target_id().to_string();
            let mut val = match act {
                BrowserAction::Navigate { url } => {
                    tab.navigate(url)?;
                    serde_json::json!({ "url": url, "bridge": "cdp_tab" })
                }
                BrowserAction::InspectContent => tab.eval_json(DomScripts::inspect_page())?,
                BrowserAction::LocateInteractive => tab.eval_json(DomScripts::locate_interactive())?,
                BrowserAction::Click { selector } => tab.eval_json(&DomScripts::click(selector))?,
                BrowserAction::TypeText { selector: _, text } => {
                    let _ = tab.eval_json(&crate::webview::dom_ext::DomExtScripts::clear_composer_attachments(true));
                    let escaped = serde_json::to_string(text).unwrap_or_else(|_| "\"\"".into());
                    tab.eval_json(&DomScripts::type_text(&escaped, provider))?
                }
                BrowserAction::Submit { selector: _ } => {
                    update_session_state(session_id, BrowserSessionState::Working, sessions_map, event_tx);
                    tab.eval_json(&DomScripts::submit_prompt(provider))?
                }
                BrowserAction::Scroll { direction: _, amount } => tab.eval_json(&DomScripts::scroll(*amount))?,
                BrowserAction::DetectLoading => tab.eval_json(&DomScripts::detect_loading(provider))?,
                BrowserAction::ReadResponse => {
                    let v = tab.eval_json(&DomScripts::read_newest_response(provider))?;
                    let is_gen = v.get("is_generating").and_then(|b| b.as_bool()).unwrap_or(false);
                    if !is_gen {
                        update_session_state(session_id, BrowserSessionState::Connected, sessions_map, event_tx);
                    }
                    v
                }
                BrowserAction::CheckLoginState => {
                    let cookie_auth = tab
                        .check_auth_cookies(provider)
                        .unwrap_or(ProviderAuthState::LoginRequired);
                    let dom_res = tab.eval_json(&DomScripts::check_login_state(provider));
                    let report = SessionVerifier::evaluate_live_verification(provider, cookie_auth, dom_res.clone());
                    let is_auth = report.outcome == VerificationOutcome::VerifiedUsable;
                    if is_auth && !*has_verified {
                        *has_verified = true;
                        sync_record_fields(
                            provider,
                            Some(ProviderAuthState::Authenticated),
                            Some(BrowserLifecycleState::Running),
                            Some(JsBridgeState::Ready),
                            Some(ExecutionAvailability::Ready),
                            None,
                            records_map,
                            event_tx,
                        );
                        let _ = event_tx.send(BrowserEvent::AuthVerified {
                            session_id: session_id.to_string(),
                            provider: provider.as_str().to_string(),
                            attempt_id: attempt_id.to_string(),
                        });
                    }
                    match dom_res {
                        Ok(mut v) => {
                            if let Some(obj) = v.as_object_mut() {
                                obj.insert("is_authenticated".into(), serde_json::json!(is_auth));
                                obj.insert("verification_outcome".into(), serde_json::json!(report.outcome.as_str()));
                                obj.insert("auth_state".into(), serde_json::json!(report.auth_state.as_str()));
                            }
                            v
                        }
                        Err(e) => serde_json::json!({
                            "is_login_required": report.auth_state == ProviderAuthState::LoginRequired,
                            "is_authenticated": false,
                            "verification_outcome": report.outcome.as_str(),
                            "error": e
                        }),
                    }
                }
                BrowserAction::UploadFiles { files } => tab.upload_files_real(provider, files)?,
                BrowserAction::VerifyUploadedAttachments { filenames } => tab.eval_json(
                    &crate::webview::dom_ext::DomExtScripts::verify_uploaded_attachments(filenames, 0),
                )?,
                BrowserAction::InspectUploadCapabilities => tab.eval_json(
                    crate::webview::dom_ext::DomExtScripts::inspect_upload_capabilities(),
                )?,
                BrowserAction::StartNewConversation => {
                    let v = tab.eval_json(&crate::webview::dom_ext::DomExtScripts::start_new_chat(provider))?;
                    std::thread::sleep(std::time::Duration::from_millis(650));
                    v
                }
                BrowserAction::GetCurrentThreadUrl => tab.eval_json(
                    crate::webview::dom_ext::DomExtScripts::get_current_url(),
                )?,
                BrowserAction::CheckContextLimitWarning => tab.eval_json(
                    crate::webview::dom_ext::DomExtScripts::detect_context_limit_warning(),
                )?,
            };
            if let Some(obj) = val.as_object_mut() {
                obj.insert("cdp_target_id".into(), serde_json::json!(tid));
            }
            Ok(val)
        };

        let mut res = {
            let tab = conv_tabs.get_mut(conversation_key).expect("inserted");
            run_on_tab(tab, &action)
        };
        if res.is_err() && !matches!(action, BrowserAction::Submit { .. }) {
            conv_tabs.remove(conversation_key);
            if ensure_tab(conv_tabs).is_ok() {
                if let Some(tab) = conv_tabs.get_mut(conversation_key) {
                    res = run_on_tab(tab, &action);
                }
            }
        }

        return match res {
            Ok(data) => {
                let ok = data.get("success").and_then(|b| b.as_bool()).unwrap_or(true);
                let err = data.get("error").and_then(|e| e.as_str()).map(|s| s.to_string());
                BrowserActionResult {
                    success: ok,
                    action_type: action_name,
                    data: Some(data),
                    error: err,
                }
            }
            Err(e) => {
                conv_tabs.remove(conversation_key);
                BrowserActionResult {
                    success: false,
                    action_type: action_name,
                    data: None,
                    error: Some(e),
                }
            }
        };
    }

    if spawn_browser {
        return BrowserActionResult {
            success: false,
            action_type: action_name,
            data: None,
            error: Some("Browser DevTools port is not active yet for conversation tab routing.".into()),
        };
    }

    // Isolated per-conversation simulation mode (spawn_browser == false tests)
    let slug: String = conversation_key
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '-' { c } else { '_' })
        .collect();
    let entry = conv_sim_state.entry(conversation_key.to_string()).or_insert_with(|| {
        let init_url = thread_url_hint
            .filter(|s| !s.trim().is_empty())
            .map(|s| s.to_string())
            .unwrap_or_else(|| format!("{}/c/{}", provider.default_url().trim_end_matches('/'), slug));
        (init_url, 1, 0, String::new(), Vec::new())
    });

    let sim_tid = format!("sim-tab-{}", slug);
    match action {
        BrowserAction::Navigate { url } => {
            entry.0 = url.clone();
            BrowserActionResult {
                success: true,
                action_type: action_name,
                data: Some(serde_json::json!({ "url": url, "cdp_target_id": sim_tid })),
                error: None,
            }
        }
        BrowserAction::UploadFiles { files } => {
            for (path_s, _) in &files {
                let meta = std::fs::metadata(path_s);
                if !Path::new(path_s).is_file() || meta.map(|m| m.len()).unwrap_or(0) == 0 {
                    return BrowserActionResult {
                        success: false,
                        action_type: action_name,
                        data: None,
                        error: Some(format!("Simulated upload failed: missing or empty file {}", path_s)),
                    };
                }
            }
            let names: Vec<String> = files.iter().map(|(_, n)| n.clone()).collect();
            entry.4 = names.clone();
            BrowserActionResult {
                success: true,
                action_type: action_name,
                data: Some(serde_json::json!({ "verified": true, "matched_filenames": names, "method": "SIM.setFileInputFiles", "cdp_target_id": sim_tid })),
                error: None,
            }
        }
        BrowserAction::VerifyUploadedAttachments { filenames } => {
            let ok = filenames.iter().all(|f| entry.4.iter().any(|x| x == f));
            BrowserActionResult {
                success: ok,
                action_type: action_name,
                data: Some(serde_json::json!({ "verified": ok, "matched_filenames": entry.4, "cdp_target_id": sim_tid })),
                error: if ok { None } else { Some("Simulated attachment verification mismatch".into()) },
            }
        }
        BrowserAction::TypeText { selector: _, text } => {
            entry.3 = text.clone();
            BrowserActionResult {
                success: true,
                action_type: action_name,
                data: Some(serde_json::json!({ "typed_length": text.len(), "cdp_target_id": sim_tid })),
                error: None,
            }
        }
        BrowserAction::Submit { selector: _ } => {
            entry.2 = 1;
            BrowserActionResult {
                success: true,
                action_type: action_name,
                data: Some(serde_json::json!({ "submitted": true, "cdp_target_id": sim_tid })),
                error: None,
            }
        }
        BrowserAction::ReadResponse => {
            let (resp_text, is_gen, count) = match entry.2 {
                1 => {
                    entry.2 = 2;
                    let att_note = if entry.4.is_empty() {
                        String::new()
                    } else {
                        format!(" [Received uploads: {}]", entry.4.join(", "))
                    };
                    (
                        format!("{} (Thread {} epoch #{}){}: Processing '{}'", provider.display_name(), entry.0, entry.1, att_note, entry.3.chars().take(60).collect::<String>()),
                        true,
                        1u64,
                    )
                }
                2 => {
                    entry.2 = 0;
                    let att_note = if entry.4.is_empty() {
                        String::new()
                    } else {
                        format!(" Verified files: {}.", entry.4.join(", "))
                    };
                    (
                        format!("{} response in isolated thread {} (epoch #{}).{}", provider.display_name(), entry.0, entry.1, att_note),
                        false,
                        1u64,
                    )
                }
                _ => (String::new(), false, 0u64),
            };
            if !is_gen {
                entry.4.clear();
            }
            BrowserActionResult {
                success: true,
                action_type: action_name,
                data: Some(serde_json::json!({
                    "found": !resp_text.is_empty(),
                    "count": count,
                    "text": resp_text,
                    "is_generating": is_gen,
                    "is_final": !is_gen,
                    "cdp_target_id": sim_tid,
                })),
                error: None,
            }
        }
        BrowserAction::StartNewConversation => {
            entry.1 += 1;
            entry.0 = format!("{}/c/{}-ep{}", provider.default_url().trim_end_matches('/'), slug, entry.1);
            entry.2 = 0;
            entry.3.clear();
            entry.4.clear();
            BrowserActionResult {
                success: true,
                action_type: action_name,
                data: Some(serde_json::json!({ "url": entry.0, "epoch": entry.1, "cdp_target_id": sim_tid })),
                error: None,
            }
        }
        BrowserAction::GetCurrentThreadUrl => BrowserActionResult {
            success: true,
            action_type: action_name,
            data: Some(serde_json::json!({ "url": entry.0, "epoch": entry.1, "cdp_target_id": sim_tid })),
            error: None,
        },
        BrowserAction::CheckContextLimitWarning => BrowserActionResult {
            success: true,
            action_type: action_name,
            data: Some(serde_json::json!({ "limit_hit": false, "cdp_target_id": sim_tid })),
            error: None,
        },
        BrowserAction::InspectUploadCapabilities => BrowserActionResult {
            success: true,
            action_type: action_name,
            data: Some(serde_json::json!({ "accept_tokens": ["image/*", ".pdf", ".txt"], "cdp_target_id": sim_tid })),
            error: None,
        },
        BrowserAction::CheckLoginState => BrowserActionResult {
            success: true,
            action_type: action_name,
            data: Some(serde_json::json!({ "is_authenticated": true, "is_login_required": false, "cdp_target_id": sim_tid })),
            error: None,
        },
        _ => BrowserActionResult {
            success: true,
            action_type: action_name,
            data: Some(serde_json::json!({ "cdp_target_id": sim_tid })),
            error: None,
        },
    }
}

fn action_type_name(action: &BrowserAction) -> &'static str {
    match action {
        BrowserAction::Navigate { .. } => "navigate",
        BrowserAction::InspectContent => "inspect_content",
        BrowserAction::LocateInteractive => "locate_interactive",
        BrowserAction::Click { .. } => "click",
        BrowserAction::TypeText { .. } => "type_text",
        BrowserAction::Submit { .. } => "submit",
        BrowserAction::Scroll { .. } => "scroll",
        BrowserAction::DetectLoading => "detect_loading",
        BrowserAction::ReadResponse => "read_response",
        BrowserAction::CheckLoginState => "check_login_state",
        BrowserAction::UploadFiles { .. } => "upload_files",
        BrowserAction::VerifyUploadedAttachments { .. } => "verify_uploaded_attachments",
        BrowserAction::InspectUploadCapabilities => "inspect_upload_capabilities",
        BrowserAction::StartNewConversation => "start_new_conversation",
        BrowserAction::GetCurrentThreadUrl => "get_current_thread_url",
        BrowserAction::CheckContextLimitWarning => "check_context_limit_warning",
    }
}

fn update_session_state(
    session_id: &str,
    new_state: BrowserSessionState,
    sessions_map: &Arc<RwLock<HashMap<String, BrowserSession>>>,
    event_tx: &broadcast::Sender<BrowserEvent>,
) {
    futures::executor::block_on(async {
        let mut lock = sessions_map.write().await;
        if let Some(s) = lock.get_mut(session_id) {
            s.state = new_state.clone();
            s.last_active = crate::time::current_timestamp();
        }
    });
    let _ = event_tx.send(BrowserEvent::StateChanged {
        session_id: session_id.to_string(),
        state: new_state,
    });
}

#[allow(clippy::too_many_arguments)]
fn sync_record_fields(
    provider: ProviderType,
    auth: Option<ProviderAuthState>,
    browser: Option<BrowserLifecycleState>,
    bridge: Option<JsBridgeState>,
    avail: Option<ExecutionAvailability>,
    cdp_port: Option<u16>,
    records_map: &Arc<RwLock<HashMap<ProviderType, ProviderSessionRecord>>>,
    event_tx: &broadcast::Sender<BrowserEvent>,
) {
    let synced_info: Option<BrowserSessionInfo> = futures::executor::block_on(async {
        let mut lock = records_map.write().await;
        if let Some(rec) = lock.get_mut(&provider) {
            if let Some(a) = auth {
                rec.auth_state = a;
                if a == ProviderAuthState::Authenticated {
                    rec.verified_at_ms = Some(crate::persistence::now_ms());
                } else if a != ProviderAuthState::VerificationPending {
                    rec.verified_at_ms = None;
                }
            }
            if let Some(b) = browser {
                rec.browser_state = b;
            }
            if let Some(br) = bridge {
                rec.bridge_state = br;
            }
            if let Some(av) = avail {
                rec.availability = av;
            }
            if let Some(p) = cdp_port {
                rec.cdp_port = Some(p);
            }
            Some(rec.to_session_info())
        } else {
            None
        }
    });

    if let Some(info) = synced_info {
        let _ = event_tx.send(BrowserEvent::SessionSynced(info));
    }
}

#[derive(Debug, Clone)]
pub struct ProfileEdgeProcessInfo {
    pub pid: u32,
    pub is_headless: bool,
    pub window_count: usize,
    pub taskbar_entry: bool,
}

#[cfg(target_os = "windows")]
pub fn count_visible_windows_for_pid(pid: u32) -> (usize, bool) {
    if pid == 0 {
        return (0, false);
    }
    unsafe {
        use windows::Win32::Foundation::{BOOL, HWND, LPARAM};
        use windows::Win32::UI::WindowsAndMessaging::{
            EnumWindows, GetClassNameW, GetWindow, GetWindowLongW, GetWindowThreadProcessId,
            IsWindowVisible, GWL_EXSTYLE, GW_OWNER, WS_EX_APPWINDOW, WS_EX_NOACTIVATE,
            WS_EX_TOOLWINDOW,
        };

        struct CountData {
            pid: u32,
            visible_count: std::sync::atomic::AtomicUsize,
            taskbar_entry: std::sync::atomic::AtomicBool,
        }

        unsafe extern "system" fn enum_cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
            let data = unsafe { &*(lparam.0 as *const CountData) };
            let mut proc_id = 0u32;
            GetWindowThreadProcessId(hwnd, Some(&mut proc_id));
            if proc_id == data.pid && IsWindowVisible(hwnd).as_bool() {
                let mut cls = [0u16; 128];
                let cl = GetClassNameW(hwnd, &mut cls);
                let class_name = if cl > 0 {
                    String::from_utf16_lossy(&cls[..cl as usize])
                } else {
                    String::new()
                };
                // Ignore Windows IME / UAC input-indicator / tooltip overlay windows created on GUI threads.
                let is_os_overlay = matches!(
                    class_name.as_str(),
                    "UAC_InputIndicatorOverlayWnd"
                        | "UAC Input Indicator"
                        | "MSCTFIME UI"
                        | "IME"
                        | "tooltips_class32"
                        | "SysShadow"
                );
                let ex = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
                let owner = GetWindow(hwnd, GW_OWNER).0 as usize;
                let is_noactivate = (ex & WS_EX_NOACTIVATE.0) != 0;
                let is_tool = (ex & WS_EX_TOOLWINDOW.0) != 0;
                let is_app = (ex & WS_EX_APPWINDOW.0) != 0;
                if !is_os_overlay && (!is_noactivate || is_app) {
                    data.visible_count.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    if !is_tool && (owner == 0 || is_app) {
                        data.taskbar_entry.store(true, std::sync::atomic::Ordering::Relaxed);
                    }
                }
            }
            BOOL(1)
        }

        let data = CountData {
            pid,
            visible_count: std::sync::atomic::AtomicUsize::new(0),
            taskbar_entry: std::sync::atomic::AtomicBool::new(false),
        };
        let _ = EnumWindows(Some(enum_cb), LPARAM(&data as *const _ as isize));
        (
            data.visible_count.load(std::sync::atomic::Ordering::Relaxed),
            data.taskbar_entry.load(std::sync::atomic::Ordering::Relaxed),
        )
    }
}

#[cfg(not(target_os = "windows"))]
pub fn count_visible_windows_for_pid(_pid: u32) -> (usize, bool) {
    (0, false)
}

#[cfg(target_os = "windows")]
pub fn inspect_profile_edge_process(profile_dir: &Path) -> Option<ProfileEdgeProcessInfo> {
    let dir_str = profile_dir.to_string_lossy().to_string();
    let script = format!(
        "$d='{}'; Get-CimInstance Win32_Process -Filter \"Name='msedge.exe'\" | Where-Object {{ $_.CommandLine -and $_.CommandLine.IndexOf($d, [StringComparison]::OrdinalIgnoreCase) -ge 0 -and $_.CommandLine -notmatch '--type=' }} | Select-Object -First 1 | ForEach-Object {{ Write-Output (\"\" + $_.ProcessId + \"|\" + ($_.CommandLine -match '--headless=new')) }}",
        dir_str.replace('\'', "''")
    );
    let out = std::process::Command::new("powershell")
        .args(["-NoProfile", "-Command", &script])
        .output()
        .ok()?;
    let text = String::from_utf8_lossy(&out.stdout);
    let line = text.lines().map(str::trim).find(|l| !l.is_empty())?;
    let (pid_s, hl_s) = line.split_once('|')?;
    let pid = pid_s.trim().parse::<u32>().ok()?;
    let is_headless = hl_s.trim().eq_ignore_ascii_case("true");
    let (window_count, taskbar_entry) = count_visible_windows_for_pid(pid);
    Some(ProfileEdgeProcessInfo {
        pid,
        is_headless,
        window_count,
        taskbar_entry,
    })
}

#[cfg(not(target_os = "windows"))]
pub fn inspect_profile_edge_process(_profile_dir: &Path) -> Option<ProfileEdgeProcessInfo> {
    None
}

#[cfg(target_os = "windows")]
pub fn terminate_profile_edge_processes(profile_dir: &Path) {
    let dir_str = profile_dir.to_string_lossy().to_string();
    let script = format!(
        "$d='{}'; Get-CimInstance Win32_Process -Filter \"Name='msedge.exe'\" | Where-Object {{ $_.CommandLine -and $_.CommandLine.IndexOf($d, [StringComparison]::OrdinalIgnoreCase) -ge 0 }} | ForEach-Object {{ Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue }}",
        dir_str.replace('\'', "''")
    );
    let _ = std::process::Command::new("powershell")
        .args(["-NoProfile", "-Command", &script])
        .output();
}

#[cfg(not(target_os = "windows"))]
pub fn terminate_profile_edge_processes(_profile_dir: &Path) {}

/// Brings an explicitly visible Auth/Inspect browser window to foreground. Never calls ShowWindow(SW_HIDE).
#[cfg(target_os = "windows")]
pub fn focus_visible_process_window(pid: u32, title_hint: Option<&str>) -> bool {
    unsafe {
        use windows::Win32::Foundation::{BOOL, HWND, LPARAM, RECT};
        use windows::Win32::UI::WindowsAndMessaging::{
            EnumWindows, GetClassNameW, GetWindowRect, GetWindowTextW, GetWindowThreadProcessId,
            SetForegroundWindow, SetWindowPos, ShowWindow, HWND_TOP, SWP_NOMOVE, SWP_NOSIZE,
            SW_SHOW,
        };

        struct EnumData {
            target_pid: u32,
            title_hint: String,
            matched: std::sync::atomic::AtomicBool,
        }

        unsafe extern "system" fn enum_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
            let data = unsafe { &*(lparam.0 as *const EnumData) };
            let mut process_id = 0u32;
            GetWindowThreadProcessId(hwnd, Some(&mut process_id));

            let mut class_buf = [0u16; 128];
            let class_len = GetClassNameW(hwnd, &mut class_buf);
            let class_name = String::from_utf16_lossy(&class_buf[..class_len as usize]);
            if !class_name.starts_with("Chrome_WidgetWin") {
                return BOOL(1);
            }

            let mut title_buf = [0u16; 256];
            let title_len = GetWindowTextW(hwnd, &mut title_buf);
            if title_len == 0 {
                return BOOL(1);
            }
            let title = String::from_utf16_lossy(&title_buf[..title_len as usize]);

            let pid_matches = data.target_pid != 0 && process_id == data.target_pid;
            let hint_short = data.title_hint.split(" (").next().unwrap_or(&data.title_hint);
            let is_personal_browser = title.contains("Microsoft Edge")
                || title.contains("Microsoft\u{200b} Edge")
                || title.starts_with("DevTools");
            let title_matches = !hint_short.is_empty()
                && !is_personal_browser
                && title.to_lowercase().contains(&hint_short.to_lowercase());

            if pid_matches || title_matches {
                data.matched.store(true, std::sync::atomic::Ordering::Relaxed);
                let mut rect = RECT::default();
                let is_offscreen = GetWindowRect(hwnd, &mut rect).is_ok() && rect.left < -10000;
                if is_offscreen {
                    let _ = SetWindowPos(hwnd, HWND_TOP, 120, 80, 1180, 820, SWP_NOSIZE);
                } else {
                    let _ = SetWindowPos(hwnd, HWND_TOP, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE);
                }
                let _ = ShowWindow(hwnd, SW_SHOW);
                let _ = SetForegroundWindow(hwnd);
            }
            BOOL(1)
        }

        let data = EnumData {
            target_pid: pid,
            title_hint: title_hint.unwrap_or("").to_string(),
            matched: std::sync::atomic::AtomicBool::new(false),
        };
        let _ = EnumWindows(Some(enum_proc), LPARAM(&data as *const _ as isize));
        data.matched.load(std::sync::atomic::Ordering::Relaxed)
    }
}

#[cfg(not(target_os = "windows"))]
pub fn focus_visible_process_window(_pid: u32, _title_hint: Option<&str>) -> bool {
    false
}

fn browser_exit_requires_manual_retry(success: bool, headless: bool, live_cdp: bool) -> bool {
    !success || (headless && !live_cdp)
}

#[cfg(test)]
mod crash_recovery_tests {
    use super::*;

    #[test]
    fn clean_launcher_exit_without_headless_host_is_a_failure() {
        assert!(browser_exit_requires_manual_retry(true, true, false));
        assert!(browser_exit_requires_manual_retry(false, false, false));
        assert!(!browser_exit_requires_manual_retry(true, true, true));
        assert!(!browser_exit_requires_manual_retry(true, false, false));
    }

    #[tokio::test]
    async fn failed_browser_blocks_automatic_relaunch_and_preserves_authentication() {
        let dir = std::env::temp_dir().join(format!("common-crash-guard-{}-{}", std::process::id(), crate::persistence::now_ms()));
        let manager = WebViewManager::with_config(dir.clone(), false);
        let record = ProviderSessionRecord {
            provider: ProviderType::Grok, participant_id: None,
            profile_id: "profile-grok".into(), session_id: "failed-session".into(),
            webview_instance_id: "failed-instance".into(),
            auth_state: ProviderAuthState::Authenticated,
            browser_state: BrowserLifecycleState::Failed,
            bridge_state: JsBridgeState::Failed,
            availability: ExecutionAvailability::Unavailable,
            visibility: WindowVisibility::Hidden, operating_mode: BrowserOperatingMode::Headless,
            browser_pid: None, browser_executable: Some("msedge.exe".into()),
            window_count: 0, taskbar_entry: false, cdp_port: None,
            current_url: "https://grok.com/".into(),
            last_error: Some("Edge exited unexpectedly (0x80000003)".into()),
            verified_at_ms: Some(123),
        };
        manager.records.write().await.insert(ProviderType::Grok, record);
        for _ in 0..3 {
            assert!(manager.restore_bridge_unlocked(ProviderType::Grok).await.unwrap_err().contains("0x80000003"));
            assert!(manager.spawn_or_attach_session_unlocked(ProviderType::Grok, None, None, BrowserOperatingMode::Headless, false).await.unwrap_err().contains("0x80000003"));
        }
        assert!(manager.action_senders.read().await.is_empty());
        let saved = manager.get_provider_record(ProviderType::Grok).await.unwrap();
        assert_eq!(saved.auth_state, ProviderAuthState::Authenticated);
        assert_eq!(saved.verified_at_ms, Some(123));
        assert_eq!(saved.browser_state, BrowserLifecycleState::Failed);
        let _ = std::fs::remove_dir_all(dir);
    }
}
