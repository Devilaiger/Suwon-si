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

### Grok notices alongside a reply (2026-12-13)

The reply card can show a finished Grok answer even when its browser tab
also shows a usage-limit notice. If Common receives no finished answer,
the card describes the notice it observed for the delivery. **Inspect**
remains available. The behavior was reproduced with an Edge fixture. The
user supplied the original screenshot, and no new screenshot was captured.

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

### PLANNED — Suwon-si with a built-in DeepSeek engine (2026-12-13)

One header switch will move between **Chat room** and **Harness**. Chat room
shows replies and approved tool work from that room. Harness supports its
own agent setup, workspaces, sessions, and private run history. A room can
call a permitted Harness tool or agent and link to the authorized work.
Switching views preserves the current room or task and active runs. The
run surfaces and agent setup remain planned, with runtime verification pending.
[Current merge plan](external_agent_execution_deepseek_harness.md)

## 2026-12-09 Dark-Default Polish, Live Agent Status, Message Edit/Regenerate & Thread Drawer

Refined the workspace UI while preserving the existing layered glass composer, editorial timeline, and Linear/Slack-inspired restraint:
- **Dark Default (`theme.rs`, `persistence.rs`):** Set `Appearance::default()` and `PersistedUiPrefs::default().appearance` to `Appearance::Dark`.
- **Sidebar & Agent Switcher (`sidebar.rs`, `overlays.rs`, `icons.rs`, `state.rs`):** Added collapsible `PERSONAL` section (`personal_collapsed`, `#toggle-personal`), replaced raw `🔇` with monochrome `volume_off` SVG, added `AgentLiveState` (`Thinking`, `Responding`, `Online`, `Offline`) indicators on DM rows and inside `deferred-audience-menu`.
- **Message Actions & Focused Threads (`messages.rs`, `overlays.rs`, `actions.rs`, `composer.rs`, `room_activity.rs`, `right_sidebar.rs`, `key_handler.rs`, `types.rs`):** Upgraded `render_hover_action_bar` with uniform monochrome SVG icons (`reply`, `thread`, `copy`, `edit`, `refresh`, `more`), exposed `Regenerate` (`retry_or_continue_ai_message`) on completed/failed AI messages with `retry_meta`, added local-history `Edit` (`editing_message_id` + inline composer edit banner + `(edited)` indicator + `edited_at_ms` SQLite persistence), and added `RoomPanel::Thread` (`render_thread_panel` with `thread_editor` + `btn-open-thread` reply count pills on parent messages).
- **Command Palette (`command_palette.rs`), Empty Hero, Quick Theme Toggle & Presets (`messages.rs`, `header.rs`, `sidebar.rs`, `overlays.rs`, `icons.rs`, `actions.rs`, `key_handler.rs`, `room_activity.rs`):** Added `Toggle compact message density`, `Toggle Dark / Light theme`, `Export conversation as Markdown` (`rcm-export` + `Ctrl+K`), 1-click header theme toggle (`#btn-header-theme-toggle` with `sun`/`moon` SVGs), sleek sidebar pill styling for `btn-new-conversation` and `btn-search-anything` (`Search chats...`), `QUICK PRESETS` (`sparkles` SVG) inside `#deferred-composer-add-menu`, and replaced the empty-room box with a vertically centered open-canvas split hero (`#empty-room-hero`), live `@Agent` / `@everyone` pills, 4 workflow starter pills, and `btn-clear-empty-search`. Also added empty-composer `Up`-arrow recall, live `Thread · N` / `Activity · N` tab counts, AI hover bar clearance (`top: -14px`), and refined `global-toast-banner` and `jump-latest`.

Windows verification on 2026-12-09 (editorial hero & presets pass):
- `cargo test --no-fail-fast`: 94 passed, 0 failed, 4 ignored (`ui_elevation_tests`: 16 passed including `embedded_monochrome_svg_icons_load_valid_svg`, `gpui_lifecycle_tests`: 2 passed).
- `cargo build --release --bin global-chat-frontend`: linked `frontend/target/release/build/global-chat-frontend/da3d9fdf314ce9ee/out/global_chat_frontend.exe` (`30,775,808` bytes), staged to `frontend/target/release/global-chat-frontend.exe.pending` (SHA-256 `0E78D325028FE08A5A3B0F01BAA795B22E735784C3A6CFEFD414067B1F833F8B`) because the live Common window locks `global-chat-frontend.exe`. Isolated 1500ms smoke launch (`SMOKE_PID=32720 SMOKE_ALIVE=True`). Live desktop visual capture pending closing Common and relaunching `.\run_global_chat.bat`. `cargo clippy` not run.

## 2026-12-09 Reference-Inspired Hero Orb, Prompt Library, Theme/Accent Studio & Activity Hints

