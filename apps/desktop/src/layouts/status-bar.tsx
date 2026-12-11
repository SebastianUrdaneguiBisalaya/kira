import {
  ActivityIcon,
  ArrowDownUpIcon,
  CircleDollarSignIcon,
  FolderIcon,
  GitBranchIcon,
} from "lucide-react";
import type { ReactNode } from "react";

import { useText } from "../features/preferences/store";

const tones = { warning: "text-warning", success: "text-success" };

/** One item of the bar: its icon and a muted text, so an empty bar keeps its shape. */
function Item({
  icon,
  tone,
  children,
}: {
  icon: ReactNode;
  /** A color for an item that has a value; muted otherwise. */
  tone?: "warning" | "success";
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

/** The bar at the bottom: where the session works on the left, its usage and the running sessions on the right. */
export function StatusBar({
  cost,
  running = 0,
}: {
  /** The session cost, already formatted. Orange once there is one. */
  cost?: string | null;
  /** Sessions running in total. Green while there are some. */
  running?: number;
}) {
  const t = useText();
  // Nothing is selected yet: the other items show their empty text. Their values come with the sessions.
  return (
    <footer className="flex h-7 shrink-0 items-center justify-between gap-4 border-t px-3 text-[11px] text-muted-foreground">
      <div className="flex min-w-0 items-center gap-4">
        <Item icon={<FolderIcon />}>{t("statusBar.noProject")}</Item>
        <Item icon={<GitBranchIcon />}>{t("statusBar.noBranch")}</Item>
      </div>
      <div className="flex min-w-0 items-center gap-4">
        <Item icon={<ArrowDownUpIcon />}>{t("statusBar.noUsage")}</Item>
        <Item icon={<CircleDollarSignIcon />} tone={cost ? "warning" : undefined}>
          {cost ?? t("statusBar.noCost")}
        </Item>
        <Item icon={<ActivityIcon />} tone={running > 0 ? "success" : undefined}>
          {running > 0 ? t("statusBar.running", { count: running }) : t("statusBar.noSessions")}
        </Item>
      </div>
    </footer>
  );
}
