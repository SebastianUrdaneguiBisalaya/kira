import {
  ChartColumnIcon,
  CircleQuestionMarkIcon,
  PanelBottomIcon,
  PanelLeftIcon,
  PanelRightIcon,
  SettingsIcon,
} from "lucide-react";

import { KiraMark } from "#components/kira-mark";
import { Button } from "@kira/ui/components/button";

import { session } from "./sample-data";
import type { Scene } from "./window-frame";

const actions = [
  { label: "Statistics", Icon: ChartColumnIcon },
  { label: "Settings", Icon: SettingsIcon },
  { label: "Toggle terminal", Icon: PanelBottomIcon },
  { label: "Show or hide the panel", Icon: PanelRightIcon },
  { label: "Shortcuts", Icon: CircleQuestionMarkIcon },
];

export function MenuBar({ compact, scene }: { compact: boolean; scene: Scene }) {
  const onStatistics = scene === "statistics";
  return (
    <header className="grid h-10 shrink-0 grid-cols-[1fr_auto_1fr] items-center gap-2 border-b px-2">
      <div className="flex items-center gap-1">
        <Button variant="ghost" size="icon-sm" aria-label="Show or hide the sidebar">
          <PanelLeftIcon />
        </Button>
        <KiraMark className="size-4" />
        <span className="font-heading text-sm font-semibold">Kira</span>
      </div>
      <span className="truncate text-sm font-medium">
        {onStatistics ? "Statistics" : session.title}
      </span>
      <div className="flex items-center justify-end gap-1">
        {(compact ? actions.slice(0, 2) : actions).map(({ label, Icon }) => (
          <Button
            key={label}
            variant="ghost"
            size="icon-sm"
            aria-label={label}
            className={onStatistics && label === "Statistics" ? "bg-muted" : undefined}
          >
            <Icon />
          </Button>
        ))}
      </div>
    </header>
  );
}
