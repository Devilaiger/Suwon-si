# Security Policy & Documentation Verification Mandate (`security.md`)

> **Classification:** Mandatory Engineering Policy
>
> **Scope:** Applies to all components of the **Global Multi-Agent Chat & Tool-Call System**—Rust GPUI Frontend, Python `asyncio` Backend & Multi-Agent Orchestrator, gRPC (HTTP/2 over UDS/Localhost) IPC, Tool-Call Execution Layer, SQLite Metadata Store, and Local Filesystem Media/Frame Store. Works in strict conjunction with [`agents.md`](./agents.md), [`production.md`](./production.md), and [`database.md`](./database.md).

---

## 1. ABSOLUTE MANDATE: Documentation-Verified Changes Only

**Strict Rule:** **Every code change, dependency update, Protobuf schema edit, SQLite pragma/migration, tool-call handler, or configuration change MUST be explicitly verified against authoritative documentation before it is written, merged, or deployed.**

### 1.1 Zero-Hallucination & Ground-Truth Enforcement
In a multi-agent system with tool execution and a pre-1.0 Rust GUI framework (GPUI), unverified assumptions create silent security vulnerabilities (e.g., insecure defaults, improper permission flags, memory leaks, or broken sandboxing). Therefore:

1. **No Unverified APIs:** Never use a GPUI method, `tonic` transport option, `grpc.aio` interceptor, Python `asyncio` subprocess flag, or SQLite `PRAGMA` / `STRICT` DDL clause without confirming its exact signature, behavior, and security implications in the official documentation listed in [`agents.md`](./agents.md).
2. **Project Doc Alignment:** Every change MUST be checked for compliance against **all four project documents**: [`agents.md`](./agents.md), [`production.md`](./production.md), [`security.md`](./security.md), and [`database.md`](./database.md).
3. **Version-Locked Verification:** Documentation checks MUST match the **exact pinned version** in `Cargo.lock` and Python lockfiles—never rely on outdated blog posts or mismatched major versions.
4. **Synchronized with the 5-Prompt Rule:** AI agents operating on this codebase MUST obey the **Every-5-Prompts Documentation Refresh Mandate** in [`agents.md`](./agents.md) in addition to per-change verification.

### 1.2 Mandatory Change Verification Record
Every pull request, commit summary, or AI-generated patch MUST include a brief **Doc Verification Block**:
```text
[SECURITY DOC-VERIFICATION]
- Change Scope: <files / layer modified>
- Project Docs Checked: agents.md, production.md, security.md, database.md
- Upstream Docs Verified: <Exact URL(s) + pinned crate/package version>
- Security Impact Checked: <Auth / Tool Sandbox / SQLite / FS Path / UI Safety / None>
```
**Enforcement:** Any change lacking documentation verification—or relying on undocumented/guessed API behavior—is classified as a **Security Defect** and MUST be rejected until verified.

---

## 2. Threat Model for This Multi-Agent System

Because **humans**, **your primary AI**, and **external/peer AI agents** share chat rooms and invoke **tool calls**, the system faces elevated security boundaries:

| Threat Vector | Concrete Risk in This Project | Primary Defense |
| :--- | :--- | :--- |
| **Indirect Prompt Injection** | An external AI agent or untrusted tool output injects instructions tricking your primary AI into calling destructive tools. | Strict role provenance (`participants.principal_type`), data/instruction separation, HITL approval gates, per-agent `tool_allowlist_json`. |
| **Malicious Tool Execution** | Command injection, arbitrary file read/write, or secret exfiltration via tool-call inputs. | Strict Protobuf/JSON Schema validation, `shell=False` subprocesses, OS sandboxing, least-privilege tool allowlists. |
| **Local IPC Hijacking** | Another local process connects to the gRPC UDS or localhost port to impersonate the UI or inject tool approvals. | `0700` dir + `0600` UDS permissions, peer credential checks, loopback-only binding + cryptographic bearer tokens. |
| **Storage Attacks** | SQL injection via agent metadata, path traversal (`../../`) via media/frame filenames, or decompression bombs in GPUI. | 100% parameterized SQLite queries, `STRICT` schema + content-addressed `SHA-256` paths ([`database.md`](./database.md)), image dimension/size caps. |
| **UI Spoofing** | An AI agent formats Markdown to mimic a Human message or a "Tool Approved" system banner. | Native GPUI structural role badges outside Markdown renderers; approvals only accepted from verified human UI actions. |
| **Runaway Agent Loops / DoS** | Adversarial or buggy AI agents flood gRPC streams, exhaust disk with frames, or trigger infinite tool loops. | gRPC message caps, per-room hop/tool limits, disk quotas, per-agent rate limits, global UI kill-switch (`EmergencyStopAll`). |

---

## 3. Multi-Agent & Tool-Call Security Controls

