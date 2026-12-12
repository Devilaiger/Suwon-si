# Common UI migration

## Implemented 2026-12-07

- Browser companion. Installed the free MIT UI Stacks Empty State from the public registry. The build renders it to static HTML and compiles Tailwind utilities without the global Preflight reset. The served page uses the existing authenticated browser JavaScript to show the panel after a successful empty fetch and hide it on the first message or room change. The new panel adds zero JavaScript downloads or runtime browser libraries. Build with `npm ci --ignore-scripts` and `npm run build` in `backend/web-ui`. The MIT notice is in that directory. [Installation](https://uistacks.dev/docs/installation) · [Empty State](https://uistacks.dev/components/empty-state) · [License](https://uistacks.dev/license)
- Native GPUI. Replaced the emoji placeholder in the empty timeline and no-search-results branch with a bordered, theme-aware message panel. The room label, search query and next action remain real application data. Search, composer, and populated timeline stay on their existing paths. [GPUI styling source](https://docs.rs/crate/gpui/0.2.2/source/src/styled.rs)

## Public crawl and ranked migration candidates

The same-origin public sitemap produced 677 successful pages, including 468 component URLs, 176 block URLs and 22 template URLs (each count includes its index). One additional URL, the MCP endpoint, returned 405 to GET. The crawl respected the site's robots exclusions and did not access private or paid source. Ranking reflects fit to Common. Check each component's license before copying source. [Public catalog](https://uistacks.dev/components) · [Blocks](https://uistacks.dev/blocks) · [Templates](https://uistacks.dev/templates)

| Priority | Reference | Common surface and regression boundary |
| --- | --- | --- |
| 1 | [Empty State](https://uistacks.dev/components/empty-state) | Browser installation and native adaptation implemented. Check first message and no-results recovery. |
| 2 | [Prompt Input](https://uistacks.dev/components/prompt-input) | Composer. Retain drafts, mention IDs, attachment selection, paste, shortcuts and send behavior. |
| 3 | [Message](https://uistacks.dev/components/message) | Timeline. Preserve author badges, streaming, reply links, rich content and scroll anchoring. |
| 4 | [Thinking State](https://uistacks.dev/components/thinking-state) | Collapsed provider activity. Preserve final/diagnostic separation and reduced motion. |
| 5 | [Attachment](https://uistacks.dev/components/attachment) | Composer chips and Shared Context. Preserve upload limits, previews, progress and errors. |
| 6 | [Run Card](https://uistacks.dev/components/run-card) and [Tool Call](https://uistacks.dev/components/tool-call) | Diagnostics and actual execution status. Keep controls bound to existing state. |
| 7 | [Command Launcher](https://uistacks.dev/blocks/command-launcher) | Command palette. Preserve keyboard navigation and focus restoration. |
| 8 | [App Shell](https://uistacks.dev/blocks/app-shell) | Sidebar and header. Preserve stable room IDs and saved native geometry. |
| 9 | [Agent Setup](https://uistacks.dev/blocks/agent-setup) | Teammate/MCP setup. Preserve scoped credentials, masked previews and separate provider states. |
| 10 | [Approval Request](https://uistacks.dev/components/approval-request) | Native active-room approval cards. Verify explicit decisions, the argument hash and backend rejection of stale requests. |

Use the existing browser companion for React; continue native adaptations for GPUI. A desktop renderer replacement needs a separate migration with feature and performance parity evidence.

## Image references

Existing screenshots from previous Windows checks are under `C:/Users/Anurag/Documents/Codex/2026-11-29/referenced-chatgpt-conversation-this-is-an/outputs/`. See `settings-dark.png`, `search.png`, `providers-dark-verified.png` and `invite-dark-verified.png` for the baseline. New empty-state screenshots are pending a successful browser and native render check. Automated build results do not substitute for screenshots.

The browser build, dependency audit and JS syntax check passed. A synthetic
DOM test covered empty history, first send, literal message text and observer
room switching. Headless Chrome launch returned Windows EPERM, so no current
visual capture is marked verified.

The native GPUI real-window lifecycle test passed hover, overlay and resize
checks. Seven native library tests and three security regression tests passed.
The isolated standalone app did not surface a targetable window for a fresh
screenshot. Eight persistence/rendering tests passed. The live Edge extraction
test failed after Edge logged Crashpad access denied and disconnected CDP.
The backend suite passed 27 checks with Windows stdio skipped.

### Security and documentation review

Read the repository governance suite and checked the pinned GPUI 0.2.2 Styled
source, React static rendering, Tailwind CSS source detection, UI Stacks registry
and licensing. The generated HTML contains fixed build-time text. Browser room
data still flows through the existing authenticated API and is assigned as text.
The native change uses existing theme tokens and presentation methods. Review
found no new IPC, credential, persistence or approval boundary in this change.
[React static rendering](https://react.dev/reference/react-dom/server/renderToStaticMarkup) ·
[Tailwind build inputs](https://tailwindcss.com/docs/detecting-classes-in-source-files)

## Antigravity handoff

See [the handoff message](antigravity-ui-handoff.txt). The local participant database has no active Antigravity agent. Once an authenticated Antigravity participant is connected, resolve its stable ID in the intended room before sending. Do not broadcast the handoff.

## Native conversation controls — 2026-12-07

The composer now uses a raised input surface with a divided action row, larger attachment thumbnails and explicit Enter/Shift+Enter hints. Its existing editor, drop target, recipient controls and send handlers remain in use. Thinking cards use the conversation surface and label their disclosure action. The execution panel distinguishes hide from open. The command palette has a distinct search field, wider desktop results and a no-match state. The Shared Context empty state gives different guidance for an empty room and a filter with no matches. MCP setup identifies where to paste the preview and gives it a bordered, scrollable area. These are native GPUI adaptations. The following migration entry documents the subsequent native approval integration. Existing screenshot references above are baselines.
Verification: 86 default Rust test results passed, including real-window GPUI lifecycle, composer, persistence, security and routing checks. Four installed-Edge tests are opt-in. The updated release was staged because the previous executable was in use. The normal batch launcher successfully applied the staged release in an isolated launch check. No new screenshot of the changed UI was captured.

## Room messages, shell, run cards and approvals — 2026-12-07

The native approval card now uses the existing SubmitToolApproval RPC. It appears
only for a pending tool in the active room. It shows the caller, risk and exact
argument text. Allow once and Deny submit the displayed hash. Unknown risk
disables approval. Disconnect clears requests and in-flight controls. The
backend checks the human principal, membership, pending state and argument hash.

Native message rows use a subtle leading border. Tool updates attach to their
parent message in the correct room. Initial history and room changes use the
same tool record conversion. Run cards show name, risk, state and scrollable
output. The title bar uses the room description when available. Earlier entries
describe the migration as it stood on their verification runs.

Verification on Windows: 88 Rust test results passed in the final serial suite
run, with four live Edge tests ignored. The lifecycle fixture included a pending
approval and tool row and completed native prepaint, paint, overlays and resize.
The approval decision test covered room, snapshot, hash, unknown risk and
terminal-state rejection. The backend suites passed 27 tests with one skip.
The web UI build and synthetic DOM room-switch/send checks passed. The isolated
batch launcher installed the staged executable; its desktop process was seen
with no Edge descendant sampled during 28 idle seconds. The installed executable
was locked by the open Common session, so the new binary is staged for its next
launch. Window capture exposed only the prior running build. There is no fresh
screenshot or end-to-end approval click against a live provider for this revision.

## Populated native room redesign

The default dark room uses a graphite canvas, raised neutral reply surfaces and
violet selection indicators. A new segmented inspector puts Room, Activity,
Routes and Models directly under the room header. Room retains the existing
teammate actions, member invitations and file controls. Agent status colors
keep their semantic meaning across themes.

The public UI Stacks references used for interaction research were Plan Card,
Agent Roster, Live Runs, Agent Map, Diff Block, Model Card, Browser Frame,
Workflow Canvas and Automation Card. Common uses original GPUI text, borders,
rounded surfaces and existing provider glyphs. All displayed values come from
the loaded room, roster, model registry, session, message or schedule records.

The step list formats ordered response content. It has no research launcher.
Activity summarizes execution and scheduled messages. Routes is a read-only
handoff history. Models reports available capabilities and linked browser
status. Visual workflow editing, arbitrary automation authoring, browser page
embedding and provider pricing comparisons are outside this implementation.

Windows verification: a separate synthetic room used the production GPUI
renderer and dark appearance. The roster, numbered steps and colored diff
rendered together. Clicks on Activity, Routes and Models each displayed the
corresponding room data. Evidence in the outputs folder referenced above:
native-room-redesign.png, native-room-activity.png, native-room-routes.png,
native-room-models.png. The synthetic fixture set its room name directly;
its composer retained the initial placeholder. It did not exercise live model
authentication. The full Rust suite passed 88 checks with four live Edge tests
ignored. The batch launcher installed the hash-checked release in an isolated
startup test and no Edge child was observed during the eight-second idle check.
The current desktop executable was locked, so its replacement is staged.

## Layered composer redesign — 2026-12-08

Redesigned the native GPUI composer and footer (`frontend/src/components/composer.rs`,
`theme.rs`, `icons.rs`, `overlays.rs`, `composer_editor.rs`, `state.rs`, `actions.rs`,
`key_handler.rs`) to match the 1:1 frosted glass reference:
- Outer frosted glass shell (`COMPOSER_TRAY_GLASS`, `rounded(20px)`, `pt=3px`,
  `px=3px`, `COMPOSER_TRAY_RIM`) framing an inset raised glass prompt card
  (`COMPOSER_CARD_GLASS`, `rounded(17px)`, `COMPOSER_CARD_RIM`) with a revolving
  clockwise blue-to-violet perimeter rim highlight (`Animation::new(4200ms).repeat()`
  via `.with_animation("composer-rim-orbit-anim", ...)`, `composer_perimeter_point`,
  and `paint_composer_iridescent_rim` drawing a 14-segment `2.8px` soft aura + 16-segment
  `1.5px` core with 4 sub-steps per segment over `BEAM_FRAC = 0.24` so rounded corners
  stay curved; static `phase = 0.10` fallback when `reduced_motion` is true) and no
  harsh internal divider.
- Translucent glass circular `+` button (`btn-composer-add` opening
  `deferred-composer-add-menu` for Attach, Mention `@`, Emoji, Schedule), ghost cube
  audience selector (`btn-audience-pill`), clickable voice button (`btn-voice-input`),
  and circular send button (`btn-send-capsule`).
- Fixed floating dropdown click-toggling across all triggers (`btn-composer-add`,
  `btn-audience-pill`, `btn-brand-header`, `btn-header-participants`, `btn-center-more`,
  `room-more-btn`, `msg-act-react`, `btn-add-reaction`, `msg-act-more`,
  `btn-ai-card-more`): `floating-overlay-dismiss-backdrop` records a
  `DismissedOverlaySnapshot` with `MouseDown` coordinates before clearing overlays,
  and trigger `.on_click` handlers check `should_reopen_after_click` so 1st click
  opens, 2nd click closes cleanly (without reopening on `MouseUp`), 3rd click re-opens,
  cross-button clicks switch directly, and `#tandem-root` `.on_mouse_up` clears any
  unused snapshot. Non-dropdown composer controls (`btn-voice-input`, `btn-send-capsule`,
  `btn-tray-participants`, `btn-tray-status-pill`, `btn-view-scheduled-queue`) also
  dismiss open floating overlays cleanly on activation.
- Integrated lower tray (`composer-status-tray`) with clickable overlapping squircle
  participant/AI tiles (`btn-tray-participants` opening Room Roster), clickable
  translucent emerald dot+count pill (`btn-tray-status-pill`: `• N connected` /
  `N working` / `Connecting`, opening Room Models), concise routing caption, optional
  scheduled queue pill (`btn-view-scheduled-queue`), and right-aligned clickable
  `Manage` button (`btn-composer-manage` opening `ActiveModal::ManageAiTeammates`
  without clearing composer drafts/recipients), above one centered muted footer line.
- Updated `composer_editor.rs` selection/caret/placeholder styling for Dark mode
  (`14px` text / `21px` line height) and replaced hardcoded light backgrounds in
  `overlays.rs` mention/audience menus with theme tokens. Removed obsolete
  `mention_btn_bounds`, `emoji_btn_bounds`, and `apps_grid` icon entries.

Windows verification on 2026-12-08 (dropdown click-toggle + smooth corner beam pass):
- `cargo test --no-fail-fast`: passed 89 tests (0 failed, 4 opt-in live-Edge tests
  ignored), including real Win32 `WM_LBUTTONDOWN`/`WM_LBUTTONUP` pointer toggle checks
  in `gpui_lifecycle_tests` (`2 passed`: `+` open/close/reopen, `Room message`
  cross-switch & open/close/reopen, workspace header & participants pill toggles, and
  outside click dismissal) plus `composer_perimeter_point` checks in
  `ui_elevation_tests` (`11 passed`) and all remaining unit/integration binaries.
- `cargo build --release --bin global-chat-frontend`: compiled and linked
  `frontend/target/release/deps/global_chat_frontend.exe`, then returned
  `Access is denied (os error 5)` replacing locked `global-chat-frontend.exe`
  (active desktop PID 38832 was preserved). Staged the newly linked binary to
  `frontend/target/release/global-chat-frontend.exe.pending` (`30,236,672` bytes,
  SHA-256 `C973AC2E9790A5C020FA6E4636149B5A0BE9359C8BEB3B9BB76AC0C5F36FF135`, verified
  identical to `deps/global_chat_frontend.exe`).
- `cargo clippy --no-deps` was not available on this toolchain (`cargo-clippy.exe` not
  installed), and an isolated `run_global_chat.bat` launch was skipped because your live
  desktop session holds `global-chat-frontend.exe` and port `8765`.
- Live interactive desktop visual verification of dropdown toggle clicks and the
  smoothed corner arc remains pending closing the active app and relaunching
  `./run_global_chat.bat` (which auto-swaps `.pending` -> `.exe` on startup).

## 2026-12-08 Editorial Chat Timeline Pass (`messages.rs`, `theme.rs`)

Updated conversation feed presentation to match reference editorial styling without
boxed card chrome ("AI slop"):
- Right-aligned matte capsule bubbles for local operator messages
  (`CHAT_USER_BUBBLE_BG()` `0x2c2c33` dark / `0xf2f3f6` light, subtle
  `CHAT_USER_BUBBLE_RIM()`), inline color-matched `@Recipient` pills via
  `agent_identity_palette` + `format_mention_pill`, automatic deduping of redundant
  leading `@Recipient` text (`split_leading_mention_prefix`), suppression of empty
  `parent_message_id` phantom `"↩ Reply"` rows and redundant `To:` box badges. Remote
  humans stay left-aligned with clear identity attribution.
- Open-canvas AI responses (`render_ai_card_body` drops outer `BG_ELEVATED` box and
  border unless `is_failed`), dark-mode native squircle icon tints (`24px`, `7px`
  radius) + muted inline `role_subtitle` (`should_show_role_subtitle`), timestamps
  moved from headers to hover tooltips and `render_hover_action_bar`.
- Restrained borderless `Thinking` disclosure (left accent bar when open), cardless
  ordered lists, and hover-revealed borderless `▸ Execution details` link
  (`.opacity(0.0).group_hover(...)`, remaining visible when expanded/failed/debug).
- Centered horizontal multi-agent handoff bridges (`render_handoff_divider`, triggered
  by `extract_handoff_banner`) and centered hairline dividers for calm system events.

Windows verification on 2026-12-08 (editorial timeline pass):
- `cargo test --no-fail-fast`: 90 passed, 0 failed, 4 ignored (unit libs 8+8,
  `architecture_upgrade_tests` 8 passed / 1 ignored,
  `composer_reactions_schedule_tests` 7 passed, `gpui_lifecycle_tests` 2 passed,
  `persistence_and_rendering_tests` 8 passed / 1 ignored,
  `repair_verification_tests` 6 passed, `security_regression_tests` 3 passed,
  `ui_elevation_tests` 12 passed including
  `chat_timeline_editorial_pills_handoffs_and_dark_theme_contracts`,
  `webview_server_tests` 28 passed / 2 ignored).
- `cargo build --release --bin global-chat-frontend`: compiled cleanly to
  `frontend/target/release/global-chat-frontend.exe` (`30,445,568` bytes, SHA-256
  `D610E65B8A6DE09D153E54945CE462BBDA0730AF1C0B4C9EAC58C31C081B1FC4`).
- Isolated release `.exe` smoke start (`GLOBAL_CHAT_DB_PATH` /
  `GLOBAL_CHAT_UI_PREFS_PATH` in temp dir): alive after 1500ms, zero panics/errors.
- Live desktop screenshot capture & full `run_global_chat.bat` launch not run
  here (TCP `127.0.0.1:8765` currently held by PID `26280`; launch with
  `COMMON_HTTP_PORT` set or stop existing port `8765` listener first). `cargo clippy`
  remains unavailable (`cargo-clippy.exe` not installed on this toolchain).

## 2026-12-08 Multi-Theme Visibility & Contrast Pass (`theme.rs` + All Components)

Addressed user screenshot feedback (`media_1796711716999_899de4aa.png`) to ensure every
UI element maintains readable >= 4.5:1 WCAG contrast across `Light`, `Dark`,
`Midnight`, `HighContrast`, and `System` themes:
- `theme.rs` & `header.rs`: Added `ResolvedTheme` (`Light`, `Dark`, `Midnight`,
  `HighContrast`), exposed `Midnight` and `HighContrast` in Appearance settings with
  `flex_wrap`, added `contrast_ratio`, `BG_TOAST`/`BORDER_TOAST`/`INK_TOAST`, and
  `COMPOSER_FOOTER_INK`, and raised Light `INK_SUBTLE`/`INK_MUTED` and Light/Dark
  composer rim/circle visibility.
- `messages.rs`: Lifted `agent_identity_palette` pill backgrounds off
  `CHAT_USER_BUBBLE_BG` with bright accessible text in every theme (fixing faint
  `@Grok`/`@LM Studio` pills in Dark mode and pastel collisions in Light mode), made
  `btn-exec-details` visible at rest as a borderless subtle toggle (`▸ Execution
  details`), and suppressed redundant `↩ Reply` clutter on sequential user->AI turns
  when `reply_to.is_none()`.
- `overlays.rs`, `composer.rs`, `composer_editor.rs`, `file_viewer.rs`, `modal_room.rs`,
  `modal_invite.rs`, `sidebar.rs`, `right_sidebar.rs`: Eliminated hardcoded white/dark
  hexes that produced white-on-white dark toasts, white-on-white read inbox/sheet/PDF
  rows in Dark mode, dark ink on dark slide/session/catalog cards, and mismatched tray
  tiles (`tray_tile_palette` now aligns with `agent_identity_palette`).

Windows verification on 2026-12-08 (multi-theme visibility pass):
- `cargo test --no-fail-fast`: 91 passed, 0 failed, 4 ignored, including
  `every_theme_preserves_wcag_contrast_and_distinct_pills` in `ui_elevation_tests` (`13
  passed`) and multi-theme `Light`/`Dark`/`Midnight`/`HighContrast`/`System` draws in
  `gpui_lifecycle_tests` (`2 passed`).
- `cargo build --release --bin global-chat-frontend`: compiled and linked cleanly to
  `frontend/target/release/deps/global_chat_frontend.exe` before encountering
  `Access is denied (os error 5)` replacing active desktop PID `41920`. Staged to
  `frontend/target/release/global-chat-frontend.exe.pending` (`30,523,904` bytes,
  SHA-256 `B253FB6539ED691604CF903F0C483D121EB00551DBC7D4BDEED8668BF5CF49F8`, verified
  matching `deps/global_chat_frontend.exe`), with isolated 1500ms smoke launch alive.
- Live interactive theme check remains pending closing running PID `41920` and running
  `./run_global_chat.bat` (`cargo clippy` not installed on toolchain).

## 2026-12-10 Stitch Glass UI Replication — Invite Teammate Modal (`modal_invite.rs`, `mcp_setup.rs`, `state.rs`)

Pulled Stitch project `9693961473396117962` (`Invite Teammate — Glass UI` `node_9122156417394052379` and `Invite Teammate — Light Glass UI` `node_6370792855701646903`) and replicated Light & Dark glass styling onto the native GPUI Invite modal:
- `modal_invite.rs`: Frosted `figma-invite-card` surface with `linear_gradient`, top ambient sheen and specular hairline, glowing `PRODUCT LAUNCH / INVITE` pill breadcrumb, frosted circular `✕` close button, extracted `teammate_choice_card` (`AI teammate` / `Human` with 36px icon container + 20px ✓/○ badge), and unified segmented pill tracks (`glass_segment_tab`) across AI (`MCP`, `API key`, `Local endpoint`, `🌐 Web Models`) and Human (`Email`, `Invite link`, `Workspace`) tabs.
- `mcp_setup.rs` & `state.rs`: Added `stdio · local` badge, frosted dropdown (`mcp-client-selector` + `mcp-client-options`), split destination path + `TOML`/`JSON` badge (`config_format_label`), syntax-highlighted `StyledText` code well (`highlight_mcp_config_spans`) with top-right `mcp-inline-copy`, primary/frosted CTA buttons, collapsible `Agent skills · Chat room access` section open by default (`mcp_skills_open: true`) with live `{} of 4 enabled` pill and 2x2 interactive switch cards (`mcp_skill_flags: [bool; 4]`), `mcp-copy-skill`, and footer monospace pill `py -3.10 backend/run_mcp_server.py`.

Windows verification on 2026-12-10 (Stitch Glass Invite pass):
- `cargo test --no-fail-fast`: All 10 test targets passed (lib: 8 passed, bin: 8 passed, `architecture_upgrade_tests`: 8 passed / 1 ignored, `composer_reactions_schedule_tests`: 7 passed, `gpui_lifecycle_tests`: 2 passed with Light & Dark `ActiveModal::Invite` draws, `persistence_and_rendering_tests`: 8 passed / 1 ignored, `repair_verification_tests`: 6 passed, `security_regression_tests`: 3 passed, `ui_elevation_tests`: 14 passed with `stitch_glass_invite_and_mcp_setup_contracts`, `webview_server_tests`: 28 passed / 2 ignored; 0 failed).
- `cargo build --release --bin global-chat-frontend`: Built `frontend/target/release/global-chat-frontend.exe` (`30,621,184` bytes, SHA-256 `7E4CE591489C279A70D44CF8BE56C65D0CA1B967265DF1355834D11E76D5911B`) and verified 1500ms isolated smoke launch (`SMOKE_PID=51904`).
- Live desktop screenshot comparison inside `./run_global_chat.bat` remains pending user launch (`cargo clippy` unavailable on toolchain).

## 2026-12-10 Managed external execution

The MCP tab shows an Automatic execution panel for managed Codex CLI and
Antigravity CLI. Choose the workspace and provider executable, then copy the
launch command and private bridge token separately. Runtime status, queue
count, managed session, bounded reply preview, errors, and per-turn
cancellation are shown when available. Attached execution is labeled
unavailable. The provider roster and final room replies use existing surfaces.

The native lifecycle fixture drew both provider panels across Light and Dark
states. Rust quote handling and secret-free launch command tests passed.
The normal Windows launcher opened a synthetic room and the native pickers
enrolled a managed Codex bridge. Screenshot `common-managed-codex-setup.jpg`
in the chat output shows the resulting offline bridge with its token hidden.
The composer tray uses the room's agent count when external participants
are present. The Automatic execution panel shows managed runtime availability.
See [execution verification](external_agent_execution.md).

### Milestone 2 enrollment labels

The existing MCP tab names its setup **Passive MCP connection**. Within
**Automatic execution**, the managed launch row shows the provider and the
**Attach existing agent** row shows unavailable. **Bridge listening** reflects
a bridge heartbeat. MCP configuration readiness and bridge token issuance refer
to setup steps. A cancelled local process with an unknown provider outcome
uses the existing **Recovery required** status and the close-delivery action.
The mode labels and status layout use the existing native components.
No new visual capture was made for this label update. The milestone 1 screenshot
above remains the safe reference for the setup layout. [Verification](external_agent_execution_milestone_2.md)

### Start versus continue an external chat

Automatic execution now labels the managed option **Start a new managed chat**.
A previously mapped managed chat shows **Manage the existing Common chat**.
Continuing an existing desktop or IDE chat has its own visible unavailable
option. It must stay unavailable until Common can safely target that provider
chat and verify the turn. The existing workspace and executable pickers still
set up the managed bridge. [Open-chat test results](external_agent_execution_milestone_2.md#follow-up-on-the-actual-open-desktop-chats)

### One-click local MCP setup (2026-12-11)

On Windows, open **Invite → AI teammate → MCP** and select **Codex**,
**Antigravity** or **Claude Code**. The **Connect** button installs the server
for the current room. **Manual setup** opens the private configuration and
copy controls. After installation, the panel shows the server name and
the result of Common’s room-access check, with instructions to refresh
Antigravity’s MCP servers or restart Codex or Claude Code. Use **Check
connection** to recheck room access, or **Retry connection** after a failed
check. For Codex, the panel explains the local server’s **Auth unsupported**
label. Automatic execution has its own controls.

The native lifecycle suite draws the setup view. The server setup and room
access checks were exercised with disposable profiles. Screenshot evidence
of the updated panel has yet to be captured.

### Automatic replies to tags (2026-12-12)

The agent selector now leads with **Automatic replies to tags** for local
Codex and Antigravity. The new **Connect for automatic replies** action starts
the Common-managed worker. A live bridge shows the handle to tag. The **MCP
room access** area still sets up the provider's tools. The native setup
fixtures render both provider panels. No updated screenshot was captured.
[Root cause and real provider receipts](automatic_agent_replies.md)

### Reconnect an existing room teammate (2026-12-12)

**MCP room access** lists matching existing teammates with an individual
**Reconnect** action. After verifying room access, it shows the selected
handle, MCP server name and **Copy prompt for existing chat**. The prompt
is ordinary text for the original provider chat. The native suite
rendered the panel, and disposable Windows MCP fixtures confirmed that two
existing teammates kept their old pending tags and reply attribution.
No new screenshot of this revision was captured.

### Automatic replies for an existing teammate (2026-12-12)

The composer shows **Set up replies** when selected recipients include
Codex or Antigravity. The **Automatic replies to tags** panel offers
**Enable automatic replies** for a named existing teammate and explains
that a new CLI chat will process new tags. Older tags have a count and an
independent **Run older queued tags** action in the teammate row.
**Reconnect MCP** is the room-access action for a user-started turn.
No new screenshot was captured. [Verification](automatic_agent_replies.md#older-tags-require-a-separate-action)

### Web-agent reply status (2026-12-12)

A web turn waiting for the same browser chat displays **Queued**. Common
shows a delivery error when the browser never provides a finished answer.
Grok's progress label no longer occupies the final reply body. **Inspect**
opens the provider browser so the operator can check the thread. No new
live room screenshot was captured.

### Grok usage limits (2026-12-12)

When the Grok browser tab displays its usage-limit notice, the reply card
reports the provider limit and clears the working state. The existing
browser connection remains available for inspection. A live tab check
confirmed the provider notice and the new extractor result. No account
details or authenticated browser screenshots were saved.

### VS Code / Copilot reconnect (2026-12-12)

In **Invite → AI teammate → MCP**, select **VS Code / Copilot** and
**Reconnect MCP** next to the existing teammate. Common verifies room access
using the MCP server it installs for the Common folder. For an existing chat,
open or reload the folder in VS Code, start the server if prompted, select
**Agent** mode and use **Copy prompt for existing chat**. The automatic
execution panel reports that a managed or attached Copilot chat is unavailable.
No new screenshot was captured.

### Claude Code FCC and managed direct messages (2026-12-12)

Select **Invite → AI teammate → MCP → Claude Code → Connect a new automatic
teammate**. The panel shows the requirement for the installed FCC launcher
and a running proxy. A new message in the named managed teammate's
direct conversation starts a separate private managed chat. Plain
messages in that conversation go to the named teammate. Earlier
deliveries remain queued and can be released explicitly with **Run older
queued tags** once the worker is configured. No new screenshot was captured.

### Automatic Copilot replies (2026-12-12)

Open **Invite → AI teammate → MCP → VS Code / Copilot**. **Sign in to
Copilot CLI** opens the official GitHub sign-in. After sign-in, choose
**Enable automatic replies** beside the existing teammate or connect a
new one. The managed Copilot chat preserves the selected room identity
and can be resumed by Common. **Run older queued tags** is available
separately. The editor MCP setup can still read room messages on a
user-started turn. No new screenshot was captured.

### PLANNED — DeepSeek Harness (2026-12-12, not implemented)

Nothing in this section has been built or captured. It records the presentation
work the fully integrated DeepSeek Harness plan expects, so the backlog is not
lost. Plan: [the DeepSeek Harness integration plan](external_agent_execution_deepseek_harness.md).

- **Invite → AI teammate → MCP**: a **DeepSeek Harness** client card beside
  Codex, Antigravity and Claude Code, its reload instruction (the harness
  `acp` profile disables hot reload, so a restart is required), and a
  connected check that reports the harness's own room-access result.
- **Automatic execution**: a **DeepSeek Harness** provider entry beside Codex
  CLI and Antigravity CLI, its own workspace and executable pickers, and a
  **tool profile** choice between *Full workspace* and the stricter *Managed*
  profile.
- **Room timeline**: the existing native approval card serves harness-origin
  tool calls unchanged, because the card is driven by the shared
  `tool_call_updated` event. The only planned change is the card's caller
  line, which currently prints a raw participant id and should resolve the
  participant's handle instead.
- **Room inspector**: the harness's provider and model entries alongside the
  existing model rows.

### PLANNED — Common Chat merged with DeepSeek Harness (2026-12-12, not implemented)

Nothing in this section has been built or captured. It records the presentation
work the merge program expects. Plan:
[the merge plan](harness_merge_deepseek.md); the provider track that forms its
Phase 0 is [the integration plan](external_agent_execution_deepseek_harness.md).

- **Skill catalogue**: a new surface listing the skills a runtime agent may
  load, so the operator can see that the Common room contract is available to
  harness agents (and to every delegated child) without Common injecting an
  instruction into each prompt.
- **Question card**: a new native card for the harness's native user-question
  flow, answering it in place the way the approval card answers a tool call.
- **Run cards**: a delegated subagent appears as a run card attributed to the
  calling participant, never as a new author, so provenance stays intact.
- **Plan, goal and schedule surfaces**: the harness's native plan, goal and
  schedule state rendered alongside Common's existing scheduled-message and
  activity surfaces.
- **Agent teams as rooms**: a room whose participants are a team's members,
  with the shared task board in the inspector's Activity tab.
- **Approval card**: reused unchanged for harness-origin tool calls, because it
  is driven by the shared tool-call update event. The planned change is the
  caller line, which currently prints a raw participant id instead of the
  participant's handle.
