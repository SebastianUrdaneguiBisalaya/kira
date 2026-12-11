import { zodResolver } from "@hookform/resolvers/zod";
import { CheckIcon, ChevronDownIcon, GitBranchIcon } from "lucide-react";
import { useCallback, useState } from "react";
import { useForm } from "react-hook-form";
import { z } from "zod";

import { git } from "@kira/ipc";
import type { Branch } from "@kira/ipc";
import { Button } from "@kira/ui/components/button";
import { Field, FieldError } from "@kira/ui/components/field";
import { Input } from "@kira/ui/components/input";
import { Popover, PopoverContent, PopoverTrigger } from "@kira/ui/components/popover";

import { useText } from "../preferences/store";
import { refreshStatus, useLive } from "../sessions/live";

/** Error messages are translation keys. */
const schema = z.object({ name: z.string().trim().min(1, "panel.branch.required") });

type Values = z.infer<typeof schema>;

/** Creates a branch from the current commit and switches to it, keeping the changes. */
function NewBranch({ dir, onDone }: { dir: string; onDone: () => void }) {
  const t = useText();
  const {
    register,
    handleSubmit,
    setError,
    formState: { errors, isSubmitting },
  } = useForm<Values>({ resolver: zodResolver(schema), defaultValues: { name: "" } });
  const submit = useCallback(
    async ({ name }: Values) => {
      try {
        await git.createBranch(dir, name);
        await refreshStatus(dir);
        onDone();
      } catch (error) {
        console.error(error);
        setError("name", { message: "panel.branch.invalid" });
      }
    },
    [dir, onDone, setError],
  );
  const problem = errors.name?.message;
  return (
    <form
      onSubmit={(event) => void handleSubmit(submit)(event)}
      className="flex flex-col gap-2 border-t p-2"
    >
      <Field>
        <Input
          required
          aria-label={t("panel.branch.name")}
          placeholder={t("panel.branch.name")}
          aria-invalid={problem !== undefined}
          className="h-7 text-xs"
          {...register("name")}
        />
        {problem && <FieldError>{t(problem as Parameters<typeof t>[0])}</FieldError>}
      </Field>
      <Button type="submit" size="xs" disabled={isSubmitting}>
        {t("panel.branch.create")}
      </Button>
    </form>
  );
}

/** The branch checked out, the other branches of the repository and a way to start a new one. */
export function BranchPicker({ dir }: { dir: string }) {
  const t = useText();
  const current = useLive((state) => state.branch);
  const [open, setOpen] = useState(false);
  const [branches, setBranches] = useState<Branch[]>([]);

  const onOpenChange = useCallback(
    (next: boolean) => {
      setOpen(next);
      if (next) {
        git.branches(dir).then(setBranches, (error: unknown) => console.error(error));
      }
    },
    [dir],
  );
  const close = useCallback(() => setOpen(false), []);

  return (
    <Popover open={open} onOpenChange={onOpenChange}>
      <PopoverTrigger
        render={
          <Button variant="outline" size="sm" className="min-w-0 justify-between gap-1 text-xs" />
        }
      >
        <span className="flex min-w-0 items-center gap-1.5">
          <GitBranchIcon className="size-3.5 shrink-0" />
          <span className="truncate">{current ?? t("statusBar.noBranch")}</span>
        </span>
        <ChevronDownIcon className="size-3.5 shrink-0" />
      </PopoverTrigger>
      <PopoverContent align="start" className="w-64 gap-0 p-0 text-xs">
        <ul aria-label={t("panel.branch.list")} className="max-h-48 overflow-auto p-1">
          {branches.map((branch) => (
            <li key={branch.name} className="flex items-center gap-1.5 px-2 py-1">
              <CheckIcon className={`size-3.5 shrink-0 ${branch.current ? "" : "invisible"}`} />
              <span className="truncate">{branch.name}</span>
            </li>
          ))}
        </ul>
        <NewBranch dir={dir} onDone={close} />
      </PopoverContent>
    </Popover>
  );
}
