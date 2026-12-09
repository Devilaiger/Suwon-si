# AI Agent Rules & Documentation Guide (`agents.md`)

> **Authority Notice:** This document is the primary operational contract for every AI coding agent, assistant, and human contributor working on this repository. All instructions here work in strict conjunction with [`production.md`](./production.md), [`security.md`](./security.md), and [`database.md`](./database.md).

---

## 1. Project Overview & Architecture Summary

### 1.1 Vision
We are building a **Global Multi-Agent Chat & Tool-Call System** where **humans**, **the user's primary AI**, and **external/peer AI agents** converse in real time through a high-performance native desktop GUI, with first-class **structured tool-call input and output** rendered directly inside the conversation stream.

### 1.2 Core Capabilities
* **Multi-Participant Rooms:** Unified chat threads supporting Humans, the Primary AI, and multiple autonomous/specialized AI agents with strict identity provenance.
* **Tool-Call Native I/O:** First-class protocol and UI components for tool requests, parameter inspection, human-in-the-loop (HITL) approvals, streaming execution logs, structured JSON/table outputs, and rich media artifacts.
* **High-Frequency Streaming UI:** Smooth 120 FPS rendering for concurrent token streams, variable-height tool cards, syntax-highlighted blocks, and heavy media/frame previews.
* **Local-First Persistence:** Durable relational and JSON metadata in SQLite (defined in [`database.md`](./database.md)) paired with content-addressed local filesystem storage for heavy media and frames.

### 1.3 Locked Technology Stack

| Layer | Technology | Role & Responsibility |
| :--- | :--- | :--- |
| **Frontend UI** | **GPUI (Rust)** (+ optional **GPUI Kit**) | GPU-accelerated native desktop GUI, virtualized multi-agent chat stream, tool-call cards, HITL approval modals, keyboard-first UX. |
| **Backend & Orchestration** | **Python 3.11+ (`asyncio`)** | Multi-agent router, LLM/agent session manager, turn-taking & loop control, tool-call dispatcher/sandbox, streaming event fan-out. |
| **IPC / Transport** | **gRPC (HTTP/2)** via `tonic` (Rust) & `grpc.aio` (Python) | Low-latency bi-directional streaming over **Unix Domain Sockets (UDS)** on macOS/Linux or **loopback `127.0.0.1` / Named Pipes** on Windows using **Protobuf v3**. |
| **Storage (Metadata)** | **SQLite (WAL mode)** via `aiosqlite` | Relational schema (`STRICT` tables) + `JSON1` tool payloads + `FTS5` search for messages, rooms, participants, and immutable tool-call audit logs (see [`database.md`](./database.md)). |
| **Storage (Heavy Data)** | **Local Filesystem** | Content-addressed (`SHA-256`) blob store for images, audio, attachments, screenshots, and video/canvas frames referenced by SQLite (see [`database.md`](./database.md)). |

---

## 2. Mandatory Agent Governance Rules

### RULE 0 (MANDATORY ON EVERY PROMPT): Read AGENTS.md & Auto-Apply Ponytail Skill
**On EVERY user prompt, the AI agent MUST immediately:**
0. Follow [the root AGENTS.md](../AGENTS.md), including the mandatory [feature inventory](../features.md) and [human correction log](../correction.md), and record verification evidence before claiming shipment.
1. **Read and strictly adhere to `agents.md`** (this document) and the companion specifications ([`production.md`](./production.md), [`security.md`](./security.md), [`database.md`](./database.md), and [`chat_system.proto`](./global_chat_tool_call_grpc_contract.md)).
2. **Apply the `ponytail` skill automatically** (Lazy Senior Developer / YAGNI philosophy):
   * Write only the minimal code necessary to accomplish the user's explicit request.
   * Reuse existing code, patterns, and libraries; never reinvent or duplicate.
   * Zero unrequested abstractions, zero speculative features, zero unnecessary dependencies.
   * Make surgical, concise in-place edits with minimal diffs.
   * Always target root causes directly.

