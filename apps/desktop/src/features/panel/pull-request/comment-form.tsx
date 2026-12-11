import { zodResolver } from "@hookform/resolvers/zod";
import { useCallback, useState } from "react";
import { useForm } from "react-hook-form";
import { z } from "zod";

import { github } from "@kira/ipc";
import type { GitHubTarget } from "@kira/ipc";
import { Button } from "@kira/ui/components/button";
import { Field, FieldError } from "@kira/ui/components/field";
import { Textarea } from "@kira/ui/components/textarea";

import { useText } from "../../preferences/store";

/** Error messages are translation keys. */
const schema = z.object({ body: z.string().trim().min(1, "panel.pr.comment.required") });

type Values = z.infer<typeof schema>;

/** A new comment on the pull request. */
export function CommentForm({
  target,
  number,
  onDone,
}: {
  target: GitHubTarget;
  number: number;
  onDone: () => Promise<void>;
}) {
  const t = useText();
  const [failed, setFailed] = useState(false);
  const {
    register,
    handleSubmit,
    reset,
    formState: { errors, isSubmitting },
  } = useForm<Values>({ resolver: zodResolver(schema), defaultValues: { body: "" } });

  const submit = useCallback(
    async ({ body }: Values) => {
      setFailed(false);
      try {
        await github.comment(target, "pullRequest", number, body);
        reset();
        await onDone();
      } catch (error) {
        console.error(error);
        setFailed(true);
      }
    },
    [target, number, onDone, reset],
  );
  const problem = errors.body?.message;

  return (
    <form onSubmit={(event) => void handleSubmit(submit)(event)} className="flex flex-col gap-2">
      <Field>
        <Textarea
          rows={2}
          required
          aria-label={t("panel.pr.comment.label")}
          placeholder={t("panel.pr.comment.label")}
          aria-invalid={problem !== undefined}
          className="min-h-0 resize-none text-xs"
          {...register("body")}
        />
        {problem && <FieldError>{t(problem as Parameters<typeof t>[0])}</FieldError>}
      </Field>
      {failed && (
        <p role="alert" className="text-xs text-destructive">
          {t("panel.pr.failed")}
        </p>
      )}
      <Button type="submit" variant="outline" size="sm" disabled={isSubmitting}>
        {t("panel.pr.comment.submit")}
      </Button>
    </form>
  );
}
