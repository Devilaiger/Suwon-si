# Independent Common Milestone 2 verification

2026-12-10, Windows. This run used Codex CLI `0.174.0-alpha.17`, Antigravity CLI `1.5.27`, test-created sessions, a loopback Common HTTP and gRPC server, temporary SQLite and workspaces, and each installed provider's normal authentication. The Common bridge, persistence, lease, and delivery paths were real. The fixture passed resolved recipient IDs through the collaboration API. The Rust regression suite covered desktop mention resolution. An Antigravity profile denied tool and filesystem operations. Instrumentation recorded IDs, outcome codes, and timing without logging room text or credentials. The existing Codex application and Antigravity IDE chats were outside this test scope.

## Baseline and regressions

| Check | Result | Evidence |
| --- | --- | --- |
| Starting Python baseline | PASS | `python -m unittest discover -s backend -p 'test_*.py' -q` ran 47 tests in 24.289 seconds, with 44 passed and 3 skipped. |
| Installed-provider continuity smoke tests | PASS | Opt-in `test_agent_bridge.py` passed all 4 tests in 64.675 seconds, including 2 real turns per provider. The integration tests assert exactly one persisted reply per mention and reuse the same provider conversation ID. |
| Rust regression suite | PASS | `cargo test --offline --no-fail-fast` in `frontend` passed 94 tests and ignored 4 interactive Edge tests. Local provider, WebView, external identity, routing, and UI regressions ran. |
| Installed Edge through Common's headless DOM path | PASS | `cargo test --offline --test persistence_and_rendering_tests test_real_headless_edge_dom_type_and_extract_structured_blocks -- --ignored --nocapture` passed with the actual Edge process in 3.83 seconds against a synthetic page. Authenticated WebView providers were outside this check. |
| Installed LM Studio through Common's Rust adapter | PASS | `execute_local_chat_completion` streamed 7 callbacks from `ornith-1.0-9b`, returned the expected synthetic text, and took 9.492 seconds. The test exercised the real local endpoint. |
| Existing MCP collaboration | PASS in backend regression | The existing collaboration HTTP suite exercised the passive MCP path alongside Grok and LM Studio routing and revocation. Live passive IDE enrollment was outside this test scope. |

## Real managed execution

| Test | Result | Observation |
| --- | --- | --- |
| Human activation on Codex and Antigravity | PASS | One human request targeting both providers produced one response per recipient on both adapters. |
| Simultaneous activation and atomic ownership | PASS | Both workers claimed from the same trigger. A second Codex worker using the same synthetic identity received HTTP 400. In a separate Stop all trial both providers had emitted running events at the same time. |
| Agent-to-agent activation and managed continuity | PASS | A separate enrolled external-agent identity sent the handoff. Both live receiving agents reused the exact IDs from the human trigger and persisted one response each. The fixture supplied the initiating agent message on its behalf. |
| Offline delivery and full restart | Mixed | Both intended deliveries were pending with no execution while their bridges were offline and reappeared after restarting the HTTP, gRPC, database and workers. Codex resumed and completed. Antigravity's first claim after restart recorded `ambiguous/interrupted` with zero replies. A distinct later message resumed the same Antigravity conversation successfully. |
| Duplicate execution and publication | PASS for observed retries | Sending the exact human message nonce twice returned the original message ID and left execution and reply counts unchanged. Each successful real delivery had one attempt and one response. |
| Provider process termination and recovery | PASS for Codex | The harness killed only its active Codex child. Common recorded `ambiguous/interrupted` and zero replies, and an authorized operator closed the delivery with no replay. A distinct later message completed in the same stored Codex session. |
| Idle | PASS for the observation window | Over 8 seconds after both listening probes, Common created zero execution records and started zero additional provider child processes. The code paths only call provider inference on a claimed delivery. Provider-internal telemetry was outside this observation. |
| Credential revocation | PASS | Removing each synthetic participant with credential revocation made `bridge_worker/identify` return HTTP 403 for both old bridge credentials. |
| Extended turn and lease renewal | PASS for elapsed runtime and lease renewal | The initial long-text workloads completed once each. Codex finished in 6.578 seconds after one renewal. Antigravity took 97.109 seconds with 19 renewals through 95.172 seconds. The longer Antigravity trials exceeded 120 seconds, as detailed below. No Codex trial exceeded 120 seconds. |

