import { ActivityIcon, FolderIcon, GitBranchIcon } from "lucide-react";

import { Progress } from "@kira/ui/components/progress";

import { limits, session } from "./sample-data";

/** Where the open session works on the left; the account's limits and running sessions on the right. */
export function StatusBar({ narrow }: { narrow: boolean }) {
  return (
    <footer
      data-part="status-bar"
      className="flex h-7 shrink-0 items-center justify-between gap-4 border-t px-3 text-2xs whitespace-nowrap text-muted-foreground [&_svg]:size-3.5 [&_svg]:shrink-0"
    >
      {!narrow && (
        <div className="flex min-w-0 items-center gap-4">
          <span className="flex items-center gap-1.5">
            <FolderIcon />
            ~/code/acme-store
          </span>
          <span className="flex min-w-0 items-center gap-1.5">
            <GitBranchIcon />
            <span className="truncate">{session.branch}</span>
          </span>
        </div>
      )}
      <div className={`flex items-center gap-4 ${narrow ? "w-full justify-between" : ""}`}>
        {limits.map((limit) => (
          <span key={limit.window} className="flex items-center gap-1.5 tabular-nums">
            <span>{limit.window}</span>
            <Progress
              value={limit.percent}
              className={narrow ? "w-12" : "w-20"}
              aria-label={`${limit.window} limit`}
            />
            <span>{limit.percent}%</span>
          </span>
        ))}
        <span className="flex items-center gap-1.5 text-success">
          <ActivityIcon />2 sessions running
        </span>
      </div>
    </footer>
  );
}
