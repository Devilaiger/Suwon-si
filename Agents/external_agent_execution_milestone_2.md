# External agent execution milestone 2

**Verdict as of 2026-12-10 — BLOCKED for production attachment.** Managed Codex CLI and Antigravity CLI handled real mentions. A later proof woke the same open Codex desktop chat from Common and published synthetic replies. The Antigravity IDE test woke the operator's existing chat from a native timer. Unattended room input to existing Codex chats and a Common-triggered Antigravity IDE wake remain unavailable. Managed setup stays under **Invite → AI teammate → MCP → Automatic execution**.

The [independent source review](external_agent_execution_m2_review.md) records findings with source lines, the approved changes, and the baseline comparison against `4918b5a` and the local milestone 1 diff. The [milestone 1 implementation report](external_agent_execution.md) records the original durable-queue reproduction and setup. The [independent runtime report](external_agent_execution_m2_test.md) records real provider tests, including negative and interrupted runs.

## Execution paths

```mermaid
flowchart LR
    P[Human or authorized agent mention] --> R[Room membership and mention routing]
    R --> D[(Existing SQLite deliveries and leases)]
    D --> M[Passive MCP inbox]
    D --> W[Desktop WebView and local endpoints]
    D --> G[Agent execution gateway]
    G <-->|Scoped wait, claim, renew and status| B[Bridge on the approved provider host]
    B --> C[Managed Codex CLI JSONL]
    B --> A[Managed Antigravity CLI ACP]
    B -.-> S[Attached mode gated on verified provider support]
    C -->|Provider turn events| B
    A -->|Provider turn events| B
    B -->|Confirmed final reply via execution nonce| G
    G -->|Reply and completion in one transaction| D
    G -->|Lifecycle and preview| U[Common interface]
```