### Execution trace

Times are seconds from the worker's claim until the terminal row was observed unless otherwise stated. UUIDs identify synthetic fixture data only.

| Scenario | Provider | Execution ID | Provider session ID | Time | Renewals | Persisted reply |
| --- | --- | --- | --- | ---: | ---: | --- |
| Human trigger | Codex | `c5ff7247fd474cd3bfb0b44fa10d392b` | `01a26007-711b-7af2-9b28-fac590da8eee` | 5.703 | 1 | One, `a5d0138b-c6a6-4554-ba37-17d9da540af2` |
| Human trigger | Antigravity | `9d647b2839864d819c807d7df07fbdfc` | `a40b2add-bf7d-4264-a153-34e67497c8a6` | 7.657 | 1 | One, `81367e38-1fdf-4972-b7dc-226b3a01a158` |
| Agent handoff | Codex | `3502895be4d04b928e785aff86b2c738` | same Codex session | 4.718 | 0 | One, `827bc355-e915-475b-bdea-90d1d444fcd2` |
| Agent handoff | Antigravity | `65186ec7e9134127b0178f806af4e81d` | same Antigravity session | 3.265 | 0 | One, `6b06e23a-d3f2-4179-82c0-60395834f113` |
| Offline message after full restart | Codex | `7735cf87fea5457d95ab56cb6699162d` | same Codex session | 4.953 | 0 | One, `33469231-9daa-4e48-be09-a8cae6218ccf` |
| Offline message after full restart | Antigravity | `4d4c7df4ae1b4867849ee9aaa1c67fa3` | old session in claim, no runtime event supplying an ID | 10.110 | 1 | Zero, `ambiguous/interrupted` |
| Worker child terminated during running | Codex | `a8f9b280feb04c42b4a940465807f590` | same Codex session | 4.297 | 0 | Zero, `ambiguous/interrupted` |
| Extended prompt | Codex | `273124aff38045e0a663f47626ee17d1` | same Codex session | 6.578 | 1 | One, `4d2cc0f8-db36-4f7e-8736-c24bc32a804e` |
| Extended prompt | Antigravity | `0b7a874af0c54c6188ce3b24f99c513e` | same Antigravity session | 97.109 | 19 | One, `41ab7292-1c96-4ac8-ba98-4dc0d0ace9ed` |

The first isolated trial also recorded an actual Codex `turn_failed` after a provider running event, with no persisted reply (`a696d2c348094b2eaaedccc1892b423f`). The Antigravity turn in that trial persisted one reply (`3f0ddfae7ca5423f90a2e7e87b2e1be9`). The concurrent success above used new deliveries. The fixture never automatically replayed an ambiguous execution.

## Cancellation baseline

Before the milestone cancellation change, an authorized individual stop reached both live provider children and exited each native process with status 1. Common rejected a worker-scoped token for both cancellation requests with HTTP 403. The per-turn Codex execution was `70f1cb2a60e64de4be3580d90ecb4d87` (5.109 seconds, one renewal), while Antigravity was `6e8ae219efac489aa0d74819531ac66d` (10.094 seconds, two renewals). Authenticated gRPC Stop all reached two active executions, Codex `db3792fa7f384234b9378899794f7b6e` and Antigravity `deb000ff345243688368235be849eb30`, and exited both local children in about 10.1 seconds from claim. Each row had zero replies. The baseline recorded `cancelled` based on local process shutdown even though neither provider supplied a terminal acknowledgment.

