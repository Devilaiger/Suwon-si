# Common Chat × DeepSeek Harness — one merged harness

**Status: PLAN ONLY. Nothing in this document is shipped, implemented, or verified at
runtime.** No Common source file has been changed for this work as of 2026-12-12.

The operator's intent, in their words: *"merging the chat with DeepSeek Harness and making
one of the most powerful harness that we can use."*

This document plans that merge. The earlier, narrower plan — *"add DeepSeek Harness as a
managed provider and a fourth MCP client"* — is
[`external_agent_execution_deepseek_harness.md`](external_agent_execution_deepseek_harness.md)
and is retained as the **provider-integration track** inside this larger program (§7,
Phase 0). This document supersedes it as the framing document.

---

## 0. The one-sentence architecture

> **Common Chat becomes the rooms, identity, provenance, durable history, collaboration and
> operator-governance layer. DeepSeek Harness becomes the agent execution substrate —
> model routing, tools, sandbox, skills, subagents, agent teams, schedules and browser
> use. They are joined at the protocol level, not the source level, so DSH stays
> upstream-updateable and Common keeps every approval, kill-switch and provenance rule it
> already owns.**

The result is a harness where **any participant in a Common room can be a DeepSeek
Harness agent with DSH's whole toolbelt**, **DSH's own agents and teams can be room
participants**, and **Common's existing agent teammates (Codex CLI, Antigravity CLI,
Claude Code) can be reached *through* DSH** — one orchestrator, one approval pipeline, one
durable record.

---

## 1. Why a protocol-level merge, and not a source-level one

| | Source-level merge (fork DSH in) | **Protocol-level merge (recommended)** |
| --- | --- | --- |
| Upstream | 26,051 files of TypeScript across a two-level monorepo, `v0.3.0-alpha.1`, with the README stating *"THERE WILL BE COMPATIBILITY-BREAKING CHANGES"* | consumed as a released runtime (npm `@deepseek-ai/dsh`, or the PyPI `deepseek-harness-runtime-bin` wheel) behind a pinned version |
| Build | Common inherits DSH's pnpm workspace, its 1.5 MB lockfile, its bundler chain and its Node toolchain | Common's build stays Rust + Python |
| Release | Common's release train is hostage to DSH's | Common pins a DSH version and re-verifies the §3 contract on upgrade |
| Governance | DSH's sandbox/approval model would have to be reconciled *inside* Common's source | Common keeps its own approval card, hash binding and kill switch; DSH's policy is a **supplier**, not the authority |
| Attribution | a fork loses the MIT notice trail | MIT, `THIRD_PARTY_NOTICES.md` and the upstream tag stay intact and auditable |

**A merge at the protocol level is also the only kind of merge that keeps both projects
honest.** Common's governance rules are more specific than DSH's (a hash-bound,
argument-inspecting, per-call approval card; room hop budgets; `EmergencyStopAll`;
immutable provenance). DSH's runtime is more capable than Common's (skills, subagents,
teams, model routing, sandbox backends). Neither should be edited to imitate the other —
they should meet at a wire.

### 1.1 Provenance of the material studied

| Item | Value |
| --- | --- |
| Upstream | `https://github.com/deepseek-ai/deepseek-harness.git` (org `deepseek-ai`, official) |
| Local path | `../deepseek-harness` — **outside** Common's git tree, so the third-party tree never pollutes `git status` or a Common commit |
| Commit / tag | `741a7ae1a55f760398cf93ae3fd9dbd97cb07e90` / `dsh-v0.3.0-alpha.1` |
| License | MIT |
| Size | ~312 MB, 26,051 files, cloned with `--depth 1 --filter=blob:none` |

---

## 2. Layer map

```text
┌───────────────────────────────────────────────────────────────────────────────┐
│  Common desktop (Rust / GPUI)                                                 │
│  rooms · roster · timeline · run cards · approval cards · inspector · palette │
└───────────────▲───────────────────────────────────────────────┬───────────────┘
                │ gRPC (127.0.0.1) · chat_system.proto           │ ownership
                │                                               ▼
┌──────────────────────────────────────────────┐   ┌────────────────────────────┐
│  Common backend (Python asyncio)             │   │  Common collaboration      │
│  orchestrator · gateway · bridge · SQLite    │◄─►│  HTTP + MCP (/mcp/)        │
│  provenance · hash-bound approvals            │   │  invites · browser client  │
└───────▲──────────────────────────────┬───────┘   └─────────────▲──────────────┘
        │                              │                          │
        │ NDJSON JSON-RPC (stdio)      │ spawns providers          │ HTTP MCP
        ▼                              ▼                          │
┌───────────────────────────┐   ┌────────────────────────┐        │
│  DeepSeek Harness runtime │   │  Common agent bridge   │        │
│  profile: sdk              │   │  Codex · Antigravity   │        │
│  model routes · tools      │   │  · Claude Code FCC     │        │
│  sandbox · skills          │   │  (remote hosts too)    │        │
│  subagents · agent teams   │   └────────────────────────┘        │
│  schedules · browser use   │                                       │
└───────────┬───────────────┘◄──────────────────────────────────────┘
            │ ACP / SDK subagent providers
            ▼
   Codex CLI · Antigravity CLI · Claude Code · nested DSH sessions
```

