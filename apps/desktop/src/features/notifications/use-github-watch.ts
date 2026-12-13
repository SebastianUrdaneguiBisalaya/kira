import { useParams } from "@tanstack/react-router";
import { useEffect } from "react";

import { github } from "@kira/ipc";

import { usePreferences } from "../preferences/store";
import { useProjects } from "../projects/store";
import { useLive } from "../sessions/live";
import { useNotifications } from "./store";

/**
 * Watches GitHub for the selected project, the one in the GitHub page or else the open session's,
 * while the setting is on, and turns what is new into notifications. Mount it once.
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

  useEffect(() => {
    if (!on || !projectId || !path) {
      github.unwatch().catch((error: unknown) => console.error(error));
      return;
    }
    const add = useNotifications.getState().add;
    github
      .watch(path, (news) => {
        for (const issue of news.issues) {
          add(issue.title, { kind: "issue", projectId, number: issue.number });
        }
        for (const pull of news.pullRequests) {
          add(pull.title, { kind: "pull", projectId, number: pull.number });
        }
        for (const finished of news.finishedChecks) {
          add(finished.pullRequest.title, {
            kind: "pull",
            projectId,
            number: finished.pullRequest.number,
            passed: finished.passed,
          });
        }
      })
      .catch((error: unknown) => console.error(error));
  }, [on, projectId, path]);
}