Added selective features and UI polish inspired by modern AI chat interfaces while keeping Common's multi-agent identity and layered glass composer intact:
- **Personalized Hero Greeting & Categorized Starters (`messages.rs`, `time.rs`, `icons.rs`):** `#empty-room-hero` displays a time-of-day greeting (`current_greeting_for`), accent-tinted collaboration subtitle, the `# Launch room | Humans + AI workspace` split header, live `@Agent`/`@everyone` chips, and categorized starter chips (`Summary`, `Code review`, `Design`, `Research` with monochrome SVG icons) plus `#btn-empty-open-library`; removed the circular hero orb graphic per user feedback (`media_1796842372991_7f16b378.png`).
- **Theme, Accent & Density Popover (`header.rs`, `overlays.rs`, `theme.rs`, `persistence.rs`):** Added `#btn-header-palette` (`palette` SVG icon) next to `#btn-header-theme-toggle`, opening `#deferred-palette-menu` with 5 themes, 6 dynamic `AccentColor` swatches (`Violet`, `Indigo`, `Blue`, `Emerald`, `Rose`, `Amber` maintaining >= 4.5:1 WCAG contrast across all 4 resolved themes), and 3 density presets. Also added Accent swatches to Settings (`render_appearance_settings`).
- **Prompt Library (`modal_room.rs`, `sidebar.rs`, `overlays.rs`, `command_palette.rs`, `actions.rs`, `key_handler.rs`, `types.rs`):** Added `ActiveModal::PromptLibrary` with category tabs (`All`, `Summary`, `Code`, `Design`, `Research`, `Custom`), search filtering, 8 curated built-in templates, 1-click `Save draft` / `+ New prompt` creation, custom deletion, and `PersistedUiPrefs.saved_prompts` persistence. Accessible from sidebar `PERSONAL` (`#btn-prompt-library`), `+` menu (`btn-open-prompt-library`), empty hero (`#btn-empty-open-library`), and `Ctrl+K`.
- **Sidebar Utilities, Top Nav & Color-Coded `CHAT LIST` (`sidebar.rs`, `modal_room.rs`, `overlays.rs`, `command_palette.rs`, `icons.rs`, `types.rs`, `state.rs`, `persistence.rs`):** Added `#btn-spaces-filter` (`filter` SVG icon cycling `All` -> `Pinned` -> `Unread`), pinned-first ordering with `pin` SVG icon, `Draft` badges on inactive rooms/DMs, `#btn-sidebar-manage-ai` beside Settings, clean top navigation stack (`Inbox`, `Templates`, `Documents`, `History`, `Scheduled` with `file` and `history` SVG icons), `ActiveModal::Documents` (cross-room file browser) & `ActiveModal::History` (time-grouped conversation history jump), and collapsible `CHAT LIST` (`Favorites`, `Code`, `Research`, user-created custom swatch lists via `#btn-new-chat-list`, and `Archived`) wired to `#deferred-room-context-menu` (`LISTS` chips + `Archive Space`).

- **Minimal Upper Header Chrome Polish (`header.rs`, `theme.rs`, `icons.rs`, `sidebar.rs`, `right_sidebar.rs`):** Tuned `HEADER_HEIGHT` to `54px`, widened horizontal breathing room (`pl_5`/`pr_3`, `gap_3`), unified all top-bar icons onto monochrome SVGs (`search`, `panel_right`, `more`, `menu`, `chevron_left`, `chevron_right`, `close`, `stop`), and turned `#btn-stop-all` into a compact `Stop` capsule (quiet at rest, danger-tinted when active).
- **Minimal Right Sidebar Layout & Button Polish (`right_sidebar.rs`, `room_activity.rs`):** Grouped section counts beside titles (`PEOPLE 1`, `AGENT ROSTER 3`, `SHARED CONTEXT 7`), removed the outer double-nested `Agent roster` card border, aligned uniform `22x22` action icons (`@`, `▾`, `more` SVG) and `rounded_full` pill buttons (`Invite`, `Debug: Off`, `Login`, `Newest`, `+`), added `.overflow_hidden().truncate()` on model/filename rows so text truncates cleanly with ellipses, and refined `SHARED CONTEXT` filter chips and file hover actions.
- **Right Sidebar Attractiveness & Detailings (`right_sidebar.rs`):** Fixed the `SHARED CONTEXT` `"..."` subtitle collapse bug via `.w_full()` + floating `absolute right_1p5()` hover pill for file actions (`sc-pin-btn`, `sc-dl-btn`, `sc-rm-btn`); added `#btn-roster-target-all` (`@all`) quick-target toggle, provider-distinct `agent_identity_palette` squircle icons/glyphs, rounded-full `STATUS_*_BG` status pills, inline local model context/vision labels, targeted-AI highlight borders, quiet secondary actions (`0.65` opacity), `#btn-clear-sc-search` (`×`), an `11px` `pin` SVG icon on pinned files, and the `N pinned · M shared` + `#btn-right-export-md` (`Export` Markdown) bottom bar.
- **Room Multi-Agent Control Center Redesign (`right_sidebar.rs`, `room_activity.rs`, `overlays.rs`, `modal_room.rs`, `icons.rs`):** Added compact Room Header (`#room`, member/ready counter, inline description edit, `Collab`/`Solo` coordination pill, Quick Actions popover); independently collapsible `PEOPLE`, `AGENT ROSTER`, and `SHARED CONTEXT` sections; human online/offline dots, `MemberRole` (`Owner`/`Admin`/`Member`/`Viewer`) + Permissions modal and member dropdown; Agent Roster health summary indicator, `Default` badge, running dot, `AgentConfig` modal (model switch, custom instructions, assigned task, memory/context toggles), priority order (`↑`/`↓`), retry connection, and expanded 3-dot agent menu; `SHARED CONTEXT` drag-and-drop & folder upload, skeleton shimmer rows, Sort popover (`Newest`/`Oldest`/`Name`/`Type`), multi-select batch toolbar, expandable inline `Context Manager` panel, per-file agent ACL/rename menu, `ConfirmAction` confirmation dialog, and clean `EXT · SIZE · AGE` subtitles without `"..."` collapse.
- **Strict AI Chatroom UI/UX Visual Polish (`right_sidebar.rs`, `room_activity.rs`):** Zero behavioral/feature changes; refined navigation tab spacing (`28px` targets, active `2px` violet underline accent bar, focus/hover borders), Room Header typography (`13px semibold`) & `24x24` icon buttons, `PEOPLE` `28px` avatars with `8px` status rings & bordered role badges, `AGENT ROSTER` bordered health capsule (`#roster-health-summary`), elevated charcoal agent cards (`BG_CARD_SUBTLE` -> hover `BG_ELEVATED`), `24px` agent icon tiles, bordered source/status pills, dark-mode hover fix replacing light-mode pastel hover hexes on action pills, active `@` violet accent, `SHARED CONTEXT` `30px` search input, bordered filter chips, `30px` file tiles with hairline row separators, and uniform `24px` footer `Export` button.

