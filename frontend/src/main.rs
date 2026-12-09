#![allow(unused)]

pub mod global_chat {
    tonic::include_proto!("globalchat.v1");
}

pub mod types;
pub mod theme;
pub mod icons;
pub mod time;
pub mod attachments;
pub mod capabilities;
pub mod preprocessors;
pub mod conversation_memory;
pub mod file_preview;
pub mod overlay_layout;
pub mod local_models;
pub mod persistence;
pub mod state;
pub mod actions;
pub mod collaboration_bridge;
pub mod key_handler;
pub mod components;
pub mod webview;

use gpui::{prelude::*, *};
use state::GlobalChatApp;

fn main() {
    let shutdown_tx_slot: std::sync::Arc<
        std::sync::Mutex<Option<tokio::sync::mpsc::Sender<types::BackendCommand>>>,
    > = std::sync::Arc::new(std::sync::Mutex::new(None));
    let shutdown_tx_app = shutdown_tx_slot.clone();

    Application::new().with_assets(icons::ControlAssets).run(move |cx: &mut App| {
        components::composer_editor::register_composer_keybindings(cx);

        let bounds_path = persistence::window_bounds_file_path();
        let monitor_rects: Vec<(f32, f32, f32, f32)> = cx
            .displays()
            .into_iter()
            .map(|d| {
                let b = d.bounds();
                (b.origin.x.into(), b.origin.y.into(), b.size.width.into(), b.size.height.into())
            })
            .collect();

        let restored = persistence::load_window_bounds_from_path(&bounds_path)
            .and_then(|saved| persistence::validate_window_bounds_against_monitors(&saved, &monitor_rects));

        let initial_window_bounds = if let Some(ref b) = restored {
            let rect = Bounds::new(
                gpui::point(px(b.x), px(b.y)),
                gpui::size(px(b.width), px(b.height)),
            );
            if b.maximized {
                WindowBounds::Maximized(rect)
            } else {
                WindowBounds::Windowed(rect)
            }
        } else {
            WindowBounds::Windowed(Bounds::centered(None, gpui::size(px(1260.0), px(840.0)), cx))
        };

        let saved_restore_state = std::sync::Arc::new(std::sync::Mutex::new(
            restored.unwrap_or_default(),
        ));
        let saved_state_obs = saved_restore_state.clone();
        let bounds_path_obs = bounds_path.clone();

        let window = cx.open_window(
            WindowOptions {
                window_bounds: Some(initial_window_bounds),
                focus: true,
                titlebar: Some(TitlebarOptions {
                    appears_transparent: true,
                    ..Default::default()
                }),
                is_movable: true,
                is_resizable: true,
                is_minimizable: true,
                window_min_size: Some(gpui::size(px(720.0), px(520.0))),
                ..Default::default()
            },
            |_, cx| cx.new(|cx| GlobalChatApp::new(cx)),
        )
        .unwrap();

        window
            .update(cx, |view, window, cx| {
                if let Ok(mut guard) = shutdown_tx_app.lock() {
                    *guard = view.cmd_tx.clone();
                }

                window.set_window_title("Common");
                cx.observe_window_appearance(window, |_, window, cx| { window.refresh(); cx.notify(); }).detach();
                let editor_fh = view.composer_editor.read(cx).focus_handle.clone();
                window.focus(&editor_fh);
                cx.activate(true);

                let shutdown_tx_quit = shutdown_tx_app.clone();
                cx.on_app_quit(move |_this, _cx| {
                    let tx = shutdown_tx_quit.lock().ok().and_then(|mut g| g.take());
                    async move {
                        persistence::flush_preferences().await;
                        if let Some(tx) = tx {
                            let (done_tx, done_rx) = tokio::sync::oneshot::channel();
                            if tx.try_send(types::BackendCommand::ShutdownAllRuntimes(done_tx)).is_ok() {
                                let _ = done_rx.await;
                            }
                        }
                    }
                })
                .detach();

                cx.observe_window_bounds(window, move |_, window, _| {
                    let is_max = window.is_maximized();
                    let wb = window.bounds();
                    let w: f32 = wb.size.width.into();
                    let h: f32 = wb.size.height.into();
                    if w >= 320.0 && h >= 240.0 {
                        if let Ok(mut guard) = saved_state_obs.lock() {
                            guard.maximized = is_max;
                            if !is_max {
                                guard.x = wb.origin.x.into();
                                guard.y = wb.origin.y.into();
                                guard.width = w;
                                guard.height = h;
                            }
                            persistence::queue_window_bounds(bounds_path_obs.clone(), guard.clone());
                        }
                    }
                })
                .detach();

                cx.spawn(async move |this, cx| {
                    let _ = this.update(cx, |this, cx| {
                        this.poll_events(cx);
                    });
                    loop {
                        cx.background_executor().timer(std::time::Duration::from_millis(30)).await;
                        if this.update(cx, |this, cx| {
                            this.poll_events(cx);
                        }).is_err() {
                            break;
                        }
                    }
                }).detach();
            })
            .unwrap();
    });

    let pending_tx = shutdown_tx_slot.lock().ok().and_then(|mut g| g.take());
    if let Some(tx) = pending_tx {
        let (done_tx, done_rx) = tokio::sync::oneshot::channel();
        if tx.try_send(types::BackendCommand::ShutdownAllRuntimes(done_tx)).is_ok() {
            let _ = done_rx.blocking_recv();
        }
    }
}
