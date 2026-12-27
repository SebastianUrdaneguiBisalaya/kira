import { ClaudeAI, GoogleAntigravity, OpenAIDark, OpenCodeDark } from "@ridemountainpig/svgl-react";

import type { Agent } from "./sample-data";
import type { AgentIcon } from "./task-card";

/** How the window names each agent, and its logo. */
export const agents: Record<Agent, { name: string; Icon: AgentIcon }> = {
  claude: { name: "Claude Code", Icon: ClaudeAI },
  codex: { name: "Codex", Icon: OpenAIDark },
  antigravity: { name: "Antigravity CLI", Icon: GoogleAntigravity },
  opencode: { name: "OpenCode", Icon: OpenCodeDark },
};
