import { zodResolver } from "@hookform/resolvers/zod";
import { MessageCircleQuestionIcon } from "lucide-react";
import { useCallback, useId, useMemo, useState } from "react";
import { Controller, useForm } from "react-hook-form";
import { z } from "zod";

import { sessions } from "@kira/ipc";
import type { Question, QuestionReply, QuestionRequest, SessionId, Subagent } from "@kira/ipc";
import { Button } from "@kira/ui/components/button";
import { Checkbox } from "@kira/ui/components/checkbox";
import {
  Field,
  FieldContent,
  FieldDescription,
  FieldError,
  FieldGroup,
  FieldLabel,
  FieldLegend,
  FieldSet,
  FieldTitle,
} from "@kira/ui/components/field";
import { Input } from "@kira/ui/components/input";
import { RadioGroup, RadioGroupItem } from "@kira/ui/components/radio-group";

import { useText } from "../preferences/store";
import { useChat } from "./store";

const answer = z.object({
  /** Labels of the options chosen. */
  chosen: z.array(z.string()),
  /** What the user wrote instead of an option, or next to them if several can be chosen. */
  own: z.string().trim(),
});

type Answer = z.infer<typeof answer>;

/** Questions can be left without an answer, but not all of them. Messages are translation keys. */
const schema = z.object({
  answers: z
    .array(answer)
    .refine(
      (answers) => answers.some(({ chosen, own }) => chosen.length > 0 || own !== ""),
      "chat.question.required",
    ),
});

type Values = z.infer<typeof schema>;

/** One question: its options, if it has them, and a field to write another answer. */
function QuestionField({
  question,
  value,
  onChange,
}: {
  question: Question;
  value: Answer;
  onChange: (value: Answer) => void;
}) {
  const t = useText();
  const id = useId();
  const { header, options, multiple } = question;

  const rows = options.map((option, index) => {
    const control = `${id}-${index}`;
    return (
      <FieldLabel key={option.label} htmlFor={control}>
        <Field orientation="horizontal">
          {multiple ? (
            <Checkbox
              id={control}
              checked={value.chosen.includes(option.label)}
              onCheckedChange={(checked) => {
                const others = value.chosen.filter((label) => label !== option.label);
                onChange({ ...value, chosen: checked ? [...others, option.label] : others });
              }}
            />
          ) : (
            <RadioGroupItem id={control} value={option.label} />
          )}
          <FieldContent>
            <FieldTitle>{option.label}</FieldTitle>
            {option.description && <FieldDescription>{option.description}</FieldDescription>}
          </FieldContent>
        </Field>
      </FieldLabel>
    );
  });

  return (
    <FieldSet className="min-w-0 gap-2">
      <FieldLegend variant="label" className="break-words">
        {header && <span className="block text-xs text-muted-foreground">{header}</span>}
        {question.text}
      </FieldLegend>
      {multiple && options.length > 0 && (
        <FieldDescription>{t("chat.question.several")}</FieldDescription>
      )}
      {options.length > 0 &&
        (multiple ? (
          <div className="grid gap-2">{rows}</div>
        ) : (
          <RadioGroup
            aria-label={question.text}
            value={value.chosen[0] ?? null}
            // Only one answer: choosing an option replaces what was written.
            onValueChange={(label: string) => onChange({ chosen: [label], own: "" })}
          >
            {rows}
          </RadioGroup>
        ))}
      <Input
        aria-label={`${question.text} ${t("chat.question.own")}`}
        placeholder={t(options.length > 0 ? "chat.question.own" : "chat.question.write")}
        value={value.own}
        onChange={(event) => {
          const own = event.target.value;
          onChange({ chosen: multiple || own.trim() === "" ? value.chosen : [], own });
        }}
      />
    </FieldSet>
  );
}

/** What the agent asks, answered in one go or declined. */
export function QuestionForm({
  session,
  request,
  subagents,
}: {
  session: SessionId;
  request: QuestionRequest;
  subagents: Subagent[];
}) {
  const t = useText();
  const [failed, setFailed] = useState(false);
  const settleQuestions = useChat((state) => state.settleQuestions);
  const { id, questions } = request;
  const defaultValues = useMemo<Values>(
    () => ({ answers: questions.map(() => ({ chosen: [], own: "" })) }),
    [questions],
  );
  const {
    control,
    handleSubmit,
    formState: { errors, isSubmitting },
  } = useForm<Values>({ resolver: zodResolver(schema), defaultValues });
  const [declining, setDeclining] = useState(false);
  const busy = isSubmitting || declining;

  const reply = useCallback(
    async (content: QuestionReply) => {
      setFailed(false);
      try {
        const answered = await sessions.answerQuestions(session, id, content);
        await settleQuestions(session, id, answered);
      } catch (error) {
        console.error(error);
        const pending = await sessions.pendingQuestions(session);
        if (pending.some((item) => item.id === id)) {
          setFailed(true);
        } else {
          // Already answered or withdrawn: nothing is waiting for it anymore.
          await settleQuestions(session, id, null);
        }
      }
    },
    [session, id, settleQuestions],
  );
  const submit = useCallback(
    ({ answers }: Values) =>
      reply({
        type: "answered",
        answers: answers.map(({ chosen, own }) => (own === "" ? chosen : [...chosen, own])),
      }),
    [reply],
  );
  const decline = () => {
    setDeclining(true);
    reply({ type: "declined" })
      .catch((error: unknown) => console.error(error))
      .finally(() => setDeclining(false));
  };

  const origin = request.subagent
    ? (subagents.find((item) => item.id === request.subagent)?.name ?? request.subagent)
    : null;
  const problem = errors.answers?.message ?? errors.answers?.root?.message;

  return (
    <form
      onSubmit={(event) => void handleSubmit(submit)(event)}
      className="flex flex-col gap-4 rounded-xl border bg-card p-3 text-card-foreground"
    >
      <div className="flex flex-col gap-1">
        <div className="flex items-center gap-2 font-medium">
          <MessageCircleQuestionIcon className="size-4 shrink-0 text-warning" />
          {t("chat.question.title")}
        </div>
        {origin && (
          <p className="text-muted-foreground">
            {t("chat.approval.fromSubagent", { name: origin })}
          </p>
        )}
      </div>
      <FieldGroup>
        {questions.map((question, index) => (
          <Controller
            // The questions of a request never change, and two can have the same text.
            // oxlint-disable-next-line react/no-array-index-key
            key={index}
            control={control}
            name={`answers.${index}`}
            render={({ field }) => (
              <QuestionField question={question} value={field.value} onChange={field.onChange} />
            )}
          />
        ))}
      </FieldGroup>
      {problem && <FieldError>{t(problem as Parameters<typeof t>[0])}</FieldError>}
      {failed && <FieldError>{t("chat.question.failed")}</FieldError>}
      <div className="flex flex-wrap items-center gap-2">
        <Button type="submit" size="sm" disabled={busy}>
          {t("chat.question.submit")}
        </Button>
        <Button type="button" size="sm" variant="ghost" disabled={busy} onClick={decline}>
          {t("chat.question.decline")}
        </Button>
      </div>
    </form>
  );
}
