/** Every route of the app. Pages render inside the layout route, so the sidebar survives navigation. */
import {
  createHashHistory,
  createRootRoute,
  createRoute,
  createRouter,
} from "@tanstack/react-router";

import { App } from "./app";
import { ChatPage } from "./features/chat/chat-page";
import { HomePage } from "./pages/home-page";

const root = createRootRoute({ component: App });

/** The shell shared by the chat routes; it has no path of its own. */
const home = createRoute({ getParentRoute: () => root, id: "home", component: HomePage });

/** A new session: the greeting and the message box. */
const index = createRoute({ getParentRoute: () => home, path: "/", component: ChatPage });

/** One session's conversation. */
const session = createRoute({
  getParentRoute: () => home,
  path: "/sessions/$sessionId",
  component: ChatPage,
});

export const router = createRouter({
  routeTree: root.addChildren([home.addChildren([index, session])]),
  // The app is served from files: a hash keeps every route on `index.html`.
  history: createHashHistory(),
  defaultPreload: false,
});

declare module "@tanstack/react-router" {
  interface Register {
    router: typeof router;
  }
}
