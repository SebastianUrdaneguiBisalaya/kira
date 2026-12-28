import { useNavigate } from "@tanstack/react-router";
import { useCallback, useState } from "react";

import { useOnMount } from "#hooks/use-on-mount";
import { storage } from "@kira/ipc";
import type { CommandError } from "@kira/ipc";
import {
  AlertDialog,
  AlertDialogAction,
  AlertDialogCancel,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
} from "@kira/ui/components/alert-dialog";
import { Button } from "@kira/ui/components/button";
import { Field, FieldLabel } from "@kira/ui/components/field";
import { Input } from "@kira/ui/components/input";

import { dismissProject } from "../../notifications/toasts";
import { usePreferences, useText } from "../../preferences/store";
import { useProjects } from "../../projects/store";
import { useLive } from "../../sessions/live";
import { useSessions } from "../../sessions/store";
import { useTerminals } from "../../terminal/store";
import { SettingRow } from "../setting-row";

interface BodyProps {
  onClose: () => void;
  onDone: () => void;
}

function StatisticsBody({ onClose, onDone }: BodyProps) {
  const t = useText();
  const [busy, setBusy] = useState(false);
  const [failed, setFailed] = useState(false);

  const remove = useCallback(async () => {
    setBusy(true);
    setFailed(false);
    try {
      await storage.deleteStatistics();
      // The statistics page reads again.
      useSessions.getState().touch();
      onDone();
      onClose();
    } catch (error) {
      console.error(error);
      setFailed(true);
    } finally {
      setBusy(false);
    }
  }, [onClose, onDone]);

  return (
    <AlertDialogContent>
      <AlertDialogHeader>
        <AlertDialogTitle>{t("settings.storage.statistics")}</AlertDialogTitle>
        <AlertDialogDescription>
          {t("settings.storage.statistics.description")}
        </AlertDialogDescription>
      </AlertDialogHeader>
      {failed && (
        <p role="alert" className="text-sm text-destructive">
          {t("settings.storage.data.failed")}
        </p>
      )}
      <AlertDialogFooter>
        <AlertDialogCancel>{t("session.cancel")}</AlertDialogCancel>
        <AlertDialogAction
          variant="destructive"
          disabled={busy}
          onClick={(event) => {
            // Stays open until they are deleted, or shows that they were not.
            event.preventDefault();
            void remove();
          }}
        >
          {t("session.delete.confirm")}
        </AlertDialogAction>
      </AlertDialogFooter>
    </AlertDialogContent>
  );
}

function AllDataBody({ onClose, onDone }: BodyProps) {
  const t = useText();
  const navigate = useNavigate();
  // Set when a worktree holds work that would be lost: the user must then confirm again.
  const [unsaved, setUnsaved] = useState(false);
  const [typed, setTyped] = useState("");
  const [busy, setBusy] = useState(false);
  const [failed, setFailed] = useState(false);
  const word = t("settings.storage.all.word");

  const remove = useCallback(async () => {
    setBusy(true);
    setFailed(false);
    const before = useProjects.getState().all;
    try {
      await storage.deleteAll(unsaved ? "discardChanges" : "safe");
      onClose();
    } catch (error) {
      const code = (error as CommandError | null)?.code;
      if (code === "uncommittedChanges" || code === "unreferencedCommits") {
        setUnsaved(true);
        setTyped("");
      } else {
        console.error(error);
        setFailed(true);
      }
    } finally {
      setBusy(false);
    }
    // Also after a failure, which may come when some projects are already gone.
    await useProjects.getState().load();
    const left = new Set(useProjects.getState().all.map((project) => project.id));
    const gone = before.filter((project) => !left.has(project.id));
    for (const { id } of gone) {
      dismissProject(id);
      // The terminals of its sessions end with them.
      useTerminals.getState().dropProject(id);
    }
    useSessions.getState().touch();
    onDone();
    // Leave the session that was open.
    if (gone.some((project) => project.id === useLive.getState().session?.projectId)) {
      await navigate({ to: "/" });
    }
  }, [unsaved, navigate, onClose, onDone]);

  return (
    <AlertDialogContent>
      <AlertDialogHeader>
        <AlertDialogTitle>
          {t(unsaved ? "projects.remove.unsaved.title" : "settings.storage.all")}
        </AlertDialogTitle>
        <AlertDialogDescription>
          {t(unsaved ? "settings.storage.all.unsaved" : "settings.storage.all.description")}
        </AlertDialogDescription>
      </AlertDialogHeader>
      <Field>
        <FieldLabel htmlFor="all-data-typed">{t("session.delete.type", { name: word })}</FieldLabel>
        <Input
          id="all-data-typed"
          required
          autoComplete="off"
          value={typed}
          onChange={(event) => setTyped(event.target.value)}
        />
      </Field>
      {failed && (
        <p role="alert" className="text-sm text-destructive">
          {t("settings.storage.data.failed")}
        </p>
      )}
      <AlertDialogFooter>
        <AlertDialogCancel>{t("session.cancel")}</AlertDialogCancel>
        <AlertDialogAction
          variant="destructive"
          disabled={busy || typed !== word}
          onClick={(event) => {
            // Stays open until everything is deleted, or shows why it was not.
            event.preventDefault();
            void remove();
          }}
        >
          {t(unsaved ? "session.delete.discard" : "session.delete.confirm")}
        </AlertDialogAction>
      </AlertDialogFooter>
    </AlertDialogContent>
  );
}

/** The space the database takes, and deleting the statistics or everything but the settings. */
export function StoredData({ onDeleted }: { onDeleted: () => void }) {
  const t = useText();
  const locale = usePreferences((state) => state.locale);
  // `null` while it is read, or if it could not be.
  const [size, setSize] = useState<number | null>(null);
  const [asking, setAsking] = useState<"statistics" | "all" | null>(null);

  const measure = useCallback(async () => setSize(await storage.size()), []);
  useOnMount(measure);

  const close = useCallback(() => setAsking(null), []);
  const done = useCallback(() => {
    measure().catch((error: unknown) => console.error(error));
    onDeleted();
  }, [measure, onDeleted]);

  const megabytes =
    size === null
      ? null
      : (size / 1_000_000).toLocaleString(locale, {
          minimumFractionDigits: 1,
          maximumFractionDigits: 1,
        });

  return (
    <>
      <SettingRow
        title={t("settings.storage.database")}
        description={t("settings.storage.database.hint")}
      >
        {megabytes !== null && (
          <span className="text-sm text-muted-foreground tabular-nums">
            {t("settings.storage.size", { size: megabytes })}
          </span>
        )}
      </SettingRow>
      <SettingRow
        title={t("settings.storage.statistics")}
        description={t("settings.storage.statistics.hint")}
      >
        <Button variant="outline" size="sm" onClick={() => setAsking("statistics")}>
          {t("session.delete.confirm")}
        </Button>
      </SettingRow>
      <SettingRow title={t("settings.storage.all")} description={t("settings.storage.all.hint")}>
        <Button variant="destructive" size="sm" onClick={() => setAsking("all")}>
          {t("session.delete.confirm")}
        </Button>
      </SettingRow>
      <AlertDialog open={asking !== null} onOpenChange={(open) => !open && close()}>
        {asking === "statistics" && <StatisticsBody onClose={close} onDone={done} />}
        {asking === "all" && <AllDataBody onClose={close} onDone={done} />}
      </AlertDialog>
    </>
  );
}
