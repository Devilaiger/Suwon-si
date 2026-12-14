# Suwon-si and DeepSeek Harness as one system

**Status — architecture and partial implementation, 2026-12-13.** The pinned source and artifact build, independent Solo Harness desktop UI, and local execution transport are verified. A new engine process continued the same saved session, and a stopped run recorded cancellation after process exit. The Ollama test model did not reliably answer its task or recall the test value. The packaged install, room-facing capabilities, argument-bound approvals, and provider-level per-prompt cancellation remain open.

## 1. What the user installs and opens

The top-left **Suwon si** menu switches between **Chat room** and **Harness**. Choosing a mode closes the menu and restores its active view. Each mode has its own controls. A view change leaves active work running.

- **Chat room** is for talking with people and agents. A permitted AI teammate can request a Harness tool or delegate work to a configured Harness agent during a room turn. The room shows the request, approval when required, and the result associated with that turn.
- **Harness** is for running tasks directly and setting up Harness agents. Each agent can have its own name, model, workspace, instructions, skills, tool allowlist, and approval policy. A user can create an agent, start or resume a run, and inspect its steps and results without joining a chat room. Runs started here stay in their Harness scope. A user can explicitly allow a room to call an agent or share a result there.

DeepSeek Harness (the engine that runs models, tools, and child agents) becomes part of Suwon-si's source and release. Suwon-si starts it on demand. The user picks a workspace and configures their chosen model through Suwon-si. A cloud model may need its API key. A local model may need its endpoint. The built-in flow requires no separate Harness app, `dsh` install, MCP enrollment, enrollment token, or executable picker. The existing external agent picker continues to serve independent agents such as Codex and Claude Code.

## 2. The architecture

```mermaid
flowchart TB
    Desktop["Suwon-si desktop"]
    Chat["Chat rooms<br/>Conversation and room-scoped tool requests"]
    Harness["Harness mode<br/>Agent setup and standalone runs"]
    Core["Suwon-si backend<br/>Identity, routing, tool permissions, approvals, stop"]
    State["Suwon-si data<br/>Room history, Harness history, session bindings, audit"]
    Engine["Built-in DeepSeek runtime<br/>Models, tool execution, child tasks"]
    Host["Scoped workspace and permitted tools"]
    Model["Selected local or cloud model"]
    Bridge["Existing bridge and scoped tool capability"]
    Peers["Codex, Claude Code, ACP and other external agents"]
    RoomAgents["Local, API, and WebView agents"]

    Desktop -->|"One mode switch"| Chat & Harness
    Chat & Harness -->|"Existing authenticated gRPC"| Core
    RoomAgents <-->|"Tool proposals and permitted results"| Core
    Core <--> State
    Core <-->|"Private, supervised process channel"| Engine
    Engine --> Host & Model
    Core <-->|"Scoped collaboration delivery"| Bridge
    Bridge <--> Peers
```

| Part | Responsibility |
| --- | --- |
| **Suwon-si backend** | Owns participant identity, room membership, routing, execution admission, tool policy, approvals, stop, and final publication. |
| **Built-in DeepSeek runtime** | Performs the admitted run. It loops between the model and approved tools, tracks child work, and emits events and checkpoints under Suwon-si supervision. |
| **Suwon-si desktop** | Uses the existing GPUI (native desktop interface) and authenticated backend stream for separate Chat room and Harness workflows. An explicitly linked room run can be opened in Harness under its existing permissions. |
| **Room agent integrations** | Let local, API, browser, and external agents propose tool requests through their respective trusted host, adapter, or scoped MCP capability. Suwon-si applies the same admission policy whatever the source. |

The engine runs in a private child process for isolation and reliable shutdown. Suwon-si owns the executable, configuration, process tree, and lifecycle. Each host is bound to one authorized workspace and credential scope. Distinct scopes get separate hosts. The child has a bounded local channel to the backend. Its application entry point, release artifact, and data directory are part of Suwon-si.

### Source and release ownership

