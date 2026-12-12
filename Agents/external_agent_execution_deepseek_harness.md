# DeepSeek Harness — fully integrated provider for Common Chat

**Status: PLAN ONLY. Nothing in this document is shipped, implemented, or verified at
runtime.** No Common source file has been changed for this work as of 2026-12-12.

> **Parent program.** The operator's actual goal is larger than a provider integration:
> merge Common Chat with DeepSeek Harness into one combined harness. That program is
> planned in **[the DeepSeek Harness merge plan](harness_merge_deepseek.md)**, which
> supersedes this document as the framing. This document remains the **provider
> integration track** — the detailed contract, change list and verification plan for
> making DeepSeek Harness a first-class Common managed provider — and is Phase 0 of the
> merge program. Read the merge plan first.

Scope: add DeepSeek Harness (`deepseek-ai/deepseek-harness`) to Common as a **fully
integrated** external agent — not as a passive client only, and not as a restricted
text-only provider.

---

## 0. What "option C" is taken to mean

The operator selected **only the fully integrated variant**. This plan takes that to mean
all five of the following, together, for one harness identity:

| # | Element | Meaning |
| --- | --- | --- |
| **C1** | **One-click MCP enrolment** | The harness reaches a Common room over MCP with a real room credential, through the same *Invite → AI teammate → MCP* flow as Codex, Claude Code and Antigravity. |
| **C2** | **Managed execution** | Common's bridge drives the harness over ACP: automatic replies, session continuity, cancellation, lease renewal, recovery. |
| **C3** | **The harness's own tools run inside Common** | The harness executes shell, filesystem and network tools inside Common's own managed workspace, under a confined sandbox preset. |
| **C4** | **Native HITL approval** | Every privileged harness tool call surfaces as a Common **GPUI approval card** (the F10 surface) with argument inspection, and the operator's Allow / Deny is delivered back over ACP. |
| **C5** | **Full Common surface** | Provider picker, MCP setup card, room inspector, run cards, models — the harness appears everywhere Codex does. |

Deliberately **outside** C: DSH as an MCP *server* for other clients; *attached* execution
against an already-open harness session; DSH's own subagents, agent teams, skills,
schedules or goals; DSH-internal multi-provider routing beyond what DSH itself already
supports.

If "option C" was meant more narrowly, this plan still contains the narrower subset as
explicitly separable milestones (§10) — dropping C4 and C3 leaves a coherent C1+C2+C5
product that matches what Codex and Antigravity already do.

---

## 1. Clone provenance

The official upstream repository was cloned to a path **outside** the Common git working
tree, so the third-party tree (26,051 files) does not pollute Common's `git status` and can
never be staged into a Common commit by accident.

| Field | Value |
| --- | --- |
| Upstream | `https://github.com/deepseek-ai/deepseek-harness.git` (org: `deepseek-ai`, official) |
| Local path | `../deepseek-harness` |
| Commit | `741a7ae1a55f760398cf93ae3fd9dbd97cb07e90` |
| Tag | `dsh-v0.3.0-alpha.1` |
| Version | `0.3.0-alpha.1` |
| Author date | 2026-12-11 |
| License | MIT (`LICENSE`, `THIRD_PARTY_NOTICES.md`) |
| Size on disk | ~312 MB (blobs fetched lazily via `--filter=blob:none --depth 1`) |
| Default branch | `master` |
| Distribution | npm `@deepseek-ai/dsh`; PyPI `deepseek-harness-sdk` + `deepseek-harness-runtime-bin` (bundles the pinned `dsh` binary) |

> **Version instability is a first-class constraint.** `README.md:11-13`: *"DeepSeek Harness is
> in developer preview and iterating rapidly. THERE WILL BE COMPATIBILITY-BREAKING CHANGES."*
> `AGENTS.md:11-13`: *"Public APIs are pre-stable."* `packages/sdk/protocol/README.md:144`:
> *"No protocol-version negotiation."* The ACP `agentInfo.version` is a hardcoded `'0.0.1'`.
> Every contract below must be re-verified against the installed version at implementation
> time; the pinned-version rule in `agents.md` RULE 1 applies to DSH exactly as it does to GPUI.

---

## 2. Why this fits Common

| Common asset | Reuse for DeepSeek Harness |
| --- | --- |
| [`backend/agent_bridge/adapters/acp.py`](../../backend/agent_bridge/adapters/acp.py) — JSON-RPC-over-stdio ACP transport | Directly reusable. DSH's ACP server is also **newline-delimited JSON-RPC 2.0 on stdio**. |
| [`backend/agent_bridge/adapters/antigravity_cli.py`](../../backend/agent_bridge/adapters/antigravity_cli.py) — ACP driver (`initialize` → `session/new` → `session/prompt` → `session/cancel`) | Structural template, with four documented divergences (§3.2). |
| [`backend/agent_bridge/adapters/base.py`](../../backend/agent_bridge/adapters/base.py) — `Adapter` protocol, `OPERATIONS`, `provider_env()`, `stop()` | Directly reusable. |
| [`backend/agent_bridge_schema.sql`](../../backend/agent_bridge_schema.sql) — `agent_conversations.provider TEXT NOT NULL` | **Provider names are free-form `TEXT`. No SQLite migration.** |
| [`backend/common_mcp.py`](../../backend/common_mcp.py) — Common serves its own rooms as an MCP server | C1. DSH is an MCP **client**. No protocol work. |
| [`backend/orchestrator.py`](../../backend/orchestrator.py) — `tool_calls` / `tool_approvals`, `SubmitToolApproval`, `emit_tool_call` | C4. The whole HITL pipeline already exists and is **event-driven**. |
| [`frontend/src/components/approvals.rs`](../../frontend/src/components/approvals.rs) — the native approval card | C4. Driven purely by the gRPC `tool_call_updated` event → **reused unchanged**. |
| [`backend/local_agent_launch.py`](../../backend/local_agent_launch.py) — one-click managed launch | Provider registry entry + executable/policy/home resolution. |
| [`backend/local_mcp_setup.py`](../../backend/local_mcp_setup.py) — one-click MCP enrolment per client | C1. New client writer for DSH's YAML profile config. |

### 2.1 The three findings that make C4 possible

1. **DSH asks the client for permission.** `packages/acp/acp/src/index.ts:158-176` implements
   the ACP `session/request_permission` server→client request with exactly two one-shot
   options: `allow-once` and `reject-once`. It is *"a machine policy channel for ACP clients
   such as dsh-subagent-acp"* — i.e. the protocol was designed for precisely this.
2. **The arguments always arrive first.** DSH calls `record.drainUpdates()` *before* asking
   (`index.ts:163-164`), so the `tool_call` update carrying `rawInput` has already been
   delivered when the permission request arrives. Common therefore always holds the exact
   arguments it must show and hash.
3. **The GPUI approval card is event-driven, not local-state-driven.**
   `frontend/src/state.rs:2310-2311` decodes `ServerStreamEvent::ToolCallUpdated`;
   `frontend/src/actions.rs:647-669` inserts it into `awaiting_approval` when
   `state == 3` (`AWAITING_HUMAN_APPROVAL`); `frontend/src/components/approvals.rs:57-150`
   renders it and `approvals.rs:9-30` builds the `SubmitToolApprovalRequest` with the
   **displayed** `args_sha256`. Nothing in that path assumes the call originated in a
   Common-owned tool. **A harness-origin tool call reuses the F10 card untouched.**

### 2.2 Divergences from the Antigravity adapter (why a new file, not a parameter)

1. **Resume method differs.** DSH implements `session/resume`; it explicitly does **not**
   implement `session/load` (`packages/acp/acp/README.md:84,179`). Common's Antigravity
   adapter calls `session/load`.
2. **Extra update kinds.** DSH emits `usage_update` and `config_option_update` in addition
   to the four ACP kinds Common already filters (`packages/acp/acp/src/updates.ts:26,36,54,80,97`).
3. **Permission denial must not abort the turn.** DSH records the outcome through the normal
   tool-result path (`packages/acp/acp/README.md:157-159`). Common's Antigravity adapter
   raises `permission_denied` and kills the turn (`antigravity_cli.py:134-136`).
4. **Tool calls are not inherently fatal.** Common's Antigravity adapter aborts on any
   `tool_call` in progress (`antigravity_cli.py:111-112`). For DSH, tool calls are the
   point of C3/C4 — each one must be **classified and gated**, not blanket-denied.

