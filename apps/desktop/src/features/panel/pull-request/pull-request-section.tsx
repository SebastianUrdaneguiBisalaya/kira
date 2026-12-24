import { CheckIcon, CircleDashedIcon, CircleXIcon, RotateCcwIcon, XIcon } from "lucide-react";
import { useCallback, useMemo, useState } from "react";

import { CommentForm } from "#components/comment-form";
import { Markdown } from "#components/markdown";
import { github } from "@kira/ipc";
import type { Check, GitHubTarget } from "@kira/ipc";
import { Badge } from "@kira/ui/components/badge";
import { Button } from "@kira/ui/components/button";
import { Dialog, DialogContent, DialogHeader, DialogTitle } from "@kira/ui/components/dialog";

import { useText } from "../../preferences/store";
import { useLive } from "../../sessions/live";
import { PanelSection } from "../section";
import { CreateForm } from "./create-form";
import { FixDialog } from "./fix-dialog";
import { MergeDialog } from "./merge-dialog";
import { usePullRequest } from "./use-pull-request";

/** How many checks passed, failed or are pending. */
function summarize(checks: Check[]) {
  return {
    passed: checks.filter((check) => check.result === "passed").length,
    failed: checks.filter((check) => check.result === "failed").length,
    pending: checks.filter((check) => check.result === "pending").length,
  };
}

/** The pull request of the session's branch: its state, checks, text and comments, and what can be done to it. */
function Body({ dir, branch }: { dir: string; branch: string }) {
  const t = useText();
  const { detail, reload } = usePullRequest(dir, branch);
  const session = useLive((state) => state.session?.id ?? null);
  const target = useMemo((): GitHubTarget => ({ kind: "folder", path: dir }), [dir]);
  const [busy, setBusy] = useState(false);
  const [failed, setFailed] = useState(false);
  const [shown, setShown] = useState(false);
  const checks = useMemo(() => summarize(detail?.checks ?? []), [detail?.checks]);

  const change = useCallback(
    async (action: "close" | "reopen") => {
      if (!detail) {
        return;
      }
      setBusy(true);
      setFailed(false);
      try {
        await github[action](target, "pullRequest", detail.number);
        await reload();
      } catch (error) {
        console.error(error);
        setFailed(true);
      } finally {
        setBusy(false);
      }
    },
    [detail, target, reload],
  );

  if (detail === undefined) {
    return null;
  }
  if (detail === null) {
    return (
      <PanelSection title={t("panel.pr")}>
        <CreateForm dir={dir} branch={branch} onDone={reload} />
      </PanelSection>
    );
  }
  const open = detail.state === "open";
  const fixable = open && (checks.failed > 0 || detail.comments.length > 0 || detail.reviewed);
  return (
    <PanelSection title={t("panel.pr")}>
      <Button
        variant="ghost"
        size="sm"
        className="h-auto w-full min-w-0 justify-start gap-1.5 px-1.5 py-1 text-xs font-normal"
        onClick={() => setShown(true)}
      >
        <span className="shrink-0 text-muted-foreground">#{detail.number}</span>
        <span className="min-w-0 flex-1 truncate text-left font-medium">{detail.title}</span>
        <Badge variant={detail.state === "merged" ? "default" : "secondary"}>
          {t(`panel.pr.state.${detail.state}`)}
        </Badge>
      </Button>
      {session && fixable && <FixDialog session={session} target={target} number={detail.number} />}
      <Dialog open={shown} onOpenChange={setShown}>
        <DialogContent className="flex max-h-[90vh] flex-col gap-3 overflow-auto sm:max-w-3xl">
          <DialogHeader>
            <DialogTitle className="break-words">
              <span className="text-muted-foreground">#{detail.number}</span> {detail.title}
            </DialogTitle>
          </DialogHeader>
          <div className="flex flex-wrap items-center gap-2">
            <Badge variant={detail.state === "merged" ? "default" : "secondary"}>
              {t(`panel.pr.state.${detail.state}`)}
            </Badge>
            {detail.isDraft && <Badge variant="outline">{t("panel.pr.draft")}</Badge>}
            <span className="text-xs text-success">+{detail.additions}</span>
            <span className="text-xs text-destructive">−{detail.deletions}</span>
          </div>
          {detail.checks.length > 0 && (
            <ul
              aria-label={t("panel.pr.checks")}
              className="flex flex-wrap gap-x-3 gap-y-1 text-xs text-muted-foreground"
            >
              <li className="flex items-center gap-1 text-success">
                <CheckIcon className="size-3.5" />
                {checks.passed}
              </li>
              <li className="flex items-center gap-1 text-destructive">
                <XIcon className="size-3.5" />
                {checks.failed}
              </li>
              <li className="flex items-center gap-1">
                <CircleDashedIcon className="size-3.5" />
                {checks.pending}
              </li>
            </ul>
          )}
          {detail.body.trim() !== "" && (
            <div className="text-sm">
              <Markdown text={detail.body} html />
            </div>
          )}
          {detail.comments.length > 0 && (
            <ul aria-label={t("panel.pr.comments")} className="flex flex-col gap-2">
              {detail.comments.map((comment) => (
                <li
                  key={`${comment.createdAt}-${comment.author}`}
                  className="rounded-md border p-3 text-sm"
                >
                  <p className="mb-1 text-xs font-medium">
                    {comment.author ?? t("panel.pr.unknownAuthor")}
                  </p>
                  <Markdown text={comment.body} html />
                </li>
              ))}
            </ul>
          )}
          <CommentForm target={target} kind="pullRequest" number={detail.number} onDone={reload} />
          {failed && (
            <p role="alert" className="text-xs text-destructive">
              {t("panel.pr.failed")}
            </p>
          )}
          <div className="flex flex-wrap gap-2">
            {open && !detail.isDraft && (
              <MergeDialog target={target} pullRequest={detail} onDone={reload} />
            )}
            {open && (
              <Button
                variant="outline"
                size="sm"
                disabled={busy}
                onClick={() => void change("close")}
              >
                <CircleXIcon />
                {t("panel.pr.close")}
              </Button>
            )}
            {detail.state === "closed" && (
              <Button
                variant="outline"
                size="sm"
                disabled={busy}
                onClick={() => void change("reopen")}
              >
                <RotateCcwIcon />
                {t("panel.pr.reopen")}
              </Button>
            )}
          </div>
        </DialogContent>
      </Dialog>
    </PanelSection>
  );
}

/** The pull request of the session's branch, or the form to open one when it has none. */
export function PullRequestSection() {
  const dir = useLive((state) => state.session?.workingDir ?? null);
  const branch = useLive((state) => state.branch);
  if (!dir || !branch) {
    return null;
  }
  return <Body key={`${dir}:${branch}`} dir={dir} branch={branch} />;
}