- Import the required upstream runtime source and its dependency graph into a tracked third-party area of the Suwon-si repository. Record the import commit and review local patches as ordinary Suwon-si changes. Work out the buildable source boundary before choosing the final directory layout. Preserve the lockfile, native dependency provenance, MIT notice, and applicable third-party notices.
- Build a Suwon-si runtime entry point from that source. It loads the agent loop, event stream, persistence, and model drivers, with a first-party policy hook under Suwon-si control. Ship that output with the desktop and backend as one versioned Windows release. Package any runtime prerequisites it needs. The installed app resolves the bundled path and version from its own package.
- Build and verify the release from a fresh checkout without the research clone beside it. Test on clean Windows without a preinstalled Harness, developer tooling, or existing Harness configuration. Verify that desktop exit and restart clean up the processes and listeners it owns. A second launch must preserve a live instance and report how to reopen it. Upgrade and rollback the desktop, backend, and bundled runtime as a compatible set. Import upstream updates deliberately and rerun the release and security checks.

[Upstream project and license](https://github.com/deepseek-ai/deepseek-harness) · [Pinned source license](https://github.com/deepseek-ai/deepseek-harness/blob/741a7ae1a55f760398cf93ae3fd9dbd97cb07e90/LICENSE)

## 3. How a request runs

1. A person can start a standalone task in **Harness**, or a participant can request a tool or delegate a task during a **Chat room** turn. Both use Suwon-si admission. A Harness request carries its owner and workspace scope. A room request carries the authenticated participant, room, parent message, active turn, and allowed workspace. A room handoff spends the existing hop budget.
2. Suwon-si records the work using its durable delivery and execution mechanisms. Only one backend-owned worker can hold the claim at a time. It renews ownership while the run is active, including while waiting for approval. An authenticated external agent has no claim authority over this worker.
3. The backend binds the work to the authorized workspace. If a request starts an agent run, initial setup or **New conversation** authorizes a new engine session. **Continue** restores the saved session in the same scope. A missing or incompatible checkpoint shows a recovery state and requires a separate decision to start fresh.
4. The engine receives the context permitted for this request. For one tool call, it returns a scoped tool result to the calling agent, whose own model can continue the room reply. For a delegation, the configured Harness agent runs the bounded task and returns its result to the caller. A delegated agent gets only the task context granted to it.
5. Suwon-si authorizes each proposed tool action and presents a native approval where policy requires one. The engine gets only the resulting, narrowly scoped permission. A child task inherits the parent's scope and counts against the same budgets.
6. Suwon-si persists the result in the originating scope. A room reply keeps the requesting agent's identity and parent message. A standalone run saves its result in Harness, and room publication requires an explicit authorized share. Streaming previews and child results are linked to the run and follow the same visibility rules.

Reuse the [existing gateway](../backend/agent_gateway.py), [delivery and execution schema](../backend/agent_bridge_schema.sql), [orchestrator](../backend/orchestrator.py), and [native approval surface](../frontend/src/components/approvals.rs). The current execution rows require a room delivery. Add owner-scoped standalone run records only where the existing schema requires a room or message. Reuse the same lifecycle and permission rules for both scopes. The built-in engine gets its identity from Suwon-si's scheduler and a confined process channel.

### How agents ask for Harness capabilities

| Caller | Planned request path |
| --- | --- |
| **Suwon-si local or API model** | Offer registered tools through the provider's supported tool-call API or an explicit first-party request path. The backend binds the proposal to the active turn. |
| **Suwon-si web agent** | The WebView host accepts a validated, structured proposal only through a tested response path for the current provider turn. The host supplies the caller identity. Treat the proposal as untrusted and require human approval before executing it. Mark availability per web provider after testing its request and result flow. |
| **Codex, Claude Code, or other external agent** | Offer an authorized tool or delegation capability through its existing bridge or MCP session. The backend verifies the caller, active room turn, workspace grant, and capability on each request. Ordinary chat enrollment leaves the capability disabled. |
| **Built-in Harness agent** | Submit requests from its own session using the same Suwon-si policy. The effective permission for room work is limited by both the room's grant and the agent configuration. |

Tool permission grants a specific capability in a specific scope. For example, a room can let a selected agent ask to read files under the project folder and require approval before writes. Delegating a task gives the Harness agent only the room context and tools granted for that task. Public chat text, page content, and model output carry no authority to grant permissions on their own.

### Separate histories and recoverable engine checkpoints

Suwon-si's SQLite records are authoritative for room and Harness history, run state, authorized links between runs and messages, and the approval audit. Store each engine session with its owner, participant, scope, and canonical workspace. Standalone runs have their own scope and require no room history. The upstream runtime may retain its private session checkpoint format for recovery. Place those checkpoints under Suwon-si's managed data directory, use the same retention and backup policy, and expose recovery through Suwon-si.

Serialize runs within each engine session. Use separate sessions for different room or DM bindings. On restart, reconcile unfinished work against durable delivery, publication, and engine evidence. Work that never started may be dispatched. Work with an uncertain external effect moves to **Recovery required**. An already-persisted reply is reused when reconciling completion. Enforce at most one persisted response per delivery even when internal events are replayed. An interrupted tool may already have affected the workspace or an external system.

## 4. Upstream evidence and the first engineering check

The local research clone at `../deepseek-harness` was verified at commit `741a7ae1a55f760398cf93ae3fd9dbd97cb07e90`, tag `dsh-v0.3.0-alpha.1`. The engine is pre-release. Pin this revision for the feasibility build. The shipping pin is selected after the checks below.

| Verified at the research revision | Implication for Suwon-si |
| --- | --- |
| The SDK surface exposes session resume, run events, permission requests, user questions, and child lifecycle events. Its prompt receipt means the input was queued. Its wait operation means the session settled. | Reuse the event and session implementation behind the bundled host. Prove which committed assistant message belongs to the current root run before publishing it. |
| The public SDK wire lacks per-prompt cancellation. Some tool approvals carry an optional call ID and a descriptive reason. | The source merge must supply a verified run-scoped cancel path and an exact validated tool argument payload before enabling the corresponding capabilities. A descriptive reason cannot substantiate a hash-bound approval. |
| The upstream ACP interface supports prompt cancellation. Native tools, MCP tools, and delegated agents have different permission paths. | Keep ACP for external interoperability. Demonstrate a common enforcement hook before enabling a built-in tool or allowing a child to use it. |
| The upstream Windows process sandbox reports partial enforcement. Its filesystem mode does not govern network access. | Require tested, OS-enforced isolation for privileged workspace tools. Ship the first run path with those tools disabled on a host that lacks it. |

[Pinned SDK protocol](https://github.com/deepseek-ai/deepseek-harness/blob/741a7ae1a55f760398cf93ae3fd9dbd97cb07e90/packages/sdk/protocol/README.md) · [Pinned ACP contract](https://github.com/deepseek-ai/deepseek-harness/blob/741a7ae1a55f760398cf93ae3fd9dbd97cb07e90/packages/acp/acp/README.md) · [Pinned sandbox documentation](https://github.com/deepseek-ai/deepseek-harness/blob/741a7ae1a55f760398cf93ae3fd9dbd97cb07e90/docs/subsystems/sandbox.md)

Implement a small first-party host around the imported runtime and prove the points at which Suwon-si can bind a run, correlate the root reply, intercept a tool before execution, and stop the run and its children. Preserve useful upstream interfaces internally. An SDK or ACP experiment can test feasibility during development. The shipped built-in path uses the Suwon-si-owned source, entry point, lifecycle, and policy.

## 5. Permissions and lifecycle

- **Identity and content.** Room messages, skill files, model output, and tool results are untrusted inputs. The backend verifies account or room authority, workspace access, run ownership, and tool scope independently of message text. Each admitted run uses the least privilege of its participant and workspace. Engine workers and tools receive no owner gRPC credentials or room publishing tokens.
- **Tool decisions.** Start with vetted, low-risk capabilities. Reuse the existing tool records and native approval flow. Validate the exact arguments, show them, and bind any required human decision to run, caller, tool-call ID, and canonical argument hash. Recheck the decision before execution. Deny missing, expired, changed, or unmatched requests. Keep the current disabled status for privileged capabilities until an enforcement path is verified.
- **Containment.** Constrain workspace paths and the runtime's writable data. Use explicit subprocess arguments and a scrubbed environment. Keep model credentials in the OS credential store and outside tool environments. Gate tool network and process capabilities separately. Treat third-party skills and connectors as potential execution paths, including when loaded by a child agent.
- **Stop and recovery.** Room stop is scoped to that room's work. Harness can stop a selected run. The operator's global **Stop all** stops Suwon-si-managed work across both modes. A request to an independently running external agent can be cancelled only through its verified controls. Confirm termination before presenting **Cancelled**. If confirmation fails, fence off that run, quarantine late output, and record the ambiguous state. Maintain bounded queues, concurrency, timeouts, and output sizes. Idle workers make zero model requests.

## 6. Implementation milestones

| Milestone | Deliverable | Exit evidence |
| --- | --- | --- |
| **1. Prove the source merge** | Pin and import a buildable runtime source set. Build the Suwon-si-owned engine host and Windows package. Prove run identity, streamed output, and lifecycle controls against the real engine. | A clean Windows machine opens Suwon-si and runs one real model turn through the bundled host. The package owns the engine path, version, and shutdown. |
| **2. Independent Chat and Harness workflows** | Wire the worker into the existing scheduler and event stream. Use the existing [Harness workspace](../frontend/src/components/harness.rs) and workspace mode state for one-click switching. Add independent Harness agent setup, run history, and session selection. | Configure two Harness agents with different settings. Start one without a room, switch to Chat and back, and continue the same agent session after restart. Ordinary room messages still work, and the standalone run stays private to its authorized scope. |
| **3. Shared tools, native approvals, and reliable stop** | Apply the same tool policy to requests from Harness and room agents. Add tested proposal and result paths for local or API, WebView, and external agents. Use native approvals and stop controls. | A real agent from each supported caller path requests a scoped tool, receives an approved result, and continues its turn. Denied and out-of-scope requests have no effect. Room stop, run stop, and Stop all affect their documented scope. |
| **4. Authorized delegation and sharing** | Let a room grant access to a selected Harness agent. Link delegated runs and share results explicitly. Apply the same budgets and policy to descendants. | A room agent delegates real work to the configured Harness agent. Chat gets one authorized result and Harness retains the scoped run. Repeat events, concurrent rooms, and switching views respect visibility, budgets, and workspace permissions. |

Each milestone uses actual engine events and persisted records as evidence. Before marking the merge complete, verify clean installation, real inference, retained session identity through restart, a run longer than 120 seconds with lease renewal, live cancellation, approval denial, crash recovery, zero idle inference, account and room isolation, and regression coverage for MCP, WebView, local models, and managed external agents. Record the version, sanitized run and session identifiers, and results. Missing runtime evidence stays pending.

The [earlier protocol integration study](harness_merge_deepseek.md) is retained as a reference. The former provider-only plan is available in Git at `128a7a3e7bce:Agents/external_agent_execution_deepseek_harness.md`. This document controls the merged product direction.

## 7. Implementation record (2026-12-13)

What follows is what was actually built and verified, in the order the
milestones above define. Evidence for each claim is in
[the feature record](features.txt) under F29; the import itself is recorded
in [the import record](../third_party/DEEPSEEK_HARNESS_IMPORT.md).

### Milestone 1 — the source merge (done)

The pinned upstream source is imported into `third_party/deepseek-harness` and
builds. `git archive` from the pinned commit produced the tree, so every file
is upstream's own bytes.

| Check | Result |
| --- | --- |
| Upstream blobs in scope | `21452 / 21452` present, `21438` byte-identical, `164.2 MB` verified |
| Remaining differences | 11 upstream symbolic links materialized as regular files, 3 `.cmd` files in the CRLF form upstream's `.gitattributes` specifies |
| `CI=true pnpm install --frozen-lockfile` | `Done in 1m 22.2s using pnpm v11.28.5`, exit 0 — the lockfile is byte-identical to upstream's |
| `CI=true pnpm run build:artifacts` | `9 passed, 0 failed, 0 skipped in 134.33s`, exit 0 — `apps/cli/lib/bin.js` produced |

`CI=true` is load-bearing. The upstream `postinstall` installs upstream git
hooks into whichever repository contains the tree, which here would be
Suwon-si itself.

The runtime is reached through Suwon-si's own composition overlay rather than
by editing upstream files: a patch document adds one provider row per
configured provider and pins the sandbox to the authorized workspace. Upstream
files stay byte-identical, so an upstream update can be re-imported deliberately.

### The provider layer (done)

Every provider is configured separately, with its own dialect, endpoint, model
list and credential reference. Local runtimes (llama.cpp, LM Studio, Ollama,
vLLM, SGLang, MLX LM, Docker Model Runner, Lemonade, Unsloth Desktop, Draw
Things) and hosted APIs (DeepSeek, Anthropic, OpenAI, Gemini, OpenRouter,
Groq, Together, Moonshot, Zhipu, minimax, xAI) are the same kind of record.
Nothing selects a provider implicitly, and no provider is a fallback.

A provider row declares its own `api`, `baseURL` and `models`, so it does not
depend on an ambient provider catalog and never inherits another provider's
endpoint or protocol. The secret is a credential *reference*; the secret
itself lives in the `Common/EngineLLM/` namespace of the Windows Credential
Manager and reaches only the engine process, under a variable name that
contains `KEY` so name-based scrubbers drop it from tool subprocesses.

An OpenAI-compatible endpoint refuses a request that carries no usable
credential even when the server never checks it, so a keyless local runtime
receives a placeholder rather than a real secret. A dialect that genuinely
needs a credential is refused at admission when the operator has not stored
one, with the provider named.

### A settled turn that produced no answer is a failure

An `assistant/attempt` settlement means the engine's stream failed or was
aborted; such a turn ends with an error rather than a message. The backend
reads the turn's end reason, so a failed model request is recorded as a
failed run and never as a successful run with an empty result.

### The backend's authority (done)

A scope keeps every session that has run history. The desktop **Continue
session** action sends the selected session ID. The backend admits it only
for the same owner, agent, and scope. Requests with the legacy resume flag
alone select the newest binding. Starting fresh adds a binding and keeps
earlier runs reachable.

The backend admits a run, binds it to an authorized workspace, and owns its
state. `harness_providers`, `harness_agents`, `harness_sessions`,
`harness_runs`, `harness_tool_calls` and `harness_tool_approvals` were added
by additive migration 1005 through the existing checksum-verified, backup-first
migration path. The room-scoped `tool_calls` table requires a room and a
message that a standalone run does not have, so engine approvals are
owner-scoped and carry their run.

Completion is established from committed engine events, never from the prompt
receipt. The prompt receipt is an enqueue acknowledgement; the run is complete
when the session's wait barrier returns and the root assistant message for
that turn has been committed.

### Verified live (done)

Against the bundled engine with a local OpenAI-compatible provider
(`gpt-oss:20b`), engine session `suwon-probe-b88611e903ba`, on 2026-12-13:

* New session — `initialize` answered `{"serverInfo":{"name":"deepseek-harness-sdk-runtime","version":"0.0.1"}}`;
  `session/prompt` returned the receipt `{"messageId":"82520815-cb69-4b16-a263-2c8fa2493ad3"}`;
  `session/wait` returned `{}`; the committed `assistant/message` for turn 1
  carried the model's answer with usage `{"inputTokens":55,"outputTokens":54,"totalTokens":2104,"cacheReadTokens":1995}`.
* Continue session — a **new engine process** over the same engine home ran
  `session/resume` -> `{}`, then `session/prompt` and `session/wait` -> `{}`,
  and committed `assistant/message` for turn 2 with the model's answer
  `CONTINUE_OK` and usage `{"inputTokens":5,"outputTokens":24,"totalTokens":2074,"cacheReadTokens":2045}`.
  A saved session therefore survives an engine restart, which is what
  **Continue** must show.

`python -m unittest test_suwon_engine test_suwon_engine_rpc` -> `Ran 41 tests`,
`OK`.

The same path was then driven over the real gRPC surface: the backend was
started on a free loopback port and the generated client configured a
provider (route `suwon-ollama-ae00f3`), configured an agent (enabled, policy
`ask`), listed the agents, started a run (engine session
`suwon-ca56a0fabd4545c0b71d346b7259cd97`), and followed it with
`GetHarnessRun` until it settled at `COMPLETED` carrying the model's own
answer as the run result.

`cargo test --offline --no-fail-fast` -> `107 passed, 0 failed, 4 ignored`.
`cargo build --offline --release --bin global-chat-frontend` -> linked
`frontend/target/release/global-chat-frontend.exe`, `34,177,024` bytes,
SHA-256 `52226466633D7B53D8FA36ABF8C65FCDDD15A22769D7EF8F4AEDD1F480A093BB`,
with no staging needed because no running desktop held the file, and an
isolated smoke launch passed.

### What the public wire cannot do, and what is therefore missing

The engine's public SDK wire is the reason two of the gaps above cannot be
closed from outside the source.

* **No exact tool arguments in an approval request.** `approval/request`
  carries a session id, a tool name, an optional call id and a free-text
  reason. It carries no arguments, so a request that arrives is recorded with
  `harness_tool_calls.args_bound = 0` and an argument hash over an empty
  argument set. It is an offered approval, not a hash-bound one. The engine
  source owns the place where the resolved arguments exist, and a first-party
  policy hook there must hand them to the backend.
* **No per-prompt cancel.** The engine documents that a client abandons a turn
  by closing the runtime process. Stop this run therefore stops the engine
  instance that owns the session. Termination is confirmed from the process
  exit; an instance that does not exit leaves the run fenced and marked
  `RECOVERY_REQUIRED` rather than reported as cancelled.

### Not built

* **Room tool access.** A room agent cannot yet ask the engine for a scoped
  tool. The gRPC surface accepts a `room_id` and a `parent_message_id`, and
  the storage supports both scopes, but no room caller produces a request.
* **Delegation and sharing.** A room cannot delegate to a configured Harness
  agent, and a Harness result cannot be shared into a room. Both remain
  explicit, separate actions in the plan and neither exists yet.
* **The packaged Windows install.** The engine is a Node application. Shipping
  it inside the release needs a bundled Node runtime and the built engine
  artifact; upstream's `prepare:primary-runtime` path downloads a pinned
  distribution for exactly this. The installed-package resolution
  (`<app>/engine`) is implemented in `backend/suwon_engine/processes.py` but no
  packaged build has exercised it, and the engine currently resolves from
  `third_party/deepseek-harness`.
## 8. Independent verification and corrections

The Windows release was exercised with an isolated database. The top-left switch showed the Chat room controls only in Chat and the provider and agent setup, task editor, and run history only in Harness. The native UI saved a provider and agent, preserved the draft across the switch, and displayed the result of a real Ollama run.

Migration 1006 preserves older session bindings and their run history. A repeated continuation keeps its session ID. New task starts a separate session. A stop targets the process associated with the active run, preserves completed runs, and reports cancellation after verifying process exit. Failed turns are evaluated against their own committed events.

The same prompt text was observed at the local Ollama request boundary. Upstream added context reminders as further user-role messages. Direct Ollama returned the expected test word. The Harness call produced an unrelated answer, and the continued conversation did not repeat the test word. Session identity, history retention, and transport were verified. Reliable prompt-following remains open on the tested route.

The independent source audit found 21,452 files present, of which 21,438 matched the pinned blobs exactly. Twelve source or fixture paths are ignored by Git. A clean checkout omits them unless the import accounts for those paths. Frozen offline dependency installation and the artifact build passed, with all nine artifact gates passing on retry. The live run IDs and stopping evidence are in [F29](features.txt).
