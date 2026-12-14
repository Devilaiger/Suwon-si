//! Contract tests for the Harness workspace view.
//!
//! The Harness view is the operator's entry point to the built-in engine. It
//! must keep the controls that make a standalone run possible, and it must
//! not re-introduce the GPUI preparation hazard the lifecycle suite checks.

use std::path::PathBuf;

fn harness_source() -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("components")
        .join("harness.rs");
    std::fs::read_to_string(&path).expect("read components/harness.rs")
}

#[test]
fn harness_view_exposes_the_operator_controls() {
    let source = harness_source();
    for control in [
        "Providers",
        "Agents",
        "Add provider",
        "Add agent",
        "New session",
        "Start session",
        "Continue session",
        "Stop this run",
        "Conversation",
        "Activity",
        "Run history",
        "Duration",
        "Find a session",
        "Add workspace",
        "Default workspace",
        "Standard mode",
        "Configured models",
        "Open tools sidebar",
        "Workspace files",
        "New terminal",
        "Browser",
        "More tools",
        "Copy conversation as Markdown",
        "Copy session ID",
    ] {
        assert!(
            source.contains(control),
            "the Harness view must offer the {control} control"
        );
    }
    assert!(!source.contains("Switch to Chat room"));
    let menu = include_str!("../src/components/overlays.rs");
    assert!(menu.contains("ws-mode-harness") && menu.contains("ws-mode-chat-room"));
}

#[test]
fn harness_view_labels_the_two_kinds_of_session_start() {
    let source = harness_source();
    // A new task opens a fresh session; continuing restores the saved one.
    assert!(source.contains("start_harness_task(false"));
    assert!(source.contains("start_harness_task(true"));
}

#[test]
fn harness_view_never_pairs_hidden_with_hover() {
    let source = harness_source();
    let lines: Vec<&str> = source.lines().collect();
    for (idx, line) in lines.iter().enumerate() {
        if !line.contains(".hidden()") {
            continue;
        }
        let window = lines[idx..(idx + 6).min(lines.len())].join(" ");
        assert!(
            !window.contains(".group_hover(") && !window.contains(".hover("),
            "line {}: `.hidden()` must never be paired with hover-driven display",
            idx + 1
        );
    }
}

#[test]
fn harness_commands_reach_the_backend_through_the_command_channel() {
    let state = std::fs::read_to_string(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("src")
            .join("state.rs"),
    )
    .expect("read state.rs");
    for command in [
        "RefreshHarness",
        "SaveHarnessProvider",
        "SaveHarnessAgent",
        "StartHarnessRun",
        "WatchHarnessRun",
        "StopHarnessRun",
    ] {
        assert!(
            state.contains(command),
            "the backend command {command} must be handled"
        );
    }
}