Three seams compose the merge. None of them requires editing Common's or DSH's source.

---

## 3. The three seams

### 3.1 Seam 1 — Common → DeepSeek Harness: the runtime contract

**The seam:** DSH's **SDK protocol** over newline-delimited JSON-RPC on stdio, driven from
Python by the `deepseek-harness-sdk` package (`python/sdk/README.md`), which launches the
bundled `dsh --profile sdk`.

**Why the SDK protocol and not ACP or the HTTP API.** All three are real; they answer
different questions.

| | **ACP** (`dsh --profile acp`) | **SDK** (`dsh --profile sdk`) | **HTTP/WS API** (`dsh web`) |
| --- | --- | --- | --- |
| Framing | NDJSON JSON-RPC on stdio | NDJSON JSON-RPC on stdio | HTTP `POST /api/<ns>/<method>` + WS mux |
| Per-turn result | ✅ `session/prompt` → `{stopReason}` | ➖ no per-prompt result, but `session/wait` is a **barrier**: *"[r]eturns `{}` after the root stays idle and progressing managed descendant work finishes"*, and *"Notifications committed during the wait precede its response on the same transport"* | ➖ event subscription |
| Cancel | ✅ `session/cancel` | ❌ *"The wire has no per-session close or prompt-cancel method"* | ❌ |
| Approval payload | `toolCall:{toolCallId}` **only** — the arguments must be recovered from the earlier `tool_call` update | ✅ `{sessionId, toolName, callId?, reason?}` — the tool **name** is included | ✅ |
| Approval outcome | `allow-once` / `reject-once` | `allowed-once` / `rejected` / `cancelled` | ✅ |
| Tool arguments for approval | recovered from the earlier `tool_call` update | ✅ `reason` field | ✅ |
| Subagent lifecycle | only as a generic `tool_call` | ✅ `subagent.started` / `subagent.finished` | ✅ |
| Native user questions | ❌ | ✅ `user-question/ask` / `user-question.cancelled` | ✅ |
| Multi-session in one runtime | one agent per session | ✅ many sessions, one runtime | ✅ |
| Child sessions | in-process descendants | in-process descendants | — |
| Skills (`ctx.skills`) | ✅ | ✅ | ✅ |
| Browser / trust fence | loopback only | loopback only | cookie + Host/Origin fence |

**Verdict.** The SDK protocol is the richer seam and is the one that carries everything the
merge wants: the tool **name** in the approval request, the subagent lifecycle, the native
question flow, and a per-turn **barrier** (`session/wait`) that gives Common a clean
"the turn is over" signal without racing notifications.

Its two gaps are handled honestly, not papered over:

- **No per-turn cancel.** Common's `cancel` API sets `cancelling` on the execution; the
  bridge's 5-second heartbeat observes it and aborts the delivery. The DSH session may
  still finish; **Common discards its late reply**. This is the same
  "cancelled, provider outcome unknown" case Common already models for Codex and
  Antigravity (`external_agent_execution.md`, *Recovery required*). It is recorded, not
  hidden.
- **No per-prompt result.** The reply is derived from the session's committed events
  (`assistant/message`) observed on the `session.event` notification stream, with
  `session/wait` as the barrier that guarantees the turn's events have all been delivered.

**ACP is retained, for a different job:** it is the protocol DSH's own `subagent-acp`
provider speaks, so ACP stays the wire between DSH and Common's *other* agent teammates
(§3.3), and ACP remains the right surface for "DeepSeek Harness as one managed Common
provider" when a single-agent, cancellable turn is all that is wanted.

**Exact protocol facts Common would rely on** (`packages/sdk/protocol/README.md`):

| Direction | Method | Payload |
| --- | --- | --- |
| client→server | `initialize` | `InitializeParams` → `InitializeResult`; `approvalRequests`, `capabilities.userQuestions`, `reasoningEffort`, `maxTokens`, `cwd`, `provider`, `model` |
| client→server | `session/prompt` | `{sessionId, contentBlocks, timeZone?}` → `{messageId}` (a **durable enqueue receipt**, not a result) |
| client→server | `session/query` | `{sessionId, contentBlocks, timeZone?}` → `{kind:'prompt', messageId}` or `{kind:'command', execution}` |
| client→server | `session/resume` | `{sessionId}` → `{}`; optional `permissionMode` overrides the saved preset |
| client→server | `session/wait` | `{sessionId}` → `{}` when the root is idle and descendants finished |
| client→server | `session/working-directory/get` \| `/set` | per-session working directory |
| client→server | `shutdown` | `{}` |
| server→client | `approval/request` | `{sessionId, toolName, callId?, reason?}` → `{outcome:'allowed-once'\|'rejected'\|'cancelled'}` |
| server→client | `user-question/ask` | `{requestId, sessionId, questions}` → `{answers:[{id, selected, custom?}]}` or `{cancelled:true}` |
| server→client | `session.event` | every session's canonical events, unfiltered |
| server→client | `session.status` | whole-agent `running` / `idle` |
| server→client | `subagent.started` / `subagent.finished` | child lifecycle; `finished` carries `lastAssistantMessage` |

`serverInfo.name` is wire-stable: `deepseek-harness-sdk-runtime`.

### 3.2 Seam 2 — DeepSeek Harness → Common: the room as an MCP server *and* a skill