### 3.1 Provenance & Trust Boundaries
* **Strict Trust Tiers:** Every participant identity in the backend and SQLite `participants` / `messages` tables ([`database.md`](./database.md)) MUST carry an immutable `principal_type`: `HUMAN`, `PRIMARY_AI`, `EXTERNAL_AGENT`, or `SYSTEM`.
* **Never Elevate Peer Agents:** An `EXTERNAL_AGENT` message MUST NEVER be granted `SYSTEM` privileges, modify system prompts, or self-approve tool calls.
* **Untrusted Tool Outputs:** Treat ALL tool-call outputs (web fetches, file contents, external API responses) as **untrusted data**, wrapped in distinct structured protocol fields (`ToolCallOutput`)—never concatenated as raw instructions.

### 3.2 Tool Capability Model & Human-in-the-Loop (HITL)
* **Default-Deny Tool Registry:** Agents can only invoke tools explicitly listed in `participants.tool_allowlist_json` ([`database.md`](./database.md)) AND permitted by `room_participants.can_invoke_tools = 1`.
* **Risk Classification:** Every registered tool MUST declare a risk tier enforced in `tool_calls.risk_tier`:
  * `TIER_0_READ_SAFE`: Pure computation or read-only access to explicitly scoped workspace data (auto-allowed if configured).
  * `TIER_1_MUTATING`: Writes to scoped local workspace, spawns local compute, or sends outbound network requests (**requires HITL approval** unless user grants a scoped session allowance).
  * `TIER_2_PRIVILEGED`: Shell commands, arbitrary filesystem access, credentialed external APIs, or destructive operations (**MANDATORY explicit per-call HITL approval** in GPUI).
* **Cryptographic/Bound Approval Integrity:** Approval RPCs (`SubmitToolApproval`) sent from GPUI MUST reference the exact `tool_call_id` AND the canonical `args_sha256` stored in `tool_calls` ([`database.md`](./database.md)). The backend persists the decision into `tool_approvals` and MUST verify `tool_approvals.args_sha256 == tool_calls.args_sha256` before transitioning to `RUNNING`.

### 3.3 Tool Execution Sandboxing (Python `asyncio`)
* **Forbidden Primitives:** NEVER pass AI-generated strings to `eval()`, `exec()`, `pickle.loads()`, `yaml.load()` (use `safe_load`), or `asyncio.create_subprocess_shell()` (`shell=True`).
* **Argument Arrays Only:** Invoke external binaries exclusively via `asyncio.create_subprocess_exec(binary, *validated_args)` with an explicit, scrubbed environment (`env={...}`—never inherit secret API keys into untrusted tools).
* **Resource & Time Bounds:** Enforce strict wall-clock timeouts, memory/CPU limits (`rlimit`/cgroups/job objects), restricted working directories, and capped stdout/stderr byte capture to prevent memory exhaustion.

---

## 4. IPC & Transport Security (gRPC over UDS / Localhost)

### 4.1 Unix Domain Sockets (macOS / Linux)
* Create a dedicated private runtime directory with mode **`0700`** (owner read/write/execute only).
* Verify directory ownership matches the current user UID and is NOT a symlink before binding.
* Set socket file permissions strictly to **`0600`** immediately on creation.
* Where platform-supported, verify client PID/UID via peer credentials (`SO_PEERCRED` on Linux / `LOCAL_PEERCRED` on macOS).

### 4.2 Localhost Loopback Fallback (Windows / TCP Mode)
* Bind **exclusively** to `127.0.0.1` (or `::1`). **NEVER bind to `0.0.0.0` or `::`**.
* Generate a high-entropy per-session secret (`secrets.token_urlsafe(32)`) on startup, pass it securely to the GPUI process (never via world-readable command-line arguments visible in `ps`), and validate it in constant time (`hmac.compare_digest`) inside a `grpc.aio.ServerInterceptor` on every RPC.
* If transport is ever extended across machines/networks, **mutual TLS (mTLS)** using `rustls` (Rust `tonic`) and verified TLS certificates (`grpc.aio`) is mandatory.

### 4.3 Protocol DoS Defenses
* Enforce explicit `max_decoding_message_size` and `max_encoding_message_size` on both client and server (see [`production.md`](./production.md)).
* Enforce per-stream rate limits and reject `*_UNSPECIFIED` or unknown/malformed Protobuf enum values cleanly with `INVALID_ARGUMENT`.

---

## 5. Storage Security (SQLite & Local Filesystem)

> **Schema & Path Reference:** All table constraints, `STRICT` typing rules, and directory layouts are governed by [`database.md`](./database.md).

