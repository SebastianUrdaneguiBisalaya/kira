import { zodResolver } from "@hookform/resolvers/zod";
import { useCallback, useMemo, useState } from "react";
import { Controller, useForm } from "react-hook-form";
import { z } from "zod";

import { ChoiceSelect } from "#components/choice-select";
import { UploadPreviewBody } from "#components/upload-preview";
import { github } from "@kira/ipc";
import type { NewRepository, Project, Visibility } from "@kira/ipc";
import { Button } from "@kira/ui/components/button";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@kira/ui/components/dialog";
import { Field, FieldError, FieldLabel } from "@kira/ui/components/field";
import { Input } from "@kira/ui/components/input";
import { Switch } from "@kira/ui/components/switch";

import { useText } from "../preferences/store";
import { useProjectDialog } from "./dialog-store";

/** Error messages are translation keys. */
const schema = z.object({
  name: z.string().trim().min(1, "projects.publish.name.required"),
  visibility: z.enum(["private", "public"]),
  connect: z.boolean(),
});

type Values = z.infer<typeof schema>;

const visibilities: Visibility[] = ["private", "public"];

/** The repository exists: show what would be uploaded, or the commands to connect it by hand. */
function Created({
  project,
  created,
  connected,
}: {
  project: Project;
  created: NewRepository;
  connected: boolean;
}) {
  const t = useText();
  const close = useProjectDialog((state) => state.close);
  if (connected) {
    return <UploadPreviewBody dir={project.path} onPublished={close} onCancel={close} />;
  }
  return (
    <>
      <DialogHeader>
        <DialogTitle>{t("projects.publish.created")}</DialogTitle>
        <DialogDescription>{t("projects.publish.manual", { url: created.url })}</DialogDescription>
      </DialogHeader>
      <pre className="overflow-auto rounded-md border bg-muted/50 p-3 font-mono text-xs">
        {created.commands.join("\n")}
      </pre>
      <DialogFooter>
        <Button type="button" onClick={close}>
          {t("projects.publish.done")}
        </Button>
      </DialogFooter>
    </>
  );
}

function PublishBody({ project }: { project: Project }) {
  const t = useText();
  const close = useProjectDialog((state) => state.close);
  const [failed, setFailed] = useState<string | null>(null);
  const [created, setCreated] = useState<{ repository: NewRepository; connected: boolean } | null>(
    null,
  );
  const {
    register,
    handleSubmit,
    control,
    formState: { errors, isSubmitting },
  } = useForm<Values>({
    resolver: zodResolver(schema),
    defaultValues: { name: project.name, visibility: "private", connect: true },
  });
  const items = useMemo(
    () => visibilities.map((value) => ({ value, label: t(`projects.publish.${value}`) })),
    [t],
  );

  const submit = useCallback(
    async ({ name, visibility, connect }: Values) => {
      setFailed(null);
      try {
        const repository = await github.createRepository(project.path, name, visibility, connect);
        setCreated({ repository, connected: connect });
      } catch (error) {
        console.error(error);
        // GitHub's own words say why: the name is taken, or there already is an origin.
        setFailed((error as { message?: string } | null)?.message ?? t("projects.publish.failed"));
      }
    },
    [project.path, t],
  );

  if (created) {
    return <Created project={project} created={created.repository} connected={created.connected} />;
  }
  const message = errors.name?.message;
  return (
    <form onSubmit={(event) => void handleSubmit(submit)(event)} className="grid gap-4">
      <DialogHeader>
        <DialogTitle>{t("projects.publish.title")}</DialogTitle>
        <DialogDescription>{t("projects.publish.description")}</DialogDescription>
      </DialogHeader>
      <Field>
        <FieldLabel htmlFor="repository-name">{t("projects.publish.name")}</FieldLabel>
        <Input
          id="repository-name"
          required
          autoComplete="off"
          aria-invalid={message !== undefined}
          {...register("name")}
        />
        {message && <FieldError>{t(message as Parameters<typeof t>[0])}</FieldError>}
      </Field>
      <Controller
        control={control}
        name="visibility"
        render={({ field }) => (
          <Field>
            <FieldLabel>{t("projects.publish.visibility")}</FieldLabel>
            <ChoiceSelect
              label={t("projects.publish.visibility")}
              value={field.value}
              items={items}
              onChange={field.onChange}
            />
          </Field>
        )}
      />
      <Controller
        control={control}
        name="connect"
        render={({ field }) => (
          <Field orientation="horizontal">
            <Switch
              id="repository-connect"
              checked={field.value}
              onCheckedChange={field.onChange}
            />
            <FieldLabel htmlFor="repository-connect">{t("projects.publish.connect")}</FieldLabel>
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
          {t("projects.publish.submit")}
        </Button>
      </DialogFooter>
    </form>
  );
}

/** Creates the project's repository on GitHub, then shows what will be uploaded before publishing. */
export function PublishDialog() {
  const project = useProjectDialog((state) =>
    state.dialog?.kind === "publish" ? state.dialog.project : null,
  );
  const close = useProjectDialog((state) => state.close);
  return (
    <Dialog open={project !== null} onOpenChange={(open) => !open && close()}>
      <DialogContent>{project && <PublishBody key={project.id} project={project} />}</DialogContent>
    </Dialog>
  );
}
