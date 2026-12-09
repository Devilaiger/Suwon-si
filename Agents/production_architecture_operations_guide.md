# Production Architecture & Operations Guide (`production.md`)

> **Scope:** Production engineering, performance budgets, deployment topology, reliability standards, and operational runbooks for the **Global Multi-Agent Chat & Tool-Call System** (Rust GPUI Frontend + Python `asyncio` Backend + gRPC over UDS/Localhost + SQLite & Local Filesystem). Works in strict conjunction with [`agents.md`](./agents.md), [`security.md`](./security.md), and [`database.md`](./database.md).

---

## 1. System Topology & Data Flow

```text
+-----------------------------------------------------------------------+
|                    FRONTEND PROCESS (Rust + GPUI)                     |
|  +-------------------------------+   +-----------------------------+  |
|  | GPUI Main Thread (120 FPS)    |   | Tokio Runtime Thread        |  |
|  | - Virtualized Chat list()     |<=>| - tonic gRPC Bi-Di Streams  |  |
|  | - Tool-Call Cards & Approvals |   | - Reconnect & Backoff       |  |
|  | - Media/Frame Texture Cache   |   | - Frame/Token Coalescing    |  |
|  +-------------------------------+   +--------------+--------------+  |
+-----------------------------------------------------|-----------------+
                                                      | gRPC (HTTP/2)
                                                      | UDS (macOS/Linux)
                                                      | 127.0.0.1 (Windows)
+-----------------------------------------------------|-----------------+
|                 BACKEND PROCESS (Python 3.11+ asyncio)                |
|  +-----------------------------------------------------------------+  |
|  | grpc.aio Async Server (Event Loop Thread)                       |  |
|  | - Auth/Session Interceptor  - Message Size Caps  - Trace IDs    |  |
|  +-------------------------------+---------------------------------+  |
|                                  |                                    |
|  +-------------------------------v---------------------------------+  |
|  | Multi-Agent Orchestrator & Router (asyncio.TaskGroup)           |  |
|  | - Human <-> Primary AI <-> External/Peer AI Agents              |  |
|  | - Turn Scheduler, Budget Limits, Anti-Loop Circuit Breakers     |  |
|  +------------------+---------------------------+------------------+  |
|                     |                           |                     |
|  +------------------v-----------+   +-----------v------------------+  |
|  | Sandboxed Tool-Call Runner   |   | Persistence Layer            |  |
|  | - Async Subprocesses         |   | - Serialized SQLite Writer   |  |
|  | - Strict Schema Validation   |   |   (aiosqlite, WAL mode)      |  |
|  | - HITL Approval State Machine|   | - Local FS Content-Addressed |  |
|  +------------------------------+   |   Blob Store (Media/Frames)  |  |
+-------------------------------------+---------------------------------+
```

---

## 2. Frontend Production Standards (Rust + GPUI)

### 2.1 Frame Budget & Rendering Performance
* **Target Frame Rate:** 120 FPS (`8.33 ms` frame budget) on supported displays; minimum locked 60 FPS (`16.67 ms`) on baseline hardware.
* **Token Stream Coalescing:** When multiple AI agents stream tokens concurrently over gRPC, do **not** trigger `cx.notify()` per raw token if arrival rate exceeds display refresh. Buffer deltas in the Tokio bridge and flush batches into GPUI state at most once per frame (~8–16 ms).
* **Virtualized Timeline:** All chat streams MUST use GPUI's `list()` (variable-height virtual list) backed by cursor pagination over `room_seq` (defined in [`database.md`](./database.md)). Off-screen Markdown blocks, code highlights, and tool-call JSON trees MUST NOT be laid out or painted.
* **Heavy Media & Frame Handling:**
  * Decode images/video frames off the UI thread (dedicated worker pool) and upload bounded textures to the GPU.
  * Enforce an LRU memory cache cap (e.g., 256 MB default) for decoded frames and media thumbnails; evict textures when threads are switched or scrolled far out of viewport.

### 2.2 Release Build & Packaging
* **Cargo Release Profile:**
  * Enable `lto = "thin"` (or `"fat"` for release artifacts), `codegen-units = 1`, and `strip = "symbols"` (retaining separate debug symbols/dSYM/PDB for crash symbolication).
* **GPU Backend Verification:** Verify rendering on every target platform backend supported by GPUI:
  * macOS: Metal
  * Windows: Direct3D
  * Linux: Vulkan (X11 & Wayland)
* **Panic & Crash Resilience:** Install a structured panic hook that flushes crash diagnostics locally (scrubbed of secrets per [`security.md`](./security.md)) without corrupting UI state or leaving orphaned Python sidecar processes.

---

