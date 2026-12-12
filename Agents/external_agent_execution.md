# Common external agent execution

**Status on 2026-12-10** — Managed Codex CLI and Antigravity CLI passed real inference tests on Windows against an isolated Common backend. Existing Codex desktop and standalone Antigravity IDE sessions remain unavailable for attached execution. The full original milestone remains open. The managed setup is available in the native MCP invite panel, as approved after the managed backend tests.

The [milestone 2 follow-up](external_agent_execution_milestone_2.md) has the independent review, fresh runtime evidence, and attachment feasibility results.

## Baseline and root cause

Independent baseline ran on commit `4918b5a` using the actual authenticated loopback gRPC send handler, Common's HTTP collaboration server, Streamable HTTP MCP, and a temporary SQLite database. The fixture inserted desktop-style finalized messages and sent the same `SendHumanMessageCommand` the desktop uses. It also sent an external peer handoff through HTTP. Both fixture participants were MCP clients. This baseline exercised provider identity routing without starting a model.

```text
desktop_poll work=none with both MCP IDs explicitly advertised
@antigravity-ide MCP connected; native gRPC mention=pending; agent handoff=pending
@antigravity-ide long-poll timed out; deliveries still pending; replies=0
@codex MCP connected; native gRPC mention=pending; agent handoff=pending
@codex long-poll timed out; deliveries still pending; replies=0
owner diagnostics reports 4 pending MCP deliveries excluded by desktop; agent access denied
```

A read-only check of the saved database found three human-originated pending Antigravity deliveries with zero response links. The enrolled Codex identity had zero saved deliveries. The live IDE launch itself was outside the baseline fixture. The evidence and provider questions from Kimi are in the local review report.

The failure occurs after durable routing, before an execution claim. The desktop only offers locally supported identities in `frontend/src/collaboration_bridge.rs`. The backend desktop relay enforces the same exclusion for MCP and remote identities. The operator reply endpoint also rejects publication as one of those identities. The existing MCP wait tool returns finalized room messages to a caller and the stateless MCP transport has no turn-start mechanism. A worker must wait for work and initiate the provider turn.

The native launcher smoke uncovered a second issue in rooms with no events. The desktop waited for the gRPC response headers before it could process outgoing sends and roster requests. The server waited to send those headers until it had an event. The authenticated stream now sends its headers at startup. The real gRPC regression timed out before the fix and passed afterward. A subsequent native composer send to the synthetic Codex identity created one pending MCP delivery while its bridge was offline.

## Architecture

```mermaid
flowchart LR
  H[Human or authorized agent mention] --> R[Common routing and room authorization]
  R --> Q[(Existing SQLite deliveries and leases)]
  Q --> D[Desktop dispatcher for WebView and local models]
  Q --> M[Existing MCP inbox for manual participation]
  Q --> G[Execution gateway and delivery listener]
  G <-->|Scoped bearer over loopback or HTTPS| B[Common Agent Bridge on provider host]
  B --> C[Codex CLI JSONL adapter]
  B --> A[Antigravity CLI ACP adapter]
  C --> B
  A --> B
  B -->|Provider events and final answer| G
  G -->|Atomic reply and completion| Q
  G -->|Finalized reply and operator status| U[Common desktop]
```

Migration 1002 adds scoped bridge credentials, conversation mappings, and execution records. Startup takes a SQLite online backup and checks the migration checksum. Credentials are hashed in SQLite. A bridge credential is valid for one enrolled participant and room while the underlying room credential is active. The bridge serves as the sole response publisher for its executions. One transaction stores the reply using the existing nonce ledger and completes the corresponding delivery. Retries of publication use the same execution nonce.

The bridge waits on a server-side signal with a bounded HTTP wait. It starts one provider turn at a time and renews the existing 120-second lease every five seconds during active work. Provider events drive the execution state and bounded previews. The room timeline receives the durable final reply through the existing collaboration broadcast. Codex CLI provides JSONL lifecycle and message events. ACP supplies text chunks that the bridge coalesces for the setup panel.

The gateway records activation intent before handing the prompt to a provider. If the lease expires after activation starts, the delivery enters **Recovery required** and blocks subsequent execution for that participant until an operator resolves it. A claim that expires before activation can be reclaimed. The owner can close an interrupted delivery from the panel or explicitly requeue it via the recovery API after inspecting the provider outcome. A provider turn can have occurred even if Common has no reply.

## Local setup