## Follow-up on cancellation and recovery

- **Individual cancellation after the bridge fix.** The same authorization boundary held. Codex execution `7a510aa583d348d3a1c296bc700e6d5b` reached `ambiguous/interrupted` after 4.500 seconds. Antigravity execution `7c22b74ec9584fb1beb09a40c8fd015f` reached the same state after 10.094 seconds and two renewals. Both child processes exited with status 1. The real ACP trace showed an outgoing `session/cancel` after the local `session/prompt` task was interrupted. There was no provider terminal `stopReason` for either execution. Both deliveries had zero replies, one attempt, and required explicit operator resolution without replay.
- **Stop all after the bridge fix.** Both isolated provider processes reported `running` before one authenticated gRPC `EmergencyStopAll` request. Codex execution `11a9a5b47a1c4834a99d51b93d24a1e3` in session `01a2600f-a486-7bc1-8219-29855aaf27c3` reached `ambiguous/interrupted` in 5.078 seconds after one renewal. Antigravity execution `64b7b53ee226449d96737bddaf71dd25` in session `0a80bf76-9a28-476e-a0a3-85b69b0c6b6d` reached the same state in 10.094 seconds after two renewals. Both local provider processes exited with status 1. Both had one attempt and zero replies, and the administrator resolved them without replay. The ACP trace captured `session/cancel` and no terminal acknowledgment.
- **In-flight backend outage.** Codex execution `bf060d09c7d1427b98e7f318560e3bf6` had emitted `running` before the test backend went offline. The worker logged reconnect waits of one and two seconds. The restarted backend exposed the execution as `ambiguous/interrupted` with one attempt and zero replies. After explicit closure, fresh execution `4b4a00881fdf4e74ae617ddbd240519e` resumed the same session `01a2600a-e875-7c43-b783-123ebba90907` and published one reply (`818ccdb1-c4a3-41db-b186-8cb0ed4727fa`) in 4.875 seconds.

## Antigravity restart investigation

The installed CLI answered `session/load` with the exact saved ID, even on a failing catch-up attempt. In the controlled test, `session/load` completed in 3.015 seconds and `session/prompt` returned `end_turn` in 2.188 seconds. This produced one reply for execution `06d45aecbd1449f3b0cf86dc933adb84` in session `957c0937-4ccd-44c6-92d2-1e27a0c6dad0` after a full bridge and provider process restart. A separate restart into the same session also loaded correctly in 2.578 seconds, then a Common HTTP `ReadError` during `renew` caused local interruption of `session/prompt`. Execution `99440aa97b364db2b7258f5bfdc53161` became ambiguous after 5.094 seconds and recorded zero responses. The native child was still alive when the bridge canceled the ACP request. The same HTTP renewal failure occurred without any provider restart, during fresh session execution `2f3af0e2ec89438b9ee2c37cdfa25005` at the first five-second heartbeat, and during long-running execution `96e339a856bb43e194787562b295f07e` at the fourth heartbeat around 20 seconds.

Changing only HTTPX client connection reuse from five seconds to two seconds let all three new real turns complete. The connection pool change left Uvicorn's default five-second keep-alive and the five-second renewal interval in place. The fresh session was `64f8e2ec-9d6a-4a18-b420-04761c15dfa4`. After separate worker and provider restarts, `session/load` returned the exact ID after 2.609 and 3.032 seconds. Both prompts returned `end_turn`, with no renewal error. Each execution made one attempt and published one reply.

| Comparison | Execution ID | From claim | Reply ID |
| --- | --- | ---: | --- |
| Fresh session | `c3093490545a46e3895d455bc79fbbb1` | 5.891s | `abc251dc-d9ca-46b8-b0ae-b1792da11649` |
| First restart | `e67a786fc7ed4eb69bcb679c17b29f9f` | 5.250s | `f3089708-78c0-41d8-b614-dd8d3b5ee96a` |
| Second restart | `5238ab8a8f33497d9e5712dd6f8987dc` | 5.281s | `c4f26e7d-15aa-493a-a35e-24fbcc4cff75` |

