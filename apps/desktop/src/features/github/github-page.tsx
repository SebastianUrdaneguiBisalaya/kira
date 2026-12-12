import { Navigate, getRouteApi, useNavigate } from "@tanstack/react-router";
import { CircleDotIcon, GitPullRequestIcon, PlayIcon, PlusIcon } from "lucide-react";
import { useCallback, useEffect, useMemo, useState } from "react";
import type { ReactNode } from "react";

import { ChoiceSelect } from "#components/choice-select";
import { usePagedList } from "#hooks/use-paged-list";
import { github, projects as projectsApi } from "@kira/ipc";
import type { Filter, GitHubTarget, Project } from "@kira/ipc";
import { Button } from "@kira/ui/components/button";
import { Empty, EmptyHeader, EmptyMedia, EmptyTitle } from "@kira/ui/components/empty";
import { ToggleGroup, ToggleGroupItem } from "@kira/ui/components/toggle-group";

import { useText } from "../preferences/store";
import { IssueDialog } from "./issue-dialog";
import { ItemDetail } from "./item-detail";
import { ItemList } from "./item-list";
import { RunDetailView } from "./run-detail";
import { RunList } from "./run-list";
import { ListSkeleton } from "./skeletons";
import { useGithubList } from "./use-github-list";
import type { Kind } from "./use-github-list";

const route = getRouteApi("/home/github/$projectId");

const filters: Filter[] = ["open", "closed", "all"];
const kinds: Kind[] = ["issues", "pulls", "runs"];

/** Runs per page. */
const RUNS_PAGE = 30;

/** A list on the left and the open item on the right. */
function Split({ list, detail }: { list: ReactNode; detail: ReactNode }) {
  return (
    <div className="flex min-h-0 flex-1">
      <div className="flex w-80 shrink-0 flex-col border-r">{list}</div>
      <div className="flex min-w-0 flex-1 [scrollbar-gutter:stable] flex-col overflow-auto p-4">
        {detail}
      </div>
    </div>
  );
}

/** What a pane shows while nothing is open, or when its list is empty. */
function Note({ icon, text }: { icon: ReactNode; text: string }) {
  return (
    <Empty>
      <EmptyHeader>
        <EmptyMedia variant="icon">{icon}</EmptyMedia>
        <EmptyTitle>{text}</EmptyTitle>
      </EmptyHeader>
    </Empty>
  );
}

/** The icon of each kind of item. */
const kindIcons: Record<Kind, ReactNode> = {
  issues: <CircleDotIcon />,
  pulls: <GitPullRequestIcon />,
  runs: <PlayIcon />,
};

/** Where a pane sends the user: another item, or another list. */
type Go = (to: { projectId?: string; kind?: Kind; number?: number }) => void;

/** The issues or the pull requests of the project, by state. */
function ItemsPane({
  project,
  kind,
  filter,
  number,
  go,
}: {
  project: Project;
  kind: "issues" | "pulls";
  filter: Filter;
  number: number | undefined;
  go: Go;
}) {
  const t = useText();
  const { items, loaded, hasMore, loadMore, reload } = useGithubList(project.path, kind, filter);
  const select = useCallback((next: number) => go({ number: next }), [go]);
  return (
    <Split
      list={
        !loaded ? (
          <ListSkeleton />
        ) : items.length === 0 ? (
          <Note icon={kindIcons[kind]} text={t("github.empty")} />
        ) : (
          <ItemList
            items={items}
            selected={number}
            hasMore={hasMore}
            loadMore={loadMore}
            onSelect={select}
          />
        )
      }
      detail={
        number === undefined ? (
          <Note icon={kindIcons[kind]} text={t("github.select")} />
        ) : (
          <ItemDetail
            key={`${project.id}:${kind}:${number}`}
            dir={project.path}
            projectId={project.id}
            kind={kind}
            number={number}
            onChanged={reload}
          />
        )
      }
    />
  );
}

