import { ActivityIcon, FolderIcon, GitBranchIcon } from "lucide-react";

import { agents } from "./agents";
import { limits, session } from "./sample-data";

/** Where the open session works on the left; the weekly limit of each agent and the running sessions on the right. */
export function StatusBar({ narrow, running }: { narrow: boolean; running: number }) {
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
        <span className="flex items-center gap-4 tabular-nums">
          {limits.map(({ agent, used }) => {
            const { name, Icon } = agents[agent];
            return (
              <span key={agent} className="flex items-center gap-1.5">
                <Icon aria-hidden="true" />
                <span className="sr-only">{name} weekly limit</span>
                {used}%
              </span>
            );
          })}
        </span>
        <span className="flex items-center gap-1.5 text-success">
          <ActivityIcon />
          {running} sessions running
        </span>
      </div>
    </footer>
  );
}
