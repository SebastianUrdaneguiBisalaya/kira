import { useEffect, useMemo } from "react";

import {
  AlertDialog,
  AlertDialogAction,
  AlertDialogCancel,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
  AlertDialogTrigger,
} from "@kira/ui/components/alert-dialog";
import { Button } from "@kira/ui/components/button";
import { Progress } from "@kira/ui/components/progress";

import { useDictationModel } from "../../dictation/store";
import { useText } from "../../preferences/store";
import { SettingRow } from "../setting-row";

const megabytes = (bytes: number) => Math.round(bytes / 1_000_000);

/** The dictation model: its state and the actions it allows (download, cancel, delete). */
export function DictationModelRow() {
  const t = useText();
  const status = useDictationModel((state) => state.status);
  const progress = useDictationModel((state) => state.progress);
  const failed = useDictationModel((state) => state.failed);
  const refresh = useDictationModel((state) => state.refresh);
  const download = useDictationModel((state) => state.download);
  const cancel = useDictationModel((state) => state.cancel);
  const remove = useDictationModel((state) => state.remove);

  useEffect(() => {
    void refresh();
  }, [refresh]);

  const percent = useMemo(
    () => (progress && progress.total > 0 ? (progress.downloaded / progress.total) * 100 : null),
    [progress],
  );
  const size = status ? megabytes(status.size) : 0;

  let control = null;
  if (progress) {
    control = (
      <div className="flex w-56 items-center gap-2">
        <Progress
          value={percent}
          aria-label={t("settings.dictation.model.downloading")}
          className="flex-1"
        />
        <span className="w-9 text-right text-xs text-muted-foreground">
          {percent === null ? "…" : `${Math.round(percent)}%`}
        </span>
        <Button variant="outline" size="sm" onClick={() => void cancel()}>
          {t("settings.dictation.model.cancel")}
        </Button>
      </div>
    );
  } else if (status?.installed) {
    control = (
      <AlertDialog>
        <AlertDialogTrigger render={<Button variant="outline" size="sm" />}>
          {t("settings.dictation.model.delete")}
        </AlertDialogTrigger>
        <AlertDialogContent>
          <AlertDialogHeader>
            <AlertDialogTitle>{t("settings.dictation.model.delete.title")}</AlertDialogTitle>
            <AlertDialogDescription>
              {t("settings.dictation.model.delete.description", { size })}
            </AlertDialogDescription>
          </AlertDialogHeader>
          <AlertDialogFooter>
            <AlertDialogCancel>{t("session.cancel")}</AlertDialogCancel>
            <AlertDialogAction variant="destructive" onClick={() => void remove()}>
              {t("settings.dictation.model.delete.confirm")}
            </AlertDialogAction>
          </AlertDialogFooter>
        </AlertDialogContent>
      </AlertDialog>
    );
  } else if (status) {
    control = (
      <Button size="sm" onClick={() => void download()}>
        {t("settings.dictation.model.download", { size })}
      </Button>
    );
  }

  return (
    <SettingRow
      title={t("settings.dictation.model")}
      description={
        failed ||
        (status?.installed
          ? t("settings.dictation.model.installed", { size })
          : t("settings.dictation.model.hint"))
      }
    >
      {control}
    </SettingRow>
  );
}