The desktop relay exclusion and stateless MCP transport explain the original activation failure. Mentions reached the existing pending queue, and no component originated a provider turn. The bridge originated the four new managed turns below through that same durable queue. The independent review also confirmed that sending initial gRPC metadata after authentication resolves the idle-room wait for a first server event. [Independent review and baseline links](external_agent_execution_m2_review.md#preserved-paths-and-boundaries)

## Provider capabilities

| Provider | Managed in Common | Existing conversation attachment |
| --- | --- | --- |
| Codex desktop and IDE | Passive MCP setup. Managed turns use the separately identified CLI runtime. | **BLOCKED for production**. A fixed synthetic wake and reply were verified in the already-open desktop chat through the native queue. Unattended room text and IDE integration need their own verification. |
| Codex CLI | **Verified** with `0.174.0-alpha.17`. JSONL turn events and managed UUID resumption. | A supported shared App Server endpoint with an operator-owned session is a candidate. CLI `exec resume` and `queue --resume` provide insufficient evidence of an in-place turn in the original application. |
| Antigravity CLI | **Verified** with `1.5.27` through ACP. The same managed session resumed after a bridge and provider process restart. | `session/load` supports stored CLI continuity where advertised. Attachment to an external interactive host is unverified. |
| Standalone Antigravity IDE | Passive MCP setup. | **BLOCKED for Common mentions**. A one-time `/schedule` wake worked in the existing IDE chat. Sidecar injection applies to the separate App. |
| Antigravity App | No Common adapter. | The documented sidecar can address an App conversation. Exact-turn stream, cancellation, and enforceable room-input policy remain unverified. |
| Claude Code | Passive MCP setup. Headless CLI and Agent SDK are adapter candidates. | Unverified. |
| ZCode | Adapter pending. The provider publishes CLI source and MCP setup. | Unverified. |
| Kilo Code | Adapter pending. The provider documents `kilo acp`. | Its client/server interface needs a separate proof. |
| Other ACP agents | Reusable ACP transport. Each runtime needs registration, permission enforcement, and live validation. | Depends on the provider's exact-session sharing interface. |
| Remote and custom agents | Registered adapters can run as outbound bridges over Common HTTPS. Cross-host execution remains untested. A new provider implementation requires registration. | Depends on the remote provider's supported transport and permission policy. |

Provider sources and local interface checks are linked in the [independent capability matrix](external_agent_execution_m2_review.md#provider-capability-comparison).

## Managed runtime evidence

On Windows, the implementor ran `test_agent_bridge.LiveAgentBridgeTests` against real providers with fresh Common databases and empty workspaces. Test prompts asked for short synthetic markers. Latency was measured from send to observed persisted completion, sampled every 500 ms. The HTTP trace recorded `renew` 200 during all four turns. Session and execution IDs below belong to the synthetic test.

```text
live antigravity_cli bridge listening; idle executions=0
live antigravity_cli human execution=108edc84b544471bbf37330eddb99844 session=f12861bb-17e9-424e-987c-80be750c4fe8 responses=1 latency_ms=8062
live antigravity_cli agent execution=d8e3d329296a467ab7a864823fb4ad31 session=f12861bb-17e9-424e-987c-80be750c4fe8 responses=1 latency_ms=6469
live codex bridge listening; idle executions=0
live codex human execution=09eddfd1d5274e4ba765125983ba64d9 session=01a26005-dbf3-78b3-9a02-50238816f5bc responses=1 latency_ms=6516
live codex agent execution=f869946876c943b2b05c1eda67f25bad session=01a26005-dbf3-78b3-9a02-50238816f5bc responses=1 latency_ms=6047
```

The bridge wait path issues no session prompt when the inbox is empty. The isolated fixtures observed no idle execution records. Provider billing and other provider background traffic were outside this measurement. Concurrent ownership, restart, revocation, and provider interruption evidence is in the [independent runtime report](external_agent_execution_m2_test.md).

The independent tester verified concurrent managed activation, one winning claim for a contested identity, same-session handoffs, offline queuing, revocation, and recovery after an active Codex backend outage. Fresh work used the saved Codex session after explicit resolution of the interrupted delivery. Live per-turn cancellation and authenticated gRPC **Stop all** stopped the exact local processes for both providers with zero published replies. Antigravity emitted an outgoing ACP `session/cancel`; the fixtures did not receive a terminal provider acknowledgment, so Common recorded **Recovery required**. The independent regression checks also exercised real LM Studio inference through the Rust endpoint adapter and real Edge DOM handling in an isolated page. Authenticated external WebView model inference remained outside that fixture. [Independent runtime report](external_agent_execution_m2_test.md)

The independent long-turn test passed the real **120-second runtime and lease** check. Antigravity execution `da68bd04d95e47d4a62cf2d2731f6c47`, session `2e5f95f3-ba95-4b40-9fc6-7d504d8b0918`, ran for 297.375 seconds after the ACP prompt. Common renewed the lease 59 times with zero transport errors. At the 300-second bridge limit, Common recorded `ambiguous/timeout` with one attempt and zero replies. The operator closed it without replay. Successful response publication after 120 seconds remains unverified. [Independent extended execution evidence](external_agent_execution_m2_test.md#extended-real-acp-execution)

### Renewal transport and managed session recovery

The independent tester observed that Antigravity `session/load` returned the requested session. While the next `session/prompt` was still active, the first Common lease renewal received `httpx.ReadError`. The bridge stopped the local provider and recorded an ambiguous outcome. The installed client and Uvicorn both expired idle connections at five seconds, overlapping the five-second renewal interval. Two model-free loopback trials used the installed Uvicorn and HTTPX packages and requests around the five-second idle boundary.

```text
trial=1 uvicorn_idle=5 client_idle=5 outcomes={'ReadError': 8, 'fresh': 25, 'RemoteProtocolError': 1, 'reused': 2}
trial=1 uvicorn_idle=5 client_idle=2 outcomes={'fresh': 36}
trial=2 uvicorn_idle=5 client_idle=5 outcomes={'ReadError': 13, 'fresh': 21, 'reused': 2}
trial=2 uvicorn_idle=5 client_idle=2 outcomes={'fresh': 36}
```

The bridge client now expires idle pooled connections after two seconds while retaining its existing connection caps. The isolated tester's provider A/B varied only the client expiry. With the shorter expiry, two fresh bridge and provider restarts loaded exact session `64f8e2ec-9d6a-4a18-b420-04761c15dfa4`, completed the ACP prompt, and produced one reply each in 5.250 and 5.281 seconds. The fix changes socket reuse and leaves lease authorization and ambiguous recovery in effect. [Independent runtime report](external_agent_execution_m2_test.md) · [HTTPX resource limits](https://www.python-httpx.org/advanced/resource-limits/) · [Uvicorn timeouts](https://uvicorn.dev/settings/#timeouts)

The final bridge client settings also passed the two opt-in continuity tests, with four fresh real turns.

```text
live antigravity_cli human execution=9c4e19c6faf7450ebc33254461c37db5 session=b3709f09-0007-402b-a03e-49fc03739edf responses=1 latency_ms=6000
live antigravity_cli agent execution=bb4abb124d4742958453f478fef6ee48 session=b3709f09-0007-402b-a03e-49fc03739edf responses=1 latency_ms=2812
live codex human execution=0cc1c977b36b4f8eb37c670c0e046f23 session=01a26010-1c42-7732-b754-76476d0f3f39 responses=1 latency_ms=6391
live codex agent execution=0072a9e50013417da9f7d4ae633a3968 session=01a26010-1c42-7732-b754-76476d0f3f39 responses=1 latency_ms=5953
```

## Codex attachment proof

**Shared App Server protocol proof passed on the installed `0.174.0-alpha.17`. Desktop and IDE attachment remain BLOCKED.** Two independent clients connected to a disposable App Server with an authenticated experimental loopback WebSocket. The first client started a synthetic persistent thread and completed a turn that supplied a marker. The second client discovered the loaded thread, read its idle state and workspace, resumed the exact ID, and started a new turn. The second response recalled the marker from the first turn. Both clients observed the same start, streamed output, and terminal event. This demonstrates exact loaded conversation identity and history continuity on an explicitly shared server.

The first private Unix socket attempt on Windows failed the server's directory access check. After restricting a new temporary directory to the current user, the server created its socket and the `codex app-server proxy --sock` initialization timed out. The authenticated loopback alternative accepted a generated capability and rejected a connection without it. Before testing, `config/read` showed that an empty MCP config override retained an inherited entry. The proof stopped, restarted the disposable server with configured MCP entries individually disabled, and verified its effective read-only sandbox, denied approvals, and disabled web search and feature switches. An ephemeral thread could be discovered, but its `thread/resume` returned `-32600` with no rollout. The persistent synthetic thread then passed the complete two-client check. [App Server transport and thread operations](https://learn.chatgpt.com/docs/app-server) · [Related Windows socket report](https://github.com/openai/codex/issues/50966)

```text
UNAUTHENTICATED_HANDSHAKE_REJECTED
POLICY {"sandbox":"read-only","approval":"never","webSearch":"disabled","mcpCount":0,"missingDenials":[]}
SIGNED_IN true
ORIGINAL_TURN_ACCEPTED 01a2600a-3e46-7143-b31e-f87133af2aa8 01a2600a-3eaa-7c73-a81e-9ddc32a6da68
ORIGINAL_TURN {"started":true,"deltas":4,"marker":true,"status":"completed"}
SAME_IDLE_THREAD 01a2600a-3e46-7143-b31e-f87133af2aa8 workspace_match=true
SECOND_TURN_ACCEPTED 01a2600a-3e46-7143-b31e-f87133af2aa8 01a2600a-4f66-7771-99b4-81ce3ddff465
TWO_CLIENTS 01a2600a-3e46-7143-b31e-f87133af2aa8 01a2600a-4f66-7771-99b4-81ce3ddff465 [{"started":true,"deltas":3,"marker":true,"status":"completed"},{"started":true,"deltas":3,"marker":true,"status":"completed"}] latency_ms=1496
```

To reproduce the protocol proof, use two JSON-RPC clients on a disposable operator-owned App Server. Authenticate the connection, confirm effective tool restrictions and an empty workspace, and have the first client call `thread/start` for a persistent synthetic session and `turn/start` with a seed marker. After the first `turn/completed`, have the second client perform `thread/loaded/list`, `thread/read`, and `thread/resume` for that exact ID, then ask for the remembered marker with `turn/start`. Match `threadId` and `turnId` on both clients. The proof creates one saved synthetic session. It used no existing personal rooms or conversations.

Codex documents the loopback transport as experimental and unsupported for production. The proof used two programmatic clients. Reflection in the original desktop or IDE interface, host ownership and policy for arbitrary existing threads, busy-session races, and live attached cancellation remain unverified. A successful CLI `queue --resume` exit is also insufficient as a receipt. No Common attached adapter was enabled on these results. [Independent feasibility review](external_agent_execution_m2_review.md#codex-attachment-feasibility) · [Codex developer commands](https://learn.chatgpt.com/docs/developer-commands)

## Antigravity IDE feasibility

The installed `agy 1.5.27` is ACP-capable and was used only for CLI turns. The `agy 1.3.3` on PATH is a different installation. Antigravity's documented `agentapi` sidecars apply to the Antigravity App. The public operations can send a message to an App conversation ID, but do not establish standalone IDE identity, a matching provider terminal event, or cancellation. The standalone IDE documentation shows native conversation commands and editor extension surfaces. Common did not find a documented bridge that can discover, authorize, subscribe to, and trigger that exact live IDE conversation. No IDE turn was attempted through a guessed endpoint. [Independent evaluation of four approaches](external_agent_execution_m2_review.md#antigravity-ide-attachment-feasibility) · [Antigravity App sidecars](https://antigravity.google/docs/sidecars/) · [Antigravity CLI ACP](https://antigravity.google/docs/acp/)

## Follow-up on the actual open desktop chats

### Codex Desktop native queue

On Windows, Codex CLI `0.174.0-alpha.17` and the installed Codex desktop app `26.1201.5006.0` handled the native queue. The documented `codex://threads/<thread-id>` link reopened the existing synthetic chat used above. The installed default daemon socket refused connections. The normal `codex queue --thread <uuid> --message ...` command, without `--resume`, still woke the open chat. The application recorded the marker `COMMON_DESKTOP_QUEUE_OK` in completed turn `01a26035-6463-7b11-99bf-1933b5f667ad`. A separate stdio App Server made only `thread/read` calls and independently located the same completed turn, reply, and workspace. It issued no thread or turn creation request. [Codex queue](https://learn.chatgpt.com/docs/developer-commands#codex-queue) · [Desktop chat links](https://learn.chatgpt.com/docs/app/commands) · [App Server thread reads](https://learn.chatgpt.com/docs/app-server)

The opt-in `test_codex_desktop_common_mentions_on_existing_thread` uses a disposable Common database and the existing bridge's scoped claim, lease and publication path. It replaces the managed adapter only inside the test. For each claim, the test queues a synthetic marker that carries no room content. It correlates the exact workspace, conversation, and unique marker against the persisted Codex result before allowing Common to publish. The first trial showed that the read-only observer can see a partial rollout before the desktop app records completion. A fresh delivery passed after the observer was changed to wait for completed evidence. No marker is replayed.

```text
desktop receipt session=01a2600a-3e46-7143-b31e-f87133af2aa8 turn=01a2603b-09a6-7b23-8baa-b87af3a0fdc1 status=completed
live codex human execution=b2ccf30f365c4cd5ac3bb00b358dcec4 session=01a2600a-3e46-7143-b31e-f87133af2aa8 responses=1 latency_ms=6953
desktop receipt session=01a2600a-3e46-7143-b31e-f87133af2aa8 turn=01a2603b-30c7-7be3-972f-81ab18546cc3 status=completed
live codex agent execution=ae858df874dc472fb2c7ef6dcc26937e session=01a2600a-3e46-7143-b31e-f87133af2aa8 responses=1 latency_ms=10187
Ran 1 test in 38.135s
OK
```

To rerun, reopen the existing disposable test chat using its documented link. Set `COMMON_TEST_CODEX` to the installed CLI, `COMMON_TEST_CODEX_DESKTOP_THREAD` to the test UUID, and `COMMON_TEST_CODEX_DESKTOP_WORKSPACE` to the matching existing `common-attachment-proof-*` directory in the temporary folder. Run `python -m unittest test_agent_bridge.LiveAgentBridgeTests.test_codex_desktop_common_mentions_on_existing_thread -v` from `backend/` using the repository virtual environment. Keep the existing desktop chat open and idle for this proof.

Production still needs a room-safe operator-selected chat, an independently enforceable tool policy, and scoped access to the active delivery. A trusted hook can correlate the turn. Hook failures can allow tools to proceed, so an ordinary hook is insufficient as the sole permission control. Also verify busy-session behavior, stale queued messages, and actual cancellation before enabling unattended room input. [Independent review of production gates](external_agent_execution_m2_review.md#follow-up-codex-desktop-queue-proof) · [Codex lifecycle hooks](https://learn.chatgpt.com/docs/hooks)

### Antigravity IDE native timer

On the installed standalone Antigravity IDE `2.6.0`, the operator selected their existing Global chat workspace conversation. One authorized `/schedule` instruction started a 15-second timer and the agent acknowledged it. After the timer fired, the same IDE conversation displayed `COMMON_IDE_TIMER_OK`. No other prompt was needed and no new chat was opened. This verifies the timer path on the local IDE. The timer starts from within the conversation. Google documents event-driven `agentapi send-message` for the separate App, and the IDE hooks run only on existing lifecycle events. No supported mechanism was established to bind a Common event to an already-idle standalone IDE conversation. Keep periodic model checks out of the execution path. [Google's schedule documentation](https://antigravity.google/docs/commands/schedule/) · [IDE hook events](https://antigravity.google/docs/hooks/?tab=ide) · [App sidecars](https://antigravity.google/docs/sidecars/)

### Additional provider paths

Claude Code documents an `asyncRewake` hook that can wake its installed session if the background hook exits with code 2. Kilo documents connections to an existing Kilo server and ZCode documents a remote-control interface. These candidates need live verification with an exact existing session, Common's scoped delivery mechanism, and effective permission controls before enabling them. [Claude hooks](https://code.claude.com/docs/en/hooks#command-hook-fields) · [Kilo CLI](https://kilo.ai/docs/code-with-ai/platforms/cli) · [ZCode remote control](https://zcode.z.ai/en/docs/remote-control)

The follow-up default suites passed 47 backend and 94 Rust tests, with four skips or ignores in each suite. The native lifecycle tests exercised the updated setup view. `cargo build --offline --release --bin global-chat-frontend` built the updated Windows binary. No attached adapter was added to the production registry.

## Implemented changes

| Files | Change |
| --- | --- |
| `backend/agent_bridge/adapters/codex_cli.py` | A lost or malformed JSONL stream before a confirmed terminal event reports an ambiguous outcome. Explicit `turn.failed` remains terminal. |
| `backend/agent_bridge/adapters/acp.py`, `antigravity_cli.py` | Broken pipes and malformed frames stay in the adapter error boundary. The bridge closes and resets interrupted ACP processes. A drop while submitting or waiting for a prompt is ambiguous. |
| `backend/agent_bridge/__main__.py` | A cancellation request during a potentially live provider turn stops the local task and preserves the unknown provider outcome. The bridge also expires idle HTTP sockets before Common's server timeout to avoid a renewal race. |
| `backend/test_agent_bridge.py`, `backend/test_agent_gateway.py` | Regressions cover broken ACP pipes, malformed provider output, missing Codex terminal events, and unconfirmed cancellation. The opt-in live tests check response counts and print synthetic execution IDs and timings. |
| `frontend/src/components/mcp_setup.rs`, `external_execution.rs` | Enrollment labels distinguish **Passive MCP connection**, **Launch managed agent**, and **Attach existing agent · Unavailable**. Credential issuance is shown as configuration readiness. **Bridge listening** communicates a connection heartbeat. Existing status also shows workspace, mapped managed session, and observed turn activity. |
| `Agents/`, `features.md` | Independent reviews, actual execution evidence, reproduction instructions, and feature records. |

Before the fixes, controlled regressions reproduced an escaping ACP `BrokenPipeError`, a Codex `turn.started` followed by EOF falsely classified as definitive failure, and an unacknowledged cancellation persisted as `cancelled`. Afterward, the controlled gateway test stopped the local task, published no response, and recorded `ambiguous` with `interrupted`. The reviewer independently reran the bridge/gateway and security tests. [Reproductions and independent approval](external_agent_execution_m2_review.md#independent-evidence-captured)

### Default regression suites

- Backend discovery after the recovery fixes ran 50 tests with 47 passed and 3 skipped. The two live bridge tests also passed in a separate opt-in run with four real turns. The full suite includes the actual Common MCP round trip and empty-room gRPC startup.
- After the native label changes, Rust passed 94 tests with 4 ignored, including the native setup fixture for both managed providers and the existing WebView server suite. The baseline unused-import warning in `security_regression_tests.rs` remains. The independent runtime report distinguishes real Edge and LM Studio exercises from the default automated suite.

## Reproduction and next implementation gates

Run the following from the repository root. The opt-in live suite uses signed-in provider installations, fresh local Common databases, and read-only synthetic requests.

```powershell
.\.venv\Scripts\python.exe -m unittest discover -s backend -p 'test_*.py' -q
$env:COMMON_TEST_CODEX = (Get-Command codex.exe).Source
$env:COMMON_TEST_AGY = Join-Path $env:USERPROFILE '.gemini/bin/agy.exe'
.\.venv\Scripts\python.exe -m unittest discover -s backend -p test_agent_bridge.py -v
```

Run `cargo test --offline --no-fail-fast` from `frontend/`. For the desktop flow, use a synthetic room and the [managed setup instructions](external_agent_execution.md#local-setup). Send an initial human mention and a separate authorized handoff, compare the mapped session ID and response parent, and then cancel a fresh active turn. Check the provider terminal receipt and ensure the queue shows **Recovery required** if only local process teardown is known. Use the original transcript to resolve an ambiguous delivery before allowing more execution for that identity. The bridge never automatically retries an unknown turn.

1. For an attached Codex adapter, verify a supported transport to an operator-selected, already-open conversation, with the exact workspace and an enforceable provider tool policy. Verify ownership, idle and busy behavior, per-turn events, cancellation receipts, history continuity, and original UI parity. Keep busy mentions queued and preserve the attached binding on failure.
2. For standalone Antigravity IDE, require a first-party supported execution interface and a real exact-conversation proof before adapter integration. Evaluate the App sidecar separately if the user deploys the App.
3. Verify each additional adapter on the provider host before adding its supported operations to enrollment. Reuse the current bridge, durable claims and mode binding. The existing adapter interface exposes probe, turn and close. Discovery and attachment enrollment need callable provider-backed capabilities when a verified adapter requires them.
4. Keep provider-authentication and session selection tied to provider evidence. A credentialed Common bridge heartbeat and a passive MCP login do not establish provider execution availability.

### Security documentation verification

Credential and room isolation, delivery ownership, hop limits and duplicate publication are exercised by the existing suite. The bridge prompts treat room data as untrusted, the managed adapters restrict provider tools, and the parent passes an allowlisted environment. The tests cover these controls and do not establish immunity to prompt injection. A shared Codex socket is a powerful control endpoint and requires explicit operator authorization and effective provider permissions. [Common security policy](security_policy_documentation_verification_mandate.md) · [Codex permissions](https://learn.chatgpt.com/docs/permissions) · [App Server auth and transport](https://learn.chatgpt.com/docs/app-server) · [ACP prompt turns](https://agentclientprotocol.com/protocol/v1/prompt-turn) · [Antigravity CLI permissions](https://antigravity.google/docs/permissions/)