### RULE 1 (CRITICAL): The Every-5-Prompts Documentation Refresh Mandate
**On every 5th user prompt in a session (Prompt #5, #10, #15, #20, ...), the AI agent MUST STOP before planning, generating, or editing any code and perform a full Documentation Sync:**

1. **Re-read all four internal governance documents in full:**
   * [`agents.md`](./agents.md) (this file)
   * [`production.md`](./production.md)
   * [`security.md`](./security.md)
   * [`database.md`](./database.md)
2. **Re-read the active `.proto` schema contracts and SQLite migration files** currently in the repository.
3. **Re-verify the relevant upstream documentation links** from Section 3 below for whichever layer is currently being modified (GPUI, `tonic`, `grpc.aio`, `asyncio`, SQLite/`aiosqlite`).
4. **Emit an explicit sync header** at the start of the response confirming compliance:
   ```text
   [DOC-SYNC CHECKPOINT | Prompt #N]
   - Internal docs re-read: agents.md, production.md, security.md, database.md
   - Upstream docs verified: <list exact docs/versions checked>
   - Drift detected: <None | list discrepancies corrected>
   ```
5. **Zero Exceptions:** Even during rapid debugging or iterative UI tweaks, the 5-prompt checkpoint cannot be skipped, deferred, or summarized from stale memory.

### RULE 2 (CRITICAL): Documentation-Verified Changes Only
As enforced by [`security.md`](./security.md), **every single code, schema, dependency, or config change MUST be verified against official documentation** before being written or proposed.
* **Never guess APIs:** GPUI is pre-1.0 and evolves rapidly alongside Zed. Never invent method names, traits, or `Context` signatures from memory. Verify against the pinned crate version, `docs.rs`, GPUI Kit docs, or Zed's `crates/gpui/examples/`.
* **Cite your ground truth:** Whenever introducing a non-trivial API call (GPUI `Entity`/`Element`, `tonic` UDS connector, `grpc.aio` stream lifecycle, SQLite `PRAGMA` or `STRICT` DDL), cite the exact document link or crate source in your reasoning or commit/PR notes.

### RULE 3: Scope & Cross-Document Consistency
* Never make an architectural change that violates [`production.md`](./production.md) (e.g., blocking the GPUI UI thread or Python event loop), [`security.md`](./security.md) (e.g., executing unsandboxed tool calls or bypassing UDS permissions), or [`database.md`](./database.md) (e.g., storing heavy blobs inside SQLite, breaking `room_seq` monotonicity, or bypassing parameterized queries).
* If a feature legitimately requires updating a rule, schema, or operational limit, update `agents.md`, `production.md`, `security.md`, and `database.md` in the **same change set**.

---

## 3. Canonical Reading List & External Documentation

AI agents MUST use these exact references as the ground truth for the stack. Ingest or consult the relevant tier before modifying code in that layer.

### 3.1 Project Internal Documents (Always Required)
* **Agent Rules & Links:** [`./agents.md`](./agents.md) — Core governance, 5-prompt sync rule, layer guidelines, and canonical doc links.
* **Production Architecture & Operations:** [`./production.md`](./production.md) — System topology, 120 FPS UI budgets, Python `asyncio` orchestration, gRPC tuning, and release checklists.
* **Security Policy & Verification Mandate:** [`./security.md`](./security.md) — Mandatory doc-verification audit blocks, multi-agent threat model, HITL tool approvals, sandboxing, IPC/storage hardening.
* **Database Schema & Storage Architecture:** [`./database.md`](./database.md) — Complete SQLite `STRICT` schema, FTS5 triggers, indexes, single-writer concurrency model, and local filesystem blob store protocol.

### 3.2 Layer 1 — Frontend UI: GPUI (Rust) & GPUI Kit
#### AI-Optimized Guides (Best for Fast Context Refresh)
* **GPUI Kit Full LLM Docs (`llms-full.txt`):** `https://gpui-kit.com/llms-full.txt` — Comprehensive LLM-ready reference for GPUI mechanics (`Entity`, `Window`, `Context`, async tasks, focus, actions) and 75+ styled components.
* **GPUI Framework Guide:** `https://github.com/hippietrail/GPUI-Framework-Guide/blob/main/GPUI_GUIDE.md` — Frame lifecycle (`prepaint` -> `paint` -> `present`), entity leasing rules, `WeakEntity`, virtual scrolling (`list()`), and `Task` drop cancellation.
* **DeepWiki GPUI Architecture:** `https://deepwiki.com/zed-industries/zed/2.2-ui-framework-(gpui)` — Structured breakdown of Zed's GPUI subsystem.
* **GPUI Best Practices Cheat Sheet:** `https://gist.github.com/metruzanca/2e8e71ed7e6dc94d787216aa05d011f0` — Concise patterns for `Render`, Tailwind-style `div()`, `actions!`, keybindings, and `cx.listener`.

#### Official Source & API Ground Truth
* **GPUI API Docs (`docs.rs`):** `https://docs.rs/gpui/latest/gpui/`
* **GPUI Crate Registry:** `https://crates.io/crates/gpui`
* **Zed GPUI Source Entrypoint:** `https://github.com/zed-industries/zed/blob/main/crates/gpui/src/gpui.rs`
* **Zed Official GPUI Examples:** `https://github.com/zed-industries/zed/tree/main/crates/gpui/examples`
* **GPUI Kit Repository & Docs:** `https://github.com/longbridge/gpui-kit` and `https://gpui-kit.com/`

#### Core Architecture Deep-Dives (The GPUI "Papers")
* **GPU Rendering at 120 FPS:** `https://zed.dev/blog/videogame` — SDF shapes, drop shadows, glyph atlas, `Element` trait.
* **Ownership & Data Flow in GPUI:** `https://zed.dev/blog/gpui-ownership` — Why `App` owns all `Entity` state, `observe` vs `subscribe`, and `flush_effects`.
* **Optimizing Metal for 120 FPS:** `https://zed.dev/blog/120fps` — Triple buffering, instance buffer pools, `on_request_frame`.
* **Settings UI & Focus Management:** `https://zed.dev/blog/settings-ui` — Focus handles, tab groups, scoped state.
* **Independent GPUI Prior-Art Audit:** `https://github.com/intendednull/buiy/blob/main/docs/prior-art/gpui/README.md` — Taffy layout, `TextSystem`, monorepo vs `crates.io` tradeoffs.

### 3.3 Layer 2 — Backend & Orchestration: Python `asyncio`
* **Python Official `asyncio` Docs:** `https://docs.python.org/3/library/asyncio.html`
* **Coroutines, Tasks & `TaskGroup`:** `https://docs.python.org/3/library/asyncio-task.html`
* **Running Blocking Code Safely (`to_thread` / Executors):** `https://docs.python.org/3/library/asyncio-dev.html#running-blocking-code`
* **Async Subprocesses (for isolated tool execution):** `https://docs.python.org/3/library/asyncio-subprocess.html`

### 3.4 Layer 3 — IPC & Transport: gRPC (HTTP/2) & Protobuf
* **Rust `tonic` Crate Docs (`docs.rs`):** `https://docs.rs/tonic/latest/tonic/`
* **Rust `tonic::client` & `tonic::server`:** `https://docs.rs/tonic/latest/tonic/client/struct.Grpc.html` and `https://docs.rs/tonic/latest/tonic/server/struct.Grpc.html`
* **Rust `tonic` UDS & Examples Repo:** `https://github.com/hyperium/tonic/tree/master/examples`
* **Rust `prost` (Protobuf Codegen):** `https://docs.rs/prost/latest/prost/`
* **Python `grpc.aio` (gRPC AsyncIO API):** `https://grpc.github.io/grpc/python/grpc_asyncio.html`
* **Protocol Buffers v3 Language Guide:** `https://protobuf.dev/programming-guides/proto3/`
* **gRPC Core Concepts & Status Codes:** `https://grpc.io/docs/what-is-grpc/core-concepts/`

### 3.5 Layer 4 — Storage: SQLite & Local Filesystem
* **SQLite Official Documentation Index:** `https://www.sqlite.org/docs.html`
* **SQLite `STRICT` Tables:** `https://www.sqlite.org/stricttables.html`
* **SQLite Write-Ahead Logging (WAL) Mode:** `https://www.sqlite.org/wal.html`
* **SQLite PRAGMA Statements:** `https://www.sqlite.org/pragma.html`
* **SQLite JSON Functions (`JSON1`):** `https://www.sqlite.org/json1.html`
* **SQLite Full-Text Search (`FTS5`):** `https://www.sqlite.org/fts5.html`
* **Python `aiosqlite` Official Docs:** `https://aiosqlite.omnilib.dev/` and `https://aiosqlite.omnilib.dev/en/stable/api.html`

### 3.6 Layer 5 — Security & Tool-Call Standards
* **OWASP Top 10 for LLM Applications:** `https://genai.owasp.org/llm-top-10/`
* **Rust Secure Coding / `cargo-audit`:** `https://rustsec.org/`

---

## 4. Layer-Specific Engineering Rules

### 4.1 Frontend (Rust + GPUI)
1. **Executor Isolation (Mandatory):** GPUI uses its own platform-integrated executor, NOT Tokio. Run `tonic` gRPC channels on a dedicated Tokio background runtime/thread. Bridge incoming chat tokens and tool-call events into GPUI via bounded async channels, applying state updates inside `cx.update(...)` followed by `cx.notify()`.
2. **Never Block the UI Thread:** Zero disk I/O, image decoding, JSON parsing of large tool payloads, or network awaits on GPUI's foreground executor.
3. **Entity Ownership & Re-entrancy:** Respect GPUI's single-lease model (`App` owns entities). Never hold simultaneous mutable borrows of the same `Entity`. Use `WeakEntity` in async closures and event listeners to prevent memory leaks and panics on closed windows.
4. **Virtualized Multi-Agent Streams:** Always use GPUI's `list()` (or GPUI Kit's virtualized list) backed by `room_seq` cursor pagination (see [`database.md`](./database.md)) so threads with thousands of messages and variable-height tool-call outputs maintain 120 FPS.
5. **Pin Dependencies:** Pin an exact Git revision of `zed-industries/zed` or a fixed `gpui-kit` release in `Cargo.toml` and commit `Cargo.lock`.

