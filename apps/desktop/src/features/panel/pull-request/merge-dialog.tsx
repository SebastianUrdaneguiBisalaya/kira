import { GitMergeIcon } from "lucide-react";
import { useCallback, useMemo, useState } from "react";

import { ChoiceSelect } from "#components/choice-select";
import { github } from "@kira/ipc";
import type { GitHubTarget, MergeMethod, PullRequestDetail } from "@kira/ipc";
import {
  AlertDialog,
  AlertDialogAction,
  AlertDialogCancel,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
  AlertDialogTrigger,
} from "@kira/ui/components/alert-dialog";
import { Button } from "@kira/ui/components/button";

import { useText } from "../../preferences/store";

const methods: MergeMethod[] = ["merge", "squash", "rebase"];

/**
 * Merges the pull request, but only after the user confirms it here. The commit the user saw is
 * sent along, so the merge is refused if new commits arrived since.
 */
export function MergeDialog({
  target,
  pullRequest,
  onDone,
}: {
  target: GitHubTarget;
  pullRequest: PullRequestDetail;
  onDone: () => Promise<void>;
}) {
  const t = useText();
  const [open, setOpen] = useState(false);
  const [method, setMethod] = useState<MergeMethod>("merge");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const items = useMemo(
    () => methods.map((value) => ({ value, label: t(`panel.pr.merge.${value}`) })),
    [t],
  );

  const merge = useCallback(async () => {
    setBusy(true);
    setError(null);
    try {
      await github.merge(target, pullRequest.number, method, pullRequest.headCommit);
      setOpen(false);
      await onDone();
    } catch (failure) {
      console.error(failure);
      // GitHub's own words say why: new commits, failing checks, a protected branch.
      setError((failure as { message?: string } | null)?.message ?? t("panel.pr.failed"));
    } finally {
      setBusy(false);
    }
  }, [target, pullRequest.number, pullRequest.headCommit, method, onDone, t]);

  return (
    <AlertDialog
      open={open}
      onOpenChange={(next) => {
        setOpen(next);
        setError(null);
      }}
    >
      <AlertDialogTrigger render={<Button size="sm" />}>
        <GitMergeIcon />
        {t("panel.pr.merge")}
      </AlertDialogTrigger>
      <AlertDialogContent>
        <AlertDialogHeader>
          <AlertDialogTitle>{t("panel.pr.merge.title")}</AlertDialogTitle>
          <AlertDialogDescription>
            {t("panel.pr.merge.description", {
              number: pullRequest.number,
              head: pullRequest.headRefName,
              base: pullRequest.baseRefName,
            })}
          </AlertDialogDescription>
        </AlertDialogHeader>
        <ChoiceSelect
          label={t("panel.pr.merge.method")}
          value={method}
          items={items}
          onChange={setMethod}
        />
        {error && (
          <p role="alert" className="text-sm text-destructive">
            {error}
          </p>
        )}
        <AlertDialogFooter>
          <AlertDialogCancel>{t("session.cancel")}</AlertDialogCancel>
          <AlertDialogAction
            disabled={busy}
            onClick={(event) => {
              // Stays open until GitHub accepts it, or shows why it did not.
              event.preventDefault();
              void merge();
            }}
          >
            {t("panel.pr.merge.confirm")}
          </AlertDialogAction>
        </AlertDialogFooter>
      </AlertDialogContent>
    </AlertDialog>
  );
}
