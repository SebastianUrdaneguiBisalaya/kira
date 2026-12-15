import { zodResolver } from "@hookform/resolvers/zod";
import { useCallback, useState } from "react";
import { Controller, useForm, useWatch } from "react-hook-form";
import { z } from "zod";

import { dialogs, projects } from "@kira/ipc";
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
import { Switch } from "@kira/ui/components/switch";

import { useText } from "../preferences/store";
import { useStartNew } from "../sessions/navigation";
import { useSessions } from "../sessions/store";
import { useProjectDialog } from "./dialog-store";

/** Error messages are translation keys. */
const schema = z.object({
  name: z
    .string()
    .trim()
    .min(1, "projects.create.name.required")
    .refine((name) => !/[\\/]/.test(name) && name !== "." && name !== "..", {
      message: "projects.create.name.invalid",
    }),
  parent: z.string().min(1, "projects.create.parent.required"),
  initGit: z.boolean(),
});

type Values = z.infer<typeof schema>;

function CreateForm() {
  const t = useText();
  const close = useProjectDialog((state) => state.close);
  const startNew = useStartNew();
  const [failed, setFailed] = useState<string | null>(null);
  const {
    register,
    handleSubmit,
    control,
    setValue,
    formState: { errors, isSubmitting },
  } = useForm<Values>({
    resolver: zodResolver(schema),
    defaultValues: { name: "", parent: "", initGit: true },
  });
  const parent = useWatch({ control, name: "parent" });

  const choose = useCallback(async () => {
    const path = await dialogs.pickFolder(t("projects.create.parent.pick"));
    if (typeof path === "string") {
      setValue("parent", path, { shouldValidate: true });
    }
  }, [setValue, t]);

  const submit = useCallback(
    async ({ name, parent: folder, initGit }: Values) => {
      setFailed(null);
      try {
        const project = await projects.create(folder, name, initGit);
        useSessions.getState().touch();
        close();
        startNew(project.id);
      } catch (error) {
        console.error(error);
        // The words of the system say why: the folder exists, or cannot be written.
        setFailed((error as { message?: string } | null)?.message ?? t("projects.create.failed"));
      }
    },
    [close, startNew, t],
  );
  const problem = (key: "name" | "parent") => {
    const message = errors[key]?.message;
    return message ? <FieldError>{t(message as Parameters<typeof t>[0])}</FieldError> : null;
  };

  return (
    <form onSubmit={(event) => void handleSubmit(submit)(event)} className="grid gap-4">
      <DialogHeader>
        <DialogTitle>{t("projects.create.title")}</DialogTitle>
      </DialogHeader>
      <Field>
        <FieldLabel htmlFor="project-name">{t("projects.create.name")}</FieldLabel>
        <Input
          id="project-name"
          required
          autoComplete="off"
          aria-invalid={errors.name !== undefined}
          {...register("name")}
        />
        {problem("name")}
      </Field>
      <Field>
        <FieldLabel htmlFor="project-parent">{t("projects.create.parent")}</FieldLabel>
        <div className="flex gap-2">
          <Input
            id="project-parent"
            readOnly
            required
            value={parent}
            aria-invalid={errors.parent !== undefined}
          />
          <Button type="button" variant="outline" onClick={() => void choose()}>
            {t("projects.create.parent.choose")}
          </Button>
        </div>
        {problem("parent")}
      </Field>
      <Controller
        control={control}
        name="initGit"
        render={({ field }) => (
          <Field orientation="horizontal">
            <Switch id="project-git" checked={field.value} onCheckedChange={field.onChange} />
            <FieldLabel htmlFor="project-git">{t("projects.create.git")}</FieldLabel>
          </Field>
        )}
      />
      {failed && (
        <p role="alert" className="text-sm text-destructive">
          {failed}
        </p>
      )}
      <DialogFooter>
        <Button type="button" variant="outline" onClick={close}>
          {t("session.cancel")}
        </Button>
        <Button type="submit" disabled={isSubmitting}>
          {t("projects.create.submit")}
        </Button>
      </DialogFooter>
    </form>
  );
}

/** Creates a new folder inside a chosen one and adds it as a project, with `git init` if wanted. */
export function CreateDialog() {
  const open = useProjectDialog((state) => state.dialog?.kind === "create");
  const close = useProjectDialog((state) => state.close);
  return (
    <Dialog open={open} onOpenChange={(next) => !next && close()}>
      <DialogContent>{open && <CreateForm />}</DialogContent>
    </Dialog>
  );
}
