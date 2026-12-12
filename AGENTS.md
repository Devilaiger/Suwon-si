# Global Chat & Tool-Call System — Agent Entrypoint (`AGENTS.md`)

> **Primary Contract:** This file binds the agent to the **Global Multi-Agent Chat & Tool-Call System** (`C:\Users\Anurag\Desktop\ai\Global chat`).

## MANDATORY AGENT DIRECTIVES (EVERY PROMPT)

### Required for every agent and every run

- Start by reading this file, [features.md](features.md), [correction.md](correction.md), and the linked [plain-text feature records](Agents/features.txt). Read [Agents/ui.md](Agents/ui.md) for UI work. This applies to Codex, Antigravity, Claude Code, and any other agent. Open Common's root as the workspace. If your client cannot load this file automatically, explicitly read it before acting.
- Identify the existing workflows your change touches and establish a baseline. Preserve their behavior and data. Exercise the changed feature and related older paths through their normal entry points. Review your own diff for dead code, cleanup, dependency scope, security regressions, and behavior changes. Remove obsolete code introduced or replaced by the change.
- Run the Windows release build with `cargo build --offline --release --bin global-chat-frontend` from `frontend/` before sending the final response for Common work. If the running desktop locks the executable after Cargo links it, verify the fresh executable, stage it for the launcher, and report the build result.
- Before describing a feature as shipped, record its behavior, usage, verification steps, actual results, and safe screenshot references in `Agents/features.txt`. Update the index in `features.md` and record UI changes in `Agents/ui.md`. Mark missing evidence and failed or unrun checks explicitly. Keep screenshots free of secrets and personal chat data.
- When a human corrects an agent's mistake, add a concise entry to [correction.md](correction.md), fix the underlying issue where applicable, and verify the corrected behavior. Keep this file in the required reading set.

1. **Read Governance Documents:** On **every prompt**, the agent MUST read and adhere to the governance suite in [`Agents/`](file:///C:/Users/Anurag/Desktop/ai/Global%20chat/Agents/):
   * [`Agents/ai_agent_rules_documentation_guide.md`](file:///C:/Users/Anurag/Desktop/ai/Global%20chat/Agents/ai_agent_rules_documentation_guide.md) (`agents.md`)
   * [`Agents/production_architecture_operations_guide.md`](file:///C:/Users/Anurag/Desktop/ai/Global%20chat/Agents/production_architecture_operations_guide.md) (`production.md`)
   * [`Agents/security_policy_documentation_verification_mandate.md`](file:///C:/Users/Anurag/Desktop/ai/Global%20chat/Agents/security_policy_documentation_verification_mandate.md) (`security.md`)
   * [`Agents/database_schema_storage_architecture.md`](file:///C:/Users/Anurag/Desktop/ai/Global%20chat/Agents/database_schema_storage_architecture.md) (`database.md`)
   * [`Agents/global_chat_tool_call_grpc_contract.md`](file:///C:/Users/Anurag/Desktop/ai/Global%20chat/Agents/global_chat_tool_call_grpc_contract.md) (`chat_system.proto`)

2. **Auto-Apply Ponytail Skill:** On **every prompt**, the agent MUST automatically apply the **`ponytail`** skill (Lazy Senior Developer mode):
   * **YAGNI:** Write only minimal code necessary for explicit requests. No speculative abstractions.
   * **Reuse Existing:** Leverage established utilities, schemas, and stdlib before creating new code.
   * **No Unnecessary Dependencies:** Keep the dependency tree lean.
   * **Surgical Edits:** Targeted in-place changes with minimal diffs.
   * **Direct Root-Cause Solutions:** Fix root causes, not symptoms.

3. **GPUI Ground Truth:** Respect GPUI 120 FPS frame budgets, entity lease rules (`RefCell`), `WeakEntity` in callbacks, and virtualized `list()` with `room_seq` cursor pagination.

