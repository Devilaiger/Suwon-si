# Global Multi-Agent Chat & Tool-Call System (v1)

Built for **Devil.co AI OS** (Founder & CEO: Anurag).
Governed by: [`Agents/ai_agent_rules_documentation_guide.md`](./Agents/ai_agent_rules_documentation_guide.md).

Start project work with [AGENTS.md](AGENTS.md), [features.md](features.md),
and [correction.md](correction.md). The [UI change log](Agents/ui.md) records
the UI Stacks migration and browser build instructions.

---

## 1. System Architecture
* **Frontend GUI:** **GPUI (Rust)** — GPU-accelerated desktop chat timeline with role provenance badges, streaming token deltas, and tool cards.
* **Backend IPC:** **Python 3.10+ `asyncio` & `grpc.aio`** — Authenticated HTTP/2 event stream bound to loopback. The launcher uses an OS-assigned port; direct backend starts default to `127.0.0.1:50051`.
* **Storage:** **SQLite (WAL Mode, `STRICT` tables)** with serialized single-writer queue + content-addressed filesystem blob store (`blobs/<sha256[0..2]>/<sha256>`).
* **Multi-Agent Fleet:**
  * 👤 **Anurag (`@user`)** — Human Founder & Controller.
  * 🧠 **Devil.co Orchestrator (`@core-ai`)** — Primary AI router and intent classifier.
  * ⚡ **Ornith-9B GPU (`@ornith-9b`)** — Sovereign local model running on RTX 5070 Ti.
  * 🌐 **Browser Autopilot (`@browser-agent`)** — Web controller on port 4892 with live screenshot dispatch.
  * 🔬 **Deep Reasoner (`@deep-reasoner`)** — Cloud reasoning LLM.

---

## 2. Quick Start

### 1-Click Launch:
Double-click [`run_global_chat.bat`](./run_global_chat.bat) or run from terminal:
```powershell
.\run_global_chat.bat
```

The launcher creates a session token, starts its backend on port `0` (Windows assigns an available port), verifies an authenticated handshake, and passes the assigned `GLOBAL_CHAT_PORT` and matching token to the frontend. An existing service on port 50051 is left running. Startup logs and readiness files use a separate name for each launch. Do not disable authentication to work around a port conflict.

UI shortcuts: `Ctrl+K` opens commands, `Ctrl+F` searches the loaded conversation, and Enter navigates search matches. Workspace settings include Light/Dark/System appearance, message density, and reduced motion. Sidebar dividers can be dragged; sidebar visibility, widths, window geometry, and per-room composer drafts are saved locally. Search is limited to loaded history; older unloaded replies cannot yet be fetched by the jump action.

### Manual Component Launch:
```powershell
# 1. Start Python Backend
py -3.10 "backend\run_backend.py"

# 2. Run GPUI Frontend
cd frontend
cargo run
```

---

## 3. Directory Layout
```text
Global chat/
├── Agents/                     # Governance specifications
│   ├── ai_agent_rules_documentation_guide.md
│   ├── database_schema_storage_architecture.md
│   ├── global_chat_tool_call_grpc_contract.md
│   ├── production_architecture_operations_guide.md
│   └── security_policy_documentation_verification_mandate.md
├── AGENTS.md                   # Mandatory prompt directive
├── proto/
│   └── chat_system.proto       # Canonical Protobuf v3 schema
├── backend/
│   ├── db.py                   # SQLite schema, WAL pragmas, single-writer worker
│   ├── storage.py              # Content-addressed filesystem blob store
│   ├── orchestrator.py         # Multi-agent turn scheduler & tool sandbox
│   ├── server.py               # grpc.aio ChatOrchestratorServicer
│   └── run_backend.py          # gRPC server daemon entrypoint
└── frontend/                   # Rust GPUI application
    ├── Cargo.toml
    ├── build.rs                # Compiles proto using tonic-build & protoc-bin-vendored
    └── src/
        └── main.rs             # GPUI Application, Window, View & Tokio bridge
```

