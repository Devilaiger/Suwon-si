# Why Codex and Antigravity did not answer tags

## Confirmed finding

On 2026-12-12, a read-only check of the user's database found the message at
room sequence **155**. It had three delivery rows. Codex had one and Antigravity
had two. All three recipients had provider kind `MCP`. All three deliveries were
`pending`, with no lease, response, bridge registration, or execution record.
The work stopped before any provider request.

## Five whys

1. **Why was there no reply?** Neither provider received a turn for the tagged
   message. The three queued deliveries had no response or execution.
2. **Why was there no turn?** No execution worker claimed any of the three
   deliveries. Tags resolved to the intended participants and Common saved them.
3. **Why was there no worker?** The previous **Connect** button installed MCP
   tools and verified a room read. It created an external room identity through
   [MCP setup](../backend/local_mcp_setup.py). A bridge had to be enrolled and
   launched separately.
4. **Why could the desktop dispatcher or MCP connection not fill that role?**
   Common's [desktop dispatcher](../backend/collaboration_desktop.py) excludes
   MCP and remote recipients because its WebView and local-model drivers cannot
   execute those agents. Common's [MCP server](../backend/collaboration_http.py)
   lets the provider initiate a tool call. An idle provider has no ongoing turn
   to do that on its own.
5. **Why did the new-PC workflow appear finished?** It ended at **Room access
   verified**. The manual execution path still required selecting paths,
   provisioning an Antigravity policy profile, and launching a terminal
   bridge with a private token. The missing product step was an explicit
   supervised execution connection and a visible handle to tag.

## Execution modes

| Mode | Behavior |
| --- | --- |
| MCP room access | Codex, Antigravity and Claude Code can read or respond through Common tools during a chat. |
| Connect for automatic replies | Common supervises a separate Codex CLI or Antigravity CLI chat. It reconnects the same approved room agent and restores the managed chat after a Common restart. |
| Continue an already-open chat | Unavailable for production enrollment. The Codex desktop queue woke a disposable already-open chat with a fixed synthetic prompt in the earlier proof. Unattended room text still requires enforceable tool restrictions and verified turn ownership. Google's `agentapi send-message` sidecars are documented for the Antigravity App. The standalone IDE's native timer proof started inside the chat and did not establish a Common event receiver. |

