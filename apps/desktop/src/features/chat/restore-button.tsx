import { HistoryIcon } from "lucide-react";
import { useCallback, useState } from "react";

import { sessions } from "@kira/ipc";
import type { CommandError, SessionId } from "@kira/ipc";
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

import { useText } from "../preferences/store";
import { useChat } from "./store";

/** Under a message of the user: brings the session's files back to how they were before it. */
export function RestoreButton({
  session,
  point,
  disabled,
}: {
  session: SessionId;
  point: number;
  /** Files cannot change while the agent works. */
  disabled: boolean;
}) {
  const t = useText();
  const [open, setOpen] = useState(false);
  const [error, setError] = useState<"busy" | "failed" | null>(null);
  const [busy, setBusy] = useState(false);

  const restore = useCallback(async () => {
    setBusy(true);
    setError(null);
    try {
      await sessions.restore(session, point);
      // Restoring saves the files it replaced as a new point.
      await useChat.getState().loadPoints(session);
      setOpen(false);
    } catch (failure) {
      const code = (failure as CommandError | null)?.code;
      if (code !== "busy") {
        console.error(failure);
      }
      setError(code === "busy" ? "busy" : "failed");
    } finally {
      setBusy(false);
    }
  }, [session, point]);

  return (
    <AlertDialog
      open={open}
      onOpenChange={(next) => {
        setOpen(next);
        setError(null);
      }}
    >
      <AlertDialogTrigger
        render={
          <Button variant="ghost" size="xs" disabled={disabled} className="text-muted-foreground" />
        }
      >
        <HistoryIcon />
        {t("chat.restore.button")}
      </AlertDialogTrigger>
      <AlertDialogContent>
        <AlertDialogHeader>
          <AlertDialogTitle>{t("chat.restore.title")}</AlertDialogTitle>
          <AlertDialogDescription>{t("chat.restore.description")}</AlertDialogDescription>
        </AlertDialogHeader>
        {error && (
          <p role="alert" className="text-sm text-destructive">
            {t(error === "busy" ? "chat.restore.busy" : "chat.restore.failed")}
          </p>
        )}
        <AlertDialogFooter>
          <AlertDialogCancel>{t("session.cancel")}</AlertDialogCancel>
          <AlertDialogAction
            variant="destructive"
            disabled={busy}
            onClick={(event) => {
              // Stays open until the files are back, or shows why they are not.
              event.preventDefault();
              void restore();
            }}
          >
            {t("chat.restore.confirm")}
          </AlertDialogAction>
        </AlertDialogFooter>
      </AlertDialogContent>
    </AlertDialog>
  );
}
