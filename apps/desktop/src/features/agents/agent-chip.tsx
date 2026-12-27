import {
  ClaudeCode,
  CodexDark,
  CodexLight,
  GoogleAntigravity,
  OpenCodeDark,
  OpenCodeLight,
} from "@ridemountainpig/svgl-react";
import type { ComponentType, ReactNode, SVGProps } from "react";

import type { MessageKey } from "@kira/i18n";
import type { AgentCli } from "@kira/ipc";
import { Badge } from "@kira/ui/components/badge";

import { useText } from "../preferences/store";

type Icon = ComponentType<SVGProps<SVGSVGElement>>;

/** Each provider's icon for light and dark backgrounds. */
const agentIcons: Record<string, { light: Icon; dark: Icon }> = {
  claude: { light: ClaudeCode, dark: ClaudeCode },
  codex: { light: CodexLight, dark: CodexDark },
  opencode: { light: OpenCodeLight, dark: OpenCodeDark },
  antigravity: { light: GoogleAntigravity, dark: GoogleAntigravity },
};

/**
 * The icon that suits the theme. One that suits both is drawn once: its masks are found by id, and
 * a hidden copy with the same ids would leave the visible one blank.
 */
function AgentIcon({ light: Light, dark: Dark }: { light: Icon; dark: Icon }) {
  if (Light === Dark) {
    return <Light aria-hidden="true" className="size-4" />;
  }
  return (
    <>
      <Light aria-hidden="true" className="size-4 dark:hidden" />
      <Dark aria-hidden="true" className="hidden size-4 dark:block" />
    </>
  );
}

/** An agent CLI, dimmed when it cannot be used yet, and any control for it. */
export function AgentChip({ agent, children }: { agent: AgentCli; children?: ReactNode }) {
  const t = useText();
  const icons = agentIcons[agent.id];
  const status: MessageKey = !agent.supported
    ? "onboarding.agents.comingSoon"
    : agent.installed
      ? "onboarding.agents.installed"
      : "onboarding.agents.missing";
  return (
    <li
      className={`flex h-9 items-center gap-2 rounded-lg border border-border px-3 text-sm ${
        agent.supported && agent.installed ? "" : "opacity-50"
      }`}
    >
      {icons && <AgentIcon light={icons.light} dark={icons.dark} />}
      <span>{agent.name}</span>
      <Badge variant={agent.supported && agent.installed ? "secondary" : "outline"}>
        {t(status)}
      </Badge>
      {children}
    </li>
  );
}