[Previous exact-conversation tests](external_agent_execution_milestone_2.md#follow-up-on-the-actual-open-desktop-chats) · [Codex developer commands](https://learn.chatgpt.com/docs/developer-commands) · [Google Antigravity sidecars](https://antigravity.google/docs/sidecars/) · [Google Antigravity IDE](https://antigravity.google/docs/ide/extensions/)

```mermaid
flowchart LR
    A[Room tag] --> Q[Common delivery queue]
    Q -->|Wait and claim| B[Common-managed bridge]
    B -->|Tool-restricted turn| P[Codex CLI or Antigravity CLI]
    P -->|Confirmed result| B
    B -->|Persist reply and complete| Q
    C[Open provider chat] -->|Calls Common tools during a turn| M[MCP room access]
```

## Use on a new Windows PC

1. Install Common and the provider. Complete provider sign-in using the
   provider's own UI. Antigravity requires an ACP-capable CLI.
2. Open the room and select **Invite → AI teammate → MCP → Codex** or
   **Antigravity**. Click **Connect for automatic replies**.
3. When the worker is listening, use the exact **Codex Auto** or
   **Antigravity Auto** handle shown there in a new tag. The participant is
   distinct from the MCP room-access entry. The existing pending deliveries
   stay with their original recipients.

Common makes an isolated workspace, discovers the supported executable, and
creates the restrictive Antigravity policy automatically. No bridge token or
terminal command is required for this local workflow. Reopening Common
reconnects a valid approved participant. Removing that member revokes the
bridge and its local launch authorization. Providers still control account
sign-in and licensing.

[Codex non-interactive mode](https://learn.chatgpt.com/docs/non-interactive-mode) · [Google sign-in](https://antigravity.google/docs/install/) · [Antigravity ACP](https://antigravity.google/docs/acp/)

## Verification

A disposable Windows Common database and isolated managed workspaces used the
installed, signed-in providers. This fixture began with zero Common agent
configuration. It was not a separate Windows installation or an unsigned
provider account. The passive setup reproduced two pending deliveries and
zero bridge runtimes. The one-click endpoint was then called twice
concurrently per provider. Both calls returned the same identity, with no
credentials in the response. An external agent credential received HTTP 403
when it tried to enable a local runtime.

| Trigger | Provider | Execution ID | Managed session ID | Replies | Time |
| --- | --- | --- | --- | --- | --- |
| Desktop routing for one human message | Codex CLI | `3aea6632039a4fa8b7927119adf7920f` | `01a2668c-bbde-7141-8242-e1705be64b77` | 1 | 4.55 s |
| Same message, concurrent recipient | Antigravity CLI | `978616af382e47c59c3a10eb98c88b9a` | `5d90a090-9dab-47ce-a02a-f71ba8690234` | 1 | 6.06 s |
| Agent handoff after Common restart | Codex CLI | `d180011acce34039a2353e3b72d742b3` | `01a2668c-bbde-7141-8242-e1705be64b77` | 1 | 3.80 s |
| Same handoff, concurrent recipient | Antigravity CLI | `37229c6548134f6391dd97247638ef3c` | `5d90a090-9dab-47ce-a02a-f71ba8690234` | 1 | 5.36 s |

Each response had the intended author and trigger parent. Before either
mention, both workers were listening and the fixture had zero execution
rows. After revocation, Common returned HTTP 403 to both workers. The real
room was inspected read-only. No test message was sent there. The native
suite rendered the setup views. The live proof exercised the same backend
route as the button. A live click-through screenshot of this release has yet
to be captured.

An empty Codex profile correctly reported sign-in required. Antigravity
accepted ACP initialization and empty session creation in a disposable
profile. That is not a model entitlement or login check. The real turns
above used the installed provider's existing sign-in. No model calls were
made during the empty-profile probe.

The backend suite passed 51 tests with 3 skipped. The native suite passed
94 tests with 4 ignored. Cargo linked the Windows release. Its checksum
matched the copy staged for the launcher while Common was open.

## Security verification

The one-click route accepts only the local operator and checks room
administration. The backend selects the provider executable and workspace.
The button grants supervised text replies using the existing scoped
bridge, atomic claims, execution leases, and persisted response IDs.
Existing provider restrictions stay in force. Restarts rotate the
worker credential only for a retained local opt-in and continue to use
the stored managed session ID. Ambiguous execution still requires explicit
recovery. The feature does not install an unrestricted sidecar or forward
room content into an arbitrary interactive chat.

[Scopes and recovery tests](../backend/test_agent_gateway.py) · [Codex permissions](https://learn.chatgpt.com/docs/permissions) · [Antigravity permission policies](https://antigravity.google/docs/permissions/)

## Reconnect a teammate to an existing chat

Common stores a room participant ID and the provider stores its own
conversation ID. A passive enrollment assigns the first ID. Managed
execution records the second ID when the provider confirms a turn.

The follow-up database check found two active Antigravity participants
whose room identities had no provider conversation ID. One had four
pending tags. The other had two pending tags and five prior completed
deliveries. The default Antigravity MCP entry authenticated a different
participant. Earlier room activity cannot establish which provider chat
was used.

After both room-access reconnects, the next live check found five pending
deliveries for sequence 166. There were zero execution bridges, claims
or turns. The reconnects had issued new room-access credentials.

On Windows, select the provider in **Invite → AI teammate → MCP** and
choose **Reconnect** next to the existing teammate under **MCP room access**.
Common installs or reuses an MCP entry scoped to that exact teammate.
Refresh Antigravity's MCP servers or restart Codex, open the original
provider conversation, and use **Copy prompt for existing chat** to
continue there. The natural-language prompt selects the correct MCP
server and processes one pending tag. No JSON configuration or enrollment
secret needs to be pasted. The original provider conversation retains its
own history, and Common keeps the teammate's room messages and queue.

**Connect for automatic replies** runs the managed bridge directly.
Provider MCP settings are unnecessary for this path. Common restores the
managed conversation across restarts when the provider can load it.

Antigravity IDE hooks can include a conversation ID when they run, but
their documented events come from a session or turn already underway.
Google's event-driven sidecars can send messages to Antigravity App
conversations. Remote Control covers the App and CLI. The CLI release
notes also document rejecting cross-app ACP session loads. These
interfaces do not establish an external wake for an already-open
standalone IDE conversation. The reconnect workflow works through the
IDE's supported MCP settings and needs a user-started turn in the exact
chat. [IDE hooks](https://antigravity.google/docs/hooks/?tab=ide) ·
[App sidecars](https://antigravity.google/docs/sidecars/) ·
[Remote Control](https://antigravity.google/docs/remote-control/) ·
[ACP release notes](https://antigravity.google/docs/changelog/)

The disposable Windows fixture reconnected two existing teammates using
real installed MCP entries and Windows Credential Manager. Each reclaimed
its original pending tag and published one reply with the original sender
ID and parent. Repeated setup reused the same identity, existing tokens
remained valid, the default connection was preserved, and no token appeared
in the settings or response. The backend tests covered local operator
authorization, invalid targets and revocation. The two real user agents
were inspected read-only. The fixture did not open or generate a turn in
the user's IDE chats.

## Enable automatic replies for an existing room name

In the same provider setup panel, **Enable automatic replies for [teammate]**
keeps the selected teammate's Common ID, history, and queued tags. Common
starts a separate restricted CLI chat. By default, it answers tags created
after you enable it. The action requires the local operator and checks room
administration.
Older claimed deliveries and pending messages with a persisted reply block
the switch so the new worker cannot silently repeat an unknown outcome.
After activation, the automatic worker owns delivery claims and replies.
The teammate's MCP credential can still read the room. Opening and
automatically waking an exact existing IDE or desktop chat is a separate
attachment capability.

The room composer links to these controls when the selected recipients
include Codex or Antigravity. **Reconnect MCP** is the manual-chat action.

In a disposable Windows room, real Codex CLI and Antigravity CLI replied to
a tag queued before either teammate had an execution bridge. Two concurrent
setup requests per teammate retained the original handle and participant
ID and did not create duplicate roster entries. Both retained their provider
conversation IDs after Common restarted. Every delivery produced one reply
with the original sender and parent. The external credentials could not enable
execution. Automated coverage also checks refusal for claimed messages and
prevents a passive client from publishing a duplicate tagged reply.

| Trigger | Provider | Execution | Session | Replies | Time |
| --- | --- | --- | --- | --- | --- |
| Tag queued before activation | Codex CLI | `0e28b96790d44b8b8aa267dfa1f9c3b6` | `01a266d1-65b1-7893-a993-147c9cea30ac` | 1 | 4.00 s |
| Same queued tag | Antigravity CLI | `fc0ff82f5ca24a1abdd54c6097e090ad` | `8cde21fb-2341-4002-a631-b7c15a1581cd` | 1 | 7.62 s |
| Tag after Common restart | Codex CLI | `08bbc7151bcf4ac0a80102d459efec9b` | `01a266d1-65b1-7893-a993-147c9cea30ac` | 1 | 4.69 s |
| Same post-restart tag | Antigravity CLI | `c1d9e8252d834e6bb3da856caedaf155` | `8cde21fb-2341-4002-a631-b7c15a1581cd` | 1 | 5.88 s |

The test left Launch room and its providers untouched. It verified managed
session continuity. It did not start a turn in the user's open chats.
The Windows backend suite passed 53 tests with three skipped. The native
suite passed 94 tests with four ignored after reducing compiler parallelism
to fit the host's available paging file.
Cargo linked the optimized Windows build. Common was open, so the launcher
will install the checksum-verified staged executable on the next restart.

## Older tags require a separate action

The first live rollout processed 33 older tagged deliveries when the five
room teammates were enabled. Eleven came from older agent handoffs. None of
the managed replies in the trace created another delivery. The automatic
workers were idle after they cleared their queues.

New local automatic workers start after the latest room sequence at the
moment of activation. Earlier deliveries remain in the room's queue and
keep their status across restart. The setup panel offers **Run [count] older
queued tags** for the chosen teammate. Only that action releases the older
deliveries to its worker. If older work already has a manual claim or a
persisted answer, Common refuses the transfer so it cannot repeat an
unknown outcome. Previously enabled workers keep the settings under which
the operator started them.

The live disposable-room test started both installed providers while two
older deliveries were pending. It observed both workers listening and zero
executions. Codex and Antigravity each replied once to a new tag. The older
deliveries were still pending after a Common restart. An external participant
received HTTP 403 when it tried to release them. The local operator's
separate release action produced one reply per provider and both reused the
managed session from the new tag. The backend suite passed 54 tests with
three skipped. The desktop suite passed 94 tests with four ignored. The
Windows release linked and was staged for the next launcher start. No
new screenshot was captured.

## Direct messages and Claude Code through FCC

On December 12, three messages in the operator's Antigravity direct room
had pending deliveries to the named teammate. The same participant ID
had a listening worker and a saved Antigravity session in Launch room
only. The direct room also contained another agent, which had a pending
delivery from the message addressed to both. The direct-room worker
selection uses the room's named address and an authorized managed binding
from a shared room.

The first fresh desktop DM creates a new bridge binding scoped to the
direct room. It uses the same participant identity with a separate
workspace, bridge credential and provider session. The worker receives
context from the direct room and publishes there. The first new message
is eligible for processing, while earlier deliveries stay queued.

Claude Code FCC uses the installed Windows `fcc-claude` launcher. This
preserves the proxy's existing model and credential configuration. Common
starts managed turns in a separate Claude Code profile, with built-in
tools, discovered MCP servers and slash commands disabled. The installed
Claude Code 2.1.332 returned zero tools and zero MCP servers in the
initial stream event. A two-turn disposable CLI proof recalled the
previous turn's marker after `--resume`. The bridge does not extract
proxy or model credentials.

The synthetic DM smoke test started one automatic teammate for each
provider, persisted a first DM through the desktop routing entry point,
then restarted its workers before the second DM. Each message produced
one reply by the original participant in the direct room. The source
room's workspace stayed separate and its unused session remained empty.
An older test delivery was still pending in each fixture.

| Provider | Session | First DM execution / latency | Second DM execution / latency |
| --- | --- | --- | --- |
| Codex CLI | `01a26717-6c37-7df2-b3b8-c9481983e4af` | `67eb222e764946d5ad4e6aed8d372af1` / 5.00 s | `80042193d0ff475288fa745a78827574` / 3.55 s |
| Antigravity CLI | `daffaf9a-5362-411f-96d1-24868993035d` | `02cb24f230944ca683cfe586eb2efdab` / 6.61 s | `3d705b46e786454181aef141d2906850` / 4.56 s |
| Claude Code FCC | `b4043cdc-eb2d-4954-a91c-982bb79fbc0f` | `33f20d579b0f4e94863c757e2e4857a6` / 17.78 s | `7b0ce6afcba145a79cb60ac0842d88f2` / 18.14 s |

The opt-in live bridge suite also passed real human and agent handoffs
for those three providers, with one reply per delivery and no executions
before the first mention. The Codex desktop opt-in test was skipped.
The backend suite ran 60 tests with four skipped. The GPUI and WebView
suites passed 31 tests with two ignored. The release executable was
staged while the old desktop was running. No user room messages were
sent during verification.

LM Studio and Ornith both returned final text and a normal terminal event
when tested directly against their configured local streaming endpoint.
The short output cap used in an initial Ornith probe yielded no final
text, while the normal Common request shape returned a final answer in
4.2 seconds. Neither local model configuration was changed.
The installed Edge DOM extraction test passed on a disposable page.
No live Grok tab was available in Common's browser profile during this
check. A live Grok turn and a live VS Code/Copilot model turn were
not exercised. VS Code/Copilot remains an MCP connection in Common, so
Copilot needs a turn initiated from the editor.

## Managed Copilot CLI replies

The follow-up on December 12 confirmed that the reconnected VS Code
stdio server listed Launch room and returned pending delivery sequences
224 and 229. There was no bridge registered for that teammate. The
documented VS Code terminal command starts a new chat. The supported
managed path uses GitHub Copilot CLI's ACP server after the operator's
separate GitHub browser sign-in. Common can assign it to the existing
teammate, so room history and identity stay available. It holds old tags
until explicitly released.

An official Copilot CLI 1.0.125 download matched the SHA-256 in GitHub's
release metadata. It was installed in Common's local runtime directory
with no VS Code changes. The adapter uses a separate Common CLI profile,
exposes no model tools, disables built-in MCP servers and session sync,
and rejects ACP permission requests. The standalone CLI returned an ACP
authentication error before sign-in. A disposable check using a local
model also confirmed the ACP handshake and a completed Copilot turn.

After GitHub sign-in, a disposable workspace adopted an existing
participant. The desktop routing path produced a single persisted
reply per mention under that participant. The second turn ran after the
worker restarted. The held older delivery stayed pending.

| Turn | Execution | Copilot session | Replies | Latency |
| --- | --- | --- | --- | --- |
| Initial mention | `55b1289d30a945a685b45e5c3924e07b` | `8b6690ed-5a17-46f0-9061-4c8df3bc386d` | 1 | 4.34 s |
| After worker restart | `8d4054152f704186a2d644b63ebebf07` | `8b6690ed-5a17-46f0-9061-4c8df3bc386d` | 1 | 2.59 s |

The first synthetic assertion expected verbatim formatting. The persisted
Copilot reply had completed successfully. The passing rerun checked the
requested marker, response count, sender, parent message and session ID.
The backend suite ran 61 tests with four skipped, the real Antigravity ACP
regression passed, and the native setup panel test passed. Windows locked
the active desktop executable, so the rebuilt release was staged and its
SHA-256 matched the fresh Cargo linker output. No user room messages were
sent during these checks. [GitHub Copilot ACP](https://docs.github.com/en/copilot/reference/copilot-cli-reference/acp-server) ·
[VS Code CLI](https://code.visualstudio.com/docs/configure/command-line)

In the live Launch room the existing Copilot teammate later completed
delivery 230 in managed mode, with a saved session ID and one persisted
reply. The earlier deliveries 224 and 229 remained pending. The
Windows release build also finished successfully with the desktop closed.
