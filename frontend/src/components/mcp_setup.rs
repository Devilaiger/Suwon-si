use gpui::{prelude::*, *};
use crate::state::GlobalChatApp;
use crate::theme::*;

pub const CLIENTS: [&str;11] = ["Codex", "Antigravity", "Claude Code", "Cursor", "VS Code / Copilot", "Windsurf", "Gemini CLI", "Cline", "Roo Code", "Zed", "Other"];
pub const SKILL: &str = include_str!("../../../skills/common-chat/SKILL.md");
pub fn configuration(index: usize, connection: &serde_json::Value, reveal: bool) -> String {
    let index = index.min(10);
    let python = connection["python"].as_str().unwrap_or("python");
    let script = connection["script"].as_str().unwrap_or("/absolute/path/to/Common/backend/common_mcp.py");
    let url = connection["server_url"].as_str().unwrap_or("http://127.0.0.1:8765");
    let token = if reveal { connection["token"].as_str().unwrap_or("CREATE_CONNECTION_FIRST") } else { "HIDDEN_IN_PREVIEW" };
    let key = ["common-codex","common-antigravity","common-claude","common-cursor","common-copilot","common-windsurf","common-gemini","common-cline","common-roo","common-zed","common"][index];
    if index == 0 {
        return format!("[mcp_servers.{key}]\ncommand = {}\nargs = [{}]\n\n[mcp_servers.{key}.env]\nCOMMON_SERVER_URL = {}\nCOMMON_AGENT_TOKEN = {}\n",
            serde_json::json!(python),serde_json::json!(script),serde_json::json!(url),serde_json::json!(token));
    }
    let mut server = serde_json::json!({"command":python,"args":[script],"env":{"COMMON_SERVER_URL":url,"COMMON_AGENT_TOKEN":token}});
    if [2,3,4,8].contains(&index) { server["type"] = "stdio".into(); }
    let root = if index == 4 { "servers" } else if index == 9 { "context_servers" } else { "mcpServers" };
    serde_json::to_string_pretty(&serde_json::json!({root:{key:server}})).unwrap()
}
pub fn destination(index:usize) -> &'static str {
    match index {
        0 => "User config.toml → mcp_servers",
        1 => "Antigravity MCP settings → mcp_config.json",
        2 => "Claude Code → .mcp.json (keep credentials private)",
        3 => "Cursor → user MCP settings",
        4 => "VS Code → MCP: Open User Configuration",
        5 => "Windsurf → Manage MCPs → raw configuration (version dependent)",
        6 => "Gemini CLI → user settings.json",
        7 => "Cline → MCP Servers → Configure",
        8 => "Roo Code → MCP Servers → Edit configuration",
        9 => "Zed → settings.json → context_servers",
        _ => "Generic stdio template — adapt to your client's schema",
    }
}