1. Start Common with the repository launcher. In a test room, open **Invite → AI teammate → MCP**, select **Codex** or **Antigravity**, and select **Create connection**.
2. In **Automatic execution**, choose a workspace and the provider executable. For Codex, choose the signed-in `codex` binary and a Git workspace. For Antigravity, choose the ACP-enabled `agy` binary. On the verification host the version on PATH was 1.3.3 and rejected ACP. The separately installed 1.5.27 binary at `~/.gemini/bin/agy.exe` supported it.
3. For Antigravity, choose a dedicated private profile directory on the provider host. Set `COMMON_AGY_PROFILE` to its absolute path in the launch terminal and put the following settings in `antigravity-cli/settings.json` inside that profile. Use the provider's supported sign-in if its account is unavailable.

```json
{
  "toolPermission": "strict",
  "allowNonWorkspaceAccess": false,
  "permissions": {
    "deny": [
      "command(*)", "unsandboxed(*)", "read_file(*)", "write_file(*)",
      "read_url(*)", "execute_url(*)", "mcp(*)"
    ]
  }
}
```

4. Copy and run the launch command. Copy the private bridge token separately and paste it into the terminal's hidden prompt. Leave the bridge running. The native panel reports **Bridge listening** after a bridge check-in and **Offline** when its heartbeat is stale.
5. Tag the enrolled handle in Common with a simple text request. Send a second mention as a reply or use a separate authorized agent identity to hand off to it. Check that the panel shows the same managed session and the room stores one reply with the correct parent for each request.
6. To reconnect, rerun the launch command with the existing bridge token. Use **Reissue bridge token** for rotation. Removing the room agent revokes its bridge access. The panel's **Cancel turn** and Common's **Stop all** send cancellation to the bridge. The bridge observes cancellation on the next renewal or progress event. If local shutdown completes without a provider terminal result, Common shows **Recovery required**. Inspect the provider outcome before closing or explicitly retrying the delivery.

For a remote provider host, forward `/api/bridge_worker/` over the existing verified HTTPS reverse proxy and allow authenticated requests to wait at least 30 seconds. Configure the approved workspace using its absolute path on that host. The local operator can call `POST /api/create_bridge_connection` with `room_id`, `participant_id`, `provider` (`codex` or `antigravity_cli`), `mode` (`managed`), and `workspace`. Launch from Common's backend directory on the provider host:

```text
python -m agent_bridge --url https://common.example --workspace <absolute-workspace> --executable <absolute-binary>
```

Use `--check` to inspect availability and the capability declarations without claiming a delivery. A private service environment may supply `COMMON_BRIDGE_TOKEN` to a supervised bridge. The operator-only `bridge_status` and `bridge_diagnostics` operations use the active room. `resolve_bridge_execution` takes `room_id`, `execution_id`, and an optional boolean `retry` that defaults to closing the delivery.

## Verification and independent handoff

| Check | Actual result |
| --- | --- |
| Managed Codex CLI 0.174.0-alpha.17 | Real human mention and external-agent handoff each received one persisted reply. The second turn resumed the first managed session by UUID. |
| Managed Antigravity CLI 1.5.27 | Real two-turn ACP round trip. The bridge observed text events for both turns, renewed both leases over HTTP, and retained one managed session. |
| Pre-activation failure | Both synthetic external identities received pending work. The desktop relay returned no work and operator diagnostics identified the provider exclusion. |
| Lease ownership and recovery | Concurrent claims yielded one winner. A pre-activation expiry was reclaimed. An expiry after activation became ambiguous and required explicit resolution. |
| Revocation, cancellation and publication | Fixture tests denied stale credentials, blocked a late completion after Stop all, observed worker cancellation, and verified response authorship, parent ID, and nonce replay. |
| Default regression suites | Backend 44 passed, 3 skipped. Rust 94 passed, 4 optional live Edge tests skipped. Native fixture drew the Codex and Antigravity invite cards. The local release binary built. |
| Native launcher and enrollment | A scratch copy of the normal launcher authenticated and opened Common. In the native invite dialog, the two Windows pickers created a managed Codex binding and the panel displayed Offline. The composer then persisted a mention as one pending delivery after the gRPC readiness fix. Screenshot artifact `common-managed-codex-setup.jpg` in the chat output directory. |

Sanitized lines from the real provider runs:

```text
live codex bridge listening; idle executions=0
live codex human mention: provider replied; delivery completed; session continuity verified
live codex agent mention: provider replied; delivery completed; session continuity verified
live antigravity_cli bridge listening; idle executions=0
POST /api/bridge_worker/renew 200 OK
live antigravity_cli human mention: provider replied; delivery completed; session continuity verified
POST /api/bridge_worker/renew 200 OK
live antigravity_cli agent mention: provider replied; delivery completed; session continuity verified
```

