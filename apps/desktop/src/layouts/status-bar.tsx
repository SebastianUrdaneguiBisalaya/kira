import {
  ActivityIcon,
  ArrowDownUpIcon,
  CircleDollarSignIcon,
  FolderIcon,
  GitBranchIcon,
} from "lucide-react";
import type { ReactNode } from "react";

import { useText } from "../features/preferences/store";

/** One item of the bar: its icon and a muted text, so an empty bar keeps its shape. */
function Item({ icon, children }: { icon: ReactNode; children: ReactNode }) {
  return (
    <span className="flex items-center gap-1.5 truncate [&_svg]:size-3.5 [&_svg]:shrink-0">
      {icon}
      <span className="truncate">{children}</span>
    </span>
  );
}

/** The bar at the bottom: where the session works on the left, its usage and the running sessions on the right. */
export function StatusBar() {
  const t = useText();
  // Nothing is selected yet: every item shows its empty text. Values come with the sessions.
  return (
    <footer className="flex h-7 shrink-0 items-center justify-between gap-4 border-t px-3 text-[11px] text-muted-foreground">
      <div className="flex min-w-0 items-center gap-4">
        <Item icon={<FolderIcon />}>{t("statusBar.noProject")}</Item>
        <Item icon={<GitBranchIcon />}>{t("statusBar.noBranch")}</Item>
      </div>
      <div className="flex min-w-0 items-center gap-4">
        <Item icon={<ArrowDownUpIcon />}>{t("statusBar.noUsage")}</Item>
        <Item icon={<CircleDollarSignIcon />}>{t("statusBar.noCost")}</Item>
        <Item icon={<ActivityIcon />}>{t("statusBar.noSessions")}</Item>
      </div>
    </footer>
  );
}
