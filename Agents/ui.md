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
