import { useCallback } from "react";

import { Markdown } from "#components/markdown";
import { Button } from "@kira/ui/components/button";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@kira/ui/components/dialog";
import { Progress, ProgressLabel, ProgressValue } from "@kira/ui/components/progress";

import { useText } from "../preferences/store";
import { useUpdates } from "./store";

/** The announcement of a new version: what changed, the install button and the download progress. */
export function UpdateDialog() {
  const t = useText();
  const open = useUpdates((state) => state.open);
  const available = useUpdates((state) => state.available);
  const progress = useUpdates((state) => state.progress);
  const installError = useUpdates((state) => state.installError);
  const setOpen = useUpdates((state) => state.setOpen);
  const install = useUpdates((state) => state.install);
  const installing = progress !== null;
  // Closing mid-download would hide the only sign that something is happening.
  const onOpenChange = useCallback(
    (next: boolean) => {
      if (!installing) {
        setOpen(next);
      }
    },
    [installing, setOpen],
  );
  const onInstall = useCallback(() => void install(), [install]);
  const percent = progress?.total
    ? Math.min(100, (progress.downloaded / progress.total) * 100)
    : null;

  return (
    <Dialog open={open && available !== null} onOpenChange={onOpenChange}>
      <DialogContent className="sm:max-w-lg" showCloseButton={!installing}>
        <DialogHeader>
          <DialogTitle>{t("updates.title")}</DialogTitle>
          <DialogDescription>
            {t("updates.description", {
              version: available?.version ?? "",
              current: available?.currentVersion ?? "",
            })}
          </DialogDescription>
        </DialogHeader>
        <div className="max-h-72 [scrollbar-gutter:stable] overflow-auto text-sm">
          {available?.notes ? (
            <Markdown text={available.notes} />
          ) : (
            <p className="text-muted-foreground">{t("updates.noNotes")}</p>
          )}
        </div>
        {installing && (
          <Progress value={percent}>
            <ProgressLabel>{t("updates.downloading")}</ProgressLabel>
            <ProgressValue />
          </Progress>
        )}
        {installError && (
          <p role="alert" className="text-sm text-destructive">
            {t(installError === "busy" ? "updates.busy" : "updates.failed")}
          </p>
        )}
        <DialogFooter>
          <Button variant="outline" disabled={installing} onClick={() => setOpen(false)}>
            {t("updates.later")}
          </Button>
          <Button disabled={installing} onClick={onInstall}>
            {t("updates.install")}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