Windows verification on 2026-12-11:
- `cargo test --manifest-path frontend\Cargo.toml --no-fail-fast`: 99 passed, 0 failed, 4 opt-in live-Edge tests ignored (`ui_elevation_tests`: 21 passed; `gpui_lifecycle_tests`: 2 passed).
- `cargo build --manifest-path frontend\Cargo.toml --release --bin global-chat-frontend`: compiled and linked `32,506,368`-byte binary, staged to `frontend/target/release/global-chat-frontend.exe.pending` (SHA-256 `058FD3A9AB8A9D57FDF494ED47FDBE86E4E4AE03D1029280C408CF84000B5BE9`) while live desktop locks `.exe`. Isolated 1500ms smoke launch passed (`SMOKE_PID=18932 SMOKE_ALIVE=True`). Live desktop visual inspection pending closing Common and relaunching `.\run_global_chat.bat`. `cargo clippy` not run.

## 2026-12-11 Ultimate Multi-AI Chatroom Complete Redesign & 4-Palette Color System

Implemented full three-panel redesign and centralized 4-palette theme system inside the existing GPUI desktop frontend:
- **Centralized 4-Palette Color System (`theme.rs`, `persistence.rs`, `state.rs`, `header.rs`, `overlays.rs`):** Added `ThemePalette` (`MidnightViolet` default `#101016` / `#8B7CFF`, `GraphiteTeal` `#101617` / `#36C6B0`, `ArcticBlue` `#10141C` / `#579BFF`, `ObsidianAmber` `#141311` / `#D9A441`) with `dark_pal(...)`, subtle hairline border tokens, and dynamic `ACCENT_ON_PRIMARY()` contrast selection (`>= 4.5:1` WCAG AA across all primary CTAs in `sidebar.rs`, `composer.rs`, `room_activity.rs`, `right_sidebar.rs`, `file_viewer.rs`, `mcp_setup.rs`, `modal_invite.rs`, `modal_room.rs`). Added 4-swatch preview cards in Settings (`render_appearance_settings`) and `#deferred-palette-menu`, persisted via `PersistedUiPrefs.theme_palette`.
- **Left Sidebar Redesign + Minimal Icon Rail (`sidebar.rs`, `persistence.rs`, `state.rs`):** Added collapsible `58px` minimal icon rail (`left_sidebar_rail`, `#left-sidebar-icon-rail`) with tooltips, quick room switcher tiles, unread dots, `#btn-rail-expand`, and `#btn-rail-hide-sidebar`. Upgraded full sidebar CTA/search (`rounded_lg`), `3px` slim active accent indicator bars on active spaces/DMs/chat lists, and `Inter` root font (`state.rs`).
- **Central Chatroom, Welcome Hero, Floating Composer & Right Sidebar Harmonization (`header.rs`, `messages.rs`, `composer.rs`, `right_sidebar.rs`):** Updated `#btn-header-participants` with live status indicator and compact `rounded_lg` buttons; redesigned `#empty-room-hero` around `"Your AI team, working together."` / `"Bring multiple AI models together, collaborate, and get better results."` with live AI avatar chips and 8 contextual quick-action chips (`Summarize`, `Research`, `Code Review`, `Brainstorm`, `Analyze`, `Generate Ideas`, `Write`, `Compare Responses`) + `Prompt library`; refined `#ai-hdr` timestamps, `#usr-pill-bubble`, `#composer-outer-tray` / `#capsule-input-box` (`rounded_xl`, focus border `ACCENT_PRIMARY()`), `#btn-send-capsule`, and harmonized right sidebar status dots (`STATUS_READY_DOT_COLOR()`, `STATUS_WARN_DOT_COLOR()`, `STATUS_DANGER_DOT_COLOR()`).

Windows verification on 2026-12-11 (redesign & 4-palette pass):
- `cargo test --manifest-path frontend\Cargo.toml --no-fail-fast`: 99 passed, 0 failed, 4 opt-in live-Edge tests ignored (`ui_elevation_tests`: 21 passed verifying all 4 palettes + WCAG contrast + legacy pref roundtrips; `gpui_lifecycle_tests`: 2 passed).
- `cargo build --manifest-path frontend\Cargo.toml --release --bin global-chat-frontend`: compiled and linked `32,714,240`-byte binary (`global_chat_frontend.exe`), staged to `frontend/target/release/global-chat-frontend.exe.pending` (SHA-256 `7E61C79A3F8E314A6E69D5732F9EFBB757EB060D77A0977EDE2B85CD6F53106A`) while active desktop locks `.exe`. Isolated 1500ms smoke launch passed (`SMOKE_PID=27352 SMOKE_ALIVE=True`). Live desktop visual inspection pending closing Common and relaunching `.\run_global_chat.bat`. `cargo clippy` not run.