## 3. Backend & Multi-Agent Orchestration (Python `asyncio`)

### 3.1 Process Lifecycle & Sidecar Supervision
* **Managed Lifecycle:** The Rust GPUI host (or OS service manager) spawns and supervises the Python `asyncio` backend, passing the socket path / loopback address and runtime config via secure environment or private descriptor.
* **Startup Crash Recovery:** Before accepting RPCs, execute the crash-recovery reconciliation defined in [`database.md`](./database.md) (transition orphaned `messages.status = 'STREAMING'` to `INTERRUPTED` and `tool_calls.state = 'RUNNING'` to `FAILED`).
* **Health Checks:** Expose the standard gRPC Health Checking Protocol (`grpc.health.v1.Health`). The Rust client monitors readiness on startup and triggers exponential backoff reconnection (`100ms` -> `5s` cap with jitter) on transient disconnects.
* **Graceful Shutdown (`SIGTERM` / `SIGINT`):**
  1. Stop accepting new RPC streams.
  2. Cancel in-flight LLM/agent requests cleanly and persist partial outputs with `status = INTERRUPTED`.
  3. Terminate active tool-call subprocesses (graceful `SIGTERM`, then `SIGKILL` after grace period).
  4. Flush the SQLite writer queue, run `PRAGMA optimize;`, and execute a passive WAL checkpoint (see [`database.md`](./database.md)).
  5. Remove the Unix Domain Socket file cleanly.

### 3.2 Multi-Agent Reliability & Loop Control
Because humans, your primary AI, and external AI agents share rooms, orchestration MUST defend against cascading failures and infinite agent-to-agent chatter:
* **Turn & Depth Budgets:** Enforce the per-room budgets stored in the `rooms` table ([`database.md`](./database.md)):
  * `max_consecutive_agent_hops`: `8` default without human intervention.
  * `max_tool_calls_per_turn`: `12` default.
  * `tool_execution_timeout_sec`: `30s` default (configurable per tool).
* **Per-Agent Circuit Breakers:** If an external AI agent or tool endpoint fails repeatedly (e.g., 5 consecutive failures), trip its circuit breaker and emit a structured `AgentStatusChanged` event to the GPUI client rather than stalling the room.
* **Event Loop Lag Monitoring:** Run a lightweight periodic watchdog task (`asyncio.sleep(0.5)`) measuring scheduling drift. Log a warning if event loop lag exceeds `100ms` (indicates accidental blocking I/O or CPU starvation).

### 3.3 Deterministic Tool-Call State Machine
Every tool call MUST follow an auditable, persisted state machine in the `tool_calls` and `tool_approvals` tables ([`database.md`](./database.md)) before and after execution:
```text
REQUESTED -> VALIDATED -> [AWAITING_HUMAN_APPROVAL] -> RUNNING -> COMPLETED | FAILED | DENIED | TIMED_OUT | CANCELLED
```
* Every transition emits a timestamped gRPC `ToolCallStateChanged` event (`chat_system.proto`) to update the corresponding tool card in GPUI in real time.

---

## 4. IPC & Transport Operations (gRPC over HTTP/2)

### 4.1 Transport Endpoints
* **macOS / Linux (Primary):** Unix Domain Socket (`unix:///...`) placed inside a user-private runtime directory (e.g., `$XDG_RUNTIME_DIR/global-chat/orch.sock` or app support dir). Remove stale socket files on startup only after confirming no live PID holds the lockfile.
* **Windows (Fallback):** Loopback TCP (`127.0.0.1:<ephemeral_port>`) or Named Pipes, paired with mandatory per-session authentication tokens (see [`security.md`](./security.md)).

### 4.2 HTTP/2 Tuning & Payload Limits
* **Message Size Caps:** Configure explicit `max_decoding_message_size` and `max_encoding_message_size` on BOTH `tonic` (Rust) and `grpc.aio` (Python) to `8 MiB` (never set unlimited).
* **Heavy Media & Frames:** NEVER embed raw multi-megabyte images, audio, or video frames inside chat Protobuf messages. Stream uploads via `IngestMedia` into the Local Filesystem blob store ([`database.md`](./database.md)) and send a lightweight `MediaRef { sha256, rel_path, mime_type, byte_size, width, height, duration_ms }` over gRPC.
* **Keepalives & Flow Control:** Configure HTTP/2 keepalive pings (e.g., `30s` interval, `10s` timeout) to rapidly detect half-open streams on localhost/UDS and release backend tasks.
* **Schema Evolution:** Follow strict Protobuf v3 backwards-compatibility rules in `chat_system.proto`:
  * Never reuse or change field numbers.
  * Mark retired fields `reserved`.
  * Negotiate `protocol_version` in the initial `Handshake` RPC to detect Rust/Python binary mismatches immediately.