### 5.1 SQLite Hardening
* **Parameterized Queries Only:** 100% of SQL statements MUST use bound parameters (`?` or `:name`). Zero f-strings, `%` formatting, or string concatenation in SQL—even for internal metadata or JSON paths.
* **Disable Dangerous Extensions:** Keep `enable_load_extension(False)` (default) and never load untrusted SQLite extensions.
* **File Permissions:** Ensure `db/`, `blobs/`, `backups/`, and `tmp/` ([`database.md`](./database.md)) have mode `0700`, and `chat.db`, `chat.db-wal`, `chat.db-shm`, and stored blobs have mode `0600`.
* **Authorizer / Read-Only Separation:** Where tools are granted read access to chat history, use a dedicated read-only SQLite connection (`mode=ro` / `PRAGMA query_only = ON`) with `set_authorizer()` restricting access strictly to approved tables/views.

### 5.2 Local Filesystem Blob Store Hardening
* **Zero User/Agent Filenames on Disk:** Never use an agent-supplied or user-supplied filename to construct filesystem paths. Store all heavy media and frames strictly under content-addressed paths (`media_blobs.rel_path = 'blobs/<sha256[0..2]>/<sha256>'`), keeping original display filenames only as inert metadata in `message_media.display_filename` ([`database.md`](./database.md)).
* **Path Canonicalization:** Any workspace tool accessing user files MUST resolve paths with `Path.resolve(strict=False)` and verify `target.is_relative_to(allowed_root)` while rejecting symlink escapes.
* **Media Validation:** Validate magic bytes / MIME type and enforce strict file-size and pixel-dimension limits before writing or rendering media/frames to block decompression bombs and parser exploits.

### 5.3 Secrets & Credential Hygiene
* **OS Keychain Only:** Store LLM API keys, external agent credentials, and OAuth tokens in the OS secure keychain (macOS Keychain, Windows Credential Manager, Linux Secret Service / libsecret).
* **Zero Plaintext Leakage:** Secrets MUST NEVER be committed to Git, stored plaintext in SQLite (`participants.config_json`, `messages`, or `tool_calls` in [`database.md`](./database.md)), sent to external AI agents, or written to structured logs / crash dumps.
* **Automated Redaction:** Run a log/audit redaction filter across both Rust and Python loggers to mask common bearer tokens, API key prefixes, and `Authorization` metadata headers.

---

## 6. Frontend Security (Rust + GPUI)

1. **Memory Safety Mandate:** Apply `#![forbid(unsafe_code)]` at the crate root for application-level Rust crates. Any unavoidable FFI/platform `unsafe` code must be isolated in a minimal audited module with documented `// SAFETY:` invariants verified against Rust/OS docs.
2. **Untrusted Content Rendering:**
   * Render Markdown and code blocks from AI agents purely as styled GPUI elements—never execute embedded HTML, scripts, or arbitrary terminal escape sequences.
   * Validate all clickable hyperlinks against an explicit URL scheme allowlist (`https://` and `http://` only; block `file://`, `javascript:`, custom OS command URI schemes) and display the full target host before launching the OS browser.
3. **Visual Provenance Integrity:** Render distinct, non-spoofable native GPUI chrome (color-coded header badges, icons, and borders) separating `HUMAN`, `PRIMARY_AI`, `EXTERNAL_AGENT`, and `TOOL_OUTPUT` blocks. HITL tool-approval buttons MUST only respond to genuine GPUI pointer/keyboard events on focused elements.
4. **Global Kill-Switch:** Provide a dedicated, always-accessible GPUI action/shortcut (`Stop All Agents & Tools` -> `EmergencyStopAll` RPC) that immediately cancels all active gRPC streams and terminates running tool subprocesses.

---

## 7. Supply Chain & Dependency Security

* **Lockfiles Mandatory:** Commit `Cargo.lock` (Rust) and pinned hash-verified Python lockfiles (`uv.lock` / `poetry.lock` / `requirements.txt --require-hashes`).
* **Vulnerability Scanning:** Run `cargo audit` (against RustSec) and `pip-audit` on every dependency upgrade and before every release.
* **Minimal Dependencies:** Avoid unmaintained crates or PyPI packages; verify repository ownership and official documentation before adding any new dependency.

---

## 8. Mandatory Security Sign-Off Checklist (Per Change)

- [ ] **Doc Verification Complete:** All modified APIs, pragmas, flags, and schemas verified against pinned official docs and all four project docs (`agents.md`, `production.md`, `security.md`, `database.md`).
- [ ] **No Secrets Exposed:** No credentials in code, SQLite (`participants.config_json` etc.), logs, gRPC error strings, or tool subprocess environments.
- [ ] **Input & Schema Validated:** All gRPC messages and tool-call arguments strictly validated before execution.
- [ ] **Sandbox & HITL Preserved:** No `shell=True`, `eval`, path traversal, or bypassed `args_sha256` human approval checks.
- [ ] **Storage Safe:** Parameterized SQLite queries only; content-addressed `blobs/<prefix>/<sha256>` paths only.
- [ ] **UI Safe:** Provenance badges intact; links and media frames validated before rendering.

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
