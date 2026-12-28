import { Trash2Icon } from "lucide-react";
import { useCallback, useState } from "react";

import { IconButton } from "#components/icon-button";
import { useOnMount } from "#hooks/use-on-mount";
import type { MessageKey } from "@kira/i18n";
import { projects } from "@kira/ipc";
import type { LeftoverState, LeftoverWorktree } from "@kira/ipc";
import { Badge } from "@kira/ui/components/badge";

import { useText } from "../../preferences/store";
import { SettingRow, SettingsSection } from "../setting-row";
import { LeftoverRemoval } from "./leftover-removal";
import { StoredData } from "./stored-data";

const megabytes = (bytes: number) => Math.ceil(bytes / 1_000_000);

const warnings: Record<LeftoverState, MessageKey | null> = {
  clean: null,
  unsaved: "settings.storage.unsaved",
  unknown: "settings.storage.unknown",
};

/** The stored data and the worktrees no session uses, with the space they take. Nothing is deleted without asking. */
export function StorageSection() {
  const t = useText();
  // `null` while looking.
  const [leftovers, setLeftovers] = useState<LeftoverWorktree[] | null>(null);
  const [failed, setFailed] = useState(false);
  const [removing, setRemoving] = useState<LeftoverWorktree | null>(null);

  const look = useCallback(async () => {
    try {
      setLeftovers(await projects.leftovers());
      setFailed(false);
    } catch (error) {
      setFailed(true);
      throw error;
    }
  }, []);
  useOnMount(look);

  // Deleting the data can leave worktrees behind, such as those of a project whose folder is gone.
  const lookAgain = useCallback(() => {
    look().catch((error: unknown) => console.error(error));
  }, [look]);

  const stopRemoving = useCallback(() => setRemoving(null), []);
  const removed = useCallback(
    (path: string) => setLeftovers((all) => all?.filter((tree) => tree.path !== path) ?? null),
    [],
  );

  let status: string | null = null;
  if (failed) {
    status = t("projects.worktrees.failed");
  } else if (leftovers === null) {
    status = t("onboarding.checking");
  } else if (leftovers.length === 0) {
    status = t("settings.storage.empty");
  }

  return (
    <SettingsSection title={t("settings.storage")}>
      <StoredData onDeleted={lookAgain} />
      <SettingRow
        title={t("settings.storage.worktrees")}
        description={t("settings.storage.worktrees.hint")}
      />
      {status !== null && (
        <p role={failed ? "alert" : "status"} className="text-sm text-muted-foreground">
          {status}
        </p>
      )}
      <ul className="flex flex-col gap-1">
        {leftovers?.map((tree) => {
          const warning = warnings[tree.state];
          return (
            <li key={tree.path} className="flex items-center gap-2 rounded-md border p-2">
              <div className="min-w-0 flex-1">
                <p className="flex items-center gap-2 text-sm">
                  <span className="truncate">
                    {tree.project === null ? tree.name : `${tree.project} · ${tree.name}`}
                  </span>
                  {warning && <Badge variant="outline">{t(warning)}</Badge>}
                </p>
                <p className="truncate text-2xs text-muted-foreground">{tree.path}</p>
              </div>
              <span className="shrink-0 text-xs text-muted-foreground">
                {t("settings.storage.size", { size: megabytes(tree.size) })}
              </span>
              <IconButton
                label={t("projects.worktrees.remove", { name: tree.name })}
                onClick={() => setRemoving(tree)}
              >
                <Trash2Icon />
              </IconButton>
            </li>
          );
        })}
      </ul>
      <LeftoverRemoval worktree={removing} onClose={stopRemoving} onDone={removed} />
    </SettingsSection>
  );
}
