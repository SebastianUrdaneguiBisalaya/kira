import { ActivityIcon, FolderIcon, GitBranchIcon } from "lucide-react";
import type { ReactNode } from "react";

import { AgentLimits } from "../features/limits/agent-limits";
import { useText } from "../features/preferences/store";
import { useLive } from "../features/sessions/live";
import { useSelectedSession } from "../features/sessions/navigation";

const tones = { success: "text-success" };

/** One item of the bar: its icon and a muted text, so an empty bar keeps its shape. */
function Item({
  icon,
  tone,
  children,
}: {
  icon: ReactNode;
  /** A color for an item that has a value; muted otherwise. */
  tone?: "success";
  children: ReactNode;
}) {
  return (
    <span
      className={`flex items-center gap-1.5 truncate [&_svg]:size-3.5 [&_svg]:shrink-0 ${tone ? tones[tone] : ""}`}
    >
      {icon}
      <span className="truncate">{children}</span>
    </span>
  );
}

/** The bar at the bottom: where the open session works on the left, the limits of each agent and the running sessions on the right. */
export function StatusBar() {
  const t = useText();
  const selected = useSelectedSession();
  const project = useLive((state) => state.project);
  const branch = useLive((state) => state.branch);
  const running = useLive((state) => state.running);
  return (
    <footer className="flex h-7 shrink-0 items-center justify-between gap-4 border-t px-3 text-2xs text-muted-foreground">
      <div className="flex min-w-0 items-center gap-4">
        <Item icon={<FolderIcon />}>{project?.path ?? t("statusBar.noProject")}</Item>
        <Item icon={<GitBranchIcon />}>
          {selected && branch ? branch : t("statusBar.noBranch")}
        </Item>
      </div>
      <div className="flex min-w-0 items-center gap-4">
        <AgentLimits />
        <Item icon={<ActivityIcon />} tone={running > 0 ? "success" : undefined}>
          {running > 0 ? t("statusBar.running", { count: running }) : t("statusBar.noSessions")}
        </Item>
      </div>
    </footer>
  );
}