/** The workflow runs of the project. */
function RunsPane({
  project,
  number,
  go,
}: {
  project: Project;
  number: number | undefined;
  go: Go;
}) {
  const t = useText();
  const target = useMemo((): GitHubTarget => ({ kind: "folder", path: project.path }), [project]);
  const fetchPage = useCallback(
    (after: number | null) => github.runs(target, after, RUNS_PAGE),
    [target],
  );
  const { items, loaded, hasMore, loadMore, reload } = usePagedList(fetchPage);
  const select = useCallback((next: number) => go({ number: next }), [go]);
  return (
    <Split
      list={
        !loaded ? (
          <ListSkeleton />
        ) : items.length === 0 ? (
          <Note icon={kindIcons.runs} text={t("github.empty")} />
        ) : (
          <RunList
            items={items}
            selected={number}
            hasMore={hasMore}
            loadMore={loadMore}
            onSelect={select}
          />
        )
      }
      detail={
        number === undefined ? (
          <Note icon={kindIcons.runs} text={t("github.run.select")} />
        ) : (
          <RunDetailView
            key={`${project.id}:${number}`}
            dir={project.path}
            id={number}
            onChanged={reload}
          />
        )
      }
    />
  );
}

/** Issues, pull requests and workflow runs of one project. */
function Content({ project, projects }: { project: Project; projects: Project[] }) {
  const t = useText();
  const navigate = useNavigate();
  const { kind, number } = route.useSearch();
  const [filter, setFilter] = useState<Filter>("open");
  const [writing, setWriting] = useState(false);
  const [available, setAvailable] = useState<boolean | null>(null);
  // Grows when an issue is created, so the list of issues starts again and shows it.
  const [created, setCreated] = useState(0);
  const target = useMemo(
    (): GitHubTarget => ({ kind: "folder", path: project.path }),
    [project.path],
  );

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

  const go = useCallback<Go>(
    (to) =>
      void navigate({
        to: "/github/$projectId",
        params: { projectId: to.projectId ?? project.id },
        search: { kind: to.kind ?? kind, number: to.number },
      }),
    [navigate, project.id, kind],
  );
  const issueCreated = useCallback(
    (next: number) => {
      setCreated((count) => count + 1);
      go({ kind: "issues", number: next });
    },
    [go],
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
        {kind !== "runs" && (
          <ChoiceSelect
            label={t("github.filter")}
            value={filter}
            items={filterItems}
            onChange={setFilter}
          />
        )}
        <Button size="sm" className="ml-auto" onClick={() => setWriting(true)}>
          <PlusIcon />
          {t("github.issue.new")}
        </Button>
      </header>
      {available === false ? (
        <Note icon={<CircleDotIcon />} text={t("github.unavailable")} />
      ) : kind === "runs" ? (
        <RunsPane key={project.id} project={project} number={number} go={go} />
      ) : (
        <ItemsPane
          key={`${kind}:${created}`}
          project={project}
          kind={kind}
          filter={filter}
          number={number}
          go={go}
        />
      )}
      <IssueDialog
        open={writing}
        target={target}
        editing={null}
        onClose={closeWriter}
        onDone={issueCreated}
      />
    </div>
  );
}

/** The GitHub page, for the project in the route. */
export function GitHubPage() {
  const t = useText();
  const { projectId } = route.useParams();
  const { kind } = route.useSearch();
  // Read again for each project, so one deleted from disk meanwhile drops out.
  const [listed, setListed] = useState<{ projectId: string; projects: Project[] } | null>(null);

  useEffect(() => {
    let current = true;
    projectsApi.listAvailable().then(
      (projects) => current && setListed({ projectId, projects }),
      (error: unknown) => console.error(error),
    );
    return () => {
      current = false;
    };
  }, [projectId]);

  if (!listed) {
    return null;
  }
  const project = listed.projects.find((item) => item.id === projectId);
  if (project) {
    return <Content key={project.id} project={project} projects={listed.projects} />;
  }
  // The list is still the one of the project left behind.
  if (listed.projectId !== projectId) {
    return null;
  }
  const first = listed.projects[0];
  return first ? (
    <Navigate
      to="/github/$projectId"
      params={{ projectId: first.id }}
      search={{ kind, number: undefined }}
      replace
    />
  ) : (
    <div className="flex h-full flex-col">
      <Note icon={<CircleDotIcon />} text={t("sidebar.empty.projects")} />
    </div>
  );
}
