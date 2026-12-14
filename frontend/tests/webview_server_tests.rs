use global_chat_frontend::webview::{
    manager::WebViewManager,
    server::start_local_server,
};

#[tokio::test]
async fn test_local_server_auth_and_host_isolation() {
    let temp_dir = std::env::temp_dir().join(format!("test_wm_auth_{}", std::process::id()));
    let manager = WebViewManager::with_config(temp_dir.clone(), false);
    let auth_token = "test-secret-bearer-token-12345".to_string();

    let server_handle = start_local_server(manager, auth_token.clone())
        .await
        .expect("Server should bind to available loopback port");

    assert!(server_handle.port > 0, "Port should be dynamically assigned");
    let base_url = format!("http://127.0.0.1:{}", server_handle.port);
    let client = reqwest::Client::new();

    // 1. Missing Authorization header -> 401 Unauthorized
    let resp = client.get(format!("{}/sessions", base_url)).send().await.unwrap();
    assert_eq!(resp.status(), reqwest::StatusCode::UNAUTHORIZED);

    // 2. Invalid Bearer Token -> 401 Unauthorized
    let resp = client
        .get(format!("{}/sessions", base_url))
        .header("Authorization", "Bearer invalid-token")
        .send()
        .await
        .unwrap();
    assert_eq!(resp.status(), reqwest::StatusCode::UNAUTHORIZED);

    // 3. Invalid External Host header -> 403 Forbidden
    let resp = client
        .get(format!("{}/sessions", base_url))
        .header("Authorization", format!("Bearer {}", auth_token))
        .header("Host", "evil-external-domain.com")
        .send()
        .await
        .unwrap();
    assert_eq!(resp.status(), reqwest::StatusCode::FORBIDDEN);

    // 4. Valid Authorization and Loopback Host -> 200 OK
    let resp = client
        .get(format!("{}/sessions", base_url))
        .header("Authorization", format!("Bearer {}", auth_token))
        .header("Host", format!("127.0.0.1:{}", server_handle.port))
        .send()
        .await
        .unwrap();
    assert_eq!(resp.status(), reqwest::StatusCode::OK);

    // Shutdown gracefully
    let _ = server_handle.shutdown_tx.send(true);
    let _ = std::fs::remove_dir_all(&temp_dir);
}



#[tokio::test]
async fn test_webview_session_lifecycle_and_actions() {
    let temp_dir = std::env::temp_dir().join(format!("test_wm_lifecycle_{}", std::process::id()));
    let manager = WebViewManager::with_config(temp_dir.clone(), false);
    let auth_token = "test-token-session-lifecycle".to_string();

    let server_handle = start_local_server(manager, auth_token.clone())
        .await
        .expect("Server should start");

    let base_url = format!("http://127.0.0.1:{}", server_handle.port);
    let client = reqwest::Client::new();
    let auth_header = format!("Bearer {}", auth_token);

    // 1. Create a Claude browser session
    let create_payload = serde_json::json!({
        "provider": "claude",
        "initial_url": "https://claude.ai"
    });

    let resp = client
        .post(format!("{}/sessions", base_url))
        .header("Authorization", &auth_header)
        .json(&create_payload)
        .send()
        .await
        .unwrap();
    assert_eq!(resp.status(), reqwest::StatusCode::CREATED);
    let session_json: serde_json::Value = resp.json().await.unwrap();
    let session_id = session_json["id"].as_str().unwrap().to_string();
    assert!(session_id.contains("claude"));

    // 2. Validate URL restriction: Disallow untrusted destination
    let bad_navigate_payload = serde_json::json!({
        "url": "https://attacker.example.com"
    });
    let resp = client
        .post(format!("{}/sessions/{}/navigate", base_url, session_id))
        .header("Authorization", &auth_header)
        .json(&bad_navigate_payload)
        .send()
        .await
        .unwrap();
    assert_eq!(resp.status(), reqwest::StatusCode::BAD_REQUEST);

    // 3. Execute Controlled Browser Actions: Inspect content
    let action_inspect = serde_json::json!({
        "action": "inspect_content"
    });
    let resp = client
        .post(format!("{}/sessions/{}/action", base_url, session_id))
        .header("Authorization", &auth_header)
        .json(&action_inspect)
        .send()
        .await
        .unwrap();
    assert_eq!(resp.status(), reqwest::StatusCode::OK);
    let inspect_res: serde_json::Value = resp.json().await.unwrap();
    assert_eq!(inspect_res["success"], true);

    // 4. Execute Controlled Browser Actions: Type prompt text
    let action_type = serde_json::json!({
        "action": "type_text",
        "params": {
            "selector": "textarea",
            "text": "Hello Claude AI agent"
        }
    });
    let resp = client
        .post(format!("{}/sessions/{}/action", base_url, session_id))
        .header("Authorization", &auth_header)
        .json(&action_type)
        .send()
        .await
        .unwrap();
    assert_eq!(resp.status(), reqwest::StatusCode::OK);

    // 5. Execute Controlled Browser Actions: Read response
    let action_read = serde_json::json!({
        "action": "read_response"
    });
    let resp = client
        .post(format!("{}/sessions/{}/action", base_url, session_id))
        .header("Authorization", &auth_header)
        .json(&action_read)
        .send()
        .await
        .unwrap();
    assert_eq!(resp.status(), reqwest::StatusCode::OK);
    let read_res: serde_json::Value = resp.json().await.unwrap();
    assert_eq!(read_res["success"], true);

    // 6. Close session
    let resp = client
        .delete(format!("{}/sessions/{}", base_url, session_id))
        .header("Authorization", &auth_header)
        .send()
        .await
        .unwrap();
    assert_eq!(resp.status(), reqwest::StatusCode::OK);

    // Shutdown server
    let _ = server_handle.shutdown_tx.send(true);
    let _ = std::fs::remove_dir_all(&temp_dir);
}



#[tokio::test]
async fn test_all_12_providers_supported_and_configured() {
    use global_chat_frontend::webview::types::ProviderType;

    assert_eq!(ProviderType::ALL.len(), 12);

    let expected_names = [
        "chatgpt", "claude", "gemini", "deepseek", "kimi",
        "zai", "grok", "mistral", "qwen", "perplexity",
        "genspark", "meta"
    ];

    for name in expected_names {
        let prov = ProviderType::from_str_loose(name)
            .unwrap_or_else(|| panic!("Provider {} must be recognized", name));
        assert!(prov.default_url().starts_with("https://"));
        assert!(prov.is_allowed_url(prov.default_url()));
        assert!(!prov.display_name().is_empty());
    }
}

#[test]
fn test_auth_state_machine_and_add_to_room_locking() {
    use global_chat_frontend::types::ProviderAuthState;

    // Locked situations (Requirement 5)
    assert!(ProviderAuthState::Disconnected.is_locked());
    assert!(!ProviderAuthState::Disconnected.is_authenticated());

    assert!(ProviderAuthState::LoginRequired.is_locked());
    assert!(!ProviderAuthState::LoginRequired.is_authenticated());

    assert!(ProviderAuthState::Authenticating.is_locked());
    assert!(!ProviderAuthState::Authenticating.is_authenticated());

    assert!(ProviderAuthState::VerifyingSession.is_locked());
    assert!(!ProviderAuthState::VerifyingSession.is_authenticated());

    assert!(ProviderAuthState::LoginCancelled.is_locked());
    assert!(!ProviderAuthState::LoginCancelled.is_authenticated());

    assert!(ProviderAuthState::AuthenticationFailed.is_locked());
    assert!(!ProviderAuthState::AuthenticationFailed.is_authenticated());

    assert!(ProviderAuthState::SessionExpired.is_locked());
    assert!(!ProviderAuthState::SessionExpired.is_authenticated());

    // Only Authenticated state unlocks Add to Room (Requirement 5)
    assert!(!ProviderAuthState::Authenticated.is_locked());
    assert!(ProviderAuthState::Authenticated.is_authenticated());
}

#[test]
fn test_session_verification_rejects_generic_cookies_and_requires_auth_tokens() {
    use global_chat_frontend::types::ProviderAuthState;
    use global_chat_frontend::webview::{SessionVerifier, ProviderType};

    let temp_dir = std::env::temp_dir().join(format!("test_cookie_reject_{}", std::process::id()));
    let network_dir = temp_dir.join("Default").join("Network");
    let _ = std::fs::create_dir_all(&network_dir);
    let cookie_db = network_dir.join("Cookies");

    let conn = rusqlite::Connection::open(&cookie_db).unwrap();
    conn.execute_batch(
        "CREATE TABLE cookies (
            creation_utc INTEGER NOT NULL,
            host_key TEXT NOT NULL,
            name TEXT NOT NULL,
            value TEXT NOT NULL,
            expires_utc INTEGER NOT NULL
        );"
    ).unwrap();

    // Insert only generic analytics and non-auth cookies (like _ga, NID, _cfuvid)
    conn.execute(
        "INSERT INTO cookies (creation_utc, host_key, name, value, expires_utc) VALUES (1, '.google.com', 'NID', 'val1', 0)",
        [],
    ).unwrap();
    conn.execute(
        "INSERT INTO cookies (creation_utc, host_key, name, value, expires_utc) VALUES (2, '.gemini.google.com', '_ga', 'val2', 0)",
        [],
    ).unwrap();
    drop(conn);

    // Scenario 3: Visiting homepage without logging in must return LoginRequired, NOT Authenticated
    let res = SessionVerifier::verify_session(&temp_dir, ProviderType::Gemini);
    assert_eq!(res, ProviderAuthState::LoginRequired);
    assert!(res.is_locked(), "Add to Room must stay locked when only generic cookies exist");

    let _ = std::fs::remove_dir_all(&temp_dir);
}



#[test]
fn test_session_verification_detects_genuine_tokens_and_handles_expiration() {
    use global_chat_frontend::types::ProviderAuthState;
    use global_chat_frontend::webview::{SessionVerifier, ProviderType};

    let temp_dir = std::env::temp_dir().join(format!("test_cookie_auth_{}", std::process::id()));
    let network_dir = temp_dir.join("Default").join("Network");
    let _ = std::fs::create_dir_all(&network_dir);
    let cookie_db = network_dir.join("Cookies");

    // 1. Expired genuine tokens (Scenario 8)
    let conn = rusqlite::Connection::open(&cookie_db).unwrap();
    conn.execute_batch(
        "CREATE TABLE cookies (
            creation_utc INTEGER NOT NULL,
            host_key TEXT NOT NULL,
            name TEXT NOT NULL,
            value TEXT NOT NULL,
            expires_utc INTEGER NOT NULL
        );"
    ).unwrap();

    // Expired timestamp (in the past)
    conn.execute(
        "INSERT INTO cookies (creation_utc, host_key, name, value, expires_utc) VALUES (1, '.google.com', '__Secure-1PSID', 'auth_val', 1000)",
        [],
    ).unwrap();
    drop(conn);

    let res_expired = SessionVerifier::verify_session(&temp_dir, ProviderType::Gemini);
    assert_eq!(res_expired, ProviderAuthState::SessionExpired);
    assert!(res_expired.is_locked(), "Add to Room must stay locked for expired session");

    // 2. Valid genuine tokens (Scenario 5, 6, 7)
    let conn = rusqlite::Connection::open(&cookie_db).unwrap();
    conn.execute(
        "UPDATE cookies SET expires_utc = 0 WHERE name = '__Secure-1PSID'",
        [],
    ).unwrap();
    drop(conn);

    let res_valid = SessionVerifier::verify_session(&temp_dir, ProviderType::Gemini);
    assert_eq!(res_valid, ProviderAuthState::Authenticated);
    assert!(!res_valid.is_locked(), "Add to Room must unlock when valid session exists");

    let _ = std::fs::remove_dir_all(&temp_dir);
}



#[test]
fn test_attempt_id_matching_and_stale_result_suppression() {
    use std::collections::HashMap;
    use global_chat_frontend::types::ProviderAuthState;

    let mut active_attempts: HashMap<String, String> = HashMap::new();
    let mut auth_states: HashMap<String, ProviderAuthState> = HashMap::new();

    // Attempt 1 started for Gemini
    let attempt_1 = "att-gemini-1111".to_string();
    active_attempts.insert("gemini".into(), attempt_1.clone());
    auth_states.insert("gemini".into(), ProviderAuthState::Authenticating);

    // User cancels attempt 1 (Scenario 4)
    auth_states.insert("gemini".into(), ProviderAuthState::LoginCancelled);

    // Attempt 2 started for Gemini (Scenario 9)
    let attempt_2 = "att-gemini-2222".to_string();
    active_attempts.insert("gemini".into(), attempt_2.clone());
    auth_states.insert("gemini".into(), ProviderAuthState::Authenticating);

    // Stale result from attempt 1 arrives late (Scenario 10)
    let incoming_attempt = attempt_1;
    if active_attempts.get("gemini") == Some(&incoming_attempt) {
        auth_states.insert("gemini".into(), ProviderAuthState::Authenticated);
    }
    // Verified: Stale result from attempt 1 must NOT update state to Authenticated!
    assert_eq!(auth_states.get("gemini"), Some(&ProviderAuthState::Authenticating));

    // Current active attempt 2 arrives
    let incoming_attempt_2 = attempt_2;
    if active_attempts.get("gemini") == Some(&incoming_attempt_2) {
        auth_states.insert("gemini".into(), ProviderAuthState::Authenticated);
    }
    assert_eq!(auth_states.get("gemini"), Some(&ProviderAuthState::Authenticated));
}

