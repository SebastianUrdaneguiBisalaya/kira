import { CloudUploadIcon } from "lucide-react";
import { useCallback, useState } from "react";

import { UploadDialog } from "#components/upload-preview";
import { git } from "@kira/ipc";
import { Button } from "@kira/ui/components/button";

import { useText } from "../preferences/store";
import { refreshStatus, useLive } from "../sessions/live";

/**
 * Publishes the branch, or pushes its new commits. Shown only when there is something to upload:
 * the branch has commits and no upstream yet, or is ahead of it. It never forces.
 */
export function PushRow({ dir }: { dir: string }) {
  const t = useText();
  const branch = useLive((state) => state.branch);
  const hasCommits = useLive((state) => state.hasCommits);
  const upstream = useLive((state) => state.upstream);
  const ahead = useLive((state) => state.ahead);
  const behind = useLive((state) => state.behind);
  const [busy, setBusy] = useState(false);
  const [failed, setFailed] = useState(false);
  const [previewing, setPreviewing] = useState(false);

  const push = useCallback(async () => {
    setBusy(true);
    setFailed(false);
    try {
      await git.publish(dir);
      await refreshStatus(dir);
    } catch (error) {
      console.error(error);
      setFailed(true);
    } finally {
      setBusy(false);
    }
  }, [dir]);

  const closePreview = useCallback(() => setPreviewing(false), []);
  const published = useCallback(async () => {
    setPreviewing(false);
    await refreshStatus(dir);
  }, [dir]);

  const publish = upstream === null;
  const offered = branch !== null && hasCommits && (publish || ahead > 0);
  if (!offered && behind === 0) {
    return null;
  }
  return (
    <div className="flex flex-col gap-2">
      {behind > 0 && (
        <p className="text-xs text-muted-foreground">{t("panel.push.behind", { count: behind })}</p>
      )}
      {offered && (
        <Button
          variant="outline"
          size="sm"
          disabled={busy}
          onClick={() => (publish ? setPreviewing(true) : void push())}
        >
          <CloudUploadIcon />
          {publish ? t("panel.push.publish") : t("panel.push.ahead", { count: ahead })}
        </Button>
      )}
      <UploadDialog dir={dir} open={previewing} onClose={closePreview} onPublished={published} />
      {failed && (
        <p role="alert" className="text-xs text-destructive">
          {t("panel.push.failed")}
        </p>
      )}
    </div>
  );
}
