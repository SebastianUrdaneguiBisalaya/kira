import type { ModelStatus } from "@kira/ipc";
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

import { useDictationModels } from "../../dictation/store";
import { useText } from "../../preferences/store";
import { SettingRow } from "../setting-row";

const megabytes = (bytes: number) => Math.round(bytes / 1_000_000);

/** One dictation model: its state and the actions it allows (download, cancel, delete). */
export function DictationModelRow({ status }: { status: ModelStatus }) {
  const t = useText();
  const { model, installed } = status;
  const progress = useDictationModels((state) =>
    state.download?.model === model ? state.download.progress : null,
  );
  // One download at a time, and none may lose the file the models share.
  const busy = useDictationModels((state) => state.download !== null);
  const failed = useDictationModels((state) =>
    state.failed?.model === model ? state.failed.message : null,
  );
  const start = useDictationModels((state) => state.start);
  const cancel = useDictationModels((state) => state.cancel);
  const remove = useDictationModels((state) => state.remove);

  const percent =
    progress && progress.total > 0 ? (progress.downloaded / progress.total) * 100 : null;
  const size = megabytes(status.size);
  const name = t(`settings.dictation.model.${model}`);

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
  } else if (installed) {
    control = (
      <AlertDialog>
        <AlertDialogTrigger render={<Button variant="outline" size="sm" disabled={busy} />}>
          {t("settings.dictation.model.delete")}
        </AlertDialogTrigger>
        <AlertDialogContent>
          <AlertDialogHeader>
            <AlertDialogTitle>
              {t("settings.dictation.model.delete.title", { name })}
            </AlertDialogTitle>
            <AlertDialogDescription>
              {t("settings.dictation.model.delete.description", { size })}
            </AlertDialogDescription>
          </AlertDialogHeader>
          <AlertDialogFooter>
            <AlertDialogCancel>{t("session.cancel")}</AlertDialogCancel>
            <AlertDialogAction variant="destructive" onClick={() => void remove(model)}>
              {t("settings.dictation.model.delete.confirm")}
            </AlertDialogAction>
          </AlertDialogFooter>
        </AlertDialogContent>
      </AlertDialog>
    );
  } else {
    control = (
      <Button size="sm" disabled={busy} onClick={() => void start(model)}>
        {t("settings.dictation.model.download", { size })}
      </Button>
    );
  }

  return (
    <SettingRow
      title={name}
      description={
        failed ||
        [
          t(`settings.dictation.model.${model}.hint`),
          installed && t("settings.dictation.model.installed", { size }),
        ]
          .filter(Boolean)
          .join(" ")
      }
    >
      {control}
    </SettingRow>
  );
}
