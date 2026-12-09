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

