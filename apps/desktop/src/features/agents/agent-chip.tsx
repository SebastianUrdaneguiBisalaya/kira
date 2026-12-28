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

/**
 * An agent CLI, dimmed while it is being checked or when it is not installed, and any control for
 * it.
 */
export function AgentChip({
  agent,
  checking = false,
  children,
}: {
  agent: AgentCli;
  checking?: boolean;
  children?: ReactNode;
}) {
  const t = useText();
  const icons = agentIcons[agent.id];
  const ready = agent.installed && !checking;
  let status: MessageKey = agent.installed
    ? "onboarding.agents.installed"
    : "onboarding.agents.missing";
  if (checking) {
    status = "onboarding.loading";
  }
  return (
    <li
      className={`flex h-9 items-center gap-2 rounded-lg border border-border px-3 text-sm transition-opacity ${
        ready ? "" : "opacity-50"
      }`}
    >
      {icons && <AgentIcon light={icons.light} dark={icons.dark} />}
      <span>{agent.name}</span>
      {/* As wide with any status, so the chips do not move when it changes. */}
      <Badge variant={ready ? "secondary" : "outline"} className="min-w-24">
        {t(status)}
      </Badge>
      {children}
    </li>
  );
}