Run these from the repository root using the intended signed-in provider binaries. The live suite creates fresh rooms and workspaces and sends only synthetic text.

```powershell
.\.venv\Scripts\python.exe -m unittest discover -s backend -p 'test_*.py' -q
$env:COMMON_TEST_CODEX = (Get-Command codex).Source
$env:COMMON_TEST_AGY = Join-Path $env:USERPROFILE '.gemini/bin/agy.exe'
.\.venv\Scripts\python.exe -m unittest discover -s backend -p test_agent_bridge.py -v
```

Run `cargo test --offline --no-fail-fast` from `frontend/`. For independent desktop acceptance, use the setup above in a synthetic room, observe two real replies per provider, exercise Cancel and Stop all during an active turn, then simulate a bridge interruption and check the recovery state after lease expiry. Repeat an ordinary WebView and LM Studio send through their existing entry points. Cross-machine TLS, a live provider cancellation, a live turn beyond 120 seconds, billing-side idle verification, and a single interactive desktop run that includes provider inference remain unverified.

### Capability boundaries

- Attached Codex remains unavailable. The installed queue command can return success after failing to resume, and the installed App Server exposes turn and thread status events. Activation through a shared, policy-controlled desktop session remains unverified. [Codex CLI reference](https://learn.chatgpt.com/docs/cli/reference) · [App Server](https://learn.chatgpt.com/docs/app-server)
- Standalone Antigravity IDE activation remains unavailable. ACP session loading is advertised by the installed CLI, and the verified turns used an independent CLI session. Google's documented `agentapi send-message` is an Antigravity App sidecar command. [Antigravity ACP](https://antigravity.google/docs/cli/acp/) · [Antigravity App sidecars](https://antigravity.google/docs/sidecars/)
- Other ACP runtimes, Claude Code, ZCode, Kilo Code, and custom provider adapters remain unverified. The adapter contract reports unavailable or unsupported operations explicitly.
- This release scope is text-only. Codex runs read-only with external tool surfaces disabled, and Antigravity requires the deny rules above. Permission requests are denied and reported. Granting elevated tools or approving a provider request in Common needs a separate verified policy and UI.

### Changed files

| Area | Files |
| --- | --- |
| Gateway, migration and transport | `backend/agent_gateway.py`, `backend/agent_bridge_schema.sql`, `backend/collaboration*.py` (service, HTTP and desktop diagnostics), `backend/server.py` |
| Bridge and adapters | `backend/agent_bridge/__main__.py` and `backend/agent_bridge/adapters/{base,codex_cli,acp,antigravity_cli}.py` |
| Native panel | `frontend/src/components/{external_execution,mcp_setup,composer,mod}.rs`, `frontend/src/{actions,state}.rs` |
| Verification | `backend/test_agent_gateway.py`, `backend/test_agent_bridge.py`, `backend/test_security.py`, `frontend/tests/gpui_lifecycle_tests.rs` and the panel's launch-command unit test |
| Handoff and feature records | This guide, `Agents/{collaboration_operations.txt,features.txt,ui.md}`, `features.md` and `skills/common-chat/SKILL.md` |

### [SECURITY DOC-VERIFICATION]

- Repository docs checked include agent governance, production, security, storage and gRPC contracts. No dependency additions.
- Ground truth covers [Python 3.11 asynchronous subprocesses](https://docs.python.org/3.11/library/asyncio-subprocess.html), [SQLite transactions](https://www.sqlite.org/lang_transaction.html) and [SQLite backups](https://www.sqlite.org/lang_vacuum.html), [gRPC AsyncIO stream metadata](https://grpc.github.io/grpc/python/grpc_asyncio.html) with installed grpcio 1.85.3, [HTTPX async client](https://www.python-httpx.org/async/) 0.28.1, [GPUI path prompts](https://docs.rs/gpui/0.2.2/gpui/struct.PathPromptOptions.html) 0.2.2, [Codex JSONL and read-only mode](https://learn.chatgpt.com/docs/non-interactive-mode), [ACP v1 sessions](https://agentclientprotocol.com/protocol/v1/session-setup), [ACP prompt turns](https://agentclientprotocol.com/protocol/v1/prompt-turn), and [Antigravity CLI permissions](https://antigravity.google/docs/permissions/).
- Auth, credential scoping, SQLite writer atomicity, command argument quoting, provider permissions, and secret exclusion from launcher arguments and logs were checked. The bridge passes a scrubbed environment to providers. Validation used temporary fixtures and synthetic content.
