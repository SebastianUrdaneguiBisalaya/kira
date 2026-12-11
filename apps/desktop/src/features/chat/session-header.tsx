import { FolderIcon, GitBranchIcon } from "lucide-react";

import { Badge } from "@kira/ui/components/badge";

import { useText } from "../preferences/store";
import { useLive } from "../sessions/live";
import { StateDot } from "../sidebar/state-dot";

/** Where the open session works: its project, its branch with a worktree badge, and its state. */
export function SessionHeader() {
  const t = useText();
  const session = useLive((state) => state.session);
  const project = useLive((state) => state.project);
  const branch = useLive((state) => state.branch);
  if (!session) {
    return null;
  }
  const inWorktree = project !== null && session.workingDir !== project.path;
  const place = branch ?? session.branch;
  return (
    <div className="flex h-9 shrink-0 items-center gap-3 border-b px-4 text-xs text-muted-foreground">
      <span className="flex items-center gap-1.5">
        <StateDot state={session.state} />
        {t(`sidebar.state.${session.state}`)}
      </span>
      {project && (
        <span className="flex min-w-0 items-center gap-1.5">
          <FolderIcon className="size-3.5 shrink-0" />
          <span className="truncate">{project.name}</span>
        </span>
      )}
      {place && (
        <span className="flex min-w-0 items-center gap-1.5">
          <GitBranchIcon className="size-3.5 shrink-0" />
          <span className="truncate">{place}</span>
          {inWorktree && <Badge variant="secondary">{t("chat.header.worktree")}</Badge>}
        </span>
      )}
    </div>
  );
}