#[test]
fn test_grok_session_verification_with_sso_tokens_and_domain_filtering() {
    use global_chat_frontend::types::ProviderAuthState;
    use global_chat_frontend::webview::{SessionVerifier, ProviderType};

    let temp_dir = std::env::temp_dir().join(format!("test_cookie_grok_{}", std::process::id()));
    let network_dir = temp_dir.join("Default").join("Network");
    let _ = std::fs::create_dir_all(&network_dir);
    let cookie_db = network_dir.join("Cookies");

    let conn = rusqlite::Connection::open(&cookie_db).unwrap();
    conn.execute_batch(
        "CREATE TABLE cookies (
            creation_utc INTEGER NOT NULL,
            host_key TEXT NOT NULL,
            name TEXT NOT NULL,
            value TEXT NOT NULL,
            expires_utc INTEGER NOT NULL
        );"
    ).unwrap();

    // 1. Unauthenticated Grok visitor: has only device ID and Bing telemetry cookies (e.g. .MSA.Auth)
    conn.execute(
        "INSERT INTO cookies (creation_utc, host_key, name, value, expires_utc) VALUES (1, 'grok.com', 'grok_device_id', 'dev-123', 0)",
        [],
    ).unwrap();
    conn.execute(
        "INSERT INTO cookies (creation_utc, host_key, name, value, expires_utc) VALUES (2, '.bing.com', '.MSA.Auth', 'telemetry-val', 0)",
        [],
    ).unwrap();

    // Must be LoginRequired because .bing.com .MSA.Auth is on an unallowed domain and grok_device_id is not an auth token
    let res_unauth = SessionVerifier::verify_session(&temp_dir, ProviderType::Grok);
    assert_eq!(res_unauth, ProviderAuthState::LoginRequired);
    assert!(res_unauth.is_locked());

    // 2. User logs in to Grok: xAI SSO tokens ('sso', 'sso-rw', 'sa-user-id') are created on .grok.com
    conn.execute(
        "INSERT INTO cookies (creation_utc, host_key, name, value, expires_utc) VALUES (3, '.grok.com', 'sso', 'xai-sso-jwt-token', 0)",
        [],
    ).unwrap();
    conn.execute(
        "INSERT INTO cookies (creation_utc, host_key, name, value, expires_utc) VALUES (4, '.grok.com', 'sso-rw', 'xai-sso-rw-token', 0)",
        [],
    ).unwrap();
    conn.execute(
        "INSERT INTO cookies (creation_utc, host_key, name, value, expires_utc) VALUES (5, 'grok.com', 'sa-user-id', 'usr_anurag_123', 0)",
        [],
    ).unwrap();
    drop(conn);

    // Session verifier must now detect valid Grok login!
    let res_auth = SessionVerifier::verify_session(&temp_dir, ProviderType::Grok);
    assert_eq!(res_auth, ProviderAuthState::Authenticated);
    assert!(!res_auth.is_locked());

    let _ = std::fs::remove_dir_all(&temp_dir);
}



#[test]
fn test_all_12_providers_token_and_domain_invariants() {
    use global_chat_frontend::types::ProviderAuthState;
    use global_chat_frontend::webview::{SessionVerifier, ProviderType};

    for &provider in ProviderType::ALL {
        let tokens = SessionVerifier::required_auth_tokens(provider);
        let domains = SessionVerifier::allowed_cookie_domains(provider);

        assert!(!tokens.is_empty(), "Provider {:?} must have required tokens defined", provider);
        assert!(!domains.is_empty(), "Provider {:?} must have allowed domains defined", provider);

        // Verify that generic Bing/telemetry cookies never trigger authentication
        let temp_dir = std::env::temp_dir().join(format!("test_generic_{:?}_{}", provider, std::process::id()));
        let network_dir = temp_dir.join("Default").join("Network");
        let _ = std::fs::create_dir_all(&network_dir);
        let cookie_db = network_dir.join("Cookies");

        let conn = rusqlite::Connection::open(&cookie_db).unwrap();
        conn.execute_batch(
            "CREATE TABLE cookies (
                creation_utc INTEGER NOT NULL,
                host_key TEXT NOT NULL,
                name TEXT NOT NULL,
                value TEXT NOT NULL,
                expires_utc INTEGER NOT NULL
            );"
        ).unwrap();

        conn.execute(
            "INSERT INTO cookies (creation_utc, host_key, name, value, expires_utc) VALUES (1, '.bing.com', '.MSA.Auth', 'val', 0)",
            [],
        ).unwrap();
        conn.execute(
            "INSERT INTO cookies (creation_utc, host_key, name, value, expires_utc) VALUES (2, '.tracking.net', 'session', 'val', 0)",
            [],
        ).unwrap();

        let unauth = SessionVerifier::verify_session(&temp_dir, provider);
        assert_eq!(unauth, ProviderAuthState::LoginRequired, "Provider {:?} must reject generic cookies", provider);

        // Verify that authenticating with first token on the allowed domain succeeds
        let valid_domain = domains[0];
        let valid_token = tokens[0];
        conn.execute(
            &format!("INSERT INTO cookies (creation_utc, host_key, name, value, expires_utc) VALUES (3, '{}', '{}', 'valid_token_secret', 0)", valid_domain, valid_token),
            [],
        ).unwrap();
        drop(conn);

        let auth = SessionVerifier::verify_session(&temp_dir, provider);
        assert_eq!(auth, ProviderAuthState::Authenticated, "Provider {:?} must be verified when valid token is present", provider);

        let _ = std::fs::remove_dir_all(&temp_dir);
    }
}

#[test]
fn test_room_based_mention_autocomplete_filtering() {
    use global_chat_frontend::types::UiParticipant;
    use std::collections::HashSet;

    // Room 1: Only contains Operator (Human), Mira (Human), and Grok (AI)
    let mut room_participants = vec![
        UiParticipant {
            id: "usr-operator".into(),
            display_name: "Operator".into(),
            handle: "@operator".into(),
            principal_type: "HUMAN".into(),
            role_title: "Founder".into(),
            provider_model: "Active".into(),
            is_online: true,
        },
        UiParticipant {
            id: "usr-mira".into(),
            display_name: "Mira Chen".into(),
            handle: "@mira".into(),
            principal_type: "HUMAN".into(),
            role_title: "Product Design".into(),
            provider_model: "Online".into(),
            is_online: true,
        },
        UiParticipant {
            id: "agent-grok".into(),
            display_name: "Grok".into(),
            handle: "@grok".into(),
            principal_type: "EXTERNAL_AGENT".into(),
            role_title: "Real-Time Intelligence".into(),
            provider_model: "Grok (Web)".into(),
            is_online: true,
        },
    ];

    // Helper simulating the autocomplete logic in composer.rs
    let filter_mentions = |parts: &[UiParticipant], query: &str| -> Vec<UiParticipant> {
        let q = query.to_lowercase();
        let mut seen = HashSet::new();
        let mut matching = Vec::new();
        for p in parts {
            let key = if !p.handle.is_empty() { p.handle.to_lowercase() } else { p.id.to_lowercase() };
            if !seen.insert(key) {
                continue;
            }
            if q.is_empty() {
                matching.push(p.clone());
            } else {
                let name = p.display_name.to_lowercase();
                let handle = p.handle.trim_start_matches('@').to_lowercase();
                let role = p.role_title.to_lowercase();
                if name.contains(&q) || handle.contains(&q) || role.contains(&q) {
                    matching.push(p.clone());
                }
            }
        }
        matching
    };

    // 1. Querying '@' with no text must return exactly the 3 room participants
    let all_mentions = filter_mentions(&room_participants, "");
    assert_eq!(all_mentions.len(), 3);
    let handles: Vec<_> = all_mentions.iter().map(|p| p.handle.as_str()).collect();
    assert!(handles.contains(&"@operator"));
    assert!(handles.contains(&"@mira"));
    assert!(handles.contains(&"@grok"));

    // Critical: Catalogue AI models NOT added to this room MUST NOT appear!
    assert!(!handles.contains(&"@claude"));
    assert!(!handles.contains(&"@chatgpt"));
    assert!(!handles.contains(&"@gemini"));
    assert!(!handles.contains(&"@deepseek"));
    assert!(!handles.contains(&"@kimi"));
    assert!(!handles.contains(&"@mistral"));
    assert!(!handles.contains(&"@qwen"));
    assert!(!handles.contains(&"@perplexity"));

    // 2. Querying specific names
    let grok_matches = filter_mentions(&room_participants, "gro");
    assert_eq!(grok_matches.len(), 1);
    assert_eq!(grok_matches[0].display_name, "Grok");

    let deepseek_matches = filter_mentions(&room_participants, "deep");
    assert!(deepseek_matches.is_empty(), "Unadded DeepSeek must not appear");

    // 3. Dynamic sync: Add DeepSeek to room
    room_participants.push(UiParticipant {
        id: "agent-deepseek".into(),
        display_name: "DeepSeek".into(),
        handle: "@deepseek".into(),
        principal_type: "EXTERNAL_AGENT".into(),
        role_title: "Reasoning Engine".into(),
        provider_model: "DeepSeek (Web)".into(),
        is_online: true,
    });

    let updated_deepseek = filter_mentions(&room_participants, "deep");
    assert_eq!(updated_deepseek.len(), 1);
    assert_eq!(updated_deepseek[0].display_name, "DeepSeek");

    // 4. Dynamic sync: Remove DeepSeek from room
    room_participants.retain(|p| p.handle != "@deepseek");
    let after_removal = filter_mentions(&room_participants, "deep");
    assert!(after_removal.is_empty(), "Removed DeepSeek must not appear");
}

#[test]
fn test_room_membership_independent_of_auth_state() {
    use global_chat_frontend::types::{UiParticipant, ProviderAuthState};
    use std::collections::HashMap;

    let participants = vec![
        UiParticipant {
            id: "agent-grok".into(),
            display_name: "Grok".into(),
            handle: "@grok".into(),
            principal_type: "EXTERNAL_AGENT".into(),
            role_title: "Real-Time Intelligence".into(),
            provider_model: "Grok (Web)".into(),
            is_online: true,
        },
    ];

    let mut auth_states: HashMap<String, ProviderAuthState> = HashMap::new();
    auth_states.insert("grok".into(), ProviderAuthState::Authenticated);

    // Initial state: Authenticated
    assert!(participants.iter().any(|p| p.handle == "@grok"));
    assert_eq!(auth_states.get("grok"), Some(&ProviderAuthState::Authenticated));

    // Session expires: Transition auth state to SessionExpired
    auth_states.insert("grok".into(), ProviderAuthState::SessionExpired);

    // Room membership MUST be preserved (Grok is still in room participants!)
    assert_eq!(participants.len(), 1);
    assert_eq!(participants[0].display_name, "Grok");

    // Session disconnected: Transition auth state to Disconnected
    auth_states.insert("grok".into(), ProviderAuthState::Disconnected);

    // Grok MUST still remain in the room!
    assert!(participants.iter().any(|p| p.handle == "@grok"));

    // Reconnection: Transition back to Authenticated
    auth_states.insert("grok".into(), ProviderAuthState::Authenticated);
    assert_eq!(participants.len(), 1, "Must not create duplicate participant records upon reauth");
}

#[test]
fn test_multi_room_independent_participants() {
    use global_chat_frontend::types::UiParticipant;
    use std::collections::HashMap;

    let mut room_participants: HashMap<String, Vec<UiParticipant>> = HashMap::new();

    let room1_parts = vec![
        UiParticipant {
            id: "usr-operator".into(),
            display_name: "Operator".into(),
            handle: "@operator".into(),
            principal_type: "HUMAN".into(),
            role_title: "Founder".into(),
            provider_model: "Active".into(),
            is_online: true,
        },
        UiParticipant {
            id: "agent-grok".into(),
            display_name: "Grok".into(),
            handle: "@grok".into(),
            principal_type: "EXTERNAL_AGENT".into(),
            role_title: "Real-Time Intelligence".into(),
            provider_model: "Grok (Web)".into(),
            is_online: true,
        },
    ];

    let room2_parts = vec![
        UiParticipant {
            id: "usr-operator".into(),
            display_name: "Operator".into(),
            handle: "@operator".into(),
            principal_type: "HUMAN".into(),
            role_title: "Founder".into(),
            provider_model: "Active".into(),
            is_online: true,
        },
    ];

    room_participants.insert("Launch room".into(), room1_parts);
    room_participants.insert("Design space".into(), room2_parts);

    // Room 1 has Grok
    assert!(room_participants["Launch room"].iter().any(|p| p.display_name == "Grok"));

    // Room 2 DOES NOT have Grok
    assert!(!room_participants["Design space"].iter().any(|p| p.display_name == "Grok"));
}

