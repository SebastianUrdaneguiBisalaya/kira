/** Every route of the app. Pages render inside the layout route, so the sidebar survives navigation. */
import {
  createHashHistory,
  createRootRoute,
  createRoute,
  createRouter,
  lazyRouteComponent,
} from "@tanstack/react-router";

import { App } from "./app";
import { ChatPage } from "./features/chat/chat-page";
import { GitHubPage } from "./features/github/github-page";
import { rangeOf } from "./features/statistics/navigation";
import { HomePage } from "./pages/home-page";

const root = createRootRoute({ component: App });

/** The shell shared by the chat routes; it has no path of its own. */
const home = createRoute({ getParentRoute: () => root, id: "home", component: HomePage });

/** A new session: the greeting and the message box. The project is in the search. */
const index = createRoute({
  getParentRoute: () => home,
  path: "/",
  component: ChatPage,
  // The project the new session is for; without one the message box picks it.
  validateSearch: (search: Record<string, unknown>): { project?: string } =>
    typeof search.project === "string" ? { project: search.project } : {},
});

/** One session's conversation. */
const session = createRoute({
  getParentRoute: () => home,
  path: "/sessions/$sessionId",
  component: ChatPage,
  // The message to go to, removed once it is shown.
  validateSearch: (search: Record<string, unknown>): { message?: number } =>
    typeof search.message === "number" ? { message: search.message } : {},
});

/** Issues and pull requests of one project; the open item and the list are in the search. */
const githubRoute = createRoute({
  getParentRoute: () => home,
  path: "/github/$projectId",
  component: GitHubPage,
  validateSearch: (search: Record<string, unknown>) => ({
    kind:
      search.kind === "pulls"
        ? ("pulls" as const)
        : search.kind === "runs"
          ? ("runs" as const)
          : ("issues" as const),
    number: typeof search.number === "number" ? search.number : undefined,
  }),
});

/** What was spent and when; the time it covers is in the search. Its charts are read when it opens. */
const statisticsRoute = createRoute({
  getParentRoute: () => home,
  path: "/statistics",
  component: lazyRouteComponent(
    () => import("./features/statistics/statistics-page"),
    "StatisticsPage",
  ),
  validateSearch: (search: Record<string, unknown>) => ({ range: rangeOf(search.range) }),
});

export const router = createRouter({
  routeTree: root.addChildren([home.addChildren([index, session, githubRoute, statisticsRoute])]),
  // The app is served from files: a hash keeps every route on `index.html`.
  history: createHashHistory(),
  defaultPreload: false,
});

declare module "@tanstack/react-router" {
  interface Register {
    router: typeof router;
  }
}