## 2026-12-12 "Suwon si" Workspace Header, Panel Layering, Title Bar & Bottom Profile Card Polish

Focused visual refinement matching the operator's top-left header, top navigation bar, and bottom profile screenshots without altering functionality or unrelated chatroom logic:
- **Workspace Name & Top-Left Header (`state.rs`, `sidebar.rs`, `overlays.rs`):** Renamed default workspace identity from `"common"` to `"Suwon si"` (`current_workspace: "Suwon si".into()`), paired a dynamic `"S"` `26x26px` `rounded_lg` accent icon container with horizontally aligned `"Suwon si"` (`13.5px semibold`) + compact `10.5px` monochrome `chevron_down` SVG + `"Humans + AI workspace"` subtitle, unified header bottom hairline separation (`rgba(PANEL_HAIRLINE())`), and crisp `26x26px` collapse button (`#btn-left-sidebar-collapse`).
- **Top Navigation Bar & Seamless `1px` Panel Boundaries (`theme.rs`, `header.rs`, `right_sidebar.rs`, `sidebar.rs`):** Introduced `PANEL_HAIRLINE()` (`0xffffff12` dark / `0x00000014` light), replaced the chunky `6px` opaque inter-panel `render_panel_resizer` fill with a transparent `3px` hit strip (accent highlight only on hover) so single `1px` low-opacity panel hairlines align seamlessly from top header to bottom edge, standardized `#btn-header-participants` & `#btn-stop-all` to `26px` height, header icon controls to `28x28px` (eliminated heavy active dark square on `#btn-center-toggle-sidebar`), and Windows caption buttons (`render_windows_caption_controls`) to uniform `28x28px` `rounded_lg`.
- **Bottom Account Switcher Card (`sidebar.rs`):** Redesigned `#btn-user-profile-alex` inside `BG_CARD_SUBTLE()` with `rounded_xl` and `1px` `PANEL_HAIRLINE()` border, upgraded avatar to `30x30px` with an `8px` live status dot (`STATUS_READY_DOT_COLOR()`), tightened `"Operator"` / `"Personal workspace"` vertical stack, and aligned `26x26px` (`13px` SVG) action buttons.

Windows verification on 2026-12-12 (`Suwon si` header, layering & profile card):
- `cargo test --manifest-path frontend\Cargo.toml --no-fail-fast`: 99 passed, 0 failed, 4 opt-in live-Edge tests ignored (`ui_elevation_tests`: 21 passed including `PANEL_HAIRLINE()` checks; `gpui_lifecycle_tests`: 2 passed).
- `cargo build --manifest-path frontend\Cargo.toml --release --bin global-chat-frontend`: compiled and linked `32,716,800`-byte `global_chat_frontend.exe` (`12/12/2026 00:12:52`), staged to `frontend/target/release/global-chat-frontend.exe.pending` (SHA-256 `E1BB391CA8D048364F31DCB2D3B67CE416B736BDD3B0DD1E23AF7DAC34C649EE`) while active desktop locks `.exe`. Isolated 1500ms smoke launch passed (`SMOKE_PID=4776 SMOKE_ALIVE=True`). Live desktop check pending restarting via `.\run_global_chat.bat`. `cargo clippy` not run.
- **Right Sidebar Clutter Removal (`right_sidebar.rs`, `room_activity.rs`):** Removed the `Thread` tab from `room_panel_tabs` (leaving `Room`, `Activity`, `Routes`, `Models`), removed the duplicated compact room header card below the tabs (`# Launch room`, readiness badge, quick-invite/edit/more icons, description editor, `Collab` toggle), and removed the `AGENT ROSTER` header health summary pill and `@all` / `Debug` / `+` buttons (`#roster-health-summary`, `#btn-roster-target-all`, `#btn-toggle-debug-mode`, `#btn-roster-add-ai`).

Windows verification on 2026-12-12 (right sidebar cleanup):
- `cargo test --manifest-path frontend\Cargo.toml --no-fail-fast`: 99 passed, 0 failed, 4 opt-in live-Edge tests ignored.
- `cargo build --manifest-path frontend\Cargo.toml --release --bin global-chat-frontend`: compiled and linked `32,620,032`-byte `global_chat_frontend.exe` (`12/12/2026 00:27:44`), staged to `frontend/target/release/global-chat-frontend.exe.pending` (SHA-256 `786E7267582391AD87B354335D44C05B63BB305B152246C6EF2BF9D108635853`) while active desktop locks `.exe`. Isolated 1500ms smoke launch passed (`SMOKE_PID=25620 SMOKE_ALIVE=True`). Live desktop check pending restarting via `.\run_global_chat.bat`. `cargo clippy` not run.
- **Left Sidebar Navigation Streamlining (`sidebar.rs`):** Kept only `Templates` and `Documents` under `Search chats...` in both the expanded left sidebar (`#btn-prompt-library`, `#btn-sidebar-documents`) and minimal icon rail (`#btn-rail-templates`, `#btn-rail-documents`); removed `Inbox`, `History`, and `Scheduled` (`#btn-inbox`, `#btn-sidebar-history`, `#btn-sidebar-scheduled`, and their `#btn-rail-*` counterparts).