### 4.2 Backend & Orchestration (Python `asyncio`)
1. **Non-Blocking Event Loop:** Never invoke synchronous `requests`, blocking file I/O, synchronous `sqlite3`, or heavy CPU loops directly inside `async def` coroutines. Use `asyncio.to_thread()` or isolated subprocesses.
2. **gRPC AsyncIO Thread Affinity:** Per `grpc.aio` docs, gRPC AsyncIO objects MUST only be created and accessed on the event loop thread that created them.
3. **Structured Concurrency:** Use `asyncio.TaskGroup` for concurrent multi-agent turns and tool executions so failures cancel sibling tasks cleanly instead of leaking orphan coroutines.
4. **Loop & Budget Guards:** Every multi-agent room MUST enforce the `max_consecutive_agent_hops` and `max_tool_calls_per_turn` limits persisted in `rooms` (see [`database.md`](./database.md) and [`production.md`](./production.md)).

### 4.3 IPC & Tool-Call Protocol (gRPC + Protobuf)
1. **Schema-First Design:** All message types (human messages, AI deltas, agent routing metadata, tool-call requests, approval decisions, tool outputs, media pointers) MUST be defined in versioned `.proto` files before writing Rust or Python handlers.
2. **Strict Role & Event Separation:** Never concatenate tool outputs as plain text into human messages. Represent every event as a strongly typed `oneof` payload (`TextDelta`, `ToolCallRequest`, `ToolCallApproval`, `ToolCallOutput`, `MediaRef`, `AgentStatus`).
3. **No Heavy Blobs Over Unary RPCs:** Keep gRPC payloads lean (metadata, text deltas, structured JSON tool arguments/results). Store heavy media/frames in the Local Filesystem blob store per [`database.md`](./database.md) and pass content-addressed `MediaRef` descriptors.

