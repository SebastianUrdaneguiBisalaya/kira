import { zodResolver } from "@hookform/resolvers/zod";
import { GitPullRequestCreateArrowIcon } from "lucide-react";
import { useCallback, useEffect, useMemo, useState } from "react";
import { Controller, useForm } from "react-hook-form";
import { z } from "zod";

import { git, github } from "@kira/ipc";
import type { GitHubTarget } from "@kira/ipc";
import { Button } from "@kira/ui/components/button";
import { Field, FieldError, FieldLabel } from "@kira/ui/components/field";
import { Input } from "@kira/ui/components/input";
import { Switch } from "@kira/ui/components/switch";
import { Textarea } from "@kira/ui/components/textarea";

import { useText } from "../../preferences/store";
import { useLive } from "../../sessions/live";

/** Error messages are translation keys. */
const schema = z.object({
  title: z.string().trim().min(1, "panel.pr.create.title.required"),
  body: z.string(),
  base: z.string().trim().min(1, "panel.pr.create.base.required"),
  draft: z.boolean(),
});

type Values = z.infer<typeof schema>;

/** Branches that are where changes end up, not where they start. */
const trunks = ["main", "master"];

/** The branch most likely to be the base: a trunk, else any other branch. */
function guessBase(names: string[], head: string) {
  const others = names.filter((name) => name !== head);
  return trunks.find((name) => others.includes(name)) ?? others[0] ?? "";
}

/**
 * Opens a pull request for the session's branch. The branch must be on GitHub already: when it is
 * not, the reason is shown instead, since publishing is the push button's job.
 */
export function CreateForm({
  dir,
  branch,
  onDone,
}: {
  dir: string;
  branch: string;
  onDone: () => Promise<void>;
}) {
  const t = useText();
  const hasCommits = useLive((state) => state.hasCommits);
  const upstream = useLive((state) => state.upstream);
  const ahead = useLive((state) => state.ahead);
  const [failed, setFailed] = useState<string | null>(null);
  const target = useMemo((): GitHubTarget => ({ kind: "folder", path: dir }), [dir]);
  const {
    register,
    handleSubmit,
    control,
    setValue,
    getFieldState,
    formState: { errors, isSubmitting },
  } = useForm<Values>({
    resolver: zodResolver(schema),
    defaultValues: { title: "", body: "", base: "", draft: false },
  });

  useEffect(() => {
    let current = true;
    git
      .branches(dir)
      .then((found) => {
        // Never overwrite what the user already typed.
        if (current && !getFieldState("base").isDirty) {
          setValue(
            "base",
            guessBase(
              found.map((item) => item.name),
              branch,
            ),
          );
        }
        return undefined;
      })
      .catch(console.error);
    return () => {
      current = false;
    };
  }, [dir, branch, getFieldState, setValue]);

  const submit = useCallback(
    async (values: Values) => {
      setFailed(null);
      try {
        await github.createPullRequest(target, { head: branch, ...values });
        await onDone();
      } catch (error) {
        console.error(error);
        // GitHub's own words say why: no changes against the base, one already open.
        setFailed((error as { message?: string } | null)?.message ?? t("panel.pr.failed"));
      }
    },
    [target, branch, onDone, t],
  );

  if (trunks.includes(branch)) {
    return null;
  }
  const reason = !hasCommits
    ? "panel.pr.create.noCommits"
    : upstream === null
      ? "panel.pr.create.notPushed"
      : ahead > 0
        ? "panel.pr.create.unpushed"
        : null;
  if (reason) {
    return <p className="text-xs text-muted-foreground">{t(reason)}</p>;
  }

  const message = (key: "title" | "base") => {
    const problem = errors[key]?.message;
    return problem ? <FieldError>{t(problem as Parameters<typeof t>[0])}</FieldError> : null;
  };
  return (
    <form onSubmit={(event) => void handleSubmit(submit)(event)} className="flex flex-col gap-2">
      <Field>
        <FieldLabel htmlFor="pr-title">{t("panel.pr.create.title")}</FieldLabel>
        <Input
          id="pr-title"
          required
          aria-invalid={errors.title !== undefined}
          className="text-xs"
          {...register("title")}
        />
        {message("title")}
      </Field>
      <Field>
        <FieldLabel htmlFor="pr-body">{t("panel.pr.create.body")}</FieldLabel>
        <Textarea
          id="pr-body"
          rows={3}
          className="min-h-0 resize-none text-xs"
          {...register("body")}
        />
      </Field>
      <Field>
        <FieldLabel htmlFor="pr-base">{t("panel.pr.create.base")}</FieldLabel>
        <Input
          id="pr-base"
          required
          aria-invalid={errors.base !== undefined}
          className="text-xs"
          {...register("base")}
        />
        {message("base")}
      </Field>
      <Controller
        control={control}
        name="draft"
        render={({ field }) => (
          <Field orientation="horizontal">
            <Switch
              id="pr-draft"
              checked={field.value}
              onCheckedChange={field.onChange}
              aria-label={t("panel.pr.create.draft")}
            />
            <FieldLabel htmlFor="pr-draft">{t("panel.pr.create.draft")}</FieldLabel>
          </Field>
        )}
      />
      {failed && (
        <p role="alert" className="text-xs text-destructive">
          {failed}
        </p>
      )}
      <Button type="submit" size="sm" disabled={isSubmitting}>
        <GitPullRequestCreateArrowIcon />
        {t("panel.pr.create.submit")}
      </Button>
    </form>
  );
}