Windows verification on 2026-12-12 (left sidebar Templates & Documents only):
- `cargo test --manifest-path frontend\Cargo.toml --no-fail-fast`: 99 passed, 0 failed, 4 opt-in live-Edge tests ignored.
- `cargo build --manifest-path frontend\Cargo.toml --release --bin global-chat-frontend`: compiled and linked `32,495,104`-byte `global_chat_frontend.exe` (`12/12/2026 00:45:39`), staged to `frontend/target/release/global-chat-frontend.exe.pending` (SHA-256 `CD9B12E80DB5564C68B3041A8C737950F7744993939FF2F0AF48A1EAA98F58C1`) while active desktop locks `.exe`. Isolated 1500ms smoke launch passed (`SMOKE_PID=12624 SMOKE_ALIVE=True`). Live desktop check pending restarting via `.\run_global_chat.bat`. `cargo clippy` not run.
- **Top Header Bar Streamlining (`header.rs`, `tests/gpui_lifecycle_tests.rs`):** Removed the `1 person · 3 AI` participants summary button (`#btn-header-participants`) and `Stop` button (`#btn-stop-all`) from `render_window_chrome_bar` (`header.rs`), cleaned up unused counters/flags, and removed the obsolete `header_participants_bounds` click assertion in `gpui_lifecycle_tests.rs` (retaining click-toggle verification across `+`, audience pill, workspace header, and palette studio).

Windows verification on 2026-12-12 (top header bar cleanup):
- `cargo test --manifest-path frontend\Cargo.toml --no-fail-fast`: 99 passed, 0 failed, 4 opt-in live-Edge tests ignored (`gpui_lifecycle_tests`: 2 passed; `ui_elevation_tests`: 21 passed).
- `cargo build --manifest-path frontend\Cargo.toml --release --bin global-chat-frontend`: compiled and linked `32,541,696`-byte `global_chat_frontend.exe` (`12/12/2026 01:44:13`), staged to `frontend/target/release/global-chat-frontend.exe.pending` (SHA-256 `F7064A8AAE18FB17AB04C363C6CA214260E35D20A3CD90F3CC90A30E0566D058`) while active desktop locks `.exe`. Isolated 1500ms smoke launch passed (`SMOKE_PID=22524 SMOKE_ALIVE=True`). Live desktop check pending restarting via `.\run_global_chat.bat`. `cargo clippy` not run.

### Layered Frosted Glass Message Composer & Seamless Orbiting Beam (2026-12-12)
- `frontend/src/theme.rs`: Tuned translucent glass and rim tokens (`COMPOSER_TRAY_GLASS`, `COMPOSER_TRAY_RIM`, `COMPOSER_CARD_GLASS`, `COMPOSER_CARD_RIM`, `COMPOSER_CIRCLE_GLASS`, `COMPOSER_CIRCLE_GLASS_HOVER`, `COMPOSER_CIRCLE_RIM`) so `#composer-outer-tray`, `#capsule-input-box`, `#btn-send-capsule`, and `#btn-tray-status-pill` render layered frosted depth without masking the perimeter beam.
- `frontend/src/components/composer.rs`: Restored `rounded(px(20.0))` tray and `rounded(px(17.0))` capsule radii plus circular (`rounded_full`) send and status pill controls. Added `composer_perimeter_point_and_inward_normal` and replaced tick-prone overlapping `PathBuilder::stroke` segments in `paint_composer_iridescent_rim` with seamless closed `PathBuilder::fill` quad ribbons (`paint_ribbon`: `inset = 0.5px`, `4.0px` bloom + `1.7px` core, 36/44 segments, `BEAM_FRAC = 0.34`, `3600ms` clockwise repeat, palette-harmonized electric-blue/accent/highlight stops inside `[0.5, bw - 0.5] x [0.5, bh - 0.5]`).
- `frontend/tests/ui_elevation_tests.rs`: Extended composer perimeter unit test with 32-step inward-normal unit-length and interior-bounds assertions (`ui_elevation_tests`: `21 passed; 0 failed`).
- Verification: `cargo test --manifest-path frontend\Cargo.toml --no-fail-fast` -> `99 passed, 0 failed, 4 ignored`; `--release` binary (`32,536,576` bytes, `12/12/2026 01:59:22`) staged to `frontend/target/release/global-chat-frontend.exe.pending` (SHA-256 `C5E143570EC59A18F0D0CC70E22FCC4B9753268B827E1527F9CC1F0AD01D8684`); isolated 1500ms smoke launch passed (`SMOKE_PID=17732 SMOKE_ALIVE=True`). Live desktop visual check pending closing active instance and relaunching `.\run_global_chat.bat`. `cargo clippy` not run.

### Minimal Workspace Dropdown (`Harness` / `Chat room`) & Agent Harness Canvas (2026-12-12)
- `frontend/src/types.rs`, `frontend/src/persistence.rs`, `frontend/src/state.rs`, `frontend/src/actions.rs`: Added persisted `WorkspaceMode` (`Harness`, `#[default] ChatRoom`), `set_workspace_mode`, and room-switch auto-return to `ChatRoom`; centered chrome/body switch cleanly to `render_harness_workspace` while hiding the Chat room right inspector in `Harness` mode.
- `frontend/src/components/overlays.rs`: Simplified `#deferred-workspace-menu` to contain only `Harness` (`ws-mode-harness`) and `Chat room` (`ws-mode-chat-room`) with active highlight + trailing checkmark, removing `"Workspace: Suwon si"`, room jump items, `+ Create New Space`, `Workspace Settings`, and `Motion: Smooth (Reduce)`.
- `frontend/src/components/harness.rs`, `frontend/src/components/header.rs`, `frontend/src/components/sidebar.rs`: Added minimal theme-tokenized `#harness-workspace-canvas` (`"Agent Harness"`, status pill, `#btn-harness-back-to-chat`), simplified top bar in `Harness` mode (keeping theme/palette + Windows caption controls), and ensured `New conversation` returns to `ChatRoom`.
- `frontend/tests/ui_elevation_tests.rs`, `frontend/tests/gpui_lifecycle_tests.rs`: Verified `WorkspaceMode` labels/legacy default/JSON roundtrip and GPUI real-window draw across open menu, `Harness` mode, and `ChatRoom` mode (`100 passed, 0 failed, 4 ignored` via `task-1429`; `--release` `32,540,160`-byte binary `12/12/2026 02:48:00` staged to `.pending` SHA-256 `CAAF16FE6D1A8FD9CE6075D1C36FC3926923A4CC262C4A813B7CE86948C3BA00`; 1500ms smoke `SMOKE_PID=6148 SMOKE_ALIVE=True`). Live desktop check pending restarting via `.\run_global_chat.bat`. `cargo clippy` not run.

