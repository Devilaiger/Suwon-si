use global_chat_frontend::webview::{types::ProviderType, manager::WebViewManager, server::start_local_server};
use global_chat_frontend::file_preview::{parse_spreadsheet, validate_image_bytes};

#[test]
fn provider_allowlists_match_authority_not_text() {
    for provider in ProviderType::ALL {
        assert!(provider.is_allowed_url(provider.default_url()));
        for url in ["https://attacker.example/?next=accounts.google.com", "http://accounts.google.com", "javascript:accounts.google.com", "https://claude.ai.attacker.example", "https://claude.ai@attacker.example", "https://claude.ai:444"] {
            assert!(!provider.is_allowed_url(url), "accepted {url}");
        }
    }
}

#[test]
fn rejects_oversized_image_header() {
    let mut bytes = b"\x89PNG\r\n\x1a\n\x00\x00\x00\x0dIHDR".to_vec();
    bytes.extend_from_slice(&100_000u32.to_be_bytes());
    bytes.extend_from_slice(&100_000u32.to_be_bytes());
    bytes.extend_from_slice(&[8,2,0,0,0,0,0,0,0]);
    assert!(validate_image_bytes(&bytes).is_err());
}

#[tokio::test]
async fn host_prefix_origin_and_wrong_port_are_rejected() {
    let dir=std::env::temp_dir().join(format!("gc-security-{}",std::process::id()));
    let token="security-test-token".to_string();
    let handle=start_local_server(WebViewManager::with_config(dir,false),token.clone()).await.unwrap();
    let client=reqwest::Client::new();
    let url=format!("http://127.0.0.1:{}/sessions",handle.port);
    for host in [format!("localhost.attacker.example:{}",handle.port), "127.0.0.1:1".into()] {
        let response=client.get(&url).bearer_auth(&token).header("Host",host).send().await.unwrap();
        assert_eq!(response.status(),reqwest::StatusCode::FORBIDDEN);
    }
    let response=client.get(&url).bearer_auth(&token).header("Origin","https://attacker.example").send().await.unwrap();
    assert_eq!(response.status(),reqwest::StatusCode::FORBIDDEN);
    assert_eq!(client.get(&url).bearer_auth(&token).send().await.unwrap().status(),reqwest::StatusCode::OK);
    handle.shutdown_tx.send(true).unwrap();
}