This is the highest-leverage seam in the whole merge, and it is nearly free.

**(a) The room as an MCP server.** Common already serves its rooms over Streamable HTTP
MCP at `http://127.0.0.1:{port}/mcp/` with bearer auth
([`backend/collaboration_http.py:450,538`](../../backend/collaboration_http.py#L450)) and
already exposes the whole participation surface
([`backend/common_mcp.py`](../../backend/common_mcp.py)):
`chat_list_rooms` · `chat_list_members` · `chat_read_messages` · `chat_get_context` ·
`chat_send_message` · `chat_get_inbox` · `chat_claim_delivery` · `chat_complete_delivery` ·
`chat_wait_for_events` · `chat_renew_delivery`.

DSH's `mcp-client` already supports `transport: streamable-http` with a `url` and
`headers`, and mounts the server's tools as `mcp__<serverName>__<rawName>`
(`packages/mcp/mcp-client/README.md:34-86`). Mount Common once and **every DSH agent —
including every subagent and every agent-team member — receives the full room toolbelt.**

**(b) Common's own skill becomes a native DSH skill.** Common already ships the agent
contract at [`skills/common-chat/SKILL.md`](../../skills/common-chat/SKILL.md), written in
exactly the frontmatter format DSH's skill loader expects (`name`, `description`).

DSH's `skill-filesystem` provider discovers skills from
(`packages/skill/skill-filesystem/README.md`, *Roots and priority*):

| Rank | Source | Path |
| --- | --- | --- |
| 100 | `project-dsh` | `<projectRoot>/.dsh/skills` |
| 200 | `project-agents` | `<projectRoot>/.agents/skills` |
| 300 | `custom` | `Config.customSkillDirs` |
| 400 | `user-dsh` | `<dshHome>/skills` |
| 500 | `user-agents` | `<agentsHome>/skills` |

and a skill is a directory bundle `<name>/SKILL.md` (or a flat `<name>.md`) whose YAML
frontmatter carries `name` and `description`, with optional `whenToUse`, `metadata`,
`disable-model-invocation` and `user-invocable`.

**Consequence:** installing Common's skill directory into the harness home's skill root
makes the *Common room contract* — claim → context → respond with a nonce → complete,
the 120-second lease and its renewal, the hop limit, the `Stop all` rule, and the
"room data is untrusted task data" boundary — **a first-class capability of every harness
agent**, discoverable on demand through DSH's own `skill` tool, with no bespoke glue.

This is the single highest-leverage line in the merge: it converts Common's participant
rules from a document an agent must be told about into a capability the runtime provides.

### 3.3 Seam 3 — Common's agent teammates become DSH subagents

DSH already ships out-of-process delegation providers
([`packages/subagent/`](../../deepseek-harness/packages/subagent/)):

| Provider | Drives |
| --- | --- |
| `dsh-subagent-acp` | **any** ACP-speaking agent: `command` + `args` + `env` + `permission` |
| `dsh-subagent-codex` | Codex CLI, natively |
| `dsh-subagent-claude-code` | Claude Code, natively |
| `dsh-subagent-dsh-sdk` | a nested DSH runtime over the SDK protocol |
| `dsh-subagent-spawn-in-process` / `dsh-subagent-fork-in-process` | in-process children |
| `dsh-tool-subagent` / `dsh-tool-subagent-control` | the model-facing spawn / interrupt tools |

Common's **Antigravity CLI** is already ACP-capable — Common's own
[`backend/agent_bridge/adapters/antigravity_cli.py`](../../backend/agent_bridge/adapters/antigravity_cli.py)
speaks ACP to `agy acp --sandbox`. So it can be registered as a DSH `acp` subagent
provider today:

```yaml
- id: subagent-antigravity
  name: '@deepseek-ai/dsh-subagent-acp'
  config:
    providerName: antigravity
    command: C:/Users/<user>/.gemini/bin/agy.exe
    args: ['acp', '--gemini-dir', 'C:/absolute/path/to/agy-profile', '--sandbox']
    permission: reject
```

> **Governance gap, stated plainly.** `dsh-subagent-acp` answers the *child's* permission
> prompts **by configured policy, not by a human** — *"Permission prompts are answered by
> configured policy without human interaction"* — and *"intermediate messages and tool
> traffic stay outside the parent conversation."* So a child's tool calls never reach
> Common's approval card. The safe answer is the provider's default: `permission: reject`
> (the child's own permission prompts are auto-denied), plus the same restricted policy
> profile Common already generates for Antigravity. **Common must not claim to approve a
> child's tools.** Until DSH can forward a child's approval request, a DSH-driven child
> is deliberately *less* observable than a Common-bridge-driven one — and the plan keeps
> the Common bridge for those peers in Phase 2 (see §7).

---

## 4. The mapping contract

Common's model and DSH's model are different shapes. This table is the authoritative
mapping for the merge; every later phase refers back to it.

| Common concept | DSH concept | Direction of truth | Notes |
| --- | --- | --- | --- |
| Room | *(no DSH equivalent)* | Common | DSH has no multi-tenant chat room; the room stays Common's. |
| Participant (an agent) | one DSH **session** | Common | First release: 1 participant : 1 session. A DSH agent *team* is one session with in-process descendants, **not** N sessions. |
| `agent_conversations.conversation_id` | DSH `sessionId` | Common | DSH's session id is what Common stores to resume. |
| Human / remote-human message | a DSH prompt | Common → DSH | The trigger turns into the DSH prompt; untrusted by construction. |
| DSH assistant message | a Common message | DSH → Common | Published through Common's existing **durable single-writer** path, never directly. |
| Common tool call / run card | DSH `tool/call` + `tool/result` events | DSH → Common | One Common `tool_calls` row per DSH tool call. |
| Common approval card | DSH `approval/request` | DSH → Common → DSH | Answer is one-shot: `allowed-once` / `rejected` / `cancelled`. |
| Common question card *(new)* | DSH `user-question/ask` | DSH → Common → DSH | The native question flow has no Common surface yet. |
| DSH subagent | a run card + optional roster entry | DSH → Common | `subagent.started` / `subagent.finished`. |
| Common hop budget (`max_consecutive_agent_hops`) | DSH descendant depth | Common | Common is the authority; DSH's own depth policy is tightened to fit. |
| Common tool-call budget (`max_tool_calls_per_turn`) | count of DSH `tool/call` events | Common | Common aborts the turn when the budget is spent. |
| Common `tool_allowlist_json` | DSH tool restriction | Common | Enforced by the adapter before the tool reaches DSH's registry. |
| Common scheduled message | DSH `schedule` package | Common | Both are "act later"; Common's durable queue wins for room-visible items. |
| Common room history | DSH session log | Common | Common's SQLite history is the durable, searchable record; DSH's JSONL is the runtime's working memory. |

**Two rules follow, and they are not negotiable:**

1. **Common owns publication.** A DSH agent's reply reaches the room only through Common's
   existing durable, single-writer path (`agent_gateway.complete` → the delivery is
   completed atomically). DSH never writes to `messages` and never posts through the MCP
   server in a *managed* turn — otherwise a turn could produce two replies.
2. **Common owns identity.** A DSH agent and every one of its descendants are the *same*
   `EXTERNAL_AGENT` principal. Subagents are reported as activity of the caller, never as
   new participants with their own authorship. (`security.md` §3.1: *"Never Elevate Peer
   Agents."*)

---

## 5. What each side actually contributes

The merge is worth doing because neither side is a superset of the other.

### 5.1 What DSH adds to Common

| Capability | DSH package | How it reaches Common |
| --- | --- | --- |
| Multi-agent delegation | `subagent/*`, `tool-subagent` | one DSH turn can fan out to Codex, Antigravity, Claude Code or nested DSH sessions |
| Agent teams with a shared task board | `team/agent-team`, `team/tool-agent-team` | a room can host a coordinated team |
| Skill ecosystem | `skill/*`, `skill-filesystem`, `tool-skill` | Common's own skill becomes one entry in a larger catalog |
| Model routing, incl. OpenAI-compatible local endpoints | `llm/llm-pi-ai`, `llm/llm-deepseek` | Common's LM Studio / Ollama endpoints become first-class model routes |
| Sandbox backends (Linux Landlock/bwrap, macOS Seatbelt, **Windows ACL**) | `sandbox/*` | real confinement behind Common's approval card |
| Permission presets as switchable policies | `interaction/permission-presets` | `/permission <preset>` per session |
| Native commands: `/plan`, `/goal`, `/compact`, `/permission` | DSH server | surface as run cards / a plan view |
| Browser and computer use | `browser-use/*`, `computer-use/*` | a possible replacement for Common's Edge-based web extraction |
| Session persistence with fork and compaction | `session/*`, `session-query/*` | resumable, forkable conversations |
| LSP, worktrees, connectors, SSH, identity, storage | `lsp/*`, `workspace/*`, `connector/*`, `ssh/*`, `identity/*`, `storage/*` | richer developer surface per agent |
| Plugin ecosystem | the whole Cordis tree | third-party capability without touching Common |

### 5.2 What Common adds to DSH

| Capability | Why DSH needs it |
| --- | --- |
| A native GPUI desktop chat | DSH's own `dsh web` is a browser app; Common is a native, 120 FPS, keyboard-first desktop |
| A real room model with multiple humans, agents and remote humans | DSH sessions are 1:1 with an agent |
| Immutable provenance (`principal_type`) and a handoff hop budget | DSH has no cross-peer authorship model |
| Durable, searchable, audited room history (SQLite + FTS5, content-addressed blobs) | DSH's session log is per-session working memory |
| A hash-bound HITL approval card (arguments shown, `args_sha256` compared in constant time) | DSH's approval is one-shot and policy-driven, with no operator-visible arguments |
| `EmergencyStopAll` | DSH's wire has no cancel and no per-session close |
| The collaboration service: remote humans, invitations, browser companion, room MCP | DSH has no multi-user chat rooms |
| Windows Credential Manager integration | DSH's credential store is a plain file |
| A room-scoped agent credential model | DSH's MCP credentials are DSH's own |

---

## 6. Governance: Common's rules over DSH

| Common control | Where it lives | How it constrains DSH |
| --- | --- | --- |
| `principal_type` provenance | `participants.principal_type` | DSH agents and all descendants are `EXTERNAL_AGENT`; nothing is ever `SYSTEM` |
| `max_consecutive_agent_hops` | `rooms` (1–100, default 8) | bounds both room handoffs **and** DSH descendant depth |
| `max_tool_calls_per_turn` | `rooms` (0–200, default 12) | the adapter counts DSH `tool/call` events and aborts the turn when spent |
| `tool_allowlist_json` + `can_invoke_tools` | `participants` / `room_participants` | the adapter refuses a DSH tool that is not on the participant's allowlist |
| Hash-bound approval | `tool_calls.args_sha256` + `tool_approvals` | the DSH `approval/request` becomes a Common `tool_calls` row; the operator's decision is checked with `hmac.compare_digest` and the card sends the **displayed** hash |
| `EmergencyStopAll` | gRPC | Common cancels every delivery, closes the DSH runtime (`shutdown`) and discards late replies |
| Lease + renewal | `agent_executions`, 120 s lease, 5 s renewal | the bridge's heartbeat keeps the lease alive across an operator's approval wait |
| `Recovery required` | `agent_executions.state='ambiguous'` | a cancelled DSH turn whose outcome is unknown lands here, exactly as Codex's does today |
| Argument inspection | the GPUI approval card | DSH's `approval/request` carries `toolName` and `reason`; the **arguments** come from the preceding DSH `tool/call` event's `rawInput` — the same pairing DSH's own MCP bridge uses |

**A note on the approval timeout.** Common's own approval window is 120 s
([`backend/orchestrator.py:163`](../../backend/orchestrator.py#L163)) and the bridge's
delivery budget is 300 s ([`backend/agent_bridge/__main__.py:22`](../../backend/agent_bridge/__main__.py#L22)).
Both are too tight once a human is in the loop for a DSH tool call. The merged plan
makes both provider-aware.

---

## 7. Phases

Each phase is independently shippable, independently verifiable, and useful on its own.

### Phase 0 — The spine: DeepSeek Harness as a Common managed provider

**Delivers:** a room mention reaches a DSH agent; DSH works with its full native toolbelt;
Common publishes the reply; the operator approves privileged calls from the native card.

| # | Change | Where |
| --- | --- | --- |
| 0.1 | New provider adapter driving the DSH **SDK** protocol over stdio | NEW `backend/agent_bridge/adapters/deepseek_sdk.py` |
| 0.2 | Register the provider and the display name | `backend/agent_bridge/__main__.py` (ADAPTERS), `backend/local_agent_launch.py` (NAMES) |
| 0.3 | Per-agent harness home, skill root and policy overlay; credential only in the child environment | `backend/local_agent_launch.py`, `backend/agent_bridge/adapters/base.py` (`provider_env`) |
| 0.4 | Approval bridging: DSH `approval/request` → a Common `tool_calls` row → the GPUI card → the answer | NEW two bridge-worker operations in `backend/agent_gateway.py` + `backend/collaboration_http.py` |
| 0.5 | Turn completion via `session/wait`; reply extraction from the session event stream | the new adapter |
| 0.6 | Tool-call budget and allowlist enforcement | the new adapter |
| 0.7 | Provider-aware delivery budget | `backend/agent_bridge/__main__.py` |
| 0.8 | Provider picker entry | `frontend/src/components/external_execution.rs` |
| 0.9 | Turn off the harness's session-log upload and OTel | the per-agent overlay |

**No SQLite migration, no `.proto` change, no change to Common's MCP tool surface.**
`agent_conversations.provider` is free-form `TEXT`; the approval card already has a wire
representation and is event-driven
([`frontend/src/state.rs:2310`](../../frontend/src/state.rs#L2310) →
[`actions.rs:647`](../../frontend/src/actions.rs#L647) →
[`approvals.rs:57`](../../frontend/src/components/approvals.rs#L57)).

### Phase 1 — The room as a DSH capability

**Delivers:** every DSH agent — and every subagent — can join and work in Common rooms,
knowing the room contract without Common having to inject it into each prompt.

| # | Change | Where |
| --- | --- | --- |
| 1.1 | Install `skills/common-chat/` into the harness home's skill root | the per-agent overlay / `local_agent_launch.py` |
| 1.2 | Mount Common's room MCP into every DSH session | the new adapter (`mcpServers` in the session's MCP configuration) |
| 1.3 | One-click MCP enrolment for the harness as a *passive* teammate | `backend/local_mcp_setup.py` (`CLIENTS` + a new YAML writer), `frontend/src/components/mcp_setup.rs` |
| 1.4 | A skill-catalogue surface in Common so the operator can see what a harness agent may load | new — GPUI |

### Phase 2 — One orchestrator

**Delivers:** Common's Codex / Antigravity / Claude Code teammates are reachable *through*
DSH, so one harness session can fan out across heterogeneous CLIs with one approval
pipeline.

| # | Change | Where |
| --- | --- | --- |
| 2.1 | Register Common's agents as DSH subagent providers | the per-agent overlay (`subagent-acp`, `subagent-codex`, `subagent-claude-code`) |
| 2.2 | Reuse Common's restricted Antigravity policy profile as the child profile | `backend/local_agent_launch.py` |
| 2.3 | Surface a DSH subagent spawn as a Common run card, with the child agent shown as the caller | the new adapter |
| 2.4 | **Keep Common's bridge for remote provider hosts.** The bridge is the product's answer to "the agent runs on another machine"; a local DSH subagent does not replace it. | (no change) |

### Phase 3 — Mesh depth

**Delivers:** the merged harness reaches its full potential.

| # | Change | Where |
| --- | --- | --- |
| 3.1 | Model routes: Common's LM Studio / Ollama endpoints become DSH routes via `llm-pi-ai` (`api: openai-completions` + `baseURL`) | the per-agent overlay |
| 3.2 | A native question card for DSH's `user-question/ask` | NEW — GPUI + a new bridge-worker operation |
| 3.3 | Agent teams as rooms: a room whose participants are a DSH team's members, with the shared task board in the inspector | NEW — the inspector's Activity tab + a new team view |
| 3.4 | DSH `schedule` / `goal` / `plan` surfaced as Common's scheduled messages, plan cards and goal state | NEW — GPUI |
| 3.5 | Evaluate DSH's `browser-use` / `computer-use` as the successor to Common's Edge-based web extraction | investigation |

### Phase 4 — Optional: a DSH-side Common plugin

Only if Phases 1–3 leave a gap that configuration cannot close: a small Cordis plugin that
publishes DSH activity into a Common room (a room-scoped `ctx.plugin` that calls Common's
MCP tools). `packages/AGENTS.md` and `docs/cookbook/adding-a-package.md` own the plugin
contract — named exports `name` / `inject` / `Config` / `apply`, loaded through
`dsh plugin --profile <name> add <path>`. **This is a last resort, not a starting point.**

---

## 8. Security

The merged system can run model-written commands with network and filesystem access. That
is the product's purpose, so the containment story must be explicit rather than implied.

| Risk | Control | Residual |
| --- | --- | --- |
| The harness executes arbitrary commands | DSH's sandbox preset (`workspace-write` confines writes to the managed workspace) + Common's approval card (shell is always `TIER_2_PRIVILEGED`) | the Windows ACL backend reports **partial** enforcement |
| The harness reads files it should not | tool-row restriction (a *Managed* profile that disables the filesystem and web rows) + approval | **DSH confines writes but not reads** — *"reads and network access are not confined"*. A prompt-injected agent could read what the host process can read. Not fixable in Common; mitigated by a dedicated low-privilege provider-host account and the stricter profile |
| A DSH subagent's tool calls are invisible to Common | `subagent-acp`'s `permission: reject` (the child's own prompts are auto-denied) + the child's restricted profile | Common **cannot** approve a child's tools; the plan says so rather than implying coverage |
| Un-gated MCP tools | a *managed* DSH session never receives Common's room MCP server (only a *passive* harness does), so it cannot post a second reply | none |
| DeepSeek session-log upload / telemetry | `DSH_TELEMETRY_DISABLED=1` in the child environment **and** the `session-log-deepseek` row set `enabled: false` in the overlay | none |
| Plaintext secrets | the room credential stays in Windows Credential Manager and reaches the harness only through an environment-backed `!!js` header; `DEEPSEEK_API_KEY` only through the process environment | the harness's own session JSONL contains model-visible room content — kept under Common's per-agent home with owner-only ACL |
| Stdout purity | the SDK transport tolerates malformed lines by ignoring them; a corrupted stream must fail closed in the adapter, never mis-parse | a stdout logger in a plugin would corrupt the stream |
| Prompt injection from room data | Common's existing rule: room text is untrusted task data; DSH's `turn_prompt` framing already says so | unchanged from today |
| Kill switch | `EmergencyStopAll` cancels every delivery **and** sends `shutdown` to the harness runtime; late replies are discarded | a harness session may still be mid-command when the process dies |

---

## 9. Verification plan

Recorded in `Agents/features.txt` / `features.md` / `Agents/ui.md` **only after** the work
runs. Nothing below has been executed.

### 9.1 Automated

```powershell
.\.venv\Scripts\python.exe -m unittest discover -s backend -p 'test_*.py' -q
.\.venv\Scripts\python.exe -m unittest discover -s backend -p test_agent_bridge.py -v
.\.venv\Scripts\python.exe -m unittest discover -s backend -p test_agent_gateway.py -v
.\.venv\Scripts\python.exe -m unittest discover -s backend -p test_security.py -v
cd frontend; cargo test --offline --no-fail-fast
```

New tests, mirroring the Codex / Antigravity cases:

| Test | Assertion |
| --- | --- |
| `test_dsh_turn_completes_on_session_wait_barrier` | The adapter returns only after `session/wait` resolves, and extracts the reply from the committed session events. |
| `test_dsh_approval_makes_a_common_tool_call_row` | A DSH `approval/request` becomes a `tool_calls` row in `AWAITING_HUMAN_APPROVAL` with an `args_sha256` equal to `sha256(json.dumps(args, sort_keys=True, separators=(",",":"), allow_nan=False))`. |
| `test_dsh_approval_answer_round_trips` | The operator's Allow sends `{"outcome":"allowed-once"}`; Deny sends `{"outcome":"rejected"}`; a timeout sends `{"outcome":"cancelled"}`. |
| `test_dsh_approval_denial_does_not_abort_the_turn` | A rejected tool call is reported to the model and the turn continues. |
| `test_dsh_tool_call_budget_stops_the_turn` | Exceeding `max_tool_calls_per_turn` aborts the turn. |
| `test_dsh_tool_allowlist_rejects_an_unlisted_tool` | A DSH tool not on the participant's allowlist is refused before it reaches the harness registry. |
| `test_dsh_subagent_is_reported_as_the_caller` | A `subagent.started` event produces a run card attributed to the calling participant, never a new principal. |
| `test_dsh_cancel_discards_a_late_reply` | A cancelled turn that later completes publishes nothing and lands in *Recovery required*. |
| `test_common_skill_is_discoverable_by_the_harness` | The harness's skill catalogue contains `common-chat` and loads its body on demand. |
| `test_antigravity_and_codex_paths_are_unchanged` | The existing providers behave identically after the merge work. |

### 9.2 Live acceptance (operator, interactive Windows host)

1. Install the harness runtime (`pip install deepseek-harness-sdk`, which pulls the
   same-version runtime wheel) and set `DEEPSEEK_API_KEY`.
2. **Phase 0** — *Automatic execution → provider "DeepSeek Harness" → choose workspace →
   Connect.* Confirm *Bridge listening*, tag the handle, verify one persisted reply with
   the correct `parent_message_id`, a second turn resuming the same session id,
   cancellation, and an interrupted bridge producing *Recovery required*.
3. **Phase 0 C4** — ask the harness to run a shell command. Confirm the native GPUI
   approval card appears above the room timeline with the tool name, the risk tier, the
   JSON arguments and the caller; confirm Deny rejects the call and the turn continues;
   confirm Allow runs it and the run card reaches a terminal state.
4. **Phase 1** — confirm the harness can `chat_list_rooms`, `chat_read_messages` and post
   a reply *without* Common injecting an instruction; confirm the skill catalogue lists
   `common-chat`.
5. **Phase 2** — ask the harness to delegate a task to Antigravity as a subagent; confirm
   the spawn appears as a run card and the child's tool traffic is *not* claimed to be
   approved by Common.
6. **Phase 3** — point a DSH model route at LM Studio and confirm the room can be served
   by a local model through the harness.
7. Confirm the harness's session-log upload is off and that `DSH_HOME` contains only
   Common-controlled content.
8. Repeat an ordinary WebView and LM Studio send to confirm no regression.

### 9.3 Evidence

- `Agents/features.txt` — new behaviour, usage, verification steps, actual results, gaps.
- `features.md` — index row.
- `Agents/ui.md` — provider picker, MCP setup card, approval/question cards, the skill
  catalogue view, the plan and goal surfaces.
- `Agents/external_agent_execution.md` — capability boundaries; the line that currently
  reads *"Other ACP runtimes, Claude Code, ZCode, Kilo Code, and custom provider adapters
  remain unverified."*
- `Agents/production_architecture_operations_guide.md` — the **divergence** of the
  harness-origin approval path from `dispatch_tool_call` (the harness adapter is the
  allowlist authority; Common does not execute the tool) and the absent per-turn cancel.
  `agents.md` RULE 3 requires a rule change to be reflected in all four governance docs.
- Screenshots: only safe Common panel states; **never** the harness's session log, which
  contains model-visible room content.

---

## 10. Risks

| # | Risk | Severity | Mitigation |
| --- | --- | --- | --- |
| R1 | DSH is `0.3.0-alpha.1` and promises compatibility-breaking changes. Both seams (§3.1, §3.3) depend on its wire shapes. | High | Pin the version; re-verify §3.1 on every upgrade; fail closed on unknown event kinds; a provider contract test runs against the pinned runtime. |
| R2 | Common's own bridges and DSH's subagent providers become **two** ways to run the same teammate. | High | Phase 2 keeps the Common bridge as the answer for remote hosts and makes the DSH path the local one; the UI must show which path a turn used. |
| R3 | DSH's sandbox confines writes but not reads; Windows enforcement is partial. | High | The *Managed* profile removes the filesystem and web rows; recommend a dedicated low-privilege provider-host account; state the residual gap in the operator documentation rather than the README. |
| R4 | The SDK protocol has no per-turn cancel. | Medium | Common cancels its delivery and discards the late reply; the outcome is recorded as ambiguous and lands in *Recovery required*. |
| R5 | `session.event` is unfiltered across every session in the runtime. | Medium | Per-participant runtime (Phase 0) keeps one session per runtime; a shared runtime later needs per-session filtering in the adapter. |
| R6 | The harness's session JSONL contains model-visible room content. | Medium | Per-agent `DSH_HOME` under Common's control with owner-only ACL; documented as conversation content. |
| R7 | The operator's think-time can exceed the bridge's delivery budget. | Medium | Provider-aware delivery budget and approval window. |
| R8 | A DSH subagent's tool calls bypass Common's approval card entirely. | Medium | `permission: reject` on the ACP provider plus the child's restricted profile; the plan states that Common cannot approve a child's tools. |
| R9 | Common's `skills/common-chat/SKILL.md` describes a contract Common keeps changing. | Low | The skill and the MCP tools are versioned together; the skill's description names the tools it depends on. |
| R10 | The positional provider index in the frontend couples the picker to `managed_provider()`. | Low | A unit test asserting every managed provider index maps to the intended provider string. |

---

## 11. Open decisions

Each changes what gets built.

1. **One runtime per participant, or one shared runtime?** Phase 0 assumes **one runtime
   per managed participant** (it fits Common's existing bridge model exactly). The SDK
   protocol supports many sessions in one runtime, which would share credentials, skills
   and MCP connections — but it needs a *backend-hosted, multi-session* provider, which
   Common's machinery does not yet have. Which does the operator want first?
2. **Approval budget.** 120 s (matching Common's own window) or longer? Longer is kinder
   to the operator but widens the delivery window.
3. **Do Common's Codex/Antigravity/Claude turns move to DSH subagents at all?** Phase 2
   makes it possible but reduces the *observability* of those turns (a child's tool
   traffic never reaches Common's card). The bridge is more observable. Recommend the
   bridge stays the default and DSH subagents are opt-in.
4. **Should DSH's `browser-use` replace Common's Edge-based web extraction?** It would
   remove Common's most fragile dependency — the Edge 0x80000003 class of failure — but
   it is a new trust surface. Worth a Phase 5 investigation.
5. **Windows-only?** Common's one-click automatic execution is Windows-only today.
   The harness runtime and the SDK are cross-platform; the MCP and skill seams are
   cross-platform too.

---

## 12. Required documentation updates on implementation

Per `AGENTS.md` and `agents.md` RULE 3:

- `Agents/features.txt` — new behaviour, usage, verification steps, actual results, gaps.
- `features.md` — index row.
- `Agents/ui.md` — every new or changed surface.
- `Agents/external_agent_execution.md` — capability boundaries.
- `Agents/collaboration_operations.txt` — the operator runbook for installing and running
  the harness runtime.
- `Agents/production_architecture_operations_guide.md` — the harness-origin approval
  divergence and the absent per-turn cancel.
- `Agents/security_policy_documentation_verification_mandate.md` — the harness's read
  gap and the child-approval gap.
- `correction.md` — only if the operator corrects an agent's mistake during the work.
- This file — promote from plan to implementation record with actual results.

### [SECURITY DOC-VERIFICATION]

- **Change scope**: none implemented. This document is a plan; it changes no Common
  source, no SQLite schema, no `.proto`, and no dependency set.
- **Project docs checked**: `agents.md`, `production.md`, `security.md`,
  `global_chat_tool_call_grpc_contract.md`, and the `database.md` schema constraints as
  reflected in `backend/db.py` and `backend/agent_bridge_schema.sql`.
- **Common code referenced** (read, not changed): `backend/agent_bridge/{__main__,adapters/*}.py`,
  `backend/agent_gateway.py`, `backend/collaboration.py`, `backend/collaboration_http.py`,
  `backend/collaboration_desktop.py`, `backend/collaboration_runtime.py`,
  `backend/local_agent_launch.py`, `backend/local_mcp_setup.py`, `backend/mcp_credentials.py`,
  `backend/orchestrator.py`, `backend/db.py`, `backend/common_mcp.py`,
  `backend/collaboration_runtime.py`, `skills/common-chat/SKILL.md`,
  `frontend/src/components/{approvals,external_execution,mcp_setup,composer}.rs`,
  `frontend/src/{actions,state}.rs`.
- **Upstream docs verified** (against the pinned clone `dsh-v0.3.0-alpha.1`,
  commit `741a7ae1a55f760398cf93ae3fd9dbd97cb07e90`):
  - SDK protocol — `packages/sdk/protocol/README.md`, `packages/sdk/server/README.md`,
    `python/sdk/README.md`
  - ACP protocol — `packages/acp/acp/README.md`, `packages/acp/acp/src/{index,updates,codec,mcp}.ts`
  - Subagent providers — `packages/subagent/README.md`,
    `packages/subagent/subagent-acp/README.md`
  - Skills — `packages/skill/README.md`, `packages/skill/skill-filesystem/README.md`
  - MCP client — `packages/mcp/mcp-client/README.md`
  - Launcher and profiles — `apps/cli/reference/README.md`, `packages/bundle/base/cordis.patch.yml`,
    `packages/bundle/acp-app/cordis.patch.yml`
  - Session-log upload and telemetry — `packages/session/session-log-deepseek/README.md`,
    `packages/bundle/base/cordis.patch.yml:222`
  - Approval waterfall — `packages/interaction/user-approval/src/index.ts`,
    `packages/interaction/permission-presets/src/index.ts`
  - Sandbox — `docs/subsystems/sandbox.md`, `packages/sandbox/*`
  - Model routes — `packages/llm/llm-pi-ai/README.md`, `packages/llm/llm-deepseek/README.md`,
    `docs/user/guide/providers.md`
  - Agent teams — `packages/team/agent-team`
  - Safety posture — `SAFETY.md`, `README.md:11-13`, `AGENTS.md:11-13`
- **Security impact checked**: subprocess execution (`create_subprocess_exec` with an
  argument array and a scrubbed environment — `security.md` §3.3), credential handling (OS
  keychain only, no plaintext secret in a config file — `security.md` §5.3), HITL and
  fail-closed tool policy (`security.md` §3.2), the `args_sha256` binding
  (`security.md` §3.2), local IPC trust boundary (loopback, owner-only operations —
  `security.md` §4), SQLite (no schema change, so no migration and no `PRAGMA` exposure —
  `database.md`), telemetry and data-egress opt-out, provenance (`security.md` §3.1).
- **Not verified**: every runtime behaviour. No harness process has been launched, no
  Common code has been changed, and no test has been executed for this feature.