### Refined 68px Workspace Header & `# Launch room` Title Bar Polish (2026-12-12)
- `frontend/src/theme.rs`: Increased `HEADER_HEIGHT` from `54.0` to `68.0` and added `WORKSPACE_ICON_BG()` (`0x8ca5ba` on Dark / `0x4b6379` on Light), `WORKSPACE_ICON_BORDER()`, and `WORKSPACE_ICON_INK()` (`0x11161c` Dark / `0xffffff` Light) so the header retains existing `BG_SIDEBAR_LEFT()` / `BG_CANVAS()` / `PANEL_HAIRLINE()` surface continuity while eliminating loud purple from the workspace emblem.
- `frontend/src/components/sidebar.rs` & `frontend/src/components/header.rs`: Upgraded `"S"` badge to `34x34px` `rounded(px(9.0))` with `14.5px` semibold monogram, refined `"Suwon si"` (`14px semibold` + `11px` chevron at `gap_1()`), `"Humans + AI workspace"` (`11.5px` `INK_MUTED()` with `2.5px` gap), `gap_3()` icon spacing, `28x28px` right-edge collapse button (`14px` `chevron_left`), and centered `15px semibold` `# Launch room` / `Harness` headings (`pl_6().pr_4()`, `gap_2()`), with subtle `BG_ROW_HOVER()` states and no extra decorative chrome.
- `frontend/tests/ui_elevation_tests.rs`: Updated `HEADER_HEIGHT` bounds check to `(68.0..=72.0)` and added `WORKSPACE_ICON_*` contrast (`>= 4.5`) and `#8CA5BA` assertions.
- Verification: `cargo test --manifest-path frontend\Cargo.toml --no-fail-fast` (`task-1487`, `BypassSandbox: true`) -> `100 passed, 0 failed, 4 ignored` (`gpui_lifecycle_tests` `2/2`, `ui_elevation_tests` `22/22`); `--release` binary (`32,541,696` bytes, `12/12/2026 02:57:48`) staged to `frontend/target/release/global-chat-frontend.exe.pending` (SHA-256 `A1155D2879F88883330F6BE9132D4F4179BF4BE19B44C10CF523D19E85754904`); isolated 1500ms smoke launch passed (`SMOKE_PID=4672 SMOKE_ALIVE=True`). Live desktop check pending restarting via `.\run_global_chat.bat`. `cargo clippy` not run.

### Minimal Social-Style 60px Header Redesign (Instagram / TikTok Inspired, 2026-12-12)
- `frontend/src/icons.rs`, `frontend/src/theme.rs`: Added `"hash"` SVG icon, tuned compact `HEADER_HEIGHT = 60.0`, and lowered `"S"` avatar fill prominence (`WORKSPACE_ICON_BG`: `0x22262e` dark / `0xf1f3f5` light, `#8CA5BA` steel monogram `WORKSPACE_ICON_INK`) so `"Suwon si"` leads visually.
- `frontend/src/components/sidebar.rs`: Removed boxed card border and oversized padding on `#btn-brand-header`; switched `"S"` badge to flat `32x32px` `.rounded_full()`, `"Suwon si"` to `15px` `FontWeight::MEDIUM` + `12px` chevron, `"Humans + AI workspace"` to `12px` regular, trimmed left-header spacing (`143px` budget at `240px` sidebar width) so `"Humans + AI workspace"` never truncates, and converted `#btn-left-sidebar-collapse` / `#btn-rail-expand` to clean `26px`/`28px` circular buttons with `15px` chevrons.
- `frontend/src/components/header.rs`: Replaced font `#`/`@` prefix with `16px` `"hash"` / `"mention"` SVG beside `15.5px` semibold room title (`16px` `layers` + `15.5px` in Harness mode) and updated header controls to flat `30px` circular hover targets with `15.5px` icons.
- `frontend/tests/ui_elevation_tests.rs`, `frontend/tests/gpui_lifecycle_tests.rs`: Added `"hash"` SVG validation, updated `HEADER_HEIGHT` (`56.0..=64.0`) + `WORKSPACE_ICON_*` contrast (`>= 4.5`) tests, and verified `"Humans + AI workspace"` `shape_text` pixel width fits cleanly inside `workspace_btn_bounds` (`100 passed, 0 failed, 4 ignored` via `task-1548`; `--release` `32,534,016`-byte binary `12/12/2026 03:17:34` staged to `.pending` SHA-256 `9322AC7D65E1064138C8ED431795AC8E2E409D145B341AD9EF81461E1AA9A672`; 1500ms smoke `SMOKE_PID=8964 SMOKE_ALIVE=True`). Live desktop check pending restarting via `.\run_global_chat.bat`. `cargo clippy` not run.

