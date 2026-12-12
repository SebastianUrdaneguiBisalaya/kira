import { getRouteApi, useNavigate } from "@tanstack/react-router";
import { PlusIcon } from "lucide-react";
import { useCallback, useEffect, useMemo, useState } from "react";

import { ChoiceSelect } from "#components/choice-select";
import { github, projects as projectsApi } from "@kira/ipc";
import type { Filter, GitHubTarget, Project } from "@kira/ipc";
import { Button } from "@kira/ui/components/button";
import { ToggleGroup, ToggleGroupItem } from "@kira/ui/components/toggle-group";

import { useText } from "../preferences/store";
import { IssueDialog } from "./issue-dialog";
import { ItemDetail } from "./item-detail";
import { ItemList } from "./item-list";
import { useGithubList } from "./use-github-list";
import type { Kind } from "./use-github-list";

const route = getRouteApi("/home/github/$projectId");

const filters: Filter[] = ["open", "closed", "all"];
const kinds: Kind[] = ["issues", "pulls"];

/** Issues and pull requests of one project: the list on the left, the open item on the right. */
function Content({ project, projects }: { project: Project; projects: Project[] }) {
  const t = useText();
  const navigate = useNavigate();
  const { kind, number } = route.useSearch();
  const [filter, setFilter] = useState<Filter>("open");
  const [writing, setWriting] = useState(false);
  const [available, setAvailable] = useState<boolean | null>(null);
  const target = useMemo((): GitHubTarget => ({ kind: "folder", path: project.path }), [project]);
  const { items, loaded, hasMore, loadMore, reload } = useGithubList(project.path, kind, filter);

  useEffect(() => {
    let current = true;
    github.check(target).then(
      () => current && setAvailable(true),
      () => current && setAvailable(false),
    );
    return () => {
      current = false;
    };
  }, [target]);

  const go = useCallback(
    (to: { projectId?: string; kind?: Kind; number?: number }) =>
      void navigate({
        to: "/github/$projectId",
        params: { projectId: to.projectId ?? project.id },
        search: { kind: to.kind ?? kind, number: to.number },
      }),
    [navigate, project.id, kind],
  );
  const select = useCallback((next: number) => go({ number: next }), [go]);
  const created = useCallback(
    (next: number) => {
      reload();
      go({ kind: "issues", number: next });
    },
    [reload, go],
  );
  const closeWriter = useCallback(() => setWriting(false), []);

  const projectItems = useMemo(
    () => projects.map((item) => ({ value: item.id, label: item.name })),
    [projects],
  );
  const filterItems = useMemo(
    () => filters.map((value) => ({ value, label: t(`github.filter.${value}`) })),
    [t],
  );

  return (
    <div className="flex h-full min-h-0 flex-col">
      <header className="flex flex-wrap items-center gap-2 border-b p-3">
        <ChoiceSelect
          label={t("github.project")}
          value={project.id}
          items={projectItems}
          onChange={(projectId) => go({ projectId, number: undefined })}
        />
        <ToggleGroup
          size="sm"
          value={[kind]}
          onValueChange={(value) => {
            const next = kinds.find((item) => item === value[0]);
            if (next) {
              go({ kind: next, number: undefined });
            }
          }}
        >
          {kinds.map((item) => (
            <ToggleGroupItem key={item} value={item}>
              {t(`github.kind.${item}`)}
            </ToggleGroupItem>
          ))}
        </ToggleGroup>
        <ChoiceSelect
          label={t("github.filter")}
          value={filter}
          items={filterItems}
          onChange={setFilter}
        />
        <Button size="sm" className="ml-auto" onClick={() => setWriting(true)}>
          <PlusIcon />
          {t("github.issue.new")}
        </Button>
      </header>
      {available === false ? (
        <p className="p-6 text-sm text-muted-foreground">{t("github.unavailable")}</p>
      ) : (
        <div className="flex min-h-0 flex-1">
          <div className="flex w-80 shrink-0 flex-col border-r">
            {loaded && items.length === 0 ? (
              <p className="p-4 text-sm text-muted-foreground">{t("github.empty")}</p>
            ) : (
              <ItemList
                items={items}
                selected={number}
                hasMore={hasMore}
                loadMore={loadMore}
                onSelect={select}
              />
            )}
          </div>
          <div className="min-w-0 flex-1 [scrollbar-gutter:stable] overflow-auto p-4">
            {number === undefined ? (
              <p className="text-sm text-muted-foreground">{t("github.select")}</p>
            ) : (
              <ItemDetail
                key={`${project.id}:${kind}:${number}`}
                dir={project.path}
                projectId={project.id}
                kind={kind}
                number={number}
                onChanged={reload}
              />
            )}
          </div>
        </div>
      )}
      <IssueDialog
        open={writing}
        target={target}
        editing={null}
        onClose={closeWriter}
        onDone={created}
      />
    </div>
  );
}

/** The GitHub page, for the project in the route. */
export function GitHubPage() {
  const { projectId } = route.useParams();
  const [projects, setProjects] = useState<Project[] | null>(null);

  useEffect(() => {
    projectsApi.list().then(setProjects, (error: unknown) => console.error(error));
  }, []);

  const project = projects?.find((item) => item.id === projectId);
  return project && projects ? (
    <Content key={project.id} project={project} projects={projects} />
  ) : null;
}
