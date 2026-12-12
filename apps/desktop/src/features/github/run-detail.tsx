import { BanIcon, RotateCcwIcon } from "lucide-react";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";

import { github } from "@kira/ipc";
import type { GitHubTarget, Log, Rerun, RunDetail, RunState } from "@kira/ipc";
import { Badge } from "@kira/ui/components/badge";
import { Button } from "@kira/ui/components/button";

import { useText } from "../preferences/store";
import { RunDetailSkeleton } from "./skeletons";

/** How often a run that has not finished is read again, in milliseconds. */
const POLL = 5000;

const isActive = (state: RunState) => state === "queued" || state === "running";

/**
 * One workflow run with its jobs, the log of what failed, and re-run and cancel. A run that has
 * not finished is read again until it does. Mount it with a `key` per run.
 */
export function RunDetailView({
  dir,
  id,
  onChanged,
}: {
  dir: string;
  id: number;
  /** The run's state changed, so the list reads again. */
  onChanged: () => void;
}) {
  const t = useText();
  const target = useMemo((): GitHubTarget => ({ kind: "folder", path: dir }), [dir]);
  const [detail, setDetail] = useState<RunDetail | null>(null);
  const [log, setLog] = useState<Log | null>(null);
  const [busy, setBusy] = useState(false);
  const [failed, setFailed] = useState<string | null>(null);
  const state = detail?.state;
  // The state last read, to tell the list when it changes.
  const last = useRef<RunState | null>(null);

  /** Reads the run, and the log of what failed once it has failed. */
  const read = useCallback(async () => {
    const found = await github.run(target, id);
    return { found, log: found.state === "failed" ? await github.failedLog(target, id) : null };
  }, [target, id]);

  /** Shows what was read, and tells the list when the state changed. */
  const show = useCallback(
    ({ found, log: failedLog }: { found: RunDetail; log: Log | null }) => {
      if (last.current !== null && last.current !== found.state) {
        onChanged();
      }
      last.current = found.state;
      setDetail(found);
      setLog(failedLog);
    },
    [onChanged],
  );

  useEffect(() => {
    let current = true;
    read().then(
      (result) => {
        if (current) {
          show(result);
        }
        return undefined;
      },
      (error: unknown) => {
        console.error(error);
        if (current) {
          setFailed(t("panel.pr.failed"));
        }
      },
    );
    return () => {
      current = false;
    };
  }, [read, show, t]);

  useEffect(() => {
    if (!state || !isActive(state)) {
      return undefined;
    }
    const timer = setInterval(() => {
      read().then(show, console.error);
    }, POLL);
    return () => clearInterval(timer);
  }, [state, read, show]);

  const run = useCallback(
    async (action: () => Promise<void>) => {
      setBusy(true);
      setFailed(null);
      try {
        await action();
        show(await read());
      } catch (error) {
        console.error(error);
        // GitHub's own words say why: the run is too old, or already finished.
        setFailed((error as { message?: string } | null)?.message ?? t("panel.pr.failed"));
      } finally {
        setBusy(false);
      }
    },
    [read, show, t],
  );
  const rerun = useCallback(
    (jobs: Rerun) => void run(() => github.rerun(target, id, jobs)),
    [run, target, id],
  );
  const cancel = useCallback(() => void run(() => github.cancelRun(target, id)), [run, target, id]);

  if (!detail) {
    return failed ? (
      <p role="alert" className="text-sm text-destructive">
        {failed}
      </p>
    ) : (
      <RunDetailSkeleton />
    );
  }
  return (
    <article className="flex max-w-3xl flex-col gap-3">
      <h2 className="font-heading text-lg font-semibold break-words">{detail.title}</h2>
      <div className="flex flex-wrap items-center gap-2">
        <Badge variant={detail.state === "failed" ? "destructive" : "secondary"}>
          {t(`github.run.state.${detail.state}`)}
        </Badge>
        <span className="text-xs text-muted-foreground">
          {detail.workflow} · {detail.branch} · {detail.event}
        </span>
      </div>
      <div className="flex flex-wrap gap-2">
        {isActive(detail.state) ? (
          <Button variant="outline" size="sm" disabled={busy} onClick={cancel}>
            <BanIcon />
            {t("github.run.cancel")}
          </Button>
        ) : (
          <Button variant="outline" size="sm" disabled={busy} onClick={() => rerun("all")}>
            <RotateCcwIcon />
            {t("github.run.rerunAll")}
          </Button>
        )}
        {(detail.state === "failed" || detail.state === "cancelled") && (
          <Button variant="outline" size="sm" disabled={busy} onClick={() => rerun("failed")}>
            <RotateCcwIcon />
            {t("github.run.rerunFailed")}
          </Button>
        )}
      </div>
      {failed && (
        <p role="alert" className="text-sm text-destructive">
          {failed}
        </p>
      )}
      <ul aria-label={t("github.run.jobs")} className="flex flex-col gap-2">
        {detail.jobs.map((job) => (
          <li key={job.name} className="rounded-md border p-3">
            <p className="flex items-center gap-2 text-sm font-medium">
              {job.name}
              <Badge variant={job.state === "failed" ? "destructive" : "secondary"}>
                {t(`github.run.state.${job.state}`)}
              </Badge>
            </p>
            <ul className="mt-2 flex flex-col gap-1 text-xs text-muted-foreground">
              {job.steps.map((step) => (
                <li key={step.name} className="flex justify-between gap-2">
                  <span className="truncate">{step.name}</span>
                  <span className={step.state === "failed" ? "text-destructive" : undefined}>
                    {t(`github.run.state.${step.state}`)}
                  </span>
                </li>
              ))}
            </ul>
          </li>
        ))}
      </ul>
      {log && (
        <section className="flex flex-col gap-1">
          <h3 className="text-sm font-medium">{t("github.run.log")}</h3>
          {log.truncated && (
            <p className="text-xs text-muted-foreground">{t("github.run.log.truncated")}</p>
          )}
          <pre className="max-h-96 [scrollbar-gutter:stable] overflow-auto rounded-md border bg-muted/50 p-3 font-mono text-xs whitespace-pre-wrap">
            {log.text}
          </pre>
        </section>
      )}
    </article>
  );
}