### Pure Typographic `Suwon si` Wordmark Header (2026-12-12)
- `frontend/src/components/sidebar.rs` (`render_left_chrome_slot`): Removed the circular `"S"` monogram badge and rendered `"Suwon si"` directly as a clean sans wordmark (`17.5px`, `FontWeight::SEMIBOLD`, `INK_PRIMARY()`, flat transparent trigger) with `12px` `chevron_down` and `12px` `"Humans + AI workspace"`, alongside circular `26px`/`28px` collapse/expand chevron buttons.
- `frontend/src/theme.rs`, `frontend/tests/ui_elevation_tests.rs`, `frontend/tests/gpui_lifecycle_tests.rs`: Removed dead `WORKSPACE_ICON_*` tokens and assertions and updated `avail_sub_w` check (`ws_bounds.size.width - 12.0`).
- Verification: `cargo test --manifest-path frontend\Cargo.toml --no-fail-fast` (`task-1591`, `BypassSandbox: true`) -> `100 passed, 0 failed, 4 ignored` (`gpui_lifecycle_tests` `2/2`, `ui_elevation_tests` `22/22`); `--release` binary (`32,525,824` bytes, `12/12/2026 03:32:28`) staged to `frontend/target/release/global-chat-frontend.exe.pending` (SHA-256 `66B2FBB3DED2CD07A7B6175AB20F2227E12F0C4EE663C57C2520FEA1BBD122D1`); 1500ms smoke launch passed (`SMOKE_PID=3908 SMOKE_ALIVE=True`). Live desktop check pending restarting via `.\run_global_chat.bat`. `cargo clippy` not run.

### Glassmorphic Sidebars, Smooth Sliding Open/Close & Responsive Overlay Drawers (2026-12-12)
- `frontend/src/theme.rs`, `frontend/src/types.rs`, `frontend/src/state.rs`: Added dark-glass sidebar surface tokens (`SIDEBAR_LEFT_GLASS`, `SIDEBAR_RIGHT_GLASS`, `SIDEBAR_SURFACE_SOFT`, `SIDEBAR_SURFACE_HOVER`, `SIDEBAR_GLASS_RIM`, `SIDEBAR_SEPARATOR`, `DRAWER_BACKDROP`), `sidebar_edge_shadow`, `SIDEBAR_SLIDE_MS` (`300ms`) & `SECTION_EXPAND_MS` (`240ms`) cubic-bezier curve (`0.22, 1.0, 0.36, 1.0`), `SidebarSlideState`, `with_section_reveal`, and `can_dock_sidebars` responsive breakpoints. (`gpui 0.2.2` lacks per-element CSS backdrop blur, so frosted depth uses layered translucent rgba fills, neutral hairlines, and directional shadows.)
- `frontend/src/components/sidebar.rs`, `frontend/src/components/header.rs`, `frontend/src/components/right_sidebar.rs`, `frontend/src/components/room_activity.rs`, `frontend/src/actions.rs`, `frontend/src/key_handler.rs`: Wired independent left/right horizontal+opacity sliding transitions (synced chrome + pinned Windows caption controls), collapsible section reveals, small-screen overlay drawers (`#sidebar-drawer-layer`) with click/Escape dismissal, and `#hdr-collapse-sc` flex truncation so `[gear]`, `[Newest v]`, and `[+]` stay aligned inside `SHARED CONTEXT`.
- `frontend/tests/ui_elevation_tests.rs`, `frontend/tests/gpui_lifecycle_tests.rs`: Added unit checks for `sidebar_smooth_ease`, `SidebarSlideState`, dock/overlay breakpoints, and frosted-glass contrast across all themes & palettes plus live GPUI window draw checks across sidebar toggles, icon rail, and narrow `500x700` drawers.
- Verification: `cargo test --manifest-path frontend\Cargo.toml --no-fail-fast` (`task-1836`, `BypassSandbox: true`) -> `101 passed, 0 failed, 4 ignored` (`gpui_lifecycle_tests` `2/2`, `ui_elevation_tests` `23/23`); `--release` binary (`32,602,624` bytes, `2026-12-12T12:30:45.0884003+05:30`) staged to `frontend/target/release/global-chat-frontend.exe.pending` (SHA-256 `677D30BFC483300950948D39124116D3EF19EE59E627FFE7ED49A6CE332616E1`); 1500ms smoke launch (`da3d9fdf314ce9ee\out\global_chat_frontend.exe`) passed (`SMOKE_PID=33280 SMOKE_ALIVE=True`). Live desktop check pending restarting via `.\run_global_chat.bat`. `cargo clippy` not run.

