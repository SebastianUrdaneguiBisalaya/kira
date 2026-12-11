import { zodResolver } from "@hookform/resolvers/zod";
import { GitCommitHorizontalIcon } from "lucide-react";
import { useCallback, useState } from "react";
import { useForm } from "react-hook-form";
import { z } from "zod";

import { git } from "@kira/ipc";
import type { Selection } from "@kira/ipc";
import { Button } from "@kira/ui/components/button";
import { Field, FieldError } from "@kira/ui/components/field";
import { Textarea } from "@kira/ui/components/textarea";

import { useText } from "../preferences/store";
import { refreshStatus } from "../sessions/live";

/** Error messages are translation keys. */
const schema = z.object({ message: z.string().trim().min(1, "panel.commit.required") });

type Values = z.infer<typeof schema>;

/** The message of a commit and its button; commits what `selection` names. */
export function CommitForm({
  dir,
  selection,
  count,
}: {
  dir: string;
  selection: Selection;
  /** How many files the selection takes. */
  count: number;
}) {
  const t = useText();
  const [failed, setFailed] = useState(false);
  const {
    register,
    handleSubmit,
    reset,
    formState: { errors, isSubmitting },
  } = useForm<Values>({ resolver: zodResolver(schema), defaultValues: { message: "" } });

  const submit = useCallback(
    async ({ message }: Values) => {
      setFailed(false);
      try {
        await git.commit(dir, message, selection);
        reset();
        await refreshStatus(dir);
      } catch (error) {
        console.error(error);
        setFailed(true);
      }
    },
    [dir, selection, reset],
  );
  const problem = errors.message?.message;

  return (
    <form onSubmit={(event) => void handleSubmit(submit)(event)} className="flex flex-col gap-2">
      <Field>
        <Textarea
          rows={2}
          required
          aria-label={t("panel.commit.message")}
          placeholder={t("panel.commit.placeholder")}
          aria-invalid={problem !== undefined}
          className="min-h-0 resize-none text-xs"
          {...register("message")}
        />
        {problem && <FieldError>{t(problem as Parameters<typeof t>[0])}</FieldError>}
      </Field>
      {count === 0 && <p className="text-xs text-muted-foreground">{t("panel.commit.nothing")}</p>}
      {failed && (
        <p role="alert" className="text-xs text-destructive">
          {t("panel.commit.failed")}
        </p>
      )}
      <Button type="submit" size="sm" disabled={isSubmitting || count === 0}>
        <GitCommitHorizontalIcon />
        {t("panel.commit.submit")}
      </Button>
    </form>
  );
}