---

## 5. Storage Operations (SQLite + Local Filesystem)

> **Canonical Specification:** Complete `STRICT` table DDL, `FTS5` triggers, indexes, migration runbooks, and blob ingestion protocols are defined in [`database.md`](./database.md).

### 5.1 SQLite Production Configuration
Initialize and configure every `aiosqlite` connection with the mandatory pragmas specified in [`database.md`](./database.md):
```sql
PRAGMA journal_mode = WAL;
PRAGMA synchronous = NORMAL;
PRAGMA foreign_keys = ON;
PRAGMA busy_timeout = 5000;
PRAGMA temp_store = MEMORY;
PRAGMA cache_size = -64000; -- ~64 MiB page cache
```
* **Concurrency Pattern:** Allow concurrent read-only connections (`PRAGMA query_only = ON;` for history pagination and `messages_fts` search) while funneling ALL writes through a single serialized `asyncio.Queue` writer task to guarantee zero `SQLITE_BUSY` write collisions.
* **WAL Management:** Monitor `-wal` file size. Run `PRAGMA wal_checkpoint(PASSIVE);` during idle windows and `PRAGMA optimize;` on clean shutdown. Never place `chat.db` on a network filesystem (NFS/SMB).
* **Schema Migrations & Backups:** Execute forward-only, transactional SQL migrations tracked in `schema_migrations` + `PRAGMA user_version` only after taking an online snapshot via `VACUUM INTO` (never raw-copy a live WAL database).

### 5.2 Local Filesystem Blob Store (Heavy Media & Frames)
* **Content-Addressed Layout:** Follow the directory layout (`db/`, `blobs/<sha256[0..2]>/<sha256>`, `backups/`, `tmp/`) and atomic write protocol (`tmp/<uuid>.part` -> `fsync` -> `os.replace()`) defined in [`database.md`](./database.md).
* **Deduplication & Garbage Collection:** Run the scheduled mark-and-sweep GC query from [`database.md`](./database.md) to delete unreferenced `media_blobs` older than the 24-hour retention grace window.
* **Disk Quota Guards:** Monitor free disk space before ingesting heavy media/frame streams; fail gracefully with `RESOURCE_EXHAUSTED` gRPC status before filling the user's drive.

---

## 6. Observability & Production Release Checklist

### 6.1 Structured Telemetry
* **Correlation IDs:** Generate a `trace_id` per user action/agent turn and propagate it via gRPC metadata (`x-trace-id`) across Rust GPUI logs, Python `asyncio` logs, and `messages.trace_id` / `tool_calls.trace_id` audit rows ([`database.md`](./database.md)).
* **Core Metrics:**
  * UI: Frame time p50/p95/p99, dropped frames, active GPU texture memory.
  * IPC: gRPC active streams, RPC error rate by status code, token-to-screen latency.
  * Backend: `asyncio` event loop lag, active agent tasks, tool execution duration/failure rate.
  * Storage: SQLite write queue depth, `-wal` file size, `media_blobs` disk usage.

### 6.2 Pre-Release Production Checklist
- [ ] All code, `.proto`, schema, and config changes passed documentation verification per [`agents.md`](./agents.md) and [`security.md`](./security.md).
- [ ] Rust release build passes `cargo clippy -- -D warnings`, `cargo test`, and 120 FPS scroll/stream soak test.
- [ ] Python backend passes `pytest` (including `asyncio` cancellation, timeout, crash-recovery, and AI-to-AI loop-breaker tests).
- [ ] SQLite migrations from [`database.md`](./database.md) tested on a copy of production-scale chat + tool-call data with WAL enabled.
- [ ] Graceful shutdown leaves zero zombie tool subprocesses, zero corrupted blobs, and clean socket removal.
- [ ] Disk quota and message-size cap tests verified under load.

---

## 7. Web AI Persistent Session & Local Stream Separation Invariants

1. **Web AI Session Dimension Separation:** Keep `ProviderAuthState`, `BrowserLifecycleState`, `JsBridgeState`, and `WindowVisibility` strictly independent. Closing the visible WebView window (`[X]`) hides the window to the persistent background Chromium runtime (`--headless=new` / hidden host) without logging out or clearing auth state, and toggling Debug Mode off restores saved `Hidden` preferences rather than mutating them.
2. **Local Model Channel Separation:** Parse provider reasoning channels (`reasoning_content`/`reasoning`, LM Studio native `reasoning.*`, Ollama `message.thinking`) and `tool_calls` into normalized `LocalStreamEvent` / `LocalStreamBuffers` independently from final assistant `content` across streaming, non-streaming, cancellation, interruption, persistence, and GPUI rendering.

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
