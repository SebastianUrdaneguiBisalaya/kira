import { useNavigate, useParams } from "@tanstack/react-router";
import { useEffect } from "react";

import { github } from "@kira/ipc";

import { text, usePreferences } from "../preferences/store";
import { useProjects } from "../projects/store";
import { useLive } from "../sessions/live";
import { notice } from "./toasts";
import type { Notice } from "./toasts";

/** More news than these at once are told in a single toast. */
const MOST = 3;

/**
 * Watches GitHub for the selected project, the one in the GitHub page or else the open session's,
 * while the setting is on, and tells what is new. Mount it once.
 */
export function useGithubWatch() {
  const on = usePreferences((state) => state.saved?.githubCheck ?? false);
  const routeProject = useParams({ strict: false, select: (params) => params.projectId ?? null });
  const sessionProject = useLive((state) => state.project?.id ?? null);
  const projectId = routeProject ?? sessionProject;
  // None once the project is removed, so its news stop too.
  const path = useProjects(
    (state) => state.available.find((item) => item.id === projectId)?.path ?? null,
  );
  const navigate = useNavigate();

  useEffect(() => {
    if (!on || !projectId || !path) {
      github.unwatch().catch((error: unknown) => console.error(error));
      return;
    }
    const view = (kind: "issues" | "pulls", number?: number) => ({
      label: text("notifications.view"),
      onClick: () =>
        void navigate({
          to: "/github/$projectId",
          params: { projectId },
          search: { kind, number },
        }),
    });
    github
      .watch(path, ({ issues, pullRequests, finishedChecks }) => {
        const news: Notice[] = [
          ...issues.map(({ number, title }) => ({
            id: `issue:${projectId}:${number}`,
            projectId,
            kind: "info" as const,
            title,
            description: text("notifications.issue"),
            action: view("issues", number),
          })),
          ...pullRequests.map(({ number, title }) => ({
            id: `pull:${projectId}:${number}`,
            projectId,
            kind: "info" as const,
            title,
            description: text("notifications.pull"),
            action: view("pulls", number),
          })),
          ...finishedChecks.map(({ passed, pullRequest: { number, title } }) => ({
            id: `pull:${projectId}:${number}`,
            projectId,
            kind: passed ? ("success" as const) : ("error" as const),
            title,
            description: text(
              passed ? "notifications.checks.passed" : "notifications.checks.failed",
            ),
            action: view("pulls", number),
          })),
        ];
        if (news.length <= MOST) {
          news.forEach(notice);
          return;
        }
        notice({
          id: `github:${projectId}`,
          projectId,
          kind: "info",
          title: text("notifications.github", { count: news.length }),
          action: view(issues.length > 0 ? "issues" : "pulls"),
        });
      })
      .catch((error: unknown) => console.error(error));
  }, [on, projectId, path, navigate]);
}
