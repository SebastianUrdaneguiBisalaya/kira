import { ExternalLinkIcon, FolderIcon, GitBranchIcon } from "lucide-react";
import { useCallback } from "react";

import { editors } from "@kira/ipc";
import { Badge } from "@kira/ui/components/badge";
import { Button } from "@kira/ui/components/button";

import { usePreferences, useText } from "../preferences/store";
import { useLive } from "../sessions/live";
import { PanelSection } from "./section";

/** Where the session works: its folder, its branch, and a button that opens it in the editor. */
export function WorkspaceSection() {
  const t = useText();
  const session = useLive((state) => state.session);
  const project = useLive((state) => state.project);
  const branch = useLive((state) => state.branch);
  const editor = usePreferences((state) => state.saved?.editor ?? null);
  const dir = session?.workingDir ?? null;
  const open = useCallback(() => {
    if (editor && dir) {
      editors.open(editor, dir).catch((error: unknown) => console.error(error));
    }
  }, [editor, dir]);
  if (!session) {
    return null;
  }
  const inWorktree = project !== null && session.workingDir !== project.path;
  return (
    <PanelSection title={t("panel.workspace")}>
      <p className="flex items-start gap-1.5 text-xs break-all">
        <FolderIcon className="mt-0.5 size-3.5 shrink-0 text-muted-foreground" />
        {session.workingDir}
      </p>
      {(branch ?? session.branch) && (
        <p className="flex items-center gap-1.5 text-xs">
          <GitBranchIcon className="size-3.5 shrink-0 text-muted-foreground" />
          <span className="truncate">{branch ?? session.branch}</span>
          {inWorktree && <Badge variant="secondary">{t("chat.header.worktree")}</Badge>}
        </p>
      )}
      {editor && (
        <Button variant="outline" size="sm" className="self-start" onClick={open}>
          <ExternalLinkIcon />
          {t("panel.openEditor")}
        </Button>
      )}
    </PanelSection>
  );
}