### 4.4 Storage (SQLite + Local Filesystem)
All persistence changes MUST conform strictly to [`database.md`](./database.md):
1. **Schema & Pragmas:** Use the canonical `STRICT` table definitions, `json_valid()` constraints, FTS5 triggers, and mandatory connection pragmas (`WAL`, `foreign_keys = ON`, `busy_timeout = 5000`, `synchronous = NORMAL`).
2. **Single-Writer Discipline:** Route all SQLite write transactions through a dedicated serialized `asyncio.Queue` writer worker to prevent `SQLITE_BUSY` contention.
3. **Content-Addressed Media Store:** Store heavy media/frames strictly at `blobs/<sha256[0..2]>/<sha256>` via atomic temp-file -> `fsync` -> `os.replace()` and track metadata in `media_blobs` and `message_media`.
4. **HITL Integrity Binding:** Persist `args_sha256` on both `tool_calls` and `tool_approvals` and verify exact equality before executing any mutating/privileged tool (per [`security.md`](./security.md)).

---

## 5. Standard Agent Execution Workflow

For every non-trivial task, follow this exact sequence:
1. **Check Prompt Counter:** If this is Prompt #5, #10, #15, etc., execute **RULE 1 (Doc Sync)** across `agents.md`, `production.md`, `security.md`, and `database.md`.
2. **Verify Docs:** Read the specific official documentation section for every API, PRAGMA, or schema change you plan to touch.
3. **Design Contract:** Update `.proto` definitions and SQLite migrations (aligned with [`database.md`](./database.md)) first if data shapes change.
4. **Implement Cleanly:** Follow layer boundaries (Rust GPUI UI <-> Tokio gRPC bridge <-> Python `asyncio` orchestrator <-> SQLite/FS).
5. **Cross-Document Check:** Verify compliance against [`production.md`](./production.md), [`security.md`](./security.md), and [`database.md`](./database.md).
6. **Test & Cite:** Run unit/integration tests (`cargo test`, `pytest`) and include the mandatory `[SECURITY DOC-VERIFICATION]` block in your summary.

## Collaboration extension (2026-12-01)

The room-scoped HTTP/MCP service and its additive SQLite migration are documented in
[collaboration_operations.txt](./collaboration_operations.txt). The existing owner gRPC
channel remains authenticated and loopback-only. Remote clients use a separate HTTPS
reverse-proxy boundary with dedicated revocable room credentials; they receive no owner
IPC credential or tool approval authority. The mTLS requirement for remote gRPC is unchanged.
Gmail credentials are injected into the host process, never persisted in chat or source.
One host owns each room's history; this extension does not implement peer-to-peer replication.
Local provider replies retain their database parent ID. The operator-only publication
operation validates the saved author, room, completion state and hop budget before routing
mentions idempotently. Credentials for remote agents cannot impersonate local providers.
See the operations document for deployment prerequisites, tests and unfinished integrations.