## Extended real ACP execution

A diagnostic comparison changed the test Uvicorn keep-alive to 15 seconds and kept the default five-second client pool. Execution `39a35ed2dbbb405fafabaef52d29b966` in session `7f6b173e-47f3-446b-95df-2c99927a999b` took 139.594 seconds from claim and 135.703 seconds from `session/prompt` to the adapter's terminal event. Its first provider `running` event arrived 6.391 seconds after claim. Renewal 24 succeeded at 120.313 seconds, and renewal 27 at 135.375 seconds. The content exceeded the supported response size. The bridge issued `session/cancel`, persisted an explicit `output_limit` error with zero replies, and made one attempt. The fixture left the response limit and provider security settings in place.

With the two-second HTTPX client pool, default five-second Uvicorn keep-alive and unchanged renewal tick, real execution `da68bd04d95e47d4a62cf2d2731f6c47` in session `2e5f95f3-ba95-4b40-9fc6-7d504d8b0918` ran for 297.375 seconds from the ACP prompt until interruption, and 300.110 seconds from claim to the observed terminal row. The first provider `running` event was at 5.391 seconds from claim. There were 59 successful renewals and zero renewal transport errors. Renewal 24 was at 120.391 seconds and renewal 59 at 295.922 seconds. Common's existing 300-second execution cap produced `ambiguous/timeout`, with one attempt and zero replies. The bridge sent `session/cancel`, closed the local child (exit 1), and the fixture administrator closed the ambiguous delivery without replay. Windows asyncio logged a `ConnectionResetError` callback during shutdown after the terminal row was observed. These two long trials verified live execution and lease renewal beyond 120 seconds. A successful reply from a turn past 120 seconds remains **NOT VERIFIED**. The shorter 97.109-second Antigravity trial published one reply.

## Coverage boundaries

The managed verification covers both installed native runtimes. Live desktop application attachment, another physical bridge host, and live authenticated WebView providers were **NOT TESTED** by this fixture. Existing provider and attachment feasibility are covered by the separate reviewer reports. The test did verify worker-scoped cancellation rejection and credential revocation. The Python and Rust regressions covered collaboration isolation and routing, while provider prompt-injection resistance and interactive approval were **NOT TESTED** with real tool calls. The fixture did not elevate either provider's permissions.

The observed execution path runs through the bridge task and heartbeat in [`backend/agent_bridge/__main__.py`](../backend/agent_bridge/__main__.py#L81), lease writes in [`backend/agent_gateway.py`](../backend/agent_gateway.py#L195), ACP resume and response limits in [`backend/agent_bridge/adapters/antigravity_cli.py`](../backend/agent_bridge/adapters/antigravity_cli.py#L156), and authenticated Stop all in [`backend/server.py`](../backend/server.py#L334).

## Reproduction handoff

Run the existing opt-in continuity checks on a host with the installed provider CLI sign-ins. From the repository root in PowerShell:

```powershell
$env:COMMON_TEST_CODEX = (Get-Command codex).Source
$env:COMMON_TEST_AGY = Join-Path $env:USERPROFILE '.gemini/bin/agy.exe'
.\.venv\Scripts\python.exe -m unittest discover -s backend -p test_agent_bridge.py -v
```

For manual cancellation and recovery, use a separate Common backend and database, add two synthetic managed participants, and keep each bridge pointed to its own test workspace. Mention both with a text-only long-output prompt, wait for their actual running state, then use per-execution Cancel or authenticated Stop all. Inspect the response count, update history, and provider exit status. Test restart separately by taking down only the test backend or the relevant bridge and retaining its workspace, mapping and database. An ambiguous execution should stay blocked until a room administrator resolves it. Use a fresh message to confirm continuity, so a previous possibly executed action is never silently repeated.
