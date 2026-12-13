import { zodResolver } from "@hookform/resolvers/zod";
import { useCallback } from "react";
import { useForm } from "react-hook-form";
import { z } from "zod";

import { github } from "@kira/ipc";
import type { GitHubTarget } from "@kira/ipc";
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
import { Textarea } from "@kira/ui/components/textarea";

import { useText } from "../preferences/store";

/** Error messages are translation keys. */
const schema = z.object({
  title: z.string().trim().min(1, "github.issue.title.required"),
  body: z.string(),
});

type Values = z.infer<typeof schema>;

/** The issue being edited; `null` to write a new one. */
export interface Editing {
  number: number;
  title: string;
  body: string;
}

function IssueForm({
  target,
  editing,
  onClose,
  onDone,
}: {
  target: GitHubTarget;
  editing: Editing | null;
  onClose: () => void;
  onDone: (number: number) => void;
}) {
  const t = useText();
  const {
    register,
    handleSubmit,
    setError,
    formState: { errors, isSubmitting },
  } = useForm<Values>({
    resolver: zodResolver(schema),
    defaultValues: { title: editing?.title ?? "", body: editing?.body ?? "" },
  });

  const submit = useCallback(
    async ({ title, body }: Values) => {
      try {
        if (editing) {
          await github.editIssue(target, editing.number, title, body);
          onDone(editing.number);
        } else {
          onDone(await github.createIssue(target, title, body));
        }
        onClose();
      } catch (error) {
        console.error(error);
        setError("title", { message: "github.issue.failed" });
      }
    },
    [target, editing, onDone, onClose, setError],
  );
  const message = errors.title?.message;

  return (
    <form
      onSubmit={(event) => void handleSubmit(submit)(event)}
      className="flex min-h-0 flex-1 flex-col gap-4"
    >
      <DialogHeader>
        <DialogTitle>{editing ? t("github.issue.edit") : t("github.issue.new")}</DialogTitle>
      </DialogHeader>
      <Field>
        <FieldLabel htmlFor="issue-title">{t("github.issue.title")}</FieldLabel>
        <Input
          id="issue-title"
          required
          aria-invalid={message !== undefined}
          {...register("title")}
        />
        {message && <FieldError>{t(message as Parameters<typeof t>[0])}</FieldError>}
      </Field>
      {/* Takes the height left: a long body scrolls inside its own field. */}
      <Field className="min-h-0 flex-1">
        <FieldLabel htmlFor="issue-body">{t("github.issue.body")}</FieldLabel>
        <Textarea id="issue-body" className="flex-1 resize-none" {...register("body")} />
      </Field>
      <DialogFooter>
        <Button type="button" variant="outline" onClick={onClose}>
          {t("session.cancel")}
        </Button>
        <Button type="submit" disabled={isSubmitting}>
          {editing ? t("github.issue.save") : t("github.issue.create")}
        </Button>
      </DialogFooter>
    </form>
  );
}

/** Writes a new issue, or edits one. `onDone` gets the issue's number once GitHub accepted it. */
export function IssueDialog({
  open,
  target,
  editing,
  onClose,
  onDone,
}: {
  open: boolean;
  target: GitHubTarget;
  editing: Editing | null;
  onClose: () => void;
  onDone: (number: number) => void;
}) {
  return (
    <Dialog open={open} onOpenChange={(next) => !next && onClose()}>
      <DialogContent className="flex h-[85vh] flex-col sm:max-w-3xl">
        <IssueForm target={target} editing={editing} onClose={onClose} onDone={onDone} />
      </DialogContent>
    </Dialog>
  );
}
