import { zodResolver } from "@hookform/resolvers/zod";
import { useCallback } from "react";
import { useForm } from "react-hook-form";
import { z } from "zod";

import { sessions } from "@kira/ipc";
import type { SessionRecord } from "@kira/ipc";
import { Button } from "@kira/ui/components/button";
import {
  Dialog,
  DialogContent,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@kira/ui/components/dialog";
import { Field, FieldError, FieldLabel } from "@kira/ui/components/field";
import { Input } from "@kira/ui/components/input";

import { useText } from "../preferences/store";
import { useSessionActions } from "./actions";
import { useSessions } from "./store";

/** Error messages are translation keys. */
const schema = z.object({
  title: z.string().trim().min(1, "session.rename.required").max(120, "session.rename.tooLong"),
});

type Values = z.infer<typeof schema>;

function RenameForm({ session }: { session: SessionRecord }) {
  const t = useText();
  const stop = useSessionActions((state) => state.stopRenaming);
  const {
    register,
    handleSubmit,
    setError,
    formState: { errors, isSubmitting },
  } = useForm<Values>({ resolver: zodResolver(schema), defaultValues: { title: session.title } });

  const submit = useCallback(
    async ({ title }: Values) => {
      try {
        await sessions.rename(session.id, title);
        useSessions.getState().touch();
        stop();
      } catch (error) {
        console.error(error);
        setError("title", { message: "session.rename.failed" });
      }
    },
    [session.id, stop, setError],
  );
  const message = errors.title?.message;

  return (
    <form onSubmit={(event) => void handleSubmit(submit)(event)} className="grid gap-4">
      <DialogHeader>
        <DialogTitle>{t("session.rename.title")}</DialogTitle>
      </DialogHeader>
      <Field>
        <FieldLabel htmlFor="session-title">{t("session.rename.label")}</FieldLabel>
        <Input
          id="session-title"
          required
          aria-invalid={message !== undefined}
          {...register("title")}
        />
        {message && <FieldError>{t(message as Parameters<typeof t>[0])}</FieldError>}
      </Field>
      <DialogFooter>
        <Button type="button" variant="outline" onClick={stop}>
          {t("session.cancel")}
        </Button>
        <Button type="submit" disabled={isSubmitting}>
          {t("session.rename.save")}
        </Button>
      </DialogFooter>
    </form>
  );
}

/** Asks for a new title. Mounted once; opened from the sidebar, the palette and the header. */
export function RenameDialog() {
  const session = useSessionActions((state) => state.renaming);
  const stop = useSessionActions((state) => state.stopRenaming);
  return (
    <Dialog open={session !== null} onOpenChange={(open) => !open && stop()}>
      <DialogContent showCloseButton={false}>
        {session && <RenameForm key={session.id} session={session} />}
      </DialogContent>
    </Dialog>
  );
}