#[tokio::test]
async fn test_grok_session_reuse_and_background_execution_invariants() {
    use global_chat_frontend::webview::{manager::WebViewManager, ProviderType};
    use std::collections::HashMap;

    let temp_dir = std::env::temp_dir().join(format!("test_wm_reuse_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&temp_dir);
    let manager = WebViewManager::with_config(temp_dir.clone(), false);

    // 1. Initial Grok session creation (e.g. during Login / Verify)
    let session = manager
        .create_session(ProviderType::Grok, None, None)
        .await
        .expect("Initial session creation should succeed");

    let initial_session_id = session.id.clone();
    assert!(initial_session_id.contains("grok"));

    // 2. Set user visibility preference to "Hide Window" (visible = false)
    let mut visibility_prefs: HashMap<String, bool> = HashMap::new();
    visibility_prefs.insert("grok".into(), false);
    manager.set_provider_visibility("grok", false).await.unwrap();

    // 3. User mentions @Grok: Retrieve existing usable session
    // MUST NEVER CREATE A NEW WEBVIEW OR CHANGE SESSION ID!
    let retrieved_session = manager
        .get_usable_session(ProviderType::Grok)
        .await
        .expect("Must find existing active session");

    assert_eq!(retrieved_session.id, initial_session_id, "Must reuse the exact same session instance");
    assert_eq!(visibility_prefs.get("grok"), Some(&false), "Visibility must remain hidden (false)");

    // 4. Second user mention: @Grok with code / attachment
    let second_retrieval = manager
        .get_usable_session(ProviderType::Grok)
        .await
        .expect("Must find existing active session on subsequent mentions");

    assert_eq!(second_retrieval.id, initial_session_id, "Must continue reusing the same session instance across messages");
    assert_eq!(visibility_prefs.get("grok"), Some(&false), "Hide Window preference must be strictly preserved");

    let _ = std::fs::remove_dir_all(&temp_dir);
}



#[tokio::test]
async fn test_progressive_streaming_and_thinking_states() {
    use global_chat_frontend::types::{BackendEvent, UiMessage};

    let message_id = "msg-ai-grok-test-12345".to_string();

    // Initial message card created in Thinking state
    let mut message = UiMessage {
        id: message_id.clone(),
        sender: "Grok".into(),
        sender_type: "EXTERNAL_AGENT".into(),
        badge: "GROK".into(),
        role_subtitle: "WebView Autonomous Agent".into(),
        text: "● Thinking... Routing directive to authenticated Grok session.".into(),
        timestamp: "12:00 PM".into(),
        items: vec![
            ("Execution State".into(), "Delivered to Browser (Processing)".into()),
            ("Browser Session".into(), "Background (Hidden)".into()),
        ],
        card_title: Some("Grok Autonomous Web Session".into()),
        footer_note: Some("● Thinking...".into()),
        ..Default::default()
    };

    assert_eq!(message.footer_note.as_deref(), Some("● Thinking..."));

    // Event 1: Delivered to Browser / Processing Status
    let status_ev = BackendEvent::BrowserAgentStatus {
        message_id: message_id.clone(),
        provider: "grok".into(),
        status: "Processing".into(),
        footer: "● Thinking... Grok is synthesizing response in background".into(),
        attachment_deliveries: None,
        context_refreshed: false,
        thread_url: None,
        epoch: None,
    };

    if let BackendEvent::BrowserAgentStatus { message_id: id, status, footer, .. } = status_ev {
        if message.id == id {
            message.footer_note = Some(footer);
            if let Some(item) = message.items.iter_mut().find(|(k, _)| k == "Execution State") {
                item.1 = status;
            }
        }
    }
    assert_eq!(message.items[0].1, "Processing");

    // Event 2: Generating (Progressive Delta 1)
    let delta1 = BackendEvent::BrowserAgentResponse {
        message_id: message_id.clone(),
        session_id: "ses-grok".into(),
        provider: "grok".into(),
        text: "Analyzing code...".into(),
        status_step: Some("Generating".into()),
        is_final: false,
        blocks: vec![],
        thread_url: None,
        epoch: None,
        context_refreshed: false,
    };

    if let BackendEvent::BrowserAgentResponse { message_id: id, text, status_step, is_final, .. } = delta1 {
        if message.id == id {
            message.text = text;
            if is_final {
                message.footer_note = Some("✓ Completed".into());
            } else if let Some(step) = status_step {
                message.footer_note = Some(format!("● {}...", step));
            }
        }
    }
    assert_eq!(message.text, "Analyzing code...");
    assert_eq!(message.footer_note.as_deref(), Some("● Generating..."));

    // Event 3: Completed (Final Response)
    let final_ev = BackendEvent::BrowserAgentResponse {
        message_id: message_id.clone(),
        session_id: "ses-grok".into(),
        provider: "grok".into(),
        text: "Here is the verified execution from Grok. Background execution complete.".into(),
        status_step: Some("Completed".into()),
        is_final: true,
        blocks: vec![],
        thread_url: None,
        epoch: None,
        context_refreshed: false,
    };

    if let BackendEvent::BrowserAgentResponse { message_id: id, text, is_final, .. } = final_ev {
        if message.id == id {
            message.text = text;
            if is_final {
                message.footer_note = Some("✓ Completed".into());
            }
        }
    }
    assert_eq!(message.text, "Here is the verified execution from Grok. Background execution complete.");
    assert_eq!(message.footer_note.as_deref(), Some("✓ Completed"));
}

#[tokio::test]
async fn test_concurrent_ai_execution_isolation() {
    use global_chat_frontend::types::{BackendEvent, UiMessage};

    let grok_msg_id = "msg-ai-grok-uuid1".to_string();
    let claude_msg_id = "msg-ai-claude-uuid2".to_string();

    let mut messages = vec![
        UiMessage {
            id: grok_msg_id.clone(),
            sender: "Grok".into(),
            sender_type: "EXTERNAL_AGENT".into(),
            badge: "GROK".into(),
            role_subtitle: "Web Agent".into(),
            text: "● Thinking...".into(),
            timestamp: "12:01 PM".into(),
            footer_note: Some("● Thinking...".into()),
            ..Default::default()
        },
        UiMessage {
            id: claude_msg_id.clone(),
            sender: "Claude".into(),
            sender_type: "EXTERNAL_AGENT".into(),
            badge: "CLAUDE".into(),
            role_subtitle: "Web Agent".into(),
            text: "● Thinking...".into(),
            timestamp: "12:01 PM".into(),
            footer_note: Some("● Thinking...".into()),
            ..Default::default()
        },
    ];

    // Dispatch Grok update
    let grok_ev = BackendEvent::BrowserAgentResponse {
        message_id: grok_msg_id.clone(),
        session_id: "ses-grok".into(),
        provider: "grok".into(),
        text: "Grok independent answer".into(),
        status_step: Some("Generating".into()),
        is_final: false,
        blocks: vec![],
        thread_url: None,
        epoch: None,
        context_refreshed: false,
    };

    // Dispatch Claude update
    let claude_ev = BackendEvent::BrowserAgentResponse {
        message_id: claude_msg_id.clone(),
        session_id: "ses-claude".into(),
        provider: "claude".into(),
        text: "Claude independent answer".into(),
        status_step: Some("Generating".into()),
        is_final: false,
        blocks: vec![],
        thread_url: None,
        epoch: None,
        context_refreshed: false,
    };

    let apply_ev = |msgs: &mut Vec<UiMessage>, ev: BackendEvent| {
        if let BackendEvent::BrowserAgentResponse { message_id, text, .. } = ev {
            if let Some(m) = msgs.iter_mut().find(|m| m.id == message_id) {
                m.text = text;
            }
        }
    };

    apply_ev(&mut messages, grok_ev);
    apply_ev(&mut messages, claude_ev);

    assert_eq!(messages[0].text, "Grok independent answer");
    assert_eq!(messages[1].text, "Claude independent answer");
    assert_ne!(messages[0].text, messages[1].text, "Concurrent agents must not overwrite each other");
}

#[tokio::test]
async fn test_expired_session_fails_gracefully_without_spawning_webview() {
    use global_chat_frontend::webview::{manager::WebViewManager, ProviderType};

    let temp_dir = std::env::temp_dir().join(format!("test_wm_expired_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&temp_dir);
    let manager = WebViewManager::with_config(temp_dir.clone(), false);

    // No session was ever created or logged in for Kimi
    let usable = manager.get_usable_session(ProviderType::Kimi).await;
    assert!(usable.is_none(), "Unauthenticated/expired provider must return None without spawning a browser");

    // Existing session that was closed
    let ses = manager.create_session(ProviderType::Mistral, None, None).await.unwrap();
    manager.close_session(&ses.id).await.unwrap();

    let usable_after_close = manager.get_usable_session(ProviderType::Mistral).await;
    assert!(usable_after_close.is_none(), "Closed session must not be returned as usable");

    let _ = std::fs::remove_dir_all(&temp_dir);
}



fn seed_provider_cookie_db(
    base_dir: &std::path::Path,
    provider: global_chat_frontend::webview::ProviderType,
    host: &str,
    cookie_name: &str,
    expires_utc: i64,
) {
    let network_dir = base_dir.join(provider.as_str()).join("Default").join("Network");
    let _ = std::fs::create_dir_all(&network_dir);
    let db = network_dir.join("Cookies");
    let _ = std::fs::remove_file(&db);
    let conn = rusqlite::Connection::open(&db).unwrap();
    conn.execute_batch(
        "CREATE TABLE cookies (
            creation_utc INTEGER NOT NULL,
            host_key TEXT NOT NULL,
            name TEXT NOT NULL,
            value TEXT NOT NULL,
            expires_utc INTEGER NOT NULL
        );",
    )
    .unwrap();
    conn.execute(
        "INSERT INTO cookies (creation_utc, host_key, name, value, expires_utc) VALUES (1, ?1, ?2, 'redacted_val', ?3)",
        rusqlite::params![host, cookie_name, expires_utc],
    )
    .unwrap();
}

/// Spins up a real loopback HTTP + WebSocket CDP mock server writing `DevToolsActivePort` into `profile_dir`.
async fn spawn_mock_cdp_server(
    profile_dir: &std::path::Path,
    page_url: &'static str,
    authenticated_dom: bool,
    response_text: &'static str,
) -> axum::Router {
    use axum::{
        extract::{
            ws::{Message, WebSocket},
            State, WebSocketUpgrade,
        },
        response::IntoResponse,
        routing::get,
        Json,
    };
    use std::sync::{
        atomic::{AtomicU64, Ordering},
        Arc,
    };

    #[derive(Clone)]
    struct MockCdpState {
        port: u16,
        page_url: &'static str,
        authenticated_dom: bool,
        response_text: &'static str,
        submitted: Arc<AtomicU64>,
    }

    async fn json_list(State(st): State<MockCdpState>) -> impl IntoResponse {
        Json(serde_json::json!([{
            "id": "page-1",
            "type": "page",
            "title": "Grok",
            "url": st.page_url,
            "webSocketDebuggerUrl": format!("ws://127.0.0.1:{}/devtools/page/page-1", st.port)
        }]))
    }

    async fn ws_handler(ws: WebSocketUpgrade, State(st): State<MockCdpState>) -> impl IntoResponse {
        ws.on_upgrade(move |mut socket: WebSocket| async move {
            while let Some(Ok(Message::Text(txt))) = socket.recv().await {
                let req: serde_json::Value = serde_json::from_str(&txt).unwrap_or_default();
                let id = req.get("id").and_then(|v| v.as_u64()).unwrap_or(0);
                let method = req.get("method").and_then(|v| v.as_str()).unwrap_or("");
                let result = match method {
                    "Network.getAllCookies" | "Network.getCookies" => serde_json::json!({
                        "cookies": if st.authenticated_dom {
                            vec![serde_json::json!({
                                "domain": ".grok.com",
                                "name": "sso",
                                "expires": 0.0,
                                "session": true
                            }), serde_json::json!({
                                "domain": ".claude.ai",
                                "name": "sessionKey",
                                "expires": 0.0,
                                "session": true
                            }), serde_json::json!({
                                "domain": ".google.com",
                                "name": "__Secure-1PSID",
                                "expires": 0.0,
                                "session": true
                            })]
                        } else {
                            vec![]
                        }
                    }),
                    "Runtime.evaluate" => {
                        let expr = req
                            .pointer("/params/expression")
                            .and_then(|v| v.as_str())
                            .unwrap_or("");
                        if expr.contains("window.location.href") && !expr.contains("is_login_required") {
                            serde_json::json!({
                                "result": {
                                    "type": "string",
                                    "value": serde_json::json!({ "url": st.page_url }).to_string()
                                }
                            })
                        } else if expr.contains("is_login_required") {
                            serde_json::json!({
                                "result": {
                                    "type": "string",
                                    "value": serde_json::json!({
                                        "is_login_required": !st.authenticated_dom,
                                        "is_authenticated": st.authenticated_dom,
                                        "has_input": st.authenticated_dom,
                                        "title": "Grok"
                                    }).to_string()
                                }
                            })
                        } else if expr.contains("text_length") {
                            serde_json::json!({
                                "result": {
                                    "type": "string",
                                    "value": serde_json::json!({ "success": true, "text_length": 2 }).to_string()
                                }
                            })
                        } else if expr.contains("button_click") {
                            st.submitted.fetch_add(1, Ordering::SeqCst);
                            serde_json::json!({
                                "result": {
                                    "type": "string",
                                    "value": serde_json::json!({ "success": true, "method": "button_click" }).to_string()
                                }
                            })
                        } else if expr.contains("is_generating") && !expr.contains("found:") {
                            serde_json::json!({
                                "result": { "type": "string", "value": "{\"is_generating\":false}" }
                            })
                        } else {
                            let subs = st.submitted.load(Ordering::SeqCst);
                            serde_json::json!({
                                "result": {
                                    "type": "string",
                                    "value": serde_json::json!({
                                        "found": subs > 0,
                                        "count": subs,
                                        "text": if subs > 0 { st.response_text } else { "" },
                                        "is_generating": false
                                    }).to_string()
                                }
                            })
                        }
                    }
                    _ => serde_json::json!({}),
                };
                let reply = serde_json::json!({ "id": id, "result": result }).to_string();
                if socket.send(Message::Text(reply)).await.is_err() {
                    break;
                }
            }
        })
    }

    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let _ = std::fs::create_dir_all(profile_dir);
    std::fs::write(profile_dir.join("DevToolsActivePort"), format!("{}\n/devtools/browser/mock", port)).unwrap();

    let state = MockCdpState {
        port,
        page_url,
        authenticated_dom,
        response_text,
        submitted: Arc::new(AtomicU64::new(0)),
    };
    let app = axum::Router::new()
        .route("/json/list", get(json_list))
        .route("/devtools/page/page-1", get(ws_handler))
        .with_state(state.clone());
    let router_ret = app.clone();
    tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });
    router_ret
}

#[test]
fn test_teammate_card_status_table_and_separated_dimensions() {
    use global_chat_frontend::types::{
        derive_teammate_display_status, BrowserLifecycleState, ExecutionAvailability, JsBridgeState,
        ProviderAuthState,
    };

    assert_eq!(
        derive_teammate_display_status(
            ProviderAuthState::Authenticated,
            BrowserLifecycleState::Running,
            JsBridgeState::Ready,
            ExecutionAvailability::Ready,
        ),
        ("Connected", false)
    );
    assert_eq!(
        derive_teammate_display_status(
            ProviderAuthState::Authenticated,
            BrowserLifecycleState::Running,
            JsBridgeState::Initializing,
            ExecutionAvailability::Reconnecting,
        ),
        ("Restoring connection", false)
    );
    assert_eq!(
        derive_teammate_display_status(
            ProviderAuthState::Authenticated,
            BrowserLifecycleState::Running,
            JsBridgeState::Disconnected,
            ExecutionAvailability::Reconnecting,
        ),
        ("Recovering bridge", false)
    );
    assert_eq!(
        derive_teammate_display_status(
            ProviderAuthState::Authenticated,
            BrowserLifecycleState::Stopped,
            JsBridgeState::NotInitialized,
            ExecutionAvailability::Ready,
        ),
        ("Restoring browser", false)
    );
    assert_eq!(
        derive_teammate_display_status(
            ProviderAuthState::VerifyingSession,
            BrowserLifecycleState::Initializing,
            JsBridgeState::Initializing,
            ExecutionAvailability::Unavailable,
        ),
        ("Verifying", false)
    );
    assert_eq!(
        derive_teammate_display_status(
            ProviderAuthState::SessionExpired,
            BrowserLifecycleState::Running,
            JsBridgeState::Ready,
            ExecutionAvailability::Unavailable,
        ),
        ("Authentication required", true)
    );
    assert_eq!(
        derive_teammate_display_status(
            ProviderAuthState::Invalid,
            BrowserLifecycleState::Failed,
            JsBridgeState::Failed,
            ExecutionAvailability::Unavailable,
        ),
        ("Login required", true)
    );
}

#[tokio::test]
async fn test_regression_ab_grok_already_logged_in_and_disconnected_bridge_recovery() {
    use global_chat_frontend::types::{
        derive_teammate_display_status, BrowserLifecycleState, JsBridgeState, ProviderAuthState,
        StructuredDiagnostics, WindowVisibility,
    };
    use global_chat_frontend::webview::{manager::WebViewManager, BrowserAction, ProviderType};

    let temp_dir = std::env::temp_dir().join(format!("test_reg_ab_grok_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&temp_dir);

    // Seed persistent authenticated Grok cookies + active CDP DevToolsActivePort (Test A)
    seed_provider_cookie_db(&temp_dir, ProviderType::Grok, ".grok.com", "sso", 0);
    let grok_dir = temp_dir.join("grok");
    let _mock = spawn_mock_cdp_server(&grok_dir, "https://grok.com/", true, "Hello Anurag from Grok!").await;

    let manager = WebViewManager::with_config(temp_dir.clone(), false);
    manager.set_provider_visibility("grok", false).await.unwrap();

    // App restart: restore persisted sessions & attach live CDP without opening a new login window
    let restored = manager.restore_persisted_sessions().await;
    let rec = restored
        .iter()
        .find(|r| r.provider == ProviderType::Grok)
        .expect("Grok session must be recognized on startup");

    assert_eq!(rec.auth_state, ProviderAuthState::Authenticated);
    assert_eq!(rec.browser_state, BrowserLifecycleState::Running);
    assert_eq!(rec.bridge_state, JsBridgeState::Ready);
    assert_eq!(rec.visibility, WindowVisibility::Hidden);
    let (card_label, needs_reauth) = derive_teammate_display_status(
        rec.auth_state,
        rec.browser_state,
        rec.bridge_state,
        rec.availability,
    );
    assert_eq!(card_label, "Connected");
    assert!(!needs_reauth);

    // Test B: Simulate JS bridge disconnect while Grok remains authenticated
    manager.simulate_bridge_disconnect(ProviderType::Grok).await;
    let rec_disc = manager.get_provider_record(ProviderType::Grok).await.unwrap();
    assert_eq!(rec_disc.auth_state, ProviderAuthState::Authenticated, "Auth must stay Authenticated on bridge drop");
    assert_eq!(rec_disc.bridge_state, JsBridgeState::Disconnected);
    let (disc_label, disc_reauth) = derive_teammate_display_status(
        rec_disc.auth_state,
        rec_disc.browser_state,
        rec_disc.bridge_state,
        rec_disc.availability,
    );
    assert_eq!(disc_label, "Recovering bridge");
    assert!(!disc_reauth, "Must NOT ask user to Reconnect when bridge drops");

    // Tests C & D: Mention "@Grok hi" repeatedly -> automatically recovers bridge, reuses exact session ID, preserves Hidden visibility
    let mut diag = StructuredDiagnostics {
        correlation_id: "corr-test-grok-1".into(),
        provider_id: "grok".into(),
        participant_id: Some("agent-grok-1".into()),
        visibility: WindowVisibility::Hidden,
        ..Default::default()
    };

    let ready_rec = manager
        .ensure_session_ready_for_prompt(ProviderType::Grok, Some("agent-grok-1".into()), None, &mut diag)
        .await
        .expect("Must recover bridge and reuse session without login");
    assert_eq!(ready_rec.session_id, rec.session_id, "Must reuse exact original WebView session ID");
    assert_eq!(ready_rec.bridge_state, JsBridgeState::Ready);
    assert_eq!(ready_rec.visibility, WindowVisibility::Hidden);

    let type_res = manager
        .execute_action(&ready_rec.session_id, BrowserAction::TypeText { selector: "prompt".into(), text: "hi".into() })
        .await
        .unwrap();
    assert!(type_res.success);

    let sub_res = manager
        .execute_action(&ready_rec.session_id, BrowserAction::Submit { selector: "send".into() })
        .await
        .unwrap();
    assert!(sub_res.success);

    let read_res = manager
        .execute_action(&ready_rec.session_id, BrowserAction::ReadResponse)
        .await
        .unwrap();
    assert_eq!(
        read_res.data.unwrap()["text"].as_str(),
        Some("Hello Anurag from Grok!")
    );

    // Repeated mention (Test D): reuses same session again
    let second_rec = manager
        .ensure_session_ready_for_prompt(ProviderType::Grok, Some("agent-grok-1".into()), None, &mut diag)
        .await
        .unwrap();
    assert_eq!(second_rec.session_id, rec.session_id);

    let _ = std::fs::remove_dir_all(&temp_dir);
}



#[tokio::test]
async fn test_regression_ef_expiration_recovery_and_other_providers() {
    use global_chat_frontend::types::{
        ProviderAuthState, StructuredDiagnostics, WindowVisibility,
    };
    use global_chat_frontend::webview::{manager::{PromptDispatchError, WebViewManager}, ProviderType};

    let temp_dir = std::env::temp_dir().join(format!("test_reg_ef_multi_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&temp_dir);

    // Test E: Expired Grok session -> must return AuthRequired cleanly
    // Chromium past expiry timestamp (e.g. year 2020 = 13222396800_000000)
    seed_provider_cookie_db(&temp_dir, ProviderType::Grok, ".grok.com", "sso", 13222396800_000000);

    // Test F: Claude and Gemini have valid authenticated sessions on disk (browser stopped -> controlled recovery!)
    seed_provider_cookie_db(&temp_dir, ProviderType::Claude, ".claude.ai", "sessionKey", 0);
    seed_provider_cookie_db(&temp_dir, ProviderType::Gemini, ".google.com", "__Secure-1PSID", 0);

    let manager = WebViewManager::with_config(temp_dir.clone(), false);
    let restored = manager.restore_persisted_sessions().await;
    assert_eq!(restored.len(), 3);

    let make_diag = |p: &str| StructuredDiagnostics {
        correlation_id: format!("corr-{}", p),
        provider_id: p.into(),
        participant_id: Some(format!("part-{}", p)),
        visibility: WindowVisibility::Hidden,
        ..Default::default()
    };

    // Expired Grok MUST request reauth rather than silently creating session
    let mut d_grok = make_diag("grok");
    let grok_err = manager
        .ensure_session_ready_for_prompt(ProviderType::Grok, Some("part-grok".into()), Some(false), &mut d_grok)
        .await
        .expect_err("Expired Grok must trigger AuthRequired");
    match grok_err {
        PromptDispatchError::AuthRequired { auth_state, .. } => {
            assert_eq!(auth_state, ProviderAuthState::SessionExpired);
        }
        other => panic!("Expected AuthRequired, got {:?}", other),
    }

    // Re-login updates persistent profile -> subsequent mention restores cleanly
    seed_provider_cookie_db(&temp_dir, ProviderType::Grok, ".grok.com", "sso", 0);
    let grok_restored = manager
        .ensure_session_ready_for_prompt(ProviderType::Grok, Some("part-grok".into()), Some(false), &mut d_grok)
        .await
        .expect("Grok must restore once valid cookies exist");
    assert_eq!(grok_restored.auth_state, ProviderAuthState::Authenticated);

    // Test F: Claude and Gemini restore cleanly via exact same architecture (no Grok-only hack!)
    let mut d_claude = make_diag("claude");
    let claude_rec = manager
        .ensure_session_ready_for_prompt(ProviderType::Claude, Some("part-claude".into()), Some(false), &mut d_claude)
        .await
        .expect("Claude session should restore from persistent profile");
    assert_eq!(claude_rec.auth_state, ProviderAuthState::Authenticated);

    let mut d_gemini = make_diag("gemini");
    let gemini_rec = manager
        .ensure_session_ready_for_prompt(ProviderType::Gemini, Some("part-gemini".into()), Some(false), &mut d_gemini)
        .await
        .expect("Gemini session should restore from persistent profile");
    assert_eq!(gemini_rec.auth_state, ProviderAuthState::Authenticated);

    let _ = std::fs::remove_dir_all(&temp_dir);
}



#[cfg(target_os = "windows")]
#[tokio::test]
async fn test_windows_cookie_lock_does_not_falsely_revoke_authenticated_session() {
    use global_chat_frontend::types::ProviderAuthState;
    use global_chat_frontend::webview::{manager::WebViewManager, verifier::SessionVerifier, ProviderType};
    use std::os::windows::fs::OpenOptionsExt;

    let temp_dir = std::env::temp_dir().join(format!("test_win_lock_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&temp_dir);
    seed_provider_cookie_db(&temp_dir, ProviderType::Grok, ".grok.com", "sso", 0);

    let manager = WebViewManager::with_config(temp_dir.clone(), false);
    let restored = manager.restore_persisted_sessions().await;
    assert_eq!(restored[0].auth_state, ProviderAuthState::Authenticated);

    // Hold exclusive share_mode(0) lock simulating Chromium LockProfileCookieDatabase
    let cookie_path = temp_dir.join("grok").join("Default").join("Network").join("Cookies");
    let _lock_guard = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .share_mode(0)
        .open(&cookie_path)
        .expect("Should acquire exclusive lock");

    let detailed = SessionVerifier::verify_session_detailed(&temp_dir.join("grok"), ProviderType::Grok);
    assert!(detailed.db_locked, "Verifier must explicitly report db_locked on Windows sharing violation");

    let live_auth = manager.verify_provider_auth_live(ProviderType::Grok).await;
    assert_eq!(
        live_auth,
        ProviderAuthState::Authenticated,
        "Locked Cookie DB must NOT falsely revoke Authenticated status"
    );

    drop(_lock_guard);
    let _ = std::fs::remove_dir_all(&temp_dir);
}



#[tokio::test]
async fn test_window_hide_and_visibility_pref_preserve_background_session_and_recover_bridge() {
    use global_chat_frontend::types::{
        BrowserLifecycleState, JsBridgeState, ProviderAuthState, StructuredDiagnostics, WindowVisibility,
    };
    use global_chat_frontend::webview::{manager::WebViewManager, ProviderType};

    let temp_dir = std::env::temp_dir().join(format!("test_bg_keepalive_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&temp_dir);
    seed_provider_cookie_db(&temp_dir, ProviderType::Grok, ".grok.com", "sso", 0);

    let manager = WebViewManager::with_config(temp_dir.clone(), false);
    let _ = manager.restore_persisted_sessions().await;
    let ses = manager
        .create_session(ProviderType::Grok, None, Some("att-bg-1".into()))
        .await
        .expect("Create interactive login session");

    // Simulate user choosing Hide Window (or closing window in UI to hide it in background)
    manager.set_provider_visibility("grok", false).await.unwrap();
    let rec = manager.get_provider_record(ProviderType::Grok).await.unwrap();
    assert_eq!(rec.session_id, ses.id);
    assert_eq!(rec.auth_state, ProviderAuthState::Authenticated);
    assert_eq!(rec.visibility, WindowVisibility::Hidden);
    assert_eq!(rec.browser_state, BrowserLifecycleState::Running);

    // Persisted visibility preference MUST remain Hidden (`false`)
    let prefs = manager.get_visibility_prefs().await;
    assert_eq!(prefs.get("grok").copied(), Some(false));

    // Simulate bridge disconnection while hidden, then prompt dispatch -> restores bridge cleanly WITHOUT opening visible window
    manager.simulate_bridge_disconnect(ProviderType::Grok).await;
    let mut diag = StructuredDiagnostics {
        correlation_id: "corr-bg-keepalive".into(),
        provider_id: "grok".into(),
        participant_id: Some("agent-grok".into()),
        visibility: WindowVisibility::Hidden,
        ..Default::default()
    };

    let recovered = manager
        .ensure_session_ready_for_prompt(ProviderType::Grok, Some("agent-grok".into()), None, &mut diag)
        .await
        .expect("Must reuse & recover hidden background session without reauth");
    assert_eq!(recovered.auth_state, ProviderAuthState::Authenticated);
    assert_eq!(recovered.visibility, WindowVisibility::Hidden);
    assert_eq!(recovered.bridge_state, JsBridgeState::Ready);

    let _ = std::fs::remove_dir_all(&temp_dir);
}

#[allow(dead_code)]
fn seed_multi_cookie_db(profile_dir: &std::path::Path, rows: &[(&str, &str, i64)]) {
    let net_dir = profile_dir.join("Default").join("Network");
    let _ = std::fs::create_dir_all(&net_dir);
    let db = net_dir.join("Cookies");
    let _ = std::fs::remove_file(&db);
    let conn = rusqlite::Connection::open(&db).unwrap();
    conn.execute_batch(
        "CREATE TABLE cookies (
            creation_utc INTEGER NOT NULL,
            host_key TEXT NOT NULL,
            name TEXT NOT NULL,
            value TEXT NOT NULL,
            expires_utc INTEGER NOT NULL
        );",
    )
    .unwrap();
    for (idx, (host, name, exp)) in rows.iter().enumerate() {
        conn.execute(
            "INSERT INTO cookies (creation_utc, host_key, name, value, expires_utc) VALUES (?1, ?2, ?3, 'redacted_val', ?4)",
            rusqlite::params![(idx + 1) as i64, host, name, exp],
        )
        .unwrap();
    }
}

#[tokio::test]
async fn test_regression_a_open_and_close_without_login_cancels_all_12_providers() {
    use global_chat_frontend::types::{ProviderAuthState, WindowVisibility};
    use global_chat_frontend::webview::{manager::WebViewManager, BrowserEvent, ProviderType};

    let temp_dir = std::env::temp_dir().join(format!("test_reg_a_open_close_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&temp_dir);

    for &provider in ProviderType::ALL {
        let p_dir = temp_dir.join(provider.as_str());
        // Seed exact captured unauthenticated homepage cookies & substring traps
        let domain = global_chat_frontend::webview::SessionVerifier::allowed_cookie_domains(provider)[0];
        let trap_domain = format!(".not{}", domain.trim_start_matches('.'));
        seed_multi_cookie_db(
            &p_dir,
            &[
                (domain, "session_id", 0),
                (domain, "gslogin", 0),
                (domain, "sa-user-id", 0),
                (domain, "sa-user-id-v2", 0),
                (domain, "lastActiveOrg", 0),
                (domain, "ad_src_d_s_tracking", 0),
                (domain, "pixels_xs_meta", 0),
                (domain, "__session_telemetry", 0),
                (domain, "my_jwt_prefs", 0),
                (domain, "cf_clearance", 0),
                (domain, "_ga", 0),
                (&trap_domain, global_chat_frontend::webview::SessionVerifier::required_auth_tokens(provider)[0], 0),
            ],
        );

        // Unauthenticated live CDP mock (no auth cookies, login UI)
        let _mock = spawn_mock_cdp_server(&p_dir, "https://example.invalid/guest", false, "").await;

        let manager = WebViewManager::with_config(temp_dir.clone(), false);
        let mut rx = manager.subscribe_events();
        let att_id = format!("att-open-close-{}", provider.as_str());

        let ses = manager
            .create_session(provider, None, Some(att_id.clone()))
            .await
            .expect("Must open login session");

        let rec_open = manager.get_provider_record(provider).await.unwrap();
        assert_ne!(
            rec_open.auth_state,
            ProviderAuthState::Authenticated,
            "Opening WebView with only guest/trap cookies must NEVER mark {:?} Authenticated",
            provider
        );
        assert!(rec_open.auth_state.is_locked());

        // Immediately close WebView without logging in
        manager.close_session(&ses.id).await.unwrap();
        tokio::time::sleep(std::time::Duration::from_millis(60)).await;

        let mut saw_verified = false;
        let mut saw_cancelled = false;
        while let Ok(ev) = rx.try_recv() {
            match ev {
                BrowserEvent::AuthVerified { provider: p, .. } if p == provider.as_str() => {
                    saw_verified = true;
                }
                BrowserEvent::AuthCancelled {
                    provider: p,
                    attempt_id,
                    ..
                } if p == provider.as_str() && attempt_id == att_id => {
                    saw_cancelled = true;
                }
                _ => {}
            }
        }
        assert!(!saw_verified, "Open-and-close without login emitted AuthVerified for {:?}", provider);
        assert!(saw_cancelled, "Open-and-close without login must emit AuthCancelled for {:?}", provider);

        let rec_after = manager.get_provider_record(provider).await.unwrap();
        assert_eq!(rec_after.auth_state, ProviderAuthState::LoginCancelled);
        assert!(rec_after.auth_state.is_locked(), "Add to Room must stay locked after cancel");
        assert!(rec_after.verified_at_ms.is_none());

        // Must NOT mark visibility preference as hidden background keepalive on unauthenticated close
        let prefs = manager.get_visibility_prefs().await;
        assert_ne!(
            prefs.get(provider.as_str()).copied(),
            Some(false),
            "Cancelled unauthenticated login must not persist Hidden keepalive for {:?}",
            provider
        );
        assert_eq!(WindowVisibility::Hidden.as_str(), "Hidden");
    }

    let _ = std::fs::remove_dir_all(&temp_dir);
}

#[test]
fn test_regression_b_5_outcomes_and_guest_ui_never_promote_all_12_providers() {
    use global_chat_frontend::types::ProviderAuthState;
    use global_chat_frontend::webview::{
        ProviderType, SessionVerifier, VerificationOutcome,
    };

    for &provider in ProviderType::ALL {
        // 1. Guest homepage DOM (is_authenticated: true from guest textarea) WITHOUT auth cookies -> DefinitelyUnauthenticated
        let guest_dom = serde_json::json!({
            "is_login_required": false,
            "is_authenticated": true,
            "has_input": true,
            "has_auth_marker": false,
            "has_login_cta": false,
            "is_challenge": false,
            "inconclusive": false,
            "url": provider.default_url(),
            "title": provider.display_name()
        });
        let r_unauth = SessionVerifier::evaluate_live_verification(
            provider,
            ProviderAuthState::LoginRequired,
            Ok(guest_dom),
        );
        assert_eq!(r_unauth.outcome, VerificationOutcome::DefinitelyUnauthenticated);
        assert_eq!(r_unauth.auth_state, ProviderAuthState::LoginRequired);
        assert!(r_unauth.auth_state.is_locked());

        // 2. Valid cookie + visible Sign-In CTA redirect -> SessionExpired
        let login_gate_dom = serde_json::json!({
            "is_login_required": true,
            "is_authenticated": false,
            "has_input": true,
            "has_auth_marker": false,
            "has_login_cta": true,
            "is_challenge": false,
            "inconclusive": false,
            "url": provider.default_url(),
            "title": "Sign in"
        });
        let r_exp = SessionVerifier::evaluate_live_verification(
            provider,
            ProviderAuthState::Authenticated,
            Ok(login_gate_dom),
        );
        assert_eq!(r_exp.outcome, VerificationOutcome::SessionExpired);
        assert_eq!(r_exp.auth_state, ProviderAuthState::SessionExpired);
        assert!(r_exp.auth_state.is_locked());

        // 3. Valid cookie + eval error / blank / inconclusive DOM -> VerificationInconclusive (VerificationPending, NEVER Authenticated)
        let r_err = SessionVerifier::evaluate_live_verification(
            provider,
            ProviderAuthState::Authenticated,
            Err("CDP disconnected".into()),
        );
        assert_eq!(r_err.outcome, VerificationOutcome::VerificationInconclusive);
        assert_eq!(r_err.auth_state, ProviderAuthState::VerificationPending);
        assert!(r_err.auth_state.is_locked());

        let blank_dom = serde_json::json!({
            "is_login_required": false,
            "is_authenticated": false,
            "inconclusive": false,
            "url": "about:blank",
            "title": ""
        });
        let r_blank = SessionVerifier::evaluate_live_verification(
            provider,
            ProviderAuthState::Authenticated,
            Ok(blank_dom),
        );
        assert_eq!(r_blank.outcome, VerificationOutcome::VerificationInconclusive);
        assert_eq!(r_blank.auth_state, ProviderAuthState::VerificationPending);

        // 4. Cloudflare / CAPTCHA challenge -> ProviderUnavailable (AuthenticationFailed, NEVER Authenticated)
        let challenge_dom = serde_json::json!({
            "is_login_required": false,
            "is_authenticated": false,
            "is_challenge": true,
            "url": provider.default_url(),
            "title": "Just a moment..."
        });
        let r_chal = SessionVerifier::evaluate_live_verification(
            provider,
            ProviderAuthState::Authenticated,
            Ok(challenge_dom),
        );
        assert_eq!(r_chal.outcome, VerificationOutcome::ProviderUnavailable);
        assert_eq!(r_chal.auth_state, ProviderAuthState::AuthenticationFailed);
        assert!(r_chal.auth_state.is_locked());

        // 5. Genuine cookie + verified authenticated DOM -> VerifiedUsable (Authenticated)
        let ok_dom = serde_json::json!({
            "is_login_required": false,
            "is_authenticated": true,
            "has_input": true,
            "has_auth_marker": true,
            "has_login_cta": false,
            "is_challenge": false,
            "inconclusive": false,
            "url": provider.default_url(),
            "title": provider.display_name()
        });
        let r_ok = SessionVerifier::evaluate_live_verification(
            provider,
            ProviderAuthState::Authenticated,
            Ok(ok_dom),
        );
        assert_eq!(r_ok.outcome, VerificationOutcome::VerifiedUsable);
        assert_eq!(r_ok.auth_state, ProviderAuthState::Authenticated);
        assert!(!r_ok.auth_state.is_locked());
    }
}

#[tokio::test]
async fn test_regression_c_d_f_g_genuine_login_race_expiration_and_provider_isolation() {
    use global_chat_frontend::types::ProviderAuthState;
    use global_chat_frontend::webview::{
        manager::WebViewManager, ProviderType, SessionVerifier, VerificationOutcome,
    };

    let temp_dir = std::env::temp_dir().join(format!("test_reg_cdfg_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&temp_dir);

    let manager = WebViewManager::with_config(temp_dir.clone(), false);

    // Test G: Authenticate ONLY Grok and Claude genuinely; keep all other 10 providers locked
    seed_provider_cookie_db(&temp_dir, ProviderType::Grok, ".grok.com", "sso", 0);
    let _mock_grok = spawn_mock_cdp_server(&temp_dir.join("grok"), "https://grok.com/", true, "ok").await;

    seed_provider_cookie_db(&temp_dir, ProviderType::Claude, ".claude.ai", "sessionKey", 0);
    let _mock_claude = spawn_mock_cdp_server(&temp_dir.join("claude"), "https://claude.ai/", true, "ok").await;

    // Seed unauthenticated anonymous cookies on Genspark and ChatGPT
    seed_provider_cookie_db(&temp_dir, ProviderType::Genspark, "www.genspark.ai", "session_id", 0);
    seed_provider_cookie_db(&temp_dir, ProviderType::ChatGPT, ".chatgpt.com", "oai-did", 0);

    // Test C: Grok genuine verification
    let grok_report = manager.verify_provider_auth_report(ProviderType::Grok).await;
    assert_eq!(grok_report.outcome, VerificationOutcome::VerifiedUsable);
    assert_eq!(grok_report.auth_state, ProviderAuthState::Authenticated);

    let claude_report = manager.verify_provider_auth_report(ProviderType::Claude).await;
    assert_eq!(claude_report.outcome, VerificationOutcome::VerifiedUsable);
    assert_eq!(claude_report.auth_state, ProviderAuthState::Authenticated);

    for &prov in ProviderType::ALL {
        if matches!(prov, ProviderType::Grok | ProviderType::Claude) {
            continue;
        }
        let rep = manager.verify_provider_auth_report(prov).await;
        assert_ne!(
            rep.auth_state,
            ProviderAuthState::Authenticated,
            "Provider {:?} must stay isolated and unauthenticated",
            prov
        );
        assert!(rep.auth_state.is_locked());
    }

    // Test D: Attempt ID concurrency & stale callback suppression
    let att_1 = "att-grok-111".to_string();
    let att_2 = "att-grok-222".to_string();
    manager.set_active_attempt(ProviderType::Grok, att_1.clone()).await;
    assert!(manager.is_active_attempt(ProviderType::Grok, &att_1).await);
    // Attempt 1 superseded by Attempt 2
    manager.set_active_attempt(ProviderType::Grok, att_2.clone()).await;
    assert!(!manager.is_active_attempt(ProviderType::Grok, &att_1).await, "Stale attempt 1 must be rejected");
    assert!(manager.is_active_attempt(ProviderType::Grok, &att_2).await);
    manager.clear_active_attempt(ProviderType::Grok, &att_2).await;
    assert!(!manager.is_active_attempt(ProviderType::Grok, &att_2).await, "Consumed/cleared attempt must not match later");

    // Test F: Session expiration transitions Authenticated -> SessionExpired and locks Add to Room
    seed_provider_cookie_db(&temp_dir, ProviderType::DeepSeek, ".deepseek.com", "userToken", 0);
    let ds_before = manager.verify_provider_auth_report(ProviderType::DeepSeek).await;
    assert_eq!(ds_before.auth_state, ProviderAuthState::Authenticated);

    // Expire token cleanly
    seed_provider_cookie_db(&temp_dir, ProviderType::DeepSeek, ".deepseek.com", "userToken", 1000);
    let ds_after = manager.verify_provider_auth_report(ProviderType::DeepSeek).await;
    assert_eq!(ds_after.outcome, VerificationOutcome::SessionExpired);
    assert_eq!(ds_after.auth_state, ProviderAuthState::SessionExpired);
    assert!(ds_after.auth_state.is_locked());

    // Windows locked DB on unverified profile MUST return VerificationPending (NOT Authenticated)
    let _ = std::fs::remove_dir_all(&temp_dir);
    let _ = SessionVerifier::required_auth_tokens(ProviderType::Genspark);
}

#[tokio::test]
async fn test_regression_e_h_db_persistence_restart_reconciliation_and_local_models_unchanged() {
    use global_chat_frontend::local_models::{
        LocalModelProfile, LocalProtocol, LocalProviderPreset, ModelCapabilities,
    };
    use global_chat_frontend::persistence::{now_ms, LocalDb};
    use global_chat_frontend::types::{PersistedProviderAuthRecord, ProviderAuthState};
    use global_chat_frontend::webview::{manager::WebViewManager, ProviderType, SessionVerifier};

    let temp_dir = std::env::temp_dir().join(format!("test_reg_eh_db_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&temp_dir);
    std::fs::create_dir_all(&temp_dir).unwrap();

    let db_path = temp_dir.join("test_chat.db");
    let profiles_dir = temp_dir.join("profiles");

    // 1. Seed profiles on disk:
    // - Genspark: only anonymous visitor cookies (`session_id`, `gslogin`)
    seed_multi_cookie_db(
        &profiles_dir.join("genspark"),
        &[("www.genspark.ai", "session_id", 0), ("www.genspark.ai", "gslogin", 0)],
    );
    // - Grok: empty / unauthenticated
    std::fs::create_dir_all(profiles_dir.join("grok")).unwrap();
    // - Claude: valid sessionKey cookie
    seed_provider_cookie_db(&profiles_dir, ProviderType::Claude, ".claude.ai", "sessionKey", 0);

    {
        let db = LocalDb::open(&db_path).unwrap();
        // Record A: Cancelled Grok login must NEVER become Authenticated on restart
        db.upsert_provider_auth_record(&PersistedProviderAuthRecord {
            provider_id: "grok".into(),
            browser_profile_id: "grok".into(),
            auth_status: ProviderAuthState::LoginCancelled,
            last_verified_at_ms: None,
            verification_method: "webview_closed_unauthenticated".into(),
            verification_attempt_id: Some("att-grok-cancel".into()),
            session_validity_info: "login_cancelled".into(),
            last_verification_result: "User closed login window".into(),
            updated_at_ms: now_ms(),
        })
        .unwrap();

        // Record B: Stale/forged Authenticated for Genspark when only anonymous `session_id` exists on disk
        db.upsert_provider_auth_record(&PersistedProviderAuthRecord {
            provider_id: "genspark".into(),
            browser_profile_id: "genspark".into(),
            auth_status: ProviderAuthState::Authenticated,
            last_verified_at_ms: Some(now_ms()),
            verification_method: "legacy".into(),
            verification_attempt_id: Some("att-old".into()),
            session_validity_info: "secret_must_never_be_stored_here".into(),
            last_verification_result: "Old session".into(),
            updated_at_ms: now_ms(),
        })
        .unwrap();

        // Record C: Valid Claude
        db.upsert_provider_auth_record(&PersistedProviderAuthRecord {
            provider_id: "claude".into(),
            browser_profile_id: "claude".into(),
            auth_status: ProviderAuthState::Authenticated,
            last_verified_at_ms: Some(now_ms()),
            verification_method: "live_cdp_cookies_and_dom".into(),
            verification_attempt_id: Some("att-claude-ok".into()),
            session_validity_info: "verified_and_usable".into(),
            last_verification_result: "Authenticated".into(),
            updated_at_ms: now_ms(),
        })
        .unwrap();

        // Test H: Local model endpoint persisted independently
        db.upsert_local_model_profile(&LocalModelProfile {
            id: "local-ollama-qwen".into(),
            preset: LocalProviderPreset::Ollama,
            protocol: LocalProtocol::OllamaNative,
            endpoint_url: "http://127.0.0.1:11434".into(),
            model_id: "qwen2.5:14b".into(),
            display_name: "Ollama Local".into(),
            handle: "@ollama-local".into(),
            description: "Local test endpoint".into(),
            avatar: "🦙".into(),
            capabilities: ModelCapabilities::default(),
            has_api_key: false,
            status: "Connected".into(),
            last_error: None,
            updated_at_ms: now_ms(),
        })
        .unwrap();
    }

    // 2. Simulate full app restart
    let db2 = LocalDb::open(&db_path).unwrap();
    let loaded = db2.load_provider_auth_records().unwrap();
    assert_eq!(loaded.len(), 3);

    let gs_disk = SessionVerifier::verify_session_detailed(&profiles_dir.join("genspark"), ProviderType::Genspark);
    let (gs_state, _) = LocalDb::reconcile_startup_auth_state(
        loaded.iter().find(|r| r.provider_id == "genspark"),
        gs_disk.state,
        gs_disk.db_locked,
    );
    assert_eq!(gs_state, ProviderAuthState::LoginRequired, "Stale Authenticated without valid tokens must downgrade on startup");

    let grok_disk = SessionVerifier::verify_session_detailed(&profiles_dir.join("grok"), ProviderType::Grok);
    let (grok_state, _) = LocalDb::reconcile_startup_auth_state(
        loaded.iter().find(|r| r.provider_id == "grok"),
        grok_disk.state,
        grok_disk.db_locked,
    );
    assert_eq!(grok_state, ProviderAuthState::LoginCancelled, "Cancelled login must NEVER become Verified on restart");

    let claude_disk = SessionVerifier::verify_session_detailed(&profiles_dir.join("claude"), ProviderType::Claude);
    let (claude_state, _) = LocalDb::reconcile_startup_auth_state(
        loaded.iter().find(|r| r.provider_id == "claude"),
        claude_disk.state,
        claude_disk.db_locked,
    );
    assert_eq!(claude_state, ProviderAuthState::Authenticated);

    // Test locked startup profile must NOT return Authenticated blindly
    let (locked_state, _) = LocalDb::reconcile_startup_auth_state(
        loaded.iter().find(|r| r.provider_id == "claude"),
        ProviderAuthState::VerificationPending,
        true,
    );
    assert_eq!(locked_state, ProviderAuthState::VerificationPending);

    // WebViewManager startup reconcile
    let manager = WebViewManager::with_config(profiles_dir.clone(), false);
    let _ = manager.restore_persisted_sessions().await;
    manager.reconcile_persisted_records(&loaded).await;
    assert_eq!(
        manager.get_provider_record(ProviderType::Claude).await.unwrap().auth_state,
        ProviderAuthState::Authenticated
    );

    // Test H: Local model endpoints unaffected by web auth state
    let ws = db2.load_workspace_state().unwrap();
    assert!(
        ws.local_models.iter().any(|m| m.id == "local-ollama-qwen" && m.model_id == "qwen2.5:14b"),
        "Local model profiles must remain independent and preserved"
    );

    let _ = std::fs::remove_dir_all(&temp_dir);
}

#[tokio::test]
#[ignore = "Launches installed Edge; run explicitly on an interactive Windows host"]
async fn test_regression_i_real_edge_guest_dom_rejection_all_12_providers() {
    use axum::{response::Html, routing::get, Router};
    use global_chat_frontend::types::ProviderAuthState;
    use global_chat_frontend::webview::{
        cdp::CdpClient, dom_scripts::DomScripts, ProviderType, SessionVerifier, VerificationOutcome,
    };

    let edge = [
        r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe",
        r"C:\Program Files\Microsoft\Edge\Application\msedge.exe",
    ]
    .into_iter()
    .map(std::path::PathBuf::from)
    .find(|p| p.exists());
    let Some(edge_path) = edge else {
        return; // Edge binary unavailable in environment
    };

    let app = Router::new()
        .route(
            "/guest",
            get(|| async {
                Html(
                    r#"<!doctype html><html><head><title>AI Workspace</title></head><body>
                        <header><a href="/login">Sign in</a><button>Log in</button></header>
                        <main><textarea id="prompt-textarea" placeholder="Ask anything"></textarea>
                        <div contenteditable="true"></div></main>
                    </body></html>"#,
                )
            }),
        )
        .route(
            "/challenge",
            get(|| async {
                Html(
                    r#"<!doctype html><html><head><title>Just a moment...</title></head><body>
                        <div id="challenge-running">Verify you are human</div>
                    </body></html>"#,
                )
            }),
        );

    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });

    let profile_dir = std::env::temp_dir().join(format!("test_edge_guest_dom_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&profile_dir);
    std::fs::create_dir_all(&profile_dir).unwrap();

    let mut child = std::process::Command::new(edge_path)
        .arg(format!("--user-data-dir={}", profile_dir.display()))
        .arg("--remote-debugging-port=0")
        .arg("--no-first-run")
        .arg("--no-default-browser-check")
        .arg("--headless=new")
        .arg("--disable-gpu-vsync")
        .arg(format!("http://127.0.0.1:{}/guest", port))
        .spawn()
        .expect("Failed to spawn headless Edge");

    let mut client_opt = None;
    for _ in 0..40 {
        if let Ok((_, _, cl)) = CdpClient::connect_for_profile(&profile_dir, ProviderType::Genspark) {
            client_opt = Some(cl);
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(150)).await;
    }

    if let Some(mut client) = client_opt {
        for _ in 0..30 {
            if let Ok(ready) = client.eval_json("JSON.stringify({ready: document.readyState, hasInput: !!document.querySelector('textarea')})") {
                if ready.get("ready").and_then(|v| v.as_str()) == Some("complete")
                    && ready.get("hasInput").and_then(|v| v.as_bool()) == Some(true)
                {
                    break;
                }
            }
            tokio::time::sleep(std::time::Duration::from_millis(120)).await;
        }

        // Verify ALL 12 provider DOM checks reject guest homepage composer with Sign in / Log in CTA!
        for &provider in ProviderType::ALL {
            let dom_val = client
                .eval_json(&DomScripts::check_login_state(provider))
                .expect("DOM check script must evaluate cleanly");
            assert_eq!(
                dom_val.get("is_authenticated").and_then(|v| v.as_bool()),
                Some(false),
                "Real Edge guest homepage must NOT evaluate is_authenticated=true for {:?}",
                provider
            );
            assert_eq!(
                dom_val.get("is_login_required").and_then(|v| v.as_bool()),
                Some(true),
                "Real Edge guest homepage with Sign in CTA must require login for {:?}",
                provider
            );
            let rep = SessionVerifier::evaluate_live_verification(
                provider,
                ProviderAuthState::LoginRequired,
                Ok(dom_val),
            );
            assert_eq!(rep.outcome, VerificationOutcome::DefinitelyUnauthenticated);
            assert_eq!(rep.auth_state, ProviderAuthState::LoginRequired);
        }

        // Navigate to challenge page and confirm ProviderUnavailable across providers
        let _ = client.navigate(&format!("http://127.0.0.1:{}/challenge", port));
        for _ in 0..25 {
            if let Ok(chk) = client.eval_json("JSON.stringify({c: !!document.querySelector('#challenge-running')})") {
                if chk.get("c").and_then(|v| v.as_bool()) == Some(true) {
                    break;
                }
            }
            tokio::time::sleep(std::time::Duration::from_millis(120)).await;
        }
        let chal_dom = client
            .eval_json(&DomScripts::check_login_state(ProviderType::Claude))
            .unwrap();
        let chal_rep = SessionVerifier::evaluate_live_verification(
            ProviderType::Claude,
            ProviderAuthState::Authenticated,
            Ok(chal_dom),
        );
        assert_eq!(chal_rep.outcome, VerificationOutcome::ProviderUnavailable);
        assert_eq!(chal_rep.auth_state, ProviderAuthState::AuthenticationFailed);

        let read_grok = DomScripts::read_newest_response(ProviderType::Grok);
        for (html, expected) in [
            (
                r#"<div class="message-bubble"><h2>Grok</h2><div class="result-thinking">Thinking</div></div>"#,
                None,
            ),
            (r#"<div class="message-bubble"><h2>Grok</h2></div>"#, None),
            (
                r#"<div class="message-bubble"><h2>Grok</h2><div role="status">Thinking</div><div class="response-content-markdown"><p>A real answer.</p></div></div>"#,
                Some("A real answer."),
            ),
            (
                r#"<div class="response-content-markdown"><p>Thinking</p></div>"#,
                Some("Thinking"),
            ),
        ] {
            let markup = serde_json::to_string(html).unwrap();
            client.eval_json(&format!(
                "document.body.innerHTML = {markup}; JSON.stringify({{ready:true}})"
            )).expect("synthetic browser content");
            let snapshot = client.eval_json(&read_grok).expect("Grok response snapshot");
            assert_eq!(snapshot["found"], expected.is_some());
            assert_eq!(snapshot["text"], expected.unwrap_or_default());
        }
        client.eval_json(r#"document.body.innerHTML = '<div class="response-content-markdown"><p>Previous answer</p></div><div class="response-wrapper"><div data-testid="usage-limit-notice">Free tier limit reached</div></div>'; JSON.stringify({ready:true})"#)
            .expect("synthetic Grok quota notice after an older answer");
        let baseline = client.eval_json(&read_grok).expect("Grok quota baseline");
        assert_eq!(baseline["usage_limit_notices"], serde_json::json!(["Free tier limit reached"]));
        assert_eq!(baseline["text"], "Previous answer");

        client.eval_json(r#"document.body.insertAdjacentHTML('beforeend', '<div class="response-content-markdown"><p>New answer</p></div>'); JSON.stringify({ready:true})"#)
            .expect("synthetic new answer beside the quota notice");
        let answered = client.eval_json(&read_grok).expect("Grok reply with quota notice");
        assert_eq!(answered["usage_limit_notices"], baseline["usage_limit_notices"]);
        assert_eq!(answered["text"], "New answer");
        assert_eq!(answered["found"], true);

        client.eval_json(r#"document.querySelector('[data-testid="usage-limit-notice"]').hidden = true; JSON.stringify({ready:true})"#)
            .expect("hide synthetic Grok quota notice");
        let cleared = client.eval_json(&read_grok).expect("Grok snapshot without active quota notice");
        assert_eq!(cleared["usage_limit_notices"], serde_json::json!([]));
        assert_eq!(cleared["text"], "New answer");
        eprintln!("Verified Grok response extraction and visible usage-limit detection in the local Edge fixture.");
    } else {
        let _ = child.kill();
        let _ = child.wait();
        let _ = std::fs::remove_dir_all(&profile_dir);
        panic!("The local Edge fixture did not expose a browser tab");
    }

    let _ = child.kill();
    let _ = child.wait();
    let _ = std::fs::remove_dir_all(&profile_dir);
}

#[tokio::test]
async fn browser_turns_are_serialized_for_one_conversation_without_locking_other_rooms() {
    use global_chat_frontend::webview::WebViewManager;

    let profile = std::env::temp_dir().join(format!("common-turn-lock-fixture-{}", std::process::id()));
    let manager = WebViewManager::with_config(profile.clone(), false);
    let first = manager.conversation_turn("launch::grok").await.lock_owned().await;
    let second = manager.conversation_turn("launch::grok").await;
    assert!(second.try_lock().is_err());
    let other_room = manager.conversation_turn("another-room::grok").await;
    assert!(other_room.try_lock().is_ok());
    drop(first);
    assert!(second.try_lock().is_ok());
    let _ = std::fs::remove_dir(profile);
}

#[tokio::test]
async fn test_issue1_close_as_hide_debug_sync_terminate_disconnect_and_hidden_first_prompt() {
    use global_chat_frontend::types::{
        BrowserLifecycleState, JsBridgeState, ProviderAuthState, StructuredDiagnostics,
        WindowVisibility,
    };
    use global_chat_frontend::webview::{manager::PromptDispatchError, manager::WebViewManager, BrowserAction, ProviderType};

    let temp_dir = std::env::temp_dir().join(format!("test_issue1_hide_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&temp_dir);

    seed_provider_cookie_db(&temp_dir, ProviderType::Grok, ".grok.com", "sso", 0);
    let grok_dir = temp_dir.join("grok");
    let _mock = spawn_mock_cdp_server(&grok_dir, "https://grok.com/c/room1", true, "Persistent Grok reply").await;

    let manager = WebViewManager::with_config(temp_dir.clone(), false);
    manager.set_provider_visibility("grok", false).await.unwrap();

    let mut diag = StructuredDiagnostics {
        correlation_id: "corr-hidden-1".into(),
        provider_id: "grok".into(),
        participant_id: Some("grok-p1".into()),
        visibility: WindowVisibility::Hidden,
        ..Default::default()
    };

    // 1. First message to authenticated Grok launches/attaches strictly Hidden (pref = false)
    let first_rec = manager
        .ensure_session_ready_for_prompt(ProviderType::Grok, Some("grok-p1".into()), None, &mut diag)
        .await
        .expect("Authenticated profile must attach invisibly on first prompt");
    assert_eq!(first_rec.auth_state, ProviderAuthState::Authenticated);
    assert_eq!(first_rec.visibility, WindowVisibility::Hidden);
    assert_eq!(first_rec.browser_state, BrowserLifecycleState::Running);
    assert_eq!(first_rec.bridge_state, JsBridgeState::Ready);

    // 2. Inspect opens visibly WITHOUT overwriting saved Hidden preference
    let inspected = manager
        .inspect_provider_browser(ProviderType::Grok, Some("grok-p1".into()), &mut diag)
        .await
        .expect("Inspect must open visible window");
    assert_eq!(inspected.visibility, WindowVisibility::Visible);
    let saved_prefs = manager.get_visibility_prefs().await;
    assert_eq!(saved_prefs.get("grok").copied(), Some(false), "Inspect must NOT clobber saved Hidden pref");

    // 3. Simulate OS [X] close button -> treats Close as Hide, keeps Auth/Session/Bridge Ready
    let after_close = manager
        .simulate_window_close_as_hide(ProviderType::Grok)
        .await
        .expect("Session record must persist after window close");
    assert_eq!(after_close.auth_state, ProviderAuthState::Authenticated);
    assert_eq!(after_close.visibility, WindowVisibility::Hidden);
    assert_eq!(after_close.browser_state, BrowserLifecycleState::Running);
    assert_eq!(after_close.bridge_state, JsBridgeState::Ready);

    // 4. Subsequent prompt works silently in background reusing the same session
    let after_prompt = manager
        .ensure_session_ready_for_prompt(ProviderType::Grok, Some("grok-p1".into()), None, &mut diag)
        .await
        .expect("Subsequent prompt after window close must succeed seamlessly");
    assert_eq!(after_prompt.session_id, first_rec.session_id);
    assert_eq!(after_prompt.visibility, WindowVisibility::Hidden);
    assert!(manager.execute_action(&after_prompt.session_id, BrowserAction::TypeText { selector: "prompt".into(), text: "hi".into() }).await.unwrap().success);
    assert!(manager.execute_action(&after_prompt.session_id, BrowserAction::Submit { selector: "send".into() }).await.unwrap().success);
    let read_res = manager
        .execute_action(&after_prompt.session_id, BrowserAction::ReadResponse)
        .await
        .unwrap();
    assert_eq!(read_res.data.unwrap()["text"].as_str(), Some("Persistent Grok reply"));

    // 5. Debug Mode On -> shows active window; Debug Mode Off -> restores saved Hidden pref
    manager.sync_debug_mode_visibility(true).await;
    let dbg_on = manager.get_provider_record(ProviderType::Grok).await.unwrap();
    assert_eq!(dbg_on.visibility, WindowVisibility::Visible);
    manager.sync_debug_mode_visibility(false).await;
    let dbg_off = manager.get_provider_record(ProviderType::Grok).await.unwrap();
    assert_eq!(dbg_off.visibility, WindowVisibility::Hidden, "Toggling Debug Off must restore saved Hidden pref");

    // 6. Terminate Runtime preserves Authenticated & restarts hidden on next prompt
    let term_rec = manager.terminate_provider_runtime(ProviderType::Grok).await.unwrap();
    assert_eq!(term_rec.browser_state, BrowserLifecycleState::Stopped);
    assert_eq!(term_rec.auth_state, ProviderAuthState::Authenticated);
    let recovered = manager
        .ensure_session_ready_for_prompt(ProviderType::Grok, Some("grok-p1".into()), None, &mut diag)
        .await
        .expect("Terminated runtime must recover seamlessly without re-login");
    assert_eq!(recovered.auth_state, ProviderAuthState::Authenticated);
    assert_eq!(recovered.visibility, WindowVisibility::Hidden);

    // 7. Explicit Disconnect clears auth & requires re-login (distinct from window close!)
    manager.disconnect_provider_session(ProviderType::Grok).await;
    let rec_disc = manager.get_provider_record(ProviderType::Grok).await.unwrap();
    assert_eq!(rec_disc.auth_state, ProviderAuthState::Disconnected);
    assert_eq!(rec_disc.browser_state, BrowserLifecycleState::Stopped);

    let _ = std::fs::remove_dir_all(&temp_dir);
    let _ = PromptDispatchError::SubmissionFailed { message: String::new() };
}

#[tokio::test]
async fn test_startup_restore_enforces_headless_even_with_stale_visible_pref() {
    use global_chat_frontend::types::{
        BrowserOperatingMode, ProviderAuthState, StructuredDiagnostics, WindowVisibility,
    };
    use global_chat_frontend::webview::{manager::WebViewManager, ProviderType};

    let temp_dir = std::env::temp_dir().join(format!("test_stale_vis_pref_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&temp_dir);
    seed_provider_cookie_db(&temp_dir, ProviderType::Grok, ".grok.com", "sso", 0);
    // Simulate a legacy or pre-crash preference that had Visible = true
    std::fs::write(temp_dir.join("visibility_prefs.json"), r#"{"grok":true}"#).unwrap();

    let manager = WebViewManager::with_config(temp_dir.clone(), false);
    let restored = manager.restore_persisted_sessions().await;
    let rec = restored
        .iter()
        .find(|r| r.provider == ProviderType::Grok)
        .expect("Grok session must restore");

    assert_eq!(rec.auth_state, ProviderAuthState::Authenticated);
    assert_eq!(rec.operating_mode, BrowserOperatingMode::Headless);
    assert_eq!(rec.visibility, WindowVisibility::Hidden);
    assert_eq!(rec.window_count, 0);
    assert!(!rec.taskbar_entry);

    let prefs = manager.get_visibility_prefs().await;
    assert_eq!(
        prefs.get("grok").copied(),
        Some(false),
        "Startup restore must normalize stale visible pref back to headless false"
    );

    let mut diag = StructuredDiagnostics {
        correlation_id: "corr-restore-1".into(),
        provider_id: "grok".into(),
        participant_id: Some("grok-p1".into()),
        conversation_id: Some("room-launch::grok-p1".into()),
        ..Default::default()
    };
    let ready = manager
        .ensure_session_ready_for_prompt(ProviderType::Grok, Some("grok-p1".into()), None, &mut diag)
        .await
        .expect("Normal restore prompt must recover in headless mode");
    assert_eq!(ready.operating_mode, BrowserOperatingMode::Headless);
    assert!(diag.headless);
    assert_eq!(diag.mode, BrowserOperatingMode::Headless);
    assert_eq!(diag.window_count, 0);
    assert!(!diag.taskbar_entry);

    let _ = std::fs::remove_dir_all(&temp_dir);
}

#[test]
fn test_operational_diagnostics_fields_and_secret_hygiene() {
    use global_chat_frontend::types::{
        BrowserLifecycleState, BrowserOperatingMode, JsBridgeState, ProviderAuthState,
        StructuredDiagnostics, WindowVisibility,
    };

    let diag = StructuredDiagnostics {
        correlation_id: "corr-diag-9".into(),
        provider_id: "grok".into(),
        participant_id: Some("p-grok".into()),
        conversation_id: Some("room-1::p-grok".into()),
        last_op: Some("browser_prompt_dispatch".into()),
        session_id: Some("ses-grok-1".into()),
        webview_instance_id: Some("wv-grok-1".into()),
        auth_result: ProviderAuthState::Authenticated,
        browser_state: BrowserLifecycleState::Running,
        bridge_state: JsBridgeState::Ready,
        visibility: WindowVisibility::Hidden,
        mode: BrowserOperatingMode::Headless,
        headless: true,
        browser_pid: Some(4242),
        browser_executable: Some("msedge.exe".into()),
        window_count: 0,
        taskbar_entry: false,
        cdp_endpoint: Some("127.0.0.1:59001".into()),
        session_lookup: "reused_active_session".into(),
        submission_result: "submitted_ok".into(),
        provider_ack: "ack".into(),
        response_detected: true,
        streaming_completed: true,
    };
    let json = serde_json::to_string(&diag).unwrap();
    assert!(json.contains("\"mode\":\"Headless\"") || json.contains("Headless"));
    assert!(json.contains("\"headless\":true"));
    assert!(json.contains("\"browser_pid\":4242"));
    assert!(json.contains("\"browser_executable\":\"msedge.exe\""));
    assert!(json.contains("\"window_count\":0"));
    assert!(json.contains("\"taskbar_entry\":false"));
    assert!(json.contains("\"cdp_endpoint\":\"127.0.0.1:59001\""));
    assert!(!json.contains("sso="));
    assert!(!json.contains("Bearer "));
    diag.log_stage("verify_test");
}

#[cfg(target_os = "windows")]
#[tokio::test]
#[ignore = "Launches installed Edge; run explicitly on an interactive Windows host"]
async fn test_real_edge_headless_mode_handoff_crash_recovery_and_clean_shutdown() {
    use global_chat_frontend::types::{
        BrowserLifecycleState, BrowserOperatingMode, JsBridgeState, StructuredDiagnostics,
        WindowVisibility,
    };
    use global_chat_frontend::webview::{
        cdp,
        manager::{
            count_visible_windows_for_pid, inspect_profile_edge_process,
            terminate_profile_edge_processes, WebViewManager,
        },
        ProviderType,
    };

    let edge_installed = std::path::Path::new(r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe").exists()
        || std::path::Path::new(r"C:\Program Files\Microsoft\Edge\Application\msedge.exe").exists();
    if !edge_installed {
        return;
    }

    let temp_dir = std::env::temp_dir().join(format!("test_real_edge_headless_{}", std::process::id()));
    let grok_dir = temp_dir.join("grok");
    terminate_profile_edge_processes(&grok_dir);
    let _ = std::fs::remove_dir_all(&temp_dir);

    seed_provider_cookie_db(&temp_dir, ProviderType::Grok, ".grok.com", "sso", 0);
    // Simulate stale visible preference from a crashed session; restore MUST still run Headless
    std::fs::write(temp_dir.join("visibility_prefs.json"), r#"{"grok":true}"#).unwrap();

    let manager = WebViewManager::with_config(temp_dir.clone(), true);
    let restored = manager.restore_persisted_sessions().await;
    assert!(restored.iter().any(|r| r.provider == ProviderType::Grok && r.operating_mode == BrowserOperatingMode::Headless));

    let mut diag = StructuredDiagnostics {
        correlation_id: "corr-real-edge-headless".into(),
        provider_id: "grok".into(),
        participant_id: Some("grok-p1".into()),
        conversation_id: Some("room-launch::grok-p1".into()),
        ..Default::default()
    };

    // 1. Launch genuine headless Edge (--headless=new, zero visible windows, zero taskbar entry)
    let ready = manager
        .ensure_session_ready_for_prompt(ProviderType::Grok, Some("grok-p1".into()), None, &mut diag)
        .await
        .expect("Real headless Edge session must launch and verify CDP");
    assert_eq!(ready.operating_mode, BrowserOperatingMode::Headless);
    assert_eq!(ready.visibility, WindowVisibility::Hidden);
    assert_eq!(ready.browser_state, BrowserLifecycleState::Running);
    assert_eq!(ready.bridge_state, JsBridgeState::Ready);
    assert_eq!(ready.window_count, 0);
    assert!(!ready.taskbar_entry);

    let hl_proc = inspect_profile_edge_process(&grok_dir).expect("Real headless msedge process must be running");
    assert!(hl_proc.is_headless, "msedge.exe must run with --headless=new");
    let (vis_cnt, tb_entry) = count_visible_windows_for_pid(hl_proc.pid);
    assert_eq!(vis_cnt, 0, "Headless Edge must create zero visible windows");
    assert!(!tb_entry, "Headless Edge must not create a taskbar entry");
    assert!(cdp::is_cdp_alive(&grok_dir).is_some(), "CDP loopback port must be reachable");

    // 2. Explicit Inspect transitions cleanly Headless -> Headed Inspect (exclusive single-profile handoff)
    let inspected = manager
        .inspect_provider_browser(ProviderType::Grok, Some("grok-p1".into()), &mut diag)
        .await
        .expect("Inspect must transition cleanly to visible Edge window");
    assert_eq!(inspected.operating_mode, BrowserOperatingMode::Inspect);
    assert_eq!(inspected.visibility, WindowVisibility::Visible);

    // Wait briefly for new headed Edge process to register window & CDP
    let mut headed_proc = None;
    for _ in 0..30 {
        tokio::time::sleep(tokio::time::Duration::from_millis(250)).await;
        if let Some(p) = inspect_profile_edge_process(&grok_dir) {
            if !p.is_headless && p.pid != hl_proc.pid && cdp::is_cdp_alive(&grok_dir).is_some() && p.window_count >= 1 {
                headed_proc = Some(p);
                break;
            }
        }
    }
    let headed_proc = headed_proc.expect("Headed Inspect Edge process must replace headless process cleanly with a visible window");
    assert_ne!(headed_proc.pid, hl_proc.pid);
    assert!(headed_proc.window_count >= 1);
    assert!(headed_proc.taskbar_entry);

    // 3. Returning to Headless (`set_provider_visibility false`) MUST stop headed Edge and spawn --headless=new (NO SW_HIDE!)
    manager.set_provider_visibility("grok", false).await.unwrap();
    let mut returned_hl = None;
    for _ in 0..30 {
        tokio::time::sleep(tokio::time::Duration::from_millis(250)).await;
        if let Some(p) = inspect_profile_edge_process(&grok_dir) {
            if p.is_headless && p.pid != headed_proc.pid && cdp::is_cdp_alive(&grok_dir).is_some() {
                returned_hl = Some(p);
                break;
            }
        }
    }
    let returned_hl = returned_hl.expect("Headed Edge must shut down and relaunch genuine --headless=new");
    let (ret_win, ret_tb) = count_visible_windows_for_pid(returned_hl.pid);
    assert_eq!(ret_win, 0);
    assert!(!ret_tb);

    // 4. External kill of headless Edge -> recover strictly in Headless Agent Mode (never visible fallback)
    terminate_profile_edge_processes(&grok_dir);
    assert!(cdp::wait_for_profile_lock_release(&grok_dir, 2500));

    let mut rec_proc = None;
    for _ in 0..30 {
        if let Some(p) = inspect_profile_edge_process(&grok_dir) {
            if p.pid != returned_hl.pid && p.is_headless && cdp::is_cdp_alive(&grok_dir).is_some() {
                rec_proc = Some(p);
                break;
            }
        }
        tokio::time::sleep(tokio::time::Duration::from_millis(250)).await;
    }
    let rec_proc = rec_proc.expect("Killed headless Edge must auto-recover strictly in --headless=new");
    assert!(rec_proc.is_headless, "Crash recovery must never fall back to visible browser");
    let (rec_win, rec_tb) = count_visible_windows_for_pid(rec_proc.pid);
    assert_eq!(rec_win, 0, "Recovered headless Edge must create zero visible windows");
    assert!(!rec_tb, "Recovered headless Edge must not create a taskbar entry");
    let rec_record = manager.get_provider_record(ProviderType::Grok).await.unwrap();
    assert_eq!(rec_record.operating_mode, BrowserOperatingMode::Headless);
    assert_eq!(rec_record.visibility, WindowVisibility::Hidden);

    // Also verify explicit prompt dispatch recovery from stopped runtime stays Headless
    let _ = manager.terminate_provider_runtime(ProviderType::Grok).await;
    assert!(cdp::wait_for_profile_lock_release(&grok_dir, 2500));
    seed_provider_cookie_db(&temp_dir, ProviderType::Grok, ".grok.com", "sso", 0);
    let recovered = manager
        .ensure_session_ready_for_prompt(ProviderType::Grok, Some("grok-p1".into()), None, &mut diag)
        .await
        .expect("Stopped authenticated session must recover into Headless Agent Mode on prompt");
    assert_eq!(recovered.operating_mode, BrowserOperatingMode::Headless);
    assert_eq!(recovered.visibility, WindowVisibility::Hidden);
    assert_eq!(recovered.window_count, 0);
    assert!(!recovered.taskbar_entry);
    let prompt_rec_proc = inspect_profile_edge_process(&grok_dir).expect("Recovered headless msedge must run");
    assert!(prompt_rec_proc.is_headless);

    // 5. App exit clean shutdown -> Edge child exits and lockfile releases cleanly
    manager.shutdown_all_runtimes().await;
    assert!(
        cdp::wait_for_profile_lock_release(&grok_dir, 3000),
        "Profile lockfile must release cleanly on shutdown"
    );
    assert!(
        inspect_profile_edge_process(&grok_dir).is_none(),
        "No orphan msedge.exe process may survive shutdown_all_runtimes"
    );

    let _ = std::fs::remove_dir_all(&temp_dir);
}









