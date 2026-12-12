import { useParams } from "@tanstack/react-router";
import { useEffect } from "react";

import { github, projects } from "@kira/ipc";

import { usePreferences } from "../preferences/store";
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

  useEffect(() => {
    if (!on || !projectId) {
      github.unwatch().catch((error: unknown) => console.error(error));
      return;
    }
    let current = true;
    const add = useNotifications.getState().add;
    const start = async () => {
      const project = (await projects.list()).find((item) => item.id === projectId);
      if (!current || !project) {
        return;
      }
      await github.watch(project.path, (news) => {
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
      });
    };
    start().catch((error: unknown) => console.error(error));
    return () => {
      current = false;
    };
  }, [on, projectId]);
}