### Minimal Centered Empty-Room Hero & 4 Quick-Action Starter Pills (2026-12-12)
- `frontend/src/icons.rs`: Added `"sparkles_cluster"` and `"compare"` monochrome SVG icons.
- `frontend/src/components/messages.rs`: Replaced `#empty-room-hero`'s top room/AI count pill, `@Agent`/`@everyone` row, secondary starter pills, and `Prompt library` chip with a clean centered `28px` bold heading (`"Your AI team, working together."`), centered subtitle (`hero_desc`), and 4 rounded-full glass starter pills (`Summarize`, `Research`, `Code Review`, `Compare Responses`) using `SIDEBAR_SURFACE_SOFT()` / `SIDEBAR_GLASS_RIM()` / `SIDEBAR_SURFACE_HOVER()` and `apply_starter_prompt`.
- `frontend/tests/ui_elevation_tests.rs`: Covered `"sparkles_cluster"` and `"compare"` in `embedded_monochrome_svg_icons_load_valid_svg`.
- Verification: `cargo test --manifest-path frontend\Cargo.toml --no-fail-fast` (`task-1902`, `BypassSandbox: true`) -> `101 passed, 0 failed, 4 ignored` (`gpui_lifecycle_tests` `2/2`, `ui_elevation_tests` `23/23`); `--release` binary (`32,553,984` bytes, `2026-12-12T12:50:45.3603930+05:30`) staged to `frontend/target/release/global-chat-frontend.exe.pending` (SHA-256 `7961AB64C44A66A9728DC13FE16CA05A518289514A7F5D818D6006973BA11051`); 1500ms smoke launch (`da3d9fdf314ce9ee\out\global_chat_frontend.exe`) passed (`SMOKE_PID=24980 SMOKE_ALIVE=True`). Live desktop check pending restarting via `.\run_global_chat.bat`. `cargo clippy` not run.

### Room Title Header with Circular Emblem & Member-Count Subtitle (2026-12-12)
- `frontend/src/icons.rs`: Added `"rocket"` monochrome SVG icon.
- `frontend/src/components/header.rs` (`render_window_chrome_bar`): Updated center room title block to render a `32x32` circular emblem (`avatar_path` image or `ACCENT_SOFT_BG()`/`SIDEBAR_GLASS_RIM()` circle with `"rocket"` for Launch room, `"mention"` for DMs, or `"hash"` otherwise in `ACCENT_INK()`) beside the two-line `# Launch room` title (`ACCENT_INK()` `#` prefix + `14.5px` semibold `INK_PRIMARY()`) and dynamic `N members` subtitle (`INK_MUTED()`).
- `frontend/tests/ui_elevation_tests.rs`: Added `"rocket"` to `embedded_monochrome_svg_icons_load_valid_svg`.
- Verification: `cargo test --manifest-path frontend\Cargo.toml --no-fail-fast` (`task-1953`, `BypassSandbox: true`) -> `101 passed, 0 failed, 4 ignored` (`gpui_lifecycle_tests` `2/2`, `ui_elevation_tests` `23/23`); `--release` binary (`32,558,592` bytes, `2026-12-12T13:11:28.7085744+05:30`) staged to `frontend/target/release/global-chat-frontend.exe.pending` (SHA-256 `D3EE649BFB86BAB857787BF2C36697F610D0D9900437192D3011A256A65FF2FF`); 1500ms smoke launch (`da3d9fdf314ce9ee\out\global_chat_frontend.exe`) passed (`SMOKE_PID=34304 SMOKE_ALIVE=True`). Live desktop check pending restarting via `.\run_global_chat.bat`. `cargo clippy` not run.

### UI enhancement integration with automatic agent replies

The same invite panel still exposes MCP reconnect and managed execution
for the supported local agents. The PR's theme matching applies to its
active invite tab and primary MCP action. The active room's **…** menu
includes **Stop all agents and tools**. Role settings are marked as local
preferences. Shared Context file controls show inclusion in desktop
agent prompts. If the room changes during folder selection or scanning,
Common asks the operator to select the files again in the intended room.
The native GPUI window and UI contracts passed. No new screenshot was captured.

### Solo Harness and Chat room mode separation (2026-12-13)

The top-left **Suwon si** menu opens **Chat room** or **Harness**. Solo
Harness has its own navigation, composer, recent sessions, and details
panel. Chat room has its own room controls and shortcuts.

In **Providers**, use **Add provider** to save an endpoint, API format,
model IDs, and optional saved credential name. In **Agents**, use **Add
agent** to save an optional profile with its own model and instructions.
**New session** opens the centered composer in Standard mode. **Start session**
opens a fresh session. Select a saved session from the sidebar to read
its **Conversation**, review actual run status and timing in **Activity**,
or send a follow-up through **Continue session**. **Details** shows the
selected run and its session ID. **Stop this run** stops the active run
for that agent. **Refresh** reloads the saved records. Compact windows
have a **Sessions** button and show details inline.

The Windows release launched against an isolated backend with synthetic
sessions. See the F29 session workspace record for verification results
and visual evidence status.

### Harness reference layout (2026-12-13)

Harness uses a compact title bar, a collapsible workspace rail, and a
centered composer in the new-session view. The rail groups saved sessions
by workspace and shows their latest activity. Use its search icon to find
a session and its plus icon to choose and save a folder in the native
picker. The workspace menu above the composer also offers **Add workspace**.

The workspace and mode selectors open beneath their buttons. Standard
mode starts with **Default workspace**. The model settings open above
the toolbar and offer a searchable list grouped by enabled provider.
If only one configured model is available, the composer selects it
automatically. User selections persist across launches. The mode
menu offers saved agent profiles for the selected workspace. The
composer plus menu opens provider and agent settings or copies the
conversation from an open session. The arrow and Ctrl+Enter send the
prompt when a model is selected.

The top-right tools button opens the Start panel. Ctrl+Alt+B also opens
it while the composer has focus. Workspace
files opens the current folder in File Explorer. New terminal opens a
Windows shell in that folder. Browser takes an HTTP or HTTPS address
and opens it in the system browser. More tools links to Providers,
Agents, and Run history.

Conversation and Activity appear under the session title. Activity
offers duration and turn views, search, and a selected-run inspector.
Run history shows private runs across workspaces. The session menu
copies the conversation as Markdown, the session ID, or the workspace
path. The workspace-write indicator reflects the built-in engine policy.
