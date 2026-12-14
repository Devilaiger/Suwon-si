use gpui::{
    point, px, size, AnyWindowHandle, App, AppContext, Application, Bounds, WindowBounds,
    WindowOptions,
};
use global_chat_frontend::state::GlobalChatApp;
use global_chat_frontend::types::{
    BackendCommand, BrowserLifecycleState, BrowserOperatingMode, BrowserSessionInfo,
    ExecutionAvailability, JsBridgeState, ProviderAuthState, UiMessage, UiSharedFile,
    WindowVisibility,
};

fn find_window_by_title(title: &str) -> Option<windows::Win32::Foundation::HWND> {
    use windows::Win32::Foundation::{BOOL, HWND, LPARAM};
    use windows::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetWindowTextW, GetWindowThreadProcessId,
    };

    struct SearchData {
        pid: u32,
        target: String,
        found: Option<isize>,
    }

    unsafe extern "system" fn enum_cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let data = &mut *(lparam.0 as *mut SearchData);
        let mut win_pid = 0u32;
        GetWindowThreadProcessId(hwnd, Some(&mut win_pid));
        if win_pid == data.pid {
            let mut buf = [0u16; 256];
            let len = GetWindowTextW(hwnd, &mut buf);
            if len > 0 {
                let text = String::from_utf16_lossy(&buf[..len as usize]);
                if text == data.target {
                    data.found = Some(hwnd.0 as isize);
                    return BOOL(0);
                }
            }
        }
        BOOL(1)
    }

    let mut data = SearchData {
        pid: std::process::id(),
        target: title.to_string(),
        found: None,
    };
    unsafe {
        let _ = EnumWindows(Some(enum_cb), LPARAM(&mut data as *mut _ as isize));
    }
    data.found.map(HWND)
}

#[test]
fn test_no_display_none_on_hover_or_group_hover_in_components() {
    let manifest_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let components_dir = manifest_dir.join("src").join("components");
    for entry in std::fs::read_dir(&components_dir).expect("read components dir").flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("rs") {
            continue;
        }
        let text = std::fs::read_to_string(&path).expect("read component file");
        let lines: Vec<&str> = text.lines().collect();
        for (idx, line) in lines.iter().enumerate() {
            if line.contains(".hidden()") {
                let window_end = (idx + 6).min(lines.len());
                let nearby = lines[idx..window_end].join(" ");
                assert!(
                    !nearby.contains(".group_hover(") && !nearby.contains(".hover("),
                    "GPUI prepaint-before-paint hazard in {:?} line {}: `.hidden()` (Display::None in prepaint) must never be paired with `.hover`/`.group_hover` switching display",
                    path.file_name(),
                    idx + 1
                );
            }
        }
    }
}