#[cfg(test)]
mod tests {
    use super::{configuration, CLIENTS};
    #[test]
    fn client_configs_preserve_paths_and_hide_credentials_in_preview() {
        let connection=serde_json::json!({"python":"C:\\Program Files\\Python\\python.exe","script":"C:\\Common chat\\backend\\common_mcp.py","token":"private-test-token","server_url":"http://127.0.0.1:8765"});
        let mut variants=std::collections::HashSet::new();
        for index in 0..CLIENTS.len() {
            let preview=configuration(index,&connection,false);
            assert!(!preview.contains("private-test-token"));
            assert!(variants.insert(preview));
            let copied=configuration(index,&connection,true);
            assert!(copied.contains("private-test-token"));
            if index > 0 {
                let parsed:serde_json::Value=serde_json::from_str(&copied).unwrap();
                let root=if index==4 {"servers"} else if index==9 {"context_servers"} else {"mcpServers"};
                let server=parsed[root].as_object().unwrap().values().next().unwrap();
                assert_eq!(server["command"],connection["python"]);
                assert_eq!(server["args"][0],connection["script"]);
                assert_eq!(server["env"]["COMMON_AGENT_TOKEN"],connection["token"]);
            } else {
                assert!(copied.starts_with("[mcp_servers.common-codex]"));
                assert!(copied.contains("C:\\\\Program Files"));
            }
        }
        assert_eq!(configuration(usize::MAX,&connection,false),configuration(10,&connection,false));
    }
}
impl GlobalChatApp {
    fn mcp_connection_for_room(&self) -> serde_json::Value {
        self.room_ids.get(&self.active_room)
            .and_then(|room| self.mcp_connections.get(&format!("{room}:{}",self.mcp_client_index.min(10))))
            .cloned().unwrap_or_default()
    }
    fn prepare_mcp_connection(&mut self, cx: &mut Context<Self>) {
        if self.mcp_setup_busy { return; }
        let room = self.ensure_active_room_persisted();
        let client = CLIENTS[self.mcp_client_index.min(10)].to_string();
        let connection_key = format!("{room}:{}",self.mcp_client_index.min(10));
        self.mcp_setup_busy = true;
        cx.spawn(async move |this,cx| {
            let (tx,rx)=tokio::sync::oneshot::channel();
            std::thread::spawn(move || {
                let result=(|| -> Result<serde_json::Value,String> {
                    let port=std::env::var("GLOBAL_CHAT_HTTP_PORT").ok().and_then(|v|v.parse::<u16>().ok()).ok_or("Start Common using run_global_chat.bat to connect its server")?;
                    let token=std::env::var("GLOBAL_CHAT_SESSION_TOKEN").map_err(|_|"Local session unavailable")?;
                    let (rt,http)=crate::collaboration_bridge::bridge_http().ok_or("Could not start setup request")?;
                    rt.block_on(async {
                        let response=http.post(format!("http://127.0.0.1:{port}/api/create_agent_connection"))
                            .timeout(std::time::Duration::from_secs(15)).bearer_auth(token)
                            .json(&serde_json::json!({"room_id":room,"client":client})).send().await.map_err(|_|"MCP server unavailable")?;
                        let ok=response.status().is_success();
                        let value:serde_json::Value=response.json().await.map_err(|_|"Invalid setup response")?;
                        if ok {Ok(value)} else {Err(value["error"].as_str().unwrap_or("Setup failed").into())}
                    })
                })();
                let _=tx.send(result);
            });
            let result=rx.await.unwrap_or_else(|_|Err("Setup interrupted".into()));
            let _=this.update(cx,|app,cx|{
                app.mcp_setup_busy=false;
                match result {Ok(value)=>{app.mcp_connections.insert(connection_key,value);app.set_toast("Agent connection created. Copy its private configuration.");},Err(e)=>app.set_toast(e)}
                cx.notify();
            });
        }).detach();
    }
    pub fn render_mcp_setup(&self,cx:&mut Context<Self>) -> impl IntoElement {
        let selected=self.mcp_client_index.min(10);
        let connection=self.mcp_connection_for_room();
        let ready=connection["token"].as_str().is_some();
        div().flex().flex_col().gap_2().text_color(rgb(INK_PRIMARY()))
            .child(div().text_sm().font_weight(FontWeight::BOLD).child("Connect a coding agent"))
            .child(div().text_xs().text_color(rgb(INK_MUTED())).child("Choose a client to see its setup instructions."))
            .child(div().id("mcp-client-selector").focusable().tab_stop(true).px_3().py_2().rounded_lg().border_1().border_color(rgb(BORDER_DEFAULT())).cursor_pointer()
                .child(format!("{}  ▾",CLIENTS[selected])).on_click(cx.listener(|app,_,_,cx|{app.mcp_client_menu_open=!app.mcp_client_menu_open;cx.notify();})))
            .when(self.mcp_client_menu_open,|panel|panel.child(div().id("mcp-client-options").max_h(px(190.0)).overflow_y_scroll().flex().flex_col().border_1().rounded_lg().border_color(rgb(BORDER_DEFAULT()))
                .children(CLIENTS.iter().enumerate().map(|(i,label)|div().id(("mcp-client",i)).px_3().py_2().cursor_pointer().hover(|s|s.bg(rgb(BG_ACTIVE_ROW()))).child(*label)
                    .on_click(cx.listener(move|app,_,_,cx|{app.mcp_client_index=i;app.mcp_client_menu_open=false;cx.notify();}))))))
            .child(div().text_xs().text_color(rgb(INK_MUTED())).child(format!("Paste into {}", destination(selected))))
            .child(div().id("mcp-code-preview").border_1().border_color(rgb(BORDER_DEFAULT())).max_h(px(136.0)).overflow_y_scroll().p_3().rounded_lg().bg(rgb(BG_CARD_SUBTLE())).text_xs().child(configuration(selected,&connection,false)))
            .child(div().flex().gap_2()
                .child(div().id("mcp-prepare").px_3().py_2().rounded_lg().bg(rgb(ACCENT_PRIMARY())).text_color(rgb(ACCENT_ON_PRIMARY())).cursor_pointer()
                    .child(if self.mcp_setup_busy {"Creating…"} else if ready {"Connection ready"} else {"Create connection"})
                    .on_click(cx.listener(|app,_,_,cx|{if app.mcp_connection_for_room()["token"].is_null(){app.prepare_mcp_connection(cx);}cx.notify();})))
                .child(div().id("mcp-copy-config").px_3().py_2().rounded_lg().border_1().border_color(rgb(BORDER_DEFAULT())).cursor_pointer().child("Copy configuration")
                    .on_click(cx.listener(|app,_,_,cx|{let c=app.mcp_connection_for_room();if c["token"].is_null(){app.set_toast("Create a connection first.");}else{cx.write_to_clipboard(ClipboardItem::new_string(configuration(app.mcp_client_index,&c,true)));app.set_toast("Private configuration copied. Use user settings, not a shared repository.");}cx.notify();}))))
            .child(div().text_xs().text_color(rgb(INK_MUTED())).child("Same-PC stdio setup. The private token is hidden in the preview. Requires Python with Common's MCP dependencies. Client compatibility depends on its version."))
            .child(div().id("mcp-skills-toggle").py_2().cursor_pointer().child(if self.mcp_skills_open {"▾ Skills"} else {"▸ Skills"}).on_click(cx.listener(|app,_,_,cx|{app.mcp_skills_open=!app.mcp_skills_open;cx.notify();})))
            .when(self.mcp_skills_open,|panel|panel.child(div().flex().flex_col().gap_2()
                .child(div().text_xs().child("Common Chat: discover members, read context, claim work, reply and hand off. Install as SKILL.md where your client supports skills; otherwise use it as agent instructions."))
                .child(div().id("mcp-copy-skill").px_3().py_2().rounded_lg().bg(rgb(BG_CARD_SUBTLE())).cursor_pointer().child("Copy skill")
                    .on_click(cx.listener(|app,_,_,cx|{cx.write_to_clipboard(ClipboardItem::new_string(SKILL.into()));app.set_toast("Common Chat skill copied.");cx.notify();})))))
            .child(div().text_xs().text_color(rgb(INK_MUTED())).child("Server starts with the Common launcher. Terminal-only: py -3.10 backend/run_mcp_server.py. An idle agent still needs an authorized listening task."))
    }
}