---

## 3. Architecture

### 3.1 Two enrolment modes, mutually exclusive

| | **Mode A — Passive (C1)** | **Mode B — Managed (C2–C4)** |
| --- | --- | --- |
| Who drives | The harness drives itself | Common drives the harness |
| Transport | MCP (Streamable HTTP) to `http://127.0.0.1:{port}/mcp/` | ACP (NDJSON JSON-RPC) over the bridge's stdio |
| Tools | `mcp__common__*` room tools | DSH native tools, gated by Common's approval card |
| Reposting | The harness posts its own replies through `chat_send_message` | The bridge publishes the final answer through the existing durable single-writer path |
| Participant | `provider_kind='MCP'`, `can_invoke_tools=0` | `provider_kind` managed, `can_invoke_tools` per policy |

**Rule: the two modes are never active for the same participant.** In Mode B Common does
**not** mount its room MCP server into the DSH session (`mcpServers: []` on
`session/new` / `session/resume`). Two reasons:

- **Double posting.** DSH's MCP client never passes through DSH's approval gate
  (`packages/mcp/mcp-client/src/*.ts` contains no approval reference), so a mounted room
  server would let the harness publish a second, un-gated reply alongside the bridge's own.
- **Un-gated room authority.** `chat_send_message` would become reachable without any
  operator approval.

Enforcement points: `local_agent_launch.enable()` enrolls a **managed** participant;
`local_mcp_setup.install()` enrolls a **passive** one. The UI must not offer both for the
same room + teammate (§7.10).

### 3.2 Managed turn flow (Mode B)

```text
Common room mention
  -> gateway.claim            (existing)
  -> bridge.run_delivery      (existing)
       -> gateway.context     (existing)  -> turn_prompt(context, provider)
       -> adapter.turn(...)                  [NEW deepseek_harness adapter]
            -> ds h --profile acp  (NDJSON JSON-RPC)
            -> initialize / authenticate / session/new | session/resume
            -> session/prompt
                 <- session/update  agent_message_chunk      -> progress('generating', preview)
                 <- session/update  tool_call {rawInput}     -> cache args by toolCallId
                 <- session/request_permission               [NEW: hold here]
                      -> gateway.tool_update(AWAITING_HUMAN_APPROVAL)
                           -> INSERT tool_calls (args_sha256)  -> emit_tool_call
                                -> gRPC tool_call_updated -> GPUI approval card  [C4]
                      <- operator Allow/Deny -> SubmitToolApproval -> tool_calls VALIDATED/DENIED
                      -> gateway.approval_decision (polled)   -> APPROVED / DENIED
                      -> ACP reply {outcome:{outcome:'selected',optionId:'allow-once'|'reject-once'}}
                 <- session/update  tool_call_update (completed|failed)
                      -> gateway.tool_update(COMPLETED|FAILED)
       -> gateway.complete   (existing durable reply)
```

Two Common-only facts make this safe:

