import type { ProjectId, SessionId } from "@kira/ipc";
import { Button } from "@kira/ui/components/button";

import { fixChecks } from "../github/fix-checks";
import { text, useText } from "../preferences/store";
import { dismiss, notice } from "./toasts";
import type { Notice } from "./toasts";

interface Failed {
  id: string;
  projectId: ProjectId;
  /** Folder of the project. */
  dir: string;
  number: number;
  title: string;
  view: NonNullable<Notice["action"]>;
  open: (id: SessionId) => void;
}

/** Hands the failed checks to the agent, telling how it goes in the same toast. */
async function fix({ id, projectId, dir, number, title, view, open }: Failed) {
  notice({
    id,
    projectId,
    kind: "info",
    title,
    description: text("notifications.checks.fixing"),
    stays: true,
  });
  try {
    await fixChecks(projectId, dir, number, open);
    dismiss(id);
  } catch (error) {
    console.error(error);
    // The words of GitHub or of the worktree say why it did not work.
    const description = (error as { message?: string } | null)?.message ?? text("panel.pr.failed");
    notice({ id, projectId, kind: "error", title, description, action: view });
  }
}

function FailedChecks({ failed }: { failed: Failed }) {
  const t = useText();
  const view = () => {
    dismiss(failed.id);
    failed.view.onClick();
  };
  return (
    <div className="flex flex-col gap-2 text-xs">
      <p className="text-muted-foreground">{t("notifications.checks.failed")}</p>
      <div className="flex flex-wrap gap-2">
        <Button size="xs" onClick={() => void fix(failed)}>
          {t("github.fix")}
        </Button>
        <Button size="xs" variant="ghost" onClick={view}>
          {failed.view.label}
        </Button>
      </div>
    </div>
  );
}

/** The toast of a pull request whose checks failed. */
export const failedChecks = (failed: Failed): Notice => ({
  id: failed.id,
  projectId: failed.projectId,
  kind: "error",
  title: failed.title,
  description: <FailedChecks failed={failed} />,
});