#[test]
fn test_gpui_real_window_prepaint_paint_hover_inspect_overlays_and_resize() {
    let test_dir = std::env::temp_dir().join(format!("common-lifecycle-{}-{}", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    std::fs::create_dir_all(&test_dir).unwrap();
    std::env::set_var("GLOBAL_CHAT_DB_PATH", test_dir.join("chat.db"));
    std::env::set_var("GLOBAL_CHAT_UI_PREFS_PATH", test_dir.join("prefs.json"));
    let bounds = Bounds::new(point(px(40.0), px(40.0)), size(px(1260.0), px(820.0)));
    let completed = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let completed_inner = completed.clone();

    Application::new().with_assets(global_chat_frontend::icons::ControlAssets).run(move |cx: &mut App| {
        global_chat_frontend::components::composer_editor::register_composer_keybindings(cx);

        let window = cx
            .open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    focus: false,
                    show: false,
                    is_movable: true,
                    is_resizable: true,
                    ..Default::default()
                },
                |_, cx| cx.new(|cx| GlobalChatApp::new(cx)),
            )
            .expect("open offscreen GPUI verification window");

        let any_win: AnyWindowHandle = window.into();

        window
            .update(cx, |app, window, cx| {
                window.set_window_title("GPUI Lifecycle Verify");
                let first_room = app.active_room.clone();
                app.composer_editor.update(cx, |ed, cx| ed.set_text("First room draft".into(), cx));
                app.pending_attachments.push(global_chat_frontend::types::ComposerAttachment {
                    id: "attachment-first-room".into(), ..Default::default()
                });
                app.switch_room("Second test room", cx);
                assert!(app.pending_attachments.is_empty());
                assert!(app.composer_editor.read(cx).text().is_empty());
                app.composer_editor.update(cx, |ed, cx| {
                    ed.buf.replace_range(0..0, "Second room draft", true);
                    cx.notify();
                });
                app.switch_room(&first_room, cx);
                assert_eq!(app.composer_editor.read(cx).text(), "First room draft");
                assert_eq!(app.pending_attachments[0].id, "attachment-first-room");
                app.composer_editor.update(cx, |ed, _| assert!(!ed.buf.undo(), "undo must not restore another room's text"));
                app.shared_files.push(UiSharedFile {
                    id: "sf-gpui-test-1".into(),
                    filename: "Screenshot 2026-11-28.png".into(),
                    file_type: "IMAGE".into(),
                    size_or_info: "IMAGE · 83 KB".into(),
                    icon: "🖼".into(),
                    ..Default::default()
                });
                app.browser_sessions.insert(
                    "grok".into(),
                    BrowserSessionInfo {
                        id: "ses-grok-test".into(),
                        provider: "grok".into(),
                        state: "Connected".into(),
                        current_url: "https://grok.com/".into(),
                        title: "Grok (Web)".into(),
                        browser_state: BrowserLifecycleState::Running,
                        bridge_state: JsBridgeState::Ready,
                        availability: ExecutionAvailability::Ready,
                        visibility: WindowVisibility::Hidden,
                        operating_mode: BrowserOperatingMode::Headless,
                        headless: true,
                        window_count: 0,
                        taskbar_entry: false,
                        ..Default::default()
                    },
                );
                app.provider_auth_states
                    .insert("grok".into(), ProviderAuthState::Authenticated);
                let room_id = app.room_ids.entry(first_room).or_insert_with(|| "fixture-room".into()).clone();
                let tool = global_chat_frontend::global_chat::ToolCallRecord {
                    id: "fixture-call".into(), room_id, message_id: "msg-stream-gpui".into(),
                    tool_name: "Fixture read".into(), caller_id: "fixture-agent".into(),
                    state: 3, risk_tier: 1, args_json: "{}".into(), args_sha256: "a".repeat(64),
                    ..Default::default()
                };
                let tool_row = global_chat_frontend::types::UiToolCall::from(&tool);
                app.awaiting_approval.insert(tool.id.clone(), tool);
                app.messages.push(UiMessage {
                    id: "msg-user-pill-gpui".into(),
                    sender: "Operator".into(),
                    sender_type: "HUMAN".into(),
                    badge: "YOU".into(),
                    recipient_labels: vec!["Analyst".into()],
                    text: "@Analyst how did October close?".into(),
                    timestamp: "01:03 AM".into(),
                    ..Default::default()
                });
                app.messages.push(UiMessage {
                    id: "msg-research-gpui".into(),
                    sender: "Research".into(),
                    sender_type: "EXTERNAL_AGENT".into(),
                    badge: "PERPLEXITY".into(),
                    role_subtitle: "Finds and reads sources".into(),
                    text: "From 412 October tickets, the top asks were bulk invoice edits.".into(),
                    thinking_content: Some("Reviewing ticket clusters...".into()),
                    timestamp: "01:04 AM".into(),
                    activity_state: Some("Completed".into()),
                    items: vec![("Latency".into(), "420 ms".into())],
                    ..Default::default()
                });
                app.messages.push(UiMessage {
                    id: "msg-analyst-handoff-gpui".into(),
                    sender: "Analyst".into(),
                    sender_type: "EXTERNAL_AGENT".into(),
                    badge: "LM STUDIO".into(),
                    role_subtitle: "Runs the numbers".into(),
                    parent_message_id: Some("msg-research-gpui".into()),
                    reply_to: Some(("Research".into(), "size the top three by revenue".into())),
                    text: "Bulk invoice edits matter most: $214k yearly revenue.".into(),
                    timestamp: "01:05 AM".into(),
                    activity_state: Some("Completed".into()),
                    ..Default::default()
                });
                app.messages.push(UiMessage {
                    tools: vec![tool_row],
                    id: "msg-stream-gpui".into(),
                    sender: "Grok".into(),
                    sender_type: "EXTERNAL_AGENT".into(),
                    badge: "GROK".into(),
                    role_subtitle: "Headless Agent".into(),
                    text: "Streaming test frame...".into(),
                    timestamp: "Now".into(),
                    activity_state: Some("Thinking".into()),
                    ..Default::default()
                });
                app.set_toast("Inspecting Grok (Web) browser window.");
                app.browser_debug_mode = true;
                app.tag_menu_open = true;
                cx.notify();
            })
            .expect("seed GPUI state");

        cx.spawn(async move |cx| {
            use windows::Win32::Foundation::{LPARAM, WPARAM};
            use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_MOUSEMOVE};

            // Yield briefly so the Win32 platform window finishes setup before first draw.
            cx.background_executor()
                .timer(std::time::Duration::from_millis(15))
                .await;

            // Frame 1: full layout + prepaint + paint (including deferred overlays)
            cx.update(|cx| {
                cx.update_window(any_win, |_, window, cx| {
                    let _ = window.draw(cx);
                })
                .expect("draw frame 1");
            })
            .expect("app update frame 1");

            cx.update(|cx| window.update(cx, |app, _, cx| {
                app.command_open = true;
                app.command_query = "settings".into();
                app.command_index = 0;
                app.command_editor.update(cx, |_, cx| cx.emit(global_chat_frontend::components::composer_editor::ComposerEditorEvent::MentionConfirm));
            }).unwrap()).unwrap();
            cx.background_executor().timer(std::time::Duration::from_millis(15)).await;
            cx.update(|cx| window.update(cx, |app, _, _| {
                assert!(!app.command_open, "native editor confirmation must close the palette");
                assert_eq!(app.active_modal, global_chat_frontend::types::ActiveModal::Settings);
                app.active_modal = global_chat_frontend::types::ActiveModal::None;
            }).unwrap()).unwrap();

            // Sweep Win32 WM_MOUSEMOVE coordinates across Right Sidebar (AI card + Inspect + Shared Content row & buttons)
            // where `.hidden().group_hover(...)` previously panicked with `must call prepaint before paint`.
            if let Some(hwnd) = find_window_by_title("GPUI Lifecycle Verify") {
                for &x in &[1120isize, 1205isize] {
                    for y in (120..760).step_by(45) {
                        unsafe {
                            let lparam = LPARAM(((y as isize) << 16) | (x & 0xffff));
                            let _ = PostMessageW(hwnd, WM_MOUSEMOVE, WPARAM(0), lparam);
                        }
                        cx.background_executor()
                            .timer(std::time::Duration::from_millis(8))
                            .await;
                        cx.update(|cx| {
                            cx.update_window(any_win, |_, window, cx| {
                                let _ = window.draw(cx);
                            })
                            .expect("hover draw frame");
                        })
                        .expect("app update hover");
                    }
                }
            }

            // Exercise composer overlays (+ menu, audience selector, emoji) in Dark appearance
            cx.update(|cx| {
                window.update(cx, |app, _, cx| {
                    app.appearance = global_chat_frontend::theme::Appearance::Dark;
                    app.composer_add_menu_open = true;
                    app.tag_menu_open = false;
                    cx.notify();
                }).unwrap();
                cx.update_window(any_win, |_, window, cx| { let _ = window.draw(cx); }).unwrap();
                window.update(cx, |app, _, cx| {
                    app.composer_add_menu_open = false;
                    app.audience_menu_open = true;
                    cx.notify();
                }).unwrap();
                cx.update_window(any_win, |_, window, cx| { let _ = window.draw(cx); }).unwrap();
                window.update(cx, |app, _, cx| {
                    app.audience_menu_open = false;
                    app.emoji_picker_open = true;
                    cx.notify();
                }).unwrap();
                cx.update_window(any_win, |_, window, cx| { let _ = window.draw(cx); }).unwrap();
                window.update(cx, |app, _, cx| {
                    app.is_connected = true;
                    app.participants.push(global_chat_frontend::types::UiParticipant {
                        id: "ai-grok-life".into(),
                        display_name: "Grok".into(),
                        handle: "@grok".into(),
                        principal_type: "EXTERNAL_AGENT".into(),
                        role_title: "Web AI".into(),
                        provider_model: "Grok (Web)".into(),
                        is_online: true,
                    });
                    app.emoji_picker_open = false;
                    app.room_modal_target = Some(app.active_room.clone());
                    app.room_manage_tab_ais = true;
                    app.active_modal = global_chat_frontend::types::ActiveModal::ManageAiTeammates;
                    cx.notify();
                }).unwrap();
                cx.update_window(any_win, |_, window, cx| { let _ = window.draw(cx); }).unwrap();
                for (mode, step, client) in [
                    (global_chat_frontend::theme::Appearance::Dark, global_chat_frontend::types::InviteStep::AiTeammate, 0),
                    (global_chat_frontend::theme::Appearance::Light, global_chat_frontend::types::InviteStep::AiTeammate, 0),
                    (global_chat_frontend::theme::Appearance::Light, global_chat_frontend::types::InviteStep::AiTeammate, 1),
                    (global_chat_frontend::theme::Appearance::Dark, global_chat_frontend::types::InviteStep::AiTeammate, 4),
                    (global_chat_frontend::theme::Appearance::Light, global_chat_frontend::types::InviteStep::HumanTeammate, 0),
                ] {
                    window.update(cx, |app, _, cx| {
                        app.appearance = mode;
                        app.invite_step = step;
                        app.ai_subtab = global_chat_frontend::types::AiSubTab::ProviderAccount;
                        app.mcp_client_index = client;
                        if let Some(room) = app.room_ids.get(&app.active_room) {
                            let connection = if client == 4 {
                                serde_json::json!({"participant_id": "fixture-external-agent", "handle": "@copilot-fixture",
                                    "server_name": "common-vscode-0123456789abcdef", "verified": true})
                            } else { serde_json::json!({
                                "participant_id": "fixture-external-agent", "token": "fixture-placeholder",
                            }) };
                            app.mcp_connections.insert(format!("{room}:{client}"), connection);
                        }
                        app.mcp_client_menu_open = mode == global_chat_frontend::theme::Appearance::Light && step == global_chat_frontend::types::InviteStep::AiTeammate;
                        app.active_modal = global_chat_frontend::types::ActiveModal::Invite;
                        cx.notify();
                    }).unwrap();
                    cx.update_window(any_win, |_, window, cx| { let _ = window.draw(cx); }).unwrap();
                }
                window.update(cx, |app, _, cx| {
                    app.mcp_client_menu_open = false;
                    app.appearance = global_chat_frontend::theme::Appearance::Dark;
                    app.active_modal = global_chat_frontend::types::ActiveModal::None;
                    cx.notify();
                }).unwrap();
            }).unwrap();

            // Exercise each theme appearance and room inspector through native layout and paint.
            for mode in [
                global_chat_frontend::theme::Appearance::Light,
                global_chat_frontend::theme::Appearance::Dark,
                global_chat_frontend::theme::Appearance::Midnight,
                global_chat_frontend::theme::Appearance::HighContrast,
                global_chat_frontend::theme::Appearance::System,
            ] {
                cx.update(|cx| {
                    window.update(cx, |app, _, cx| {
                        app.appearance = mode;
                        app.toast_message = Some("Theme visibility check".into());
                        cx.notify();
                    }).unwrap();
                    cx.update_window(any_win, |_, window, cx| { let _ = window.draw(cx); }).unwrap();
                }).unwrap();
            }

            for tab in [global_chat_frontend::types::RoomPanel::Thread,
                        global_chat_frontend::types::RoomPanel::Runs,
                        global_chat_frontend::types::RoomPanel::Routes,
                        global_chat_frontend::types::RoomPanel::Models,
                        global_chat_frontend::types::RoomPanel::Roster] {
                cx.update(|cx| {
                    window.update(cx, |app, _, cx| {
                        if tab == global_chat_frontend::types::RoomPanel::Thread {
                            app.open_thread_for_message("msg-user-pill-gpui", cx);
                        } else {
                            app.room_panel = tab;
                            cx.notify();
                        }
                    }).unwrap();
                    cx.update_window(any_win, |_, window, cx| { let _ = window.draw(cx); }).unwrap();
                }).unwrap();
            }
            // Exercise inline message edit state & personal sidebar collapse draw
            cx.update(|cx| {
                window.update(cx, |app, _, cx| {
                    app.personal_collapsed = true;
                    app.begin_edit_message("msg-user-pill-gpui", cx);
                }).unwrap();
                cx.update_window(any_win, |_, window, cx| { let _ = window.draw(cx); }).unwrap();
                window.update(cx, |app, _, cx| {
                    app.cancel_edit_message(cx);
                    app.personal_collapsed = false;
                    cx.notify();
                }).unwrap();
                cx.update_window(any_win, |_, window, cx| { let _ = window.draw(cx); }).unwrap();
            }).unwrap();

            // Toggle Debug Off, update composer geometry/mention popup, and redraw across resize
            cx.update(|cx| {
                window
                    .update(cx, |app, _window, cx| {
                        app.browser_debug_mode = false;
                        app.toast_message = Some("Debug Mode Off: Headless Agent active.".into());
                        app.composer_editor.update(cx, |ed, cx| {
                            ed.buf.text = "@grok check layout\nline 2".into();
                            let end = ed.buf.text.len();
                            ed.buf.selected_range = end..end;
                            ed.buf.selection_reversed = false;
                            ed.set_mention_popup_open(true);
                            cx.notify();
                        });
                        cx.notify();
                    })
                    .expect("update state for resize/overlay");

                cx.update_window(any_win, |_, window, cx| {
                    let _ = window.draw(cx);
                    window.resize(size(px(860.0), px(620.0)));
                    let _ = window.draw(cx);
                    window.resize(size(px(1260.0), px(820.0)));
                    let _ = window.draw(cx);
                })
                .expect("draw resize frames");
            })
            .expect("app resize update");

            // Real-pointer Win32 dropdown toggle checks: 1st click opens, 2nd click closes,
            // 3rd click re-opens, cross-button click switches cleanly, outside click dismisses.
            if let Some(hwnd) = find_window_by_title("GPUI Lifecycle Verify") {
                use windows::Win32::Foundation::LPARAM;
                use windows::Win32::UI::WindowsAndMessaging::{
                    SetWindowPos, SWP_NOACTIVATE, SWP_NOZORDER,
                };

                unsafe {
                    let _ = SetWindowPos(
                        hwnd,
                        None,
                        40,
                        40,
                        1260,
                        820,
                        SWP_NOACTIVATE | SWP_NOZORDER,
                    );
                }
                cx.background_executor()
                    .timer(std::time::Duration::from_millis(20))
                    .await;

                let (add_center, aud_center, ws_center, pal_center, scale, add_bounds, ws_bounds, shaped_sub_w) = cx
                    .update(|cx| {
                        window
                            .update(cx, |app, _, cx| {
                                app.dismiss_all_floating_overlays();
                                app.composer_editor
                                    .update(cx, |ed, _| ed.set_mention_popup_open(false));
                                cx.notify();
                            })
                            .unwrap();
                        let shaped_sub_w = cx
                            .update_window(any_win, |_, window, cx| {
                                let _ = window.draw(cx);
                                let subtitle = "Humans + AI workspace";
                                let run = gpui::TextRun {
                                    len: subtitle.len(),
                                    font: window.text_style().font(),
                                    color: gpui::Hsla::default(),
                                    background_color: None,
                                    underline: None,
                                    strikethrough: None,
                                };
                                window
                                    .text_system()
                                    .shape_text(subtitle.into(), px(12.0), &[run], None, None)
                                    .ok()
                                    .and_then(|lines| lines.first().map(|l| f32::from(l.width())))
                                    .unwrap_or(999.0)
                            })
                            .unwrap();
                        let (ac, auc, wsc, pc, sc, ab, wsb) = window
                            .update(cx, |app, window, _| {
                                (
                                    app.add_btn_bounds.center(),
                                    app.audience_btn_bounds.center(),
                                    app.workspace_btn_bounds.center(),
                                    app.palette_btn_bounds.center(),
                                    window.scale_factor(),
                                    app.add_btn_bounds,
                                    app.workspace_btn_bounds,
                                )
                            })
                            .unwrap();
                        (ac, auc, wsc, pc, sc, ab, wsb, shaped_sub_w)
                    })
                    .unwrap();

                let avail_sub_w = f32::from(ws_bounds.size.width) - 12.0;
                assert!(
                    shaped_sub_w <= avail_sub_w,
                    "Workspace subtitle 'Humans + AI workspace' ({shaped_sub_w:.1}px) must fit without clipping in left header text area ({avail_sub_w:.1}px)"
                );

                assert!(
                    f32::from(add_bounds.size.width) > 2.0 && f32::from(add_bounds.size.height) > 2.0,
                    "add_btn_bounds must be populated before clicking: {:?}",
                    add_bounds
                );

                let to_lparam = |pos: gpui::Point<gpui::Pixels>| {
                    let x = (f32::from(pos.x) * scale).round() as isize;
                    let y = (f32::from(pos.y) * scale).round() as isize;
                    LPARAM(((y & 0xffff) << 16) | (x & 0xffff))
                };

                async fn click_win(
                    cx: &mut gpui::AsyncApp,
                    any_win: AnyWindowHandle,
                    hwnd: windows::Win32::Foundation::HWND,
                    lparam: LPARAM,
                ) {
                    use windows::Win32::Foundation::WPARAM;
                    use windows::Win32::UI::WindowsAndMessaging::{
                        SendMessageW, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE,
                    };
                    unsafe {
                        let _ = SendMessageW(hwnd, WM_MOUSEMOVE, WPARAM(0), lparam);
                    }
                    cx.update(|cx| {
                        cx.update_window(any_win, |_, window, cx| {
                            let _ = window.draw(cx);
                        })
                        .unwrap();
                    })
                    .unwrap();
                    unsafe {
                        let _ = SendMessageW(hwnd, WM_LBUTTONDOWN, WPARAM(1), lparam);
                    }
                    cx.update(|cx| {
                        cx.update_window(any_win, |_, window, cx| {
                            let _ = window.draw(cx);
                        })
                        .unwrap();
                    })
                    .unwrap();
                    unsafe {
                        let _ = SendMessageW(hwnd, WM_LBUTTONUP, WPARAM(0), lparam);
                    }
                    cx.update(|cx| {
                        cx.update_window(any_win, |_, window, cx| {
                            let _ = window.draw(cx);
                        })
                        .unwrap();
                    })
                    .unwrap();
                }

                click_win(cx, any_win, hwnd, to_lparam(add_center)).await;
                cx.update(|cx| {
                    window
                        .update(cx, |app, win, _| {
                            assert!(
                                app.composer_add_menu_open,
                                "1st click on + must open dropdown (add_bounds={:?}, vp={:?}, scale={:?}, dismissed={:?}, modal={:?})",
                                app.add_btn_bounds,
                                win.viewport_size(),
                                scale,
                                app.dismissed_overlays_on_down,
                                app.active_modal
                            );
                        })
                        .unwrap();
                })
                .unwrap();

                click_win(cx, any_win, hwnd, to_lparam(add_center)).await;
                cx.update(|cx| {
                    window
                        .update(cx, |app, _, _| {
                            assert!(
                                !app.composer_add_menu_open,
                                "2nd click on + must close dropdown"
                            );
                        })
                        .unwrap();
                })
                .unwrap();

                click_win(cx, any_win, hwnd, to_lparam(add_center)).await;
                cx.update(|cx| {
                    window
                        .update(cx, |app, _, _| {
                            assert!(
                                app.composer_add_menu_open,
                                "3rd click on + must reopen dropdown"
                            );
                        })
                        .unwrap();
                })
                .unwrap();

                click_win(cx, any_win, hwnd, to_lparam(aud_center)).await;
                cx.update(|cx| {
                    window
                        .update(cx, |app, _, _| {
                            assert!(
                                !app.composer_add_menu_open && app.audience_menu_open,
                                "clicking audience pill while + is open must switch in 1 click"
                            );
                        })
                        .unwrap();
                })
                .unwrap();

                click_win(cx, any_win, hwnd, to_lparam(aud_center)).await;
                cx.update(|cx| {
                    window
                        .update(cx, |app, _, _| {
                            assert!(
                                !app.audience_menu_open,
                                "2nd click on audience pill must close dropdown"
                            );
                        })
                        .unwrap();
                })
                .unwrap();

                click_win(cx, any_win, hwnd, to_lparam(aud_center)).await;
                cx.update(|cx| {
                    window
                        .update(cx, |app, _, _| {
                            assert!(
                                app.audience_menu_open,
                                "3rd click on audience pill must reopen dropdown"
                            );
                        })
                        .unwrap();
                })
                .unwrap();

                click_win(cx, any_win, hwnd, to_lparam(ws_center)).await;
                cx.update(|cx| {
                    window
                        .update(cx, |app, _, _| {
                            assert!(
                                !app.audience_menu_open && app.workspace_menu_open,
                                "clicking workspace header must switch cleanly"
                            );
                        })
                        .unwrap();
                })
                .unwrap();

                click_win(cx, any_win, hwnd, to_lparam(ws_center)).await;
                cx.update(|cx| {
                    window
                        .update(cx, |app, _, _| {
                            assert!(
                                !app.workspace_menu_open,
                                "2nd click on workspace header must close menu"
                            );
                        })
                        .unwrap();
                })
                .unwrap();

                click_win(cx, any_win, hwnd, to_lparam(add_center)).await;
                cx.update(|cx| {
                    window
                        .update(cx, |app, _, _| {
                            assert!(
                                app.composer_add_menu_open,
                                "+ menu should open before backdrop click"
                            );
                        })
                        .unwrap();
                })
                .unwrap();

                click_win(cx, any_win, hwnd, to_lparam(point(px(520.0), px(320.0)))).await;
                cx.update(|cx| {
                    window
                        .update(cx, |app, _, _| {
                            assert!(
                                !app.composer_add_menu_open,
                                "clicking outside dropdown must close it"
                            );
                        })
                        .unwrap();
                })
                .unwrap();

                click_win(cx, any_win, hwnd, to_lparam(pal_center)).await;
                cx.update(|cx| {
                    window
                        .update(cx, |app, _, _| {
                            assert!(
                                app.palette_menu_open,
                                "1st click on palette button must open popover"
                            );
                        })
                        .unwrap();
                })
                .unwrap();

                click_win(cx, any_win, hwnd, to_lparam(pal_center)).await;
                cx.update(|cx| {
                    window
                        .update(cx, |app, _, _| {
                            assert!(
                                !app.palette_menu_open,
                                "2nd click on palette button must close popover"
                            );
                        })
                        .unwrap();
                })
                .unwrap();

                // Verify Prompt Library, Documents, History modals and empty hero render cleanly
                cx.update(|cx| {
                    window
                        .update(cx, |app, _, cx| {
                            app.open_prompt_library(false, cx);
                        })
                        .unwrap();
                    cx.update_window(any_win, |_, window, cx| {
                        let _ = window.draw(cx);
                    })
                    .unwrap();
                    window
                        .update(cx, |app, _, cx| {
                            assert_eq!(app.active_modal, global_chat_frontend::types::ActiveModal::PromptLibrary);
                            app.open_documents_modal(cx);
                        })
                        .unwrap();
                    cx.update_window(any_win, |_, window, cx| {
                        let _ = window.draw(cx);
                    })
                    .unwrap();
                    window
                        .update(cx, |app, _, cx| {
                            assert_eq!(app.active_modal, global_chat_frontend::types::ActiveModal::Documents);
                            app.open_history_modal(cx);
                        })
                        .unwrap();
                    cx.update_window(any_win, |_, window, cx| {
                        let _ = window.draw(cx);
                    })
                    .unwrap();
                    window
                        .update(cx, |app, win, cx| {
                            assert_eq!(app.active_modal, global_chat_frontend::types::ActiveModal::History);
                            app.active_modal = global_chat_frontend::types::ActiveModal::None;
                            app.messages.clear();
                            app.workspace_menu_open = true;
                            let _ = win;
                            cx.notify();
                        })
                        .unwrap();
                    cx.update_window(any_win, |_, window, cx| {
                        let _ = window.draw(cx);
                    })
                    .unwrap();
                    window
                        .update(cx, |app, win, cx| {
                            app.set_workspace_mode(global_chat_frontend::types::WorkspaceMode::Harness, win, cx);
                            assert_eq!(app.workspace_mode, global_chat_frontend::types::WorkspaceMode::Harness);
                            assert!(!app.workspace_menu_open);
                            app.harness_loaded = true;
                            app.harness_providers.push(global_chat_frontend::global_chat::HarnessProvider {
                                id: "fixture-provider".into(),
                                display_name: "Local Lab".into(),
                                models: vec!["test-model".into()],
                                ..Default::default()
                            });
                            app.harness_agents.push(global_chat_frontend::global_chat::HarnessAgent {
                                id: "fixture-agent".into(),
                                provider_id: "fixture-provider".into(),
                                display_name: "Fixture agent".into(),
                                model_id: "test-model".into(),
                                workspace_path: r"C:\Demo\Workspace".into(),
                                ..Default::default()
                            });
                            app.harness_runs.push(global_chat_frontend::global_chat::HarnessRun {
                                id: "fixture-run".into(),
                                session_id: "fixture-session".into(),
                                agent_id: "fixture-agent".into(),
                                prompt_text: "Review the build".into(),
                                result_text: "Build ready".into(),
                                state: "COMPLETED".into(),
                                ..Default::default()
                            });
                            app.harness_default_workspace = r"C:\Demo\Default".into();
                            app.harness_workspaces.push(r"C:\Demo\Added".into());
                        })
                        .unwrap();
                    cx.update_window(any_win, |_, window, cx| {
                        let _ = window.draw(cx);
                    })
                    .unwrap();
                    for menu in [
                        global_chat_frontend::components::harness::HarnessMenu::Workspace,
                        global_chat_frontend::components::harness::HarnessMenu::Model,
                        global_chat_frontend::components::harness::HarnessMenu::ModelList,
                        global_chat_frontend::components::harness::HarnessMenu::Mode,
                        global_chat_frontend::components::harness::HarnessMenu::Permissions,
                        global_chat_frontend::components::harness::HarnessMenu::Commands,
                    ] {
                        window.update(cx, |app, _, cx| {
                            app.harness_menu = Some(menu);
                            app.overlay_anchor = point(px(530.0), px(470.0));
                            cx.notify();
                        }).unwrap();
                        cx.update_window(any_win, |_, window, cx| { let _ = window.draw(cx); }).unwrap();
                    }
                    window.update(cx, |app, _, cx| {
                        app.harness_menu = None;
                        app.harness_tools_open = true;
                        app.harness_more_tools = true;
                        cx.notify();
                    }).unwrap();
                    cx.update_window(any_win, |_, window, cx| { let _ = window.draw(cx); }).unwrap();
                    for (page, activity, details) in [
                        (global_chat_frontend::components::harness::HarnessPage::Sessions, false, true),
                        (global_chat_frontend::components::harness::HarnessPage::Sessions, true, true),
                        (global_chat_frontend::components::harness::HarnessPage::Providers, false, false),
                        (global_chat_frontend::components::harness::HarnessPage::Agents, false, false),
                        (global_chat_frontend::components::harness::HarnessPage::Runs, true, false),
                    ] {
                        window.update(cx, |app, _, cx| {
                            assert!(!app.visible_left && !app.visible_right);
                            assert!(app.harness_tools_open);
                            app.harness_page = page;
                            app.harness_menu = None;
                            app.harness_selected_session = Some("fixture-session".into());
                            app.harness_activity = activity;
                            app.harness_details = details;
                            cx.notify();
                        }).unwrap();
                        cx.update_window(any_win, |_, window, cx| { let _ = window.draw(cx); }).unwrap();
                    }
                    window.update(cx, |app, _, cx| {
                        app.harness_page = global_chat_frontend::components::harness::HarnessPage::Sessions;
                        app.harness_menu = Some(global_chat_frontend::components::harness::HarnessMenu::Session);
                        app.harness_rail_collapsed = true;
                        cx.notify();
                    }).unwrap();
                    cx.update_window(any_win, |_, window, cx| { let _ = window.draw(cx); }).unwrap();
                    window
                        .update(cx, |app, _, cx| {
                            let target = app.active_room.clone();
                            app.switch_room(&target, cx);
                            assert_eq!(app.workspace_mode, global_chat_frontend::types::WorkspaceMode::ChatRoom);
                        })
                        .unwrap();
                    cx.update_window(any_win, |_, window, cx| {
                        let _ = window.draw(cx);
                    })
                    .unwrap();
                    window
                        .update(cx, |app, win, cx| {
                            app.set_workspace_mode(global_chat_frontend::types::WorkspaceMode::Harness, win, cx);
                            assert_eq!(app.workspace_mode, global_chat_frontend::types::WorkspaceMode::Harness);
                            app.set_workspace_mode(global_chat_frontend::types::WorkspaceMode::ChatRoom, win, cx);
                            assert_eq!(app.workspace_mode, global_chat_frontend::types::WorkspaceMode::ChatRoom);
                        })
                        .unwrap();
                    cx.update_window(any_win, |_, window, cx| {
                        let _ = window.draw(cx);
                    })
                    .unwrap();
                    window
                        .update(cx, |app, _, cx| {
                            app.toggle_left_sidebar(cx);
                            assert!(!app.left_sidebar_open);
                            app.toggle_right_sidebar(cx);
                            assert!(!app.right_sidebar_open);
                        })
                        .unwrap();
                    cx.update_window(any_win, |_, window, cx| {
                        let _ = window.draw(cx);
                    })
                    .unwrap();
                    window
                        .update(cx, |app, _, cx| {
                            app.toggle_left_sidebar(cx);
                            app.left_sidebar_rail = true;
                            cx.notify();
                        })
                        .unwrap();
                    cx.update_window(any_win, |_, window, cx| {
                        let _ = window.draw(cx);
                    })
                    .unwrap();
                    window
                        .update(cx, |app, win, cx| {
                            app.left_sidebar_rail = false;
                            app.toggle_right_sidebar(cx);
                            assert!(app.left_sidebar_open && app.right_sidebar_open);
                            win.resize(size(px(500.0), px(700.0)));
                        })
                        .unwrap();
                })
                .unwrap();

                cx.background_executor()
                    .timer(std::time::Duration::from_millis(30))
                    .await;

                cx.update(|cx| {
                    cx.update_window(any_win, |_, window, cx| {
                        let _ = window.draw(cx);
                    })
                    .unwrap();
                    window
                        .update(cx, |app, win, cx| {
                            if f32::from(win.viewport_size().width) <= 560.0 {
                                assert!(!app.left_dockable);
                                assert!(!app.right_dockable);
                            }
                            if !app.left_dockable {
                                app.toggle_left_sidebar(cx);
                                assert!(app.left_overlay_open);
                                assert!(!app.right_overlay_open);
                            }
                        })
                        .unwrap();
                    cx.update_window(any_win, |_, window, cx| {
                        let _ = window.draw(cx);
                    })
                    .unwrap();
                    window
                        .update(cx, |app, win, cx| {
                            if !app.right_dockable {
                                app.toggle_right_sidebar(cx);
                                assert!(!app.left_overlay_open);
                                assert!(app.right_overlay_open);
                                app.toggle_right_sidebar(cx);
                                assert!(!app.right_overlay_open);
                            }
                            win.resize(size(px(1280.0), px(820.0)));
                        })
                        .unwrap();
                })
                .unwrap();
            }

            cx.update(|cx| {
                let _ = window.update(cx, |app, _window, _cx| {
                    if let Some(tx) = app.cmd_tx.take() {
                        let (dtx, drx) = tokio::sync::oneshot::channel();
                        if tx.try_send(BackendCommand::ShutdownAllRuntimes(dtx)).is_ok() {
                            let _ = drx.blocking_recv();
                        }
                    }
                });

                completed_inner.store(true, std::sync::atomic::Ordering::SeqCst);
                cx.quit();
            })
            .expect("app quit");
        })
        .detach();
    });

    assert!(completed.load(std::sync::atomic::Ordering::SeqCst));
}
