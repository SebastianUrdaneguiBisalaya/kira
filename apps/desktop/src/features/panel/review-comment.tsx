import { zodResolver } from "@hookform/resolvers/zod";
import { PencilIcon } from "lucide-react";
import { useCallback, useEffect } from "react";
import type { KeyboardEvent } from "react";
import { useForm } from "react-hook-form";
import { z } from "zod";

import type { SessionId } from "@kira/ipc";
import { Button } from "@kira/ui/components/button";
import { Checkbox } from "@kira/ui/components/checkbox";
import { Field, FieldError } from "@kira/ui/components/field";
import { Textarea } from "@kira/ui/components/textarea";

import { AgentName } from "../chat/agent-name";
import { useText } from "../preferences/store";
import { DiscardButton } from "./discard-button";
import { placeOf } from "./review-message";
import { useReview } from "./review-store";
import type { ReviewComment } from "./review-store";

/** Error messages are translation keys. */
const schema = z.object({ body: z.string().trim().min(1, "comment.required") });

type Values = z.infer<typeof schema>;

function Editor({
  session,
  comment,
  onClose,
}: {
  session: SessionId;
  comment: ReviewComment;
  onClose: (comment: ReviewComment) => void;
}) {
  const t = useText();
  const { id, body, draft } = comment;
  const save = useReview((state) => state.save);
  const cancel = useReview((state) => state.cancel);
  const keepDraft = useReview((state) => state.keepDraft);
  const {
    register,
    handleSubmit,
    getValues,
    setFocus,
    formState: { errors },
  } = useForm<Values>({ resolver: zodResolver(schema), defaultValues: { body: draft ?? body } });

  useEffect(() => setFocus("body"), [setFocus]);
  // Opening another file or closing the diff does not lose what was written.
  useEffect(
    () => () => keepDraft(session, id, getValues("body")),
    [keepDraft, session, id, getValues],
  );

  const submit = useCallback(
    (values: Values) => {
      save(session, id, values.body);
      onClose(comment);
    },
    [save, session, id, onClose, comment],
  );
  const leave = () => {
    cancel(session, id);
    onClose(comment);
  };
  const onKeyDown = (event: KeyboardEvent<HTMLFormElement>) => {
    if (event.nativeEvent.isComposing) {
      return;
    }
    if (event.key === "Enter" && (event.metaKey || event.ctrlKey)) {
      event.preventDefault();
      void handleSubmit(submit)();
    } else if (event.key === "Escape" && getValues("body").trim() === body) {
      leave();
    }
  };
  const problem = errors.body?.message;

  return (
    // oxlint-disable-next-line jsx-a11y/no-noninteractive-element-interactions -- keys typed in its text box
    <form
      onSubmit={(event) => void handleSubmit(submit)(event)}
      onKeyDown={onKeyDown}
      className="flex flex-col gap-2"
    >
      <Field>
        <Textarea
          rows={1}
          required
          aria-label={t("comment.label")}
          placeholder={t("comment.label")}
          aria-invalid={problem !== undefined}
          className="max-h-48 min-h-0 resize-none overflow-y-auto text-xs md:text-xs"
          {...register("body")}
        />
        {problem && <FieldError>{t(problem as Parameters<typeof t>[0])}</FieldError>}
      </Field>
      <div className="flex justify-end gap-2">
        <Button type="button" variant="ghost" size="sm" onClick={leave}>
          {t("session.cancel")}
        </Button>
        <Button type="submit" variant="outline" size="sm">
          {t("review.save")}
        </Button>
      </div>
    </form>
  );
}

/** A comment on lines of the diff, or its editor. */
export function ReviewCommentCard({
  session,
  comment,
  outdated,
  onClose,
}: {
  session: SessionId;
  comment: ReviewComment;
  /** The code changed since: the card shows the lines it was written for. */
  outdated: boolean;
  /** Its editor was closed, by saving or not. */
  onClose: (comment: ReviewComment) => void;
}) {
  const t = useText();
  const edit = useReview((state) => state.edit);
  const remove = useReview((state) => state.remove);
  const choose = useReview((state) => state.choose);
  return (
    <div className="m-2 flex flex-col gap-2 rounded-lg border bg-card p-3 font-sans text-xs text-card-foreground">
      <div className="flex min-h-6 items-center gap-1 text-muted-foreground">
        {comment.author !== null && (
          <span className="mr-1 flex items-center gap-1 font-medium">
            <AgentName agent={comment.author} />
          </span>
        )}
        <span className="min-w-0 flex-1 truncate">
          {placeOf(comment)}
          {outdated && ` · ${t("review.outdated")}`}
        </span>
        {comment.draft === null && (
          <>
            <Button
              variant="ghost"
              size="icon-xs"
              aria-label={t("review.edit")}
              title={t("review.edit")}
              onClick={() => edit(session, comment.id)}
            >
              <PencilIcon />
            </Button>
            <DiscardButton all={false} onDiscard={() => remove(session, new Set([comment.id]))} />
          </>
        )}
      </div>
      {outdated && (
        <pre className="max-h-40 overflow-auto rounded-md bg-muted p-2 font-mono">
          {comment.code}
        </pre>
      )}
      {comment.draft === null ? (
        <>
          <p className="wrap-break-word whitespace-pre-wrap">{comment.body}</p>
          {comment.author !== null && (
            <label className="flex w-fit items-center gap-2 text-muted-foreground">
              <Checkbox
                checked={comment.chosen}
                onCheckedChange={(chosen) => choose(session, new Set([comment.id]), chosen)}
              />
              {t("review.choose")}
            </label>
          )}
        </>
      ) : (
        <Editor session={session} comment={comment} onClose={onClose} />
      )}
    </div>
  );
}
