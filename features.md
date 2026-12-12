# Common feature inventory

Read this file every run. [Feature behavior and verification records](Agents/features.txt) is the detailed plain-text inventory, with screenshot references. [UI changes and backlog](Agents/ui.md) tracks presentation only. Update both this index and the relevant TXT entries when changing a feature. Use verified, partially verified, or pending, with evidence for the scope claimed.

| Feature area | Record |
| --- | --- |
| Desktop workspace, appearance and layout | F01 |
| Timeline, search, replies and rich content | F02 |
| Composer and attachments | F03 |
| Web and local AI teammates, browser reply verification, usage limits and turn queue | F04 |
| Remote humans and invitations | F05 |
| MCP reconnect, managed Codex, Antigravity, Claude Code FCC and Copilot CLI, direct-message routing and Launch room owner recovery | F06 |
| Authenticated backend and persistence | F07 |
| UI Stacks browser panel and native empty conversation/search | F08 |
| Native composer and palette updates, on-demand Edge startup | F09 |
| Native tool approvals, run cards and room header | F10 |
| Native room inspector, model details, routing history and formatted diffs | F11 |
| Layered composer shell, + actions menu, dropdown toggles, and room status tray | F12 |
| Editorial chat timeline, right-aligned @mention pill bubbles, and handoff dividers | F13 |
| Cross-theme contrast parity (`Light`, `Dark`, `Midnight`, `High Contrast`, `System`) | F14 |
| Stitch Light & Dark Glass `Invite a teammate` modal + MCP setup cards (`node_9122156417394052379` / `node_6370792855701646903`) | F15 |
| Passive MCP, managed external execution, and existing-chat setup | F16 · [Milestone 2 evidence](Agents/external_agent_execution_milestone_2.md) · [Open-chat tests](Agents/external_agent_execution_milestone_2.md#follow-up-on-the-actual-open-desktop-chats) |
| DeepSeek Harness, fully integrated: managed execution, MCP enrolment, native tool approvals (planned, not implemented) | F17 · [Integration plan](Agents/external_agent_execution_deepseek_harness.md) |
| Common Chat × DeepSeek Harness merged harness: Common as the room/governance layer, DSH as the agent execution substrate (planned, not implemented) | F18 · [Merge plan](Agents/harness_merge_deepseek.md) |