- **The lease does not expire while the operator thinks.** The bridge's `heartbeat()`
  ([`backend/agent_bridge/__main__.py:104-108`](../../backend/agent_bridge/__main__.py#L104-L108))
  renews every 5 s **independently of provider events**, so a held approval request keeps
  the 120 s lease alive.
- **The delivery budget does.** `RUN_TIMEOUT = 300` ([`__main__.py:22`](../../backend/agent_bridge/__main__.py#L22))
  bounds the whole delivery, and Common's own approval window is 120 s
  ([`backend/orchestrator.py:163`](../../backend/orchestrator.py#L163)). With C4 the operator's
  think-time is unbounded in principle, so this must become provider-aware (§7.4).

### 3.3 The bridge protocol additions

Two new authenticated operations on the existing `/api/bridge_worker/{operation}` route
([`backend/collaboration_http.py:483-514`](../../backend/collaboration_http.py#L483-L514)):

| Operation | Request | Response | Purpose |
| --- | --- | --- | --- |
| `tool_update` | `{execution_id, lease, state, tool_name?, args_json?, tool_call_id?, output_json?}` | `{tool_call_id}` | `state='AWAITING_HUMAN_APPROVAL'` → create the `tool_calls` row and emit the approval card. `state='RUNNING'\|'COMPLETED'\|'FAILED'\|'DENIED'\|'CANCELLED'` → update the row and re-emit. |
| `approval_decision` | `{execution_id, lease, tool_call_id}` | `{decision: 'APPROVED'\|'DENIED'\|'PENDING'}` | Bounded wait (≤ 20 s) for the operator's decision; the bridge polls within its 28 s HTTP timeout. |

Both reuse the gateway's existing ownership check `_owned(conn, token, execution_id, lease)`
([`backend/agent_gateway.py:288`](../../backend/agent_gateway.py#L288)).

---

## 4. Verified upstream contract (from the pinned clone)

### 4.1 Launch and configuration

| Fact | Value | Source |
| --- | --- | --- |
| Automation server command | `dsh --profile acp` (`dsh acp` is the shorthand) | `apps/cli/src/args.ts:216-218`, `docs/cli-help.md:83-99` |
| One-shot alternative | `dsh --profile headless --json "task"` | `packages/bundle/headless/src/startup.ts:53-75` |
| Profile home | `$DSH_HOME/profiles/<name>/` (default `$DSH_HOME` = `~/.dsh`) | `packages/util/home-paths/src/index.ts:12-18` |
| Config layer order | bundle patches → profile `cordis.patch.yml` → home `$DSH_HOME/cordis.patch.yml` → `--patch <path>` overlays | `apps/cli/reference/README.md:13` |
| Patches | **replace the targeted row's whole `config`** — they do *not* deep-merge | `apps/cli/reference/README.md:13` |
| `--patch` | repeatable, applied last, in argv order | `apps/cli/src/args.ts:178-183` |
| Config expressions | `!!js` expressions supported in config rows | `packages/boot/app-boot/src/index.ts:527,580` |
| Profile auto-init | `acp`, `headless`, `sdk`, `sdk-minimal`, `sdk-preset`, `web` initialize from shipped templates on first use | `apps/cli/reference/README.md:17` |
| ACP profile composition | `packages/bundle/acp-app/cordis.patch.yml` — inserts `acp` row with `provider: deepseek-official`, `model: deepseek-v4-flash`; `hmr` disabled | `packages/bundle/acp-app/cordis.patch.yml` |
| Sandbox / approval knobs | `DSH_PERMISSION_MODE` ∈ `read-only` \| `workspace-write` \| `danger-full-access`; presets `read-only`+`ask`, `workspace-write`+`ask`, `danger-full-access`+`never`; default `workspace-write` | `packages/bundle/base/cordis.patch.yml:262-295`, `packages/interaction/permission-presets/src/index.ts:163-164` |
| Model credential | `DEEPSEEK_API_KEY` (default `apiKeyEnv`); `DEEPSEEK_BASE_URL` for a custom DeepSeek-Messages base | `packages/llm/llm-deepseek-api-key/src/config.ts:20-26`, `packages/llm/llm-deepseek/src/config.ts:125-128` |
| Third-party OpenAI-compatible route | `dsh-llm-pi-ai` with `providers.<id>.baseURL` + `api: openai-completions` + `apiKeyEnv` | `packages/llm/llm-pi-ai/README.md`, `docs/user/guide/providers.md:29` |
| Session persistence | `$DSH_HOME/sessions/<projectKey(cwd)>/<sessionId>/session.vN.jsonl` | `packages/session/session-persistence-jsonl/src/format.ts:257-290` |
| ACP session id | `randomUUID()` | `packages/acp/acp/src/index.ts:202` |

### 4.2 ACP wire surface

Framing: **JSON-RPC 2.0, one JSON message per `\n`-terminated line**, stdout only
(`packages/acp/acp/src/index.ts:373-377`, using `@agentclientprotocol/sdk` **1.4.0**).
Stdout purity is a deployment constraint, not an enforced invariant
(`packages/bundle/acp-app/README.md:27,62-63`).

| Method | Support | Reference |
| --- | --- | --- |
| `initialize` | ✅ returns `protocolVersion`, `agentInfo`, `agentCapabilities`, `authMethods` | `packages/acp/acp/src/index.ts:178-193` |
| `authenticate` | ✅ **immediate success, no authentication** | `packages/acp/acp/src/index.ts:195-197` |
| `session/new` | ✅ `{cwd, mcpServers, additionalDirectories?}` → `{sessionId, configOptions}` | `packages/acp/acp/src/index.ts:199-239` |
| `session/list` | ✅ **non-standard** — `{sessions:[{sessionId,cwd}], nextCursor?}` | `packages/acp/acp/src/index.ts:293-331` |
| `session/resume` | ✅ **non-standard** — `{sessionId, cwd, mcpServers}` → `{configOptions}` | `packages/acp/acp/src/index.ts:241-291` |
| `session/close` | ✅ `{}` | `packages/acp/acp/src/index.ts:347-359` |
| `session/prompt` | ✅ `{sessionId, prompt:[{type:'text',text}]}` → `{stopReason}` | `packages/acp/acp/src/index.ts:361-365` |
| `session/cancel` | ✅ notification | `packages/acp/acp/src/index.ts:367-370` |
| `session/set_config_option` | ✅ → `{configOptions}` | `packages/acp/acp/src/index.ts:333-345` |
| `session/update` | ✅ notification `{sessionId, update}` | `packages/acp/acp/src/index.ts:124-132` |
| `session/request_permission` | ✅ server→client; options are exactly `allow-once` and `reject-once` | `packages/acp/acp/src/index.ts:158-176` |
| `session/load` | ❌ **not implemented** | `packages/acp/acp/README.md:84,179` |
| `fs/read_text_file`, `fs/write_text_file` | ❌ not implemented | `packages/acp/acp/README.md:84` |
| modes / commands / plans / terminals / elicitation | ❌ unsupported | `packages/acp/acp/README.md:84` |

`session/update` kinds (`packages/acp/acp/src/updates.ts`): `agent_thought_chunk` (:26),
`agent_message_chunk` (:36), `tool_call` (:54), `tool_call_update` (:80),
`usage_update` (:97), `config_option_update` (`packages/acp/acp/src/session.ts:199-202`).

`tool_call` payload — the exact source (`updates.ts:53-60`):

```ts
{
  sessionUpdate: 'tool_call',
  toolCallId: event.data.callId,
  title: event.data.name,
  kind: 'other',
  status: 'in_progress',
  rawInput: parseToolArguments(event.data.arguments),
}
```

`tool_call_update` payload (`updates.ts:80-84`): `{ toolCallId, status: 'completed'|'failed', content }`.

`session/request_permission` params (`index.ts:164-171`):

```ts
{ sessionId, toolCall: { toolCallId: callId },
  options: [{ optionId: 'allow-once', name: 'Allow once', kind: 'allow_once' },
            { optionId: 'reject-once', name: 'Reject', kind: 'reject_once' }] }
```

Response handling (`index.ts:172-176`): `outcome.outcome === 'cancelled'` → *cancelled*;
otherwise `outcome.optionId === 'allow-once'` → *allowed-once*, anything else → *rejected*.

`stopReason` mapping (`packages/acp/acp/src/codec.ts:14-35`): `end_turn` · `max_tokens` · `cancelled`.

`session/resume` preconditions (`packages/acp/acp/src/index.ts:245-256`): not already active in
the process, persisted and not `origin: 'subagent'`, and the supplied `cwd` must match the
recorded one by physical identity. **Resume is therefore `DSH_HOME`-scoped and
`cwd`-scoped.**

### 4.3 Approval gating — what DSH asks about and what it does not

| Tool family | Does DSH request permission? | Evidence |
| --- | --- | --- |
| DSH native tools (`tool-bash`, `tool-pwsh`, `tool-fs`, `tool-web`, …) | ✅ **yes**, via the `approval/request` waterfall, when the approval policy is `ask` | `packages/interaction/user-approval/src/index.ts:157,172,297-309` |
| MCP tools (`mcp__<server>__<tool>`) | ❌ **no** — the MCP client bridge contains no approval reference at all | `packages/mcp/mcp-client/src/*.ts` (no `approval` match) |
| `policy: 'never'` | every ask resolves `rejected` (fail-closed) | `packages/interaction/user-approval/src/index.ts:65,302` |

This is the single most important upstream fact for C4: **Common's approval card gates the
harness's native tools, and Common's own rule
"do not mount the room MCP server into a managed session" (§3.1) closes the MCP gap.**

### 4.4 MCP client configuration (Mode A)

`packages/mcp/mcp-client/README.md:34-73`:

```yaml
- id: mcp-common
  name: '@deepseek-ai/dsh-mcp-client'
  config:
    serverName: common
    transport: streamable-http
    url: http://127.0.0.1:8765/mcp/
    headers:
      Authorization: !!js '`Bearer ${process.env.COMMON_ROOM_TOKEN}`'
```

- Tools appear as `mcp__common__<tool>` (`packages/mcp/mcp-client/README.md:86`).
- `serverName` must match `[A-Za-z0-9_-]{1,32}` and be unique in the registration scope.
- `transport` is required: `stdio` or `streamable-http`.
- `oauth.credentialKey` cannot be combined with an `Authorization` header.
- The MCP client **scrubs** the child environment of ambient names matching
  `/KEY|PASSWORD|SECRET|TOKEN/i` **and all `DSH_*` names**
  (`packages/mcp/mcp-client/README.md:187`) — a stdio MCP server must be given every
  variable it needs explicitly in the row's `env:` map.
- **No MCP server is enabled by default** — each server command is trusted executable code
  outside the agent sandbox (`apps/cli/reference/README.md:144`).

### 4.5 Sandbox reality

`docs/subsystems/sandbox.md:11`:

> *"`read-only` asks the backend to deny writes … `workspace-write` permits writes under the
> workspace root … `danger-full-access` bypasses confinement. Windows subprocesses ignore
> extra directory grants; the harness file tools enforce them independently. **Network and
> process visibility are outside this vocabulary.**"*

and `apps/cli/reference/README.md:134`:

> *"Bash and filesystem mutations are restricted to the session workspace and platform
> temporary roots; **reads and network access are not confined**, while process visibility
> depends on the selected sandbox backend."*

`sandbox-policy` rows also set `workspaceRoot: !!js process.cwd()`
(`packages/bundle/base/cordis.patch.yml:262-266`) — so spawning `dsh` with `cwd` set to
Common's managed workspace confines writes to that workspace automatically.

---

## 5. Common-side change list

Provider key: **`deepseek_harness`** (managed) / **`deepseek`** (MCP client), matching the
existing `antigravity_cli` / `antigravity` split. `deepseek_harness` satisfies the gateway's
provider-name rule `[a-z][a-z0-9_]{0,31}`
([`backend/agent_gateway.py:111`](../../backend/agent_gateway.py#L111)).

### 5.1 NEW — `backend/agent_bridge/adapters/deepseek_harness.py`

The only genuinely new code on the bridge side. Modelled on
[`antigravity_cli.py`](../../backend/agent_bridge/adapters/antigravity_cli.py) and reusing
[`acp.py`](../../backend/agent_bridge/adapters/acp.py).

Constructor: `DeepSeekHarness(executable, *, profile=None, overlay=None)` — `profile` is the
per-agent `DSH_HOME`, `overlay` the per-agent `--patch` file, mirroring Antigravity's
`profile=` pattern.

| Method | Behaviour |
| --- | --- |
| `probe(mode, workspace)` | `supported` for `discover`/`availability`/`health`/`shutdown`; `unsupported` when `mode != 'managed'`; `unavailable` when the executable is missing or the profile fails to boot; `authentication: 'unavailable'` when `DEEPSEEK_API_KEY` is absent; `resume`/`recover` `supported` only when the peer advertises `agentCapabilities.sessionCapabilities.resume`; `create`/`trigger`/`stream`/`permissions`/`cancel` `supported` after a successful `initialize`. |
| `turn(workspace, mode, conversation_id, prompt, progress)` | See below. |
| `close()` | Close the ACP transport. |

`turn()` sequence:

1. `_connect()` — spawn `dsh` with the fixed arguments `('--profile', 'acp')` plus
   `('--patch', str(overlay))` when an overlay exists; `cwd=workspace`;
   `env=provider_env()` extended with the DSH variables (§5.3).
2. `initialize` with `protocolVersion: 1`, `clientInfo: {name: 'common_agent_bridge',
   version: '1.0.0'}`. Verify the echoed `protocolVersion` and that
   `agentCapabilities.sessionCapabilities.resume` is present.
3. `authenticate` — a documented no-op success; safe to call.
4. **Session acquisition** — `session/resume` when `conversation_id` is present, else
   `session/new`. `session/resume` must pass the **same `cwd`** as the original session.
   `mcpServers` is always `[]` (§3.1). Store the returned `sessionId` as Common's
   `conversation_id` so the next turn resumes it.
5. `session/prompt` with a single text block, consuming `session/update` during the
   exchange:
   - `agent_message_chunk` → append text; emit `progress('generating', session, preview)`
     throttled to the Antigravity adapter's 0.4 s cadence; enforce the existing
     `MAX_RESPONSE_BYTES` (16 KiB) reply cap.
   - `agent_thought_chunk` → ignore for the reply body.
   - `tool_call` → **cache** `{toolCallId → (title, rawInput)}` and report
     `progress('awaiting_approval', session, None)`. Do **not** abort.
   - `tool_call_update` → report the terminal state (`completed` / `failed`).
   - `usage_update` / `config_option_update` → ignore explicitly.
6. **Permission handling** — on `session/request_permission`:
   - look up the cached `tool_call` by `params['toolCall']['toolCallId']`;
   - `await self._bridge('tool_update', state='AWAITING_HUMAN_APPROVAL', tool_name=…,
     args_json=…)` → Common creates the `tool_calls` row and returns the Common
     `tool_call_id`;
   - poll `self._bridge('approval_decision', tool_call_id=…)` until `APPROVED` / `DENIED` /
     the approval budget expires;
   - reply over ACP with
     `{'outcome': {'outcome': 'selected', 'optionId': 'allow-once'}}` or
     `{'outcome': {'outcome': 'selected', 'optionId': 'reject-once'}}`, and
     `{'outcome': {'outcome': 'cancelled'}}` on budget expiry or cancellation;
   - **never abort the turn on a denial** (§2.2 divergence 3).
7. `stopReason` handling: `cancelled` → `AdapterError('cancelled')`; anything other than
   `end_turn`, or an empty reply → `AdapterError('turn_failed')`.
8. Teardown on cancellation or failure: `session/cancel` → `session/close` → `close()`.

**The adapter needs a bridge handle.** The existing `Adapter` protocol passes only
`progress` to `turn()` ([`base.py:36-40`](../../backend/agent_bridge/adapters/base.py#L36-L40)).
Minimal change: extend `progress` from a 3-argument callable to also accept an optional
keyword-only `report=` callback, or — simpler and more explicit — give `Adapter.turn()` an
extra keyword-only parameter `request=None`. **Recommendation:** add a keyword-only
`request` parameter to `Adapter.turn` and pass the bridge's request callable into it. The
Codex and Antigravity adapters ignore it (one-line signature change each).

### 5.2 `backend/agent_bridge/adapters/acp.py` — one surgical parameter

The transport today auto-denies every `session/request_permission`
([`acp.py:58-62`](../../backend/agent_bridge/adapters/acp.py#L58-L62)) and then calls
`on_permission()`. C4 needs the client to hold the request open.

Minimal change: add a `permission='deny'` keyword to `ACP.request()`.

- `permission='deny'` (**default**) → the existing behaviour, byte-for-byte. The Antigravity
  adapter is unaffected.
- `permission='ask'` → call `await on_permission(params)` and send its return value as the
  JSON-RPC result.

That is ~6 lines in `acp.py` and leaves the Antigravity path untouched.

### 5.3 `backend/agent_bridge/adapters/base.py` — the scrubbed environment

`provider_env()` ([`base.py:49-55`](../../backend/agent_bridge/adapters/base.py#L49-L55))
returns a fixed allowlist. Add the DSH variables to that allowlist:

| Variable | Why |
| --- | --- |
| `DSH_HOME` | the per-agent harness home (never the user's global `~/.dsh`) |
| `DSH_PERMISSION_MODE` | the confined sandbox preset |
| `DSH_TELEMETRY_DISABLED` | documented opt-out of OTel and session-log upload |
| `DEEPSEEK_API_KEY` | the model credential |
| `DEEPSEEK_BASE_URL` | optional custom DeepSeek-Messages endpoint |

`DEEPSEEK_API_KEY` is a first-party provider credential of the same class as the existing
`CODEX_HOME` entry — it is passed to the provider process, never written to disk, and never
to an MCP child (the MCP client scrubs `*KEY*`/`*TOKEN*`/`*SECRET*` from stdio children).

### 5.4 `backend/agent_bridge/__main__.py`

- `ADAPTERS` at [line 21](../../backend/agent_bridge/__main__.py#L21) → add
  `'deepseek_harness': DeepSeekHarness`.
- **`turn_prompt(context)` at [lines 59-79](../../backend/agent_bridge/__main__.py#L59-L79)
  becomes provider-aware.** Today it hard-codes
  *"Do not call tools, read or modify files, run commands, make network requests…"* for every
  provider. For DSH that clause contradicts C3/C4. The provider-specific instruction keeps:
  - the untrusted-room-data framing,
  - *"reveal secrets"*,
  - *"post to the room yourself"* (no double posting — §3.1),
  - *"The bridge will publish your final answer"*,
  and **drops** the no-tools clause for DSH, adding
  *"Tool calls that need approval are shown to the operator; you will be told whether the
  call was allowed."*
  Implementation: a module-level `PROVIDER_INSTRUCTIONS` dict keyed by provider, defaulting
  to today's text. One line changed at the call site
  ([line 115](../../backend/agent_bridge/__main__.py#L115)) to pass the provider.
- **`RUN_TIMEOUT = 300` at [line 22](../../backend/agent_bridge/__main__.py#L22) becomes
  provider-aware** — 300 s is right for a text-only turn, but C4 adds up to 120 s of operator
  think-time per approval. Map `deepseek_harness` to 900 s. The bridge's `heartbeat()` keeps
  the lease alive throughout, so the only bound that matters is the delivery budget.

### 5.5 `backend/agent_gateway.py` — the approval bridge

Two new methods on `AgentGateway`, plus a risk-tier mapping.

| Method | Behaviour |
| --- | --- |
| `async def tool_update(self, token, execution_id, lease, state, tool_name=None, args_json=None, tool_call_id=None, output_json=None)` | Verify ownership via `_owned(conn, token, execution_id, lease)` ([line 288](../../backend/agent_gateway.py#L288)). On `state='AWAITING_HUMAN_APPROVAL'`: derive the risk tier, compute `args_sha256` with **the same canonicalization** as `dispatch_tool_call` — `sha256(json.dumps(args, sort_keys=True, separators=(",",":"), allow_nan=False))` ([`backend/orchestrator.py:138-139`](../../backend/orchestrator.py#L138-L139)) — insert the `tool_calls` row with `state='AWAITING_HUMAN_APPROVAL'`, the execution's `room_id`, the triggering `message_id`, and `caller_id` = the participant; then emit the card. On a terminal `state`: update the row and re-emit. Return the Common `tool_call_id`. |
| `async def approval_decision(self, token, execution_id, lease, tool_call_id)` | Verify ownership; read the row; return `APPROVED` if the state is `VALIDATED`, `DENIED` if `DENIED`/`CANCELLED`/`TIMED_OUT`, else `PENDING` after a bounded wait (≤ 20 s, matching the bridge's HTTP timeout). |

**Risk-tier mapping** — a module-level function beside the gateway:

| Harness tool | Tier | Rationale |
| --- | --- | --- |
| `mcp__common__chat_list_rooms` / `chat_list_members` / `chat_read_messages` / `chat_get_context` | `TIER_0_READ_SAFE` | read-only room reads, already scoped by the room credential |
| `mcp__common__*` write tools (`chat_send_message`, `chat_claim_delivery`, `chat_complete_delivery`) | `TIER_1_MUTATING` | mutates the room; approve required |
| DSH filesystem read tools | `TIER_0_READ_SAFE` | read-only |
| DSH filesystem write tools **inside** the managed workspace | `TIER_1_MUTATING` | scoped write |
| DSH filesystem write tools **outside** the managed workspace | `TIER_2_PRIVILEGED` | out-of-scope write |
| DSH shell tools (`bash` / `pwsh` / terminal) | `TIER_2_PRIVILEGED` | arbitrary command execution |
| DSH `web_search` / `web_fetch` | `TIER_1_MUTATING` | outbound network |
| **anything unrecognised** | `TIER_2_PRIVILEGED` | fail closed |

`tool_calls.risk_tier` accepts exactly these three strings
([`backend/db.py:85`](../../backend/db.py#L85)), and the GPUI card renders them as
*Read only / Changes data / Privileged*
([`frontend/src/components/approvals.rs:72-77`](../../frontend/src/components/approvals.rs#L72-L77)).

**Divergence from `dispatch_tool_call` — deliberate.** `dispatch_tool_call`
([`backend/orchestrator.py:126-155`](../../backend/orchestrator.py#L126-L155)) enforces
`tool_name in TOOLS` (Common's own registry) and `can_invoke_tools`, then **executes** the
tool through `self.sandbox.execute_tool`. A harness-origin call must not go through that
path: the tool executes *inside the harness*, not in Common, and harness tool names are not
in Common's registry. The DSH path therefore inserts the row directly and the **harness
adapter is the allowlist authority**; Common's approval card remains the HITL gate for
TIER_1/TIER_2. This must be recorded in the security documentation.

### 5.6 `backend/orchestrator.py` — publish the approval card

`_emit_call(call_id)` ([lines 191-198](../../backend/orchestrator.py#L191-L198)) already does
exactly what the gateway needs: read the row, build the `ToolCallRecord`, broadcast
`tool_call_updated` on the gRPC stream. It is private and lives on the orchestrator, while
the gateway lives on the collaboration service.

Minimal change: rename `_emit_call` → **`emit_tool_call`** (four call sites:
[`orchestrator.py:161,189,224`](../../backend/orchestrator.py#L161)) and hand the
collaboration service a callback to it.

### 5.7 `backend/collaboration.py` + `backend/collaboration_runtime.py` — wiring

`start_collaboration(db, orchestrator, owner, token)`
([`backend/collaboration_runtime.py:11`](../../backend/collaboration_runtime.py#L11)) already
holds the orchestrator but only passes a message-shaped `publish` callback to
`Collaboration`. Add an **optional keyword** `emit_tool_call=None` to `Collaboration.__init__`,
set it to `orchestrator.emit_tool_call` in `start_collaboration`, and leave it `None` in
[`backend/run_mcp_server.py`](../../backend/run_mcp_server.py) (the headless server has no
desktop). The gateway then calls `await self.chat.emit_tool_call(call_id)` after each
insert/update. No constructor signature break.

### 5.8 `backend/collaboration_http.py` — two routes

In the existing `/api/bridge_worker/{operation}` handler
([lines 483-514](../../backend/collaboration_http.py#L483-L514)):

```python
if operation == 'tool_update':
    return await gateway.tool_update(token, execution, lease, data['state'],
                                     data.get('tool_name'), data.get('args_json'),
                                     data.get('tool_call_id'), data.get('output_json'))
if operation == 'approval_decision':
    return await gateway.approval_decision(token, execution, lease, data['tool_call_id'])
```

Both sit behind the existing bridge bearer token and the gateway's ownership check. The
owner-only operations (`launch_local_agent`, `connect_local_mcp`) are untouched.

### 5.9 `backend/local_agent_launch.py` — C2/C3 setup

- `NAMES` at [line 20](../../backend/local_agent_launch.py#L20) → add
  `'deepseek_harness': 'DeepSeek Harness Auto'`.
- `runtime()` at [lines 50-77](../../backend/local_agent_launch.py#L50-L77) → add the
  `'deepseek_harness'` branch:
  1. Resolve the `dsh` executable — an **absolute** path, per `base.provider_path`
     ([`base.py:42-46`](../../backend/agent_bridge/adapters/base.py#L42-L46)). Recommendation:
     the PyPI `deepseek-harness-runtime-bin` wheel, which ships a version-pinned `dsh` with
     no Node requirement; the npm global install is the alternative.
  2. Create the Common-controlled workspace folder as today (`folder/'workspace'`).
  3. Create a **per-agent harness home** at `folder/'dsh-home'` and pass it as `DSH_HOME`,
     so Common never writes into the user's global `~/.dsh` and the harness's session JSONL
     (which contains model-visible room content) stays under Common's control.
  4. Write the per-agent **policy overlay YAML** at `folder/'policy.yml'` (a `--patch`
     file) — content in §6.2.
  5. Return `partial(DeepSeekHarness, profile=folder/'dsh-home', overlay=folder/'policy.yml')`.
- `enable()` error text at [line 81](../../backend/local_agent_launch.py#L81) → name DeepSeek
  Harness.

### 5.10 `backend/local_mcp_setup.py` — C1 setup

- `CLIENTS` at [line 25](../../backend/local_mcp_setup.py#L25) → add
  `'deepseek': 'DeepSeek Harness'`.
- `install()` → `configure_deepseek(name, url, token)`, a new writer that:
  1. resolves the DSH profile directory (`$DSH_HOME/profiles/<profile>/`, default `~/.dsh`);
  2. reads and **preserves** the existing `cordis.patch.yml` — Common already uses the
     Windows `ReplaceFileW` backup pattern for Antigravity
     ([lines 164-172](../../backend/local_mcp_setup.py#L164-L172)); reuse that recovery
     contract for DSH's YAML;
  3. inserts an `mcp-common` row using `transport: streamable-http`, `url:
     http://127.0.0.1:{port}/mcp/` and an `Authorization` header whose value is a `!!js`
     expression reading the **environment**, never a literal token (§6.1);
  4. verifies the connection the way `verify_connection()` already does
     ([lines 181-194](../../backend/local_mcp_setup.py#L181-L194)): spawn the MCP server,
     `initialize`, call `chat_list_rooms`, confirm the room id is present.
- The credential path ([lines 239-276](../../backend/local_mcp_setup.py#L239-L276)) is reusable
  unchanged.

### 5.11 Frontend — C5

| File | Change |
| --- | --- |
| [`frontend/src/components/external_execution.rs:26-32`](../../frontend/src/components/external_execution.rs#L26-L32) | `managed_provider(client: usize)` → add `2 => Some(("deepseek_harness", "DeepSeek Harness"))`. **The mapping is positional** — the index originates in the MCP client picker, so the picker list and this table must move together. |
| [`frontend/src/components/mcp_setup.rs:6`](../../frontend/src/components/mcp_setup.rs#L6) | `CLIENTS: [&str; 11]` → add `"DeepSeek Harness"`, bump to 12. |
| [`frontend/src/components/mcp_setup.rs:9`](../../frontend/src/components/mcp_setup.rs#L9) | `RELOAD_CLIENT: [&str; 3]` → add the DSH reload instruction (the `acp` profile disables HMR, so a restart is required). |
| [`frontend/src/components/mcp_setup.rs:60,590`](../../frontend/src/components/mcp_setup.rs#L60) | client-specific path/status note → add the DSH equivalent. |
| [`frontend/src/components/composer.rs:590`](../../frontend/src/components/composer.rs#L590) | *"Codex and Antigravity tags wait for a manual turn or an automatic worker."* → must name DeepSeek Harness. |
| [`frontend/src/components/approvals.rs:98`](../../frontend/src/components/approvals.rs#L98) | *Recommended polish:* the card shows `Requested by {caller_id}` — a raw participant UUID. For a harness-origin call that is unreadable; resolve the participant's handle / display name from the loaded roster, falling back to `caller_id`. |

**No change is required** to `frontend/src/actions.rs`, `frontend/src/state.rs`,
`frontend/src/components/messages.rs`, `frontend/src/components/approvals.rs` (beyond the
optional name lookup), or any `.proto` file: the approval card is event-driven
(§2.1) and the gRPC contract already carries `tool_call_updated` with `risk_tier`,
`args_json` and `args_sha256` (`proto/chat_system.proto`,
`Agents/global_chat_tool_call_grpc_contract.md`).

### 5.12 What deliberately does **not** change

- `proto/chat_system.proto` — a managed external agent is an `EXTERNAL_AGENT` participant
  using the existing delivery, lease and execution machinery; the approval card already has
  a wire representation.
- `backend/db.py` — no new tables and no migration. `tool_calls` and `tool_approvals`
  already model a provider-origin call; the harness adapter is the allowlist authority and
  Common does not execute the tool.
- `backend/agent_bridge_schema.sql` — `provider TEXT NOT NULL` with no `CHECK` on the
  provider name; `mode TEXT CHECK(mode IN ('attached','managed'))` already covers Mode B.
- `backend/common_mcp.py` — Common's MCP tool surface is already sufficient (§3.1).
- `backend/collaboration.py` routing / hop budget — provider-agnostic.
- `frontend/src/components/approvals.rs` behaviour — reused as-is.

---

## 6. Security design

DSH's own [`SAFETY.md`](../../../../deepseek-harness/SAFETY.md) states it *"has not undergone
a security audit and must not be treated as secure or production-ready"*, can *"execute
model-generated code and commands, load third-party plugins, and access the network,
processes, credentials, and files made available to it"*, and that *"sandboxing, approval
prompts, and permission controls can reduce risk, but they do not guarantee isolation."*
Common's `security.md` §3.3 requires `shell=False`, argument arrays only, a scrubbed
environment, and explicit HITL approval for privileged tools.

| Risk | Mitigation | Evidence |
| --- | --- | --- |
| **The harness's native tools execute commands and read/write files.** | Sandbox preset `workspace-write` confines **writes** to Common's managed workspace (`sandbox-policy.workspaceRoot: !!js process.cwd()`); the provider process runs with `cwd` = that workspace. Every shell call is `TIER_2_PRIVILEGED` and requires an explicit operator approval card. | `packages/bundle/base/cordis.patch.yml:262-266`; `docs/subsystems/sandbox.md:11` |
| **Reads are not confined by DSH.** This is the largest residual risk and must be stated plainly in the operator-facing documentation: under `workspace-write`, DSH confines writes only — *"reads and network access are not confined"* — and the Windows ACL backend reports *partial* enforcement. | The operator's approval card is the only gate on a read that DSH chooses to gate. DSH's *own* approval policy decides what it asks about; Common cannot force a read to be asked about. **Mitigation:** Common offers a stricter *Managed profile* (§6.3) that disables the harness's filesystem and web tool rows entirely, leaving only shell + MCP-to-room. Recommend the operator run the provider host under a dedicated low-privilege account. | `docs/subsystems/sandbox.md:11`; `apps/cli/reference/README.md:134` |
| **Un-gated MCP tools.** DSH never gates MCP tools behind approval. | Mode B never mounts Common's room MCP server into the harness session (`mcpServers: []`, §3.1). MCP-to-room exists only in Mode A, where the harness is the room's own MCP teammate and posting is its job. | §4.3; `packages/mcp/mcp-client/src/*.ts` (no approval reference) |
| **Double posting.** | Mode B's prompt keeps *"post to the room yourself"* and the bridge is the sole reply publisher; Mode A has no bridge. | `__main__.py:73-78` |
| **A tool call reaching the model must fail closed.** | An unrecognised tool name is classified `TIER_2_PRIVILEGED` and requires an explicit approval card; the approval card itself refuses to submit when `args_sha256` is not 64 hex characters, the room does not match, or the state is not `AWAITING_HUMAN_APPROVAL`. | [`approvals.rs:9-30`](../../frontend/src/components/approvals.rs#L9-L30) |
| **The approval must bind to the exact arguments.** | Common computes `args_sha256` with the canonicalization already used by `dispatch_tool_call` and the operator's decision is checked with `hmac.compare_digest` against the stored hash. The card sends the **displayed** hash. | [`orchestrator.py:138-139`](../../backend/orchestrator.py#L138-L139), [`orchestrator.py:211-212`](../../backend/orchestrator.py#L211-L212), [`approvals.rs:18-19,26`](../../frontend/src/components/approvals.rs#L18-L26) |
| **Ambient credentials leaking into the provider.** | `provider_env()` carries only the allowlist plus the five DSH variables (§5.3). The MCP client additionally scrubs `*KEY*`/`*TOKEN*`/`*SECRET*` and all `DSH_*` names from stdio MCP children. | [`base.py:49-55`](../../backend/agent_bridge/adapters/base.py#L49-L55); `packages/mcp/mcp-client/README.md:187` |
| **Plaintext secrets on disk.** | The room token stays in Windows Credential Manager and reaches DSH only through a `!!js` header expression reading the launch environment; the `DEEPSEEK_API_KEY` reaches DSH only through the process environment. The `DSH_HOME` is a Common-controlled folder with owner-only ACL, so DSH's session JSONL (which contains model-visible conversation content) is not world-readable. | Common's `mcp_credentials.py`; `packages/acp/acp/README.md:145` |
| **DeepSeek session-log upload / telemetry.** | `DSH_TELEMETRY_DISABLED=1` in the harness child environment opts the process out of OTel and session telemetry; the `session-log-deepseek` row is additionally set `enabled: false` in the per-agent overlay, and `otel` is disabled. The harness then sends no `dsh_session_log` field to the model endpoint. | `packages/bundle/base/cordis.patch.yml:222`; `packages/session/session-log-deepseek/README.md` (Configuration table) |
| **Stdout purity.** | DSH's ACP stdout carries JSON-RPC. Any stdout logger, or an MCP server lacking the `resources` capability and writing a diagnostic to stdout, corrupts the frame stream. Common's ACP transport treats a non-JSON line as `protocol_error`, so corruption fails closed rather than mis-parsing — but the overlay must not enable a stdout logger. | `packages/bundle/acp-app/README.md:27,62-63`; `packages/mcp/mcp-client/README.md:183`; [`acp.py:48-50`](../../backend/agent_bridge/adapters/acp.py#L48-L50) |
| **Prompt injection from tool output.** | Common's rule stands: MCP tool output is untrusted data, never concatenated into instructions. DSH's own MCP bridge keeps tool results in the assistant history as ordinary content. | `security.md` §3.2, §2 |
| **Resume across a cwd or `DSH_HOME` change.** | DSH rejects a mismatched resume. Common's `conversation_id` must be invalidated when the workspace or the harness home changes, rather than silently downgrading to a fresh session. | `packages/acp/acp/src/index.ts:245-256` |
| **ACP server requires no authentication.** | A local `dsh --profile acp` process is trusted by virtue of being a Common-spawned child with a scrubbed environment and no listening socket. It must never be launched as a shared or network-exposed service. The `acp` profile starts no listening port. | `packages/acp/acp/src/index.ts:195-197` |
| **Approval budget exhaustion.** | If the operator does not decide inside the bridge's approval budget, the harness is told `reject-once` (a denial, not a hang) and the row is marked `TIMED_OUT`. The turn continues so the harness can report the outcome. | §5.1 step 6 |

### 6.1 The room token never lands in a profile file

Mode A's `mcp-common` row uses the `!!js` expression form documented by DSH itself
(`packages/mcp/mcp-client/README.md:46-52`):

```yaml
headers:
  Authorization: !!js '`Bearer ${process.env.COMMON_ROOM_TOKEN}`'
```

The operator never copies a literal token, the Common UI never displays one, and the
existing "bridge token hidden" behaviour is preserved.

### 6.2 The per-agent policy overlay

`folder/'policy.yml'`, passed as `dsh --profile acp --patch <path>`. Because patches
**replace** a row's whole `config`, each touched row is restated completely:

```yaml
# Common per-agent DeepSeek Harness policy.
- id: session-log-deepseek
  config:
    enabled: false

- id: session-telemetry-otel
  disabled: true

- id: otel
  disabled: true

- id: acp
  config:
    provider: deepseek-official
    model: deepseek-v4-flash
    sessionListPageSize: 100
```

The sandbox and approval policy are set through the environment rather than the overlay,
because the base bundle already reads them from there
(`packages/bundle/base/cordis.patch.yml:265,281`):

| Variable | Value | Effect |
| --- | --- | --- |
| `DSH_HOME` | Common's per-agent folder | isolates sessions and configuration |
| `DSH_PERMISSION_MODE` | `workspace-write` | writes confined to the managed workspace; approval policy `ask` |
| `DSH_TELEMETRY_DISABLED` | `1` | no OTel, no session-log upload |
| `DEEPSEEK_API_KEY` | operator-provided | model credential |
| `DEEPSEEK_BASE_URL` | optional | custom DeepSeek-Messages endpoint |

### 6.3 The Managed profile (stricter option)

The residual read risk (§6, row 2) is real. Common should therefore offer the harness two
profiles, selectable in the Automatic execution panel:

| Profile | Tool rows | Result |
| --- | --- | --- |
| **Full workspace** (default for C) | native tools enabled | the harness can read and write; shell and out-of-workspace writes are `TIER_2` and need approval |
| **Managed** | `tool-fs`, `tool-fs-search`, `tool-web`, `tool-jobs`, `tool-skill`, `tool-agent-team`, `tool-subagent`, `tool-subagent-control` disabled | the harness can run shell commands inside its workspace (each one approved) and use the room's MCP tools; no filesystem or network reads |

The Managed profile is a one-line-per-row addition to the overlay. The exact row ids for
the web/agent-team rows must be enumerated from
`packages/bundle/base/cordis.patch.yml` at implementation time; the ones confirmed today
are `tool-bash` (:300), `tool-pwsh` (:304), `tool-jobs` (:308), `tool-fs` (:315),
`tool-fs-search` (:318), `tool-skill` (:334), `tool-agent-team` (:392),
`tool-subagent` (:412), `tool-subagent-control` (:407), `tool-web` (:530),
`web` (:514), `web-search-deepseek` (:519), `web-deepseek-api` (:524),
`web-fetch-http` (:527), `mcp-resources` (:536).

---

## 7. Verification plan

Recorded in `Agents/features.txt` / `features.md` / `Agents/ui.md` **only after** the work
runs. Nothing below has been executed.

### 7.1 Automated

```powershell
# Backend
.\.venv\Scripts\python.exe -m unittest discover -s backend -p 'test_*.py' -q
.\.venv\Scripts\python.exe -m unittest discover -s backend -p test_agent_bridge.py -v
.\.venv\Scripts\python.exe -m unittest discover -s backend -p test_agent_gateway.py -v
.\.venv\Scripts\python.exe -m unittest discover -s backend -p test_security.py -v

# Desktop
cd frontend
cargo test --offline --no-fail-fast
```

New tests to write (mirroring the existing Codex / Antigravity cases):

| Test | Assertion |
| --- | --- |
| `test_deepseek_harness_resume_uses_session_resume` | The adapter issues `session/resume` with the persisted `sessionId` and the **same** `cwd`, never `session/load`. |
| `test_deepseek_harness_permission_request_creates_approval_row` | A `session/request_permission` produces a `tool_calls` row in `AWAITING_HUMAN_APPROVAL` with an `args_sha256` equal to `sha256(json.dumps(args, sort_keys=True, separators=(",",":"), allow_nan=False))`, and a `tool_call_updated` event is emitted. |
| `test_deepseek_harness_permission_denial_continues_turn` | The ACP reply is `reject-once` and the turn is **not** aborted. |
| `test_deepseek_harness_permission_allow_delivers_allow_once` | An operator approval delivers `{'outcome': {'outcome': 'selected', 'optionId': 'allow-once'}}` over ACP. |
| `test_deepseek_harness_unknown_tool_is_privileged` | An unrecognised tool name is classified `TIER_2_PRIVILEGED`. |
| `test_deepseek_harness_ignores_usage_and_config_updates` | `usage_update` / `config_option_update` do not corrupt the reply body. |
| `test_deepseek_harness_probe_reports_backend_capabilities` | `resume` is `supported` only when `sessionCapabilities.resume` is advertised; `authentication` is `unavailable` without `DEEPSEEK_API_KEY`. |
| `test_antigravity_permission_behaviour_is_unchanged` | The `acp.py` `permission='deny'` default keeps the Antigravity path byte-identical. |
| `test_deepseek_mcp_setup_preserves_existing_profile_config` | Writing the `mcp-common` row preserves every pre-existing row in `cordis.patch.yml` and leaves no literal token in the file. |
| `test_deepseek_mcp_setup_revokes_on_failure` | A failed registration revokes the room credential (the `install()` contract). |
| `test_deepseek_approval_requires_human_principal` | A non-human principal cannot decide a harness-origin approval (the `submit_tool_approval` contract). |
| `test_deepseek_approval_hash_mismatch_is_rejected` | A decision with the wrong `args_sha256` is rejected. |

### 7.2 Live acceptance (operator, interactive Windows host)

1. Install the harness runtime (PyPI `deepseek-harness-sdk` + `deepseek-harness-runtime-bin`)
   and set `DEEPSEEK_API_KEY`.
2. **C1** — in a test room, *Invite → AI teammate → MCP → DeepSeek Harness → Connect*.
   Confirm the panel reports the room-access check; confirm the harness can
   `chat_list_rooms`, `chat_read_messages` and post a reply.
3. **C2** — *Automatic execution → provider "DeepSeek Harness" → choose workspace →
   Connect.* Confirm *Bridge listening*, tag the enrolled handle, verify exactly one
   persisted reply with the correct `parent_message_id`, a second turn resuming the same
   session id, cancellation working, and an interrupted bridge producing
   *Recovery required*.
4. **C4** — ask the harness to run a shell command. Confirm the **native GPUI approval
   card** appears above the room timeline with the tool name, the risk tier (*Privileged*),
   the JSON arguments and the caller; confirm **Deny** sends the tool result back as a
   rejection and the turn continues; confirm **Allow** lets the tool run and that the run
   card shows the terminal state.
5. Confirm the harness's session-log upload is off: no `dsh_session_log` field reaches the
   model endpoint and the telemetry rows are disabled.
6. Confirm the overlay removed the intended tool rows: ask the harness to read a file
   outside its workspace and observe the expected behaviour under the chosen profile.
7. Confirm `DSH_HOME` contains only Common-controlled content and that Common's room
   credential never appears in `cordis.patch.yml`.
8. Repeat an ordinary WebView and LM Studio send to confirm no regression.

### 7.3 Evidence

- `Agents/features.txt`: a new F17 sub-record describing behaviour, usage, verification
  steps, actual results and gaps.
- `features.md`: index row.
- `Agents/ui.md`: the provider entry, the MCP setup card, the reload instructions, and the
  approval card's caller label.
- `Agents/external_agent_execution.md`: extend the capability-boundary section, which
  currently states *"Other ACP runtimes, Claude Code, ZCode, Kilo Code, and custom provider
  adapters remain unverified."*
- Screenshots: only the safe Common panel states; **never** the harness's own session log,
  which contains model-visible conversation content.

---

## 8. Risks

| # | Risk | Severity | Mitigation |
| --- | --- | --- | --- |
| R1 | DSH is `0.3.0-alpha.1` and promises compatibility-breaking changes. An ACP change breaks the adapter. | High | Pin the harness version; re-verify the §4 contract on every upgrade; fail closed on unknown update kinds. |
| R2 | Common's own `agent_conversations` records `conversation_id`; DSH's `session/resume` is `DSH_HOME`- and `cwd`-scoped. A changed workspace silently breaks continuity. | High | Store the harness home path alongside the binding; invalidate `conversation_id` when it changes instead of degraded resume. |
| R3 | DSH's sandbox confines writes only; **reads are unconfined** and Windows enforcement is partial. | High | The *Managed* profile (§6.3) removes the filesystem and web rows; recommend a dedicated low-privilege provider-host account; state the residual risk in the operator documentation. |
| R4 | The room token must reach the harness through the environment; an operator who writes it into the YAML by hand defeats the control. | Medium | The one-click writer emits only the `!!js` expression; the UI never displays or copies a literal token. |
| R5 | `failOnStartupError: true` for ACP-mounted MCP servers means a Common restart breaks session creation. | Medium | Do **not** mount the room MCP server in Mode B at all (§3.1); in Mode A the MCP client is a separate plugin row with its own reconnect policy. |
| R6 | The harness writes a session JSONL containing model-visible room content under `DSH_HOME`. | Medium | Per-agent `DSH_HOME` under Common's control with owner-only ACL; document that the file contains conversation content. |
| R7 | The operator's think-time can exceed the bridge's delivery budget. | Medium | Provider-aware `RUN_TIMEOUT` (§5.4) plus a bounded approval budget that denies rather than hangs. |
| R8 | The positional provider index in the frontend couples the MCP client picker to `managed_provider()`. | Low | Add a unit test asserting every managed provider index maps to the intended provider string. |
| R9 | `dsh` on Windows resolves 8.3 paths and profile dependencies at launch; first-run profile initialisation is slow. | Low | Measure first-boot latency in the live acceptance run; consider pre-initialising the profile during setup. |

---

## 9. Non-goals

- Writing a DSH-side Cordis plugin. C1–C4 are all achievable with DSH's shipped surfaces
  and configuration; a plugin is only justified if the Managed profile (§6.3) cannot be
  expressed as a `--patch` overlay.
- Exposing DSH as an MCP **server** to other clients. DSH's only MCP-server package is
  `packages/experimental/cua-mcp`, a Computer-Use server with no room semantics.
- *Attached* execution (binding to an already-open harness session).
- Bridging DSH's own subagents, agent teams, skills, schedules or goals.
- Multi-provider routing *inside* one harness session beyond what `dsh-llm-pi-ai` already
  provides to DSH itself.
- Any change to the gRPC contract, the SQLite schema, or Common's MCP tool surface.

---

## 10. Implementation order

Each milestone is independently shippable and independently verifiable. M1 + M2 alone
already deliver "Common's Codex, but with a better model".

| Milestone | Delivers | Touches |
| --- | --- | --- |
| **M1 — Managed basics (C2, C5)** | The harness as a managed provider: one turn, auto-reply, session resume, cancel, recovery. Tools still denied (the bridge prompt keeps today's no-tools instruction). | new adapter, `acp.py` (no change needed if the adapter refuses tools itself), `__main__.py`, `local_agent_launch.py`, frontend provider entry |
| **M2 — Passive MCP (C1)** | One-click MCP enrolment and the room MCP writer. | `local_mcp_setup.py`, `mcp_setup.rs` |
| **M3 — Approval bridge (C4)** | Harness tool calls become Common approval cards; Allow/Deny round-trips over ACP. | `acp.py` (`permission='ask'`), new adapter logic, `agent_gateway.py` (2 methods), `collaboration_http.py` (2 routes), `collaboration.py` + `collaboration_runtime.py` wiring, `orchestrator.py` rename |
| **M4 — Tools + profiles (C3)** | Native tools enabled under `workspace-write`; the *Full workspace* and *Managed* profiles; the provider-aware bridge prompt. | overlay generation in `local_agent_launch.py`, `__main__.py` (provider-aware prompt) |
| **M5 — Polish** | Approval-card caller name, room-inspector model entries, run-card attachment to the triggering message. | `approvals.rs`, `messages.rs` |

---

## 11. Decisions taken, and the ones still open

Taken in this plan (each with a rationale above):

| Decision | Choice | Why |
| --- | --- | --- |
| Installation | PyPI `deepseek-harness-sdk` + `deepseek-harness-runtime-bin` (pinned `dsh`, no Node), npm global as the alternative | a version-pinned absolute executable; Common's `provider_path` rule requires an absolute path |
| Model route | DSH's shipped `deepseek-official` / `deepseek-v4-flash`, overridable per agent in the overlay | least surprise; ACP `session/set_config_option` exists if a UI picker is wanted later |
| Credential | `DEEPSEEK_API_KEY` via the process environment | keeps Common's "secrets only in the OS keychain" rule; DSH's managed store is a plain file |
| Tool surface | C3 enabled by default, with the stricter *Managed* profile offered alongside | the residual read risk is real and must be the operator's explicit choice |
| Sandbox preset | `workspace-write` + approval `ask` | `read-only` still leaves reads unconfined and forbids the in-workspace work C3 promises |
| Enrolment | Mode A and Mode B never simultaneously for one participant | prevents double posting and un-gated room authority |
| Reply path | Mode B publishes through the bridge only | one durable, single-writer reply path |

Still open — these change what gets built and are worth an explicit answer:

1. **Windows-only?** Common's one-click automatic execution is Windows-only today
   (`local_agent_launch.py:80`). Should the harness be Windows-only too, or should C1 (the
   passive MCP path, which is platform-agnostic) ship everywhere first?
2. **Approval budget.** 120 s (matching Common's own approval window,
   [`orchestrator.py:163`](../../backend/orchestrator.py#L163)) or longer? Longer is kinder
   to the operator but widens the delivery window.
3. **Tool-row inventory.** The exact base-bundle row ids for every native tool must be
   enumerated from `packages/bundle/base/cordis.patch.yml` at implementation time; §6.3
   lists the ones confirmed today.
4. **Should Mode B also mount the room MCP server** for *read-only* context (so the harness
   can read the room's own history while composing a reply)? It would need a
   read-only-only MCP client, which DSH's `mcp-client` does not currently offer as a
   per-tool policy. Recommendation: no, until DSH ships one.

---

## 12. Required documentation updates on implementation

Per `AGENTS.md` and `agents.md` RULE 3, the following must move in the same change set:

- `Agents/features.txt` — new behaviour, usage, verification steps, actual results, gaps.
- `features.md` — index row.
- `Agents/ui.md` — provider picker, MCP setup card, reload instructions, approval-card
  caller label.
- `Agents/external_agent_execution.md` — capability boundaries; the "other ACP runtimes …
  remain unverified" line.
- `Agents/collaboration_operations.txt` — the operator runbook for enrolling a harness.
- `Agents/production_architecture_operations_guide.md` — the **divergence** of the
  harness-origin approval path from `dispatch_tool_call` (the harness adapter is the
  allowlist authority; Common does not execute the tool) must be recorded, because
  `agents.md` RULE 3 requires a rule change to be reflected in all four governance docs.
- `correction.md` — only if the operator corrects an agent's mistake during the work.
- This file — promote from plan to implementation record with actual results.

### [SECURITY DOC-VERIFICATION]

- **Change scope**: none implemented. This document is a plan; it changes no Common source,
  no SQLite schema, no `.proto`, and no dependency set.
- **Project docs checked**: `agents.md`, `production.md`, `security.md`,
  `global_chat_tool_call_grpc_contract.md`, and the `database.md` schema constraints as
  reflected in `backend/db.py` and `backend/agent_bridge_schema.sql`.
- **Common code referenced** (read, not changed): `backend/agent_bridge/{__main__,adapters/*}.py`,
  `backend/agent_gateway.py`, `backend/collaboration.py`, `backend/collaboration_http.py`,
  `backend/collaboration_runtime.py`, `backend/local_agent_launch.py`,
  `backend/local_mcp_setup.py`, `backend/mcp_credentials.py`, `backend/orchestrator.py`,
  `backend/db.py`, `backend/common_mcp.py`, `frontend/src/components/{approvals,external_execution,mcp_setup,composer}.rs`,
  `frontend/src/{actions,state}.rs`.
- **Upstream docs verified** (against the pinned clone `dsh-v0.3.0-alpha.1`,
  commit `741a7ae1a55f760398cf93ae3fd9dbd97cb07e90`):
  - ACP contract — `packages/acp/acp/README.md`, `packages/acp/acp/src/{index,updates,codec,mcp}.ts`
  - ACP protocol framing — `@agentclientprotocol/sdk` 1.4.0 (`packages/acp/acp/package.json:35`)
  - Approval waterfall — `packages/interaction/user-approval/src/index.ts`,
    `packages/interaction/permission-presets/src/index.ts`
  - MCP client — `packages/mcp/mcp-client/README.md`
  - Launcher and profiles — `apps/cli/reference/README.md`, `apps/cli/src/args.ts`,
    `packages/bundle/acp-app/cordis.patch.yml`, `packages/bundle/base/cordis.patch.yml`
  - Session persistence — `packages/session/session-persistence-jsonl/src/format.ts`
  - Sandbox — `docs/subsystems/sandbox.md`, `packages/sandbox/*`
  - Credentials and models — `packages/llm/llm-deepseek-api-key/src/config.ts`,
    `packages/llm/llm-deepseek/src/config.ts`, `packages/llm/llm-pi-ai/README.md`,
    `docs/user/guide/providers.md`
  - Session-log upload — `packages/session/session-log-deepseek/README.md`
  - Safety posture — `SAFETY.md`, `README.md:11-13`, `AGENTS.md:11-13`
- **Security impact checked**: subprocess execution (`create_subprocess_exec` with an
  argument array and a scrubbed environment — `security.md` §3.3), credential handling (OS
  keychain only, no plaintext secret in a config file — `security.md` §5.3), HITL and
  fail-closed tool policy (`security.md` §3.2), the `args_sha256` binding
  (`security.md` §3.2), local IPC trust boundary (loopback, owner-only operations —
  `security.md` §4), SQLite (no schema change, so no migration and no `PRAGMA` exposure —
  `database.md`), telemetry and data-egress opt-out.
- **Not verified**: every runtime behaviour. No harness process has been launched, no Common
  code has been changed, and no test has been executed for this feature.
