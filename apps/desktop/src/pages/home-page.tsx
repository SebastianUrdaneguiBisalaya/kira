import { Outlet, useParams } from "@tanstack/react-router";

import { RightPanel } from "../features/panel/panel";
import { useText } from "../features/preferences/store";
import { useSelectedSession } from "../features/sessions/navigation";
import { SessionMenu } from "../features/sessions/session-menu";
import { useSession } from "../features/sessions/use-session";
import { Sidebar } from "../features/sidebar/sidebar";
import { AppLayout } from "../layouts/app-layout";

/** The main page, shown once onboarding is done: the sidebar and the chat route inside the layout. */
export function HomePage() {
  const t = useText();
  const session = useSession(useSelectedSession());
  const onGitHub = useParams({ strict: false, select: (params) => params.projectId !== undefined });
  return (
    <AppLayout
      title={
        session ? <SessionMenu session={session} /> : onGitHub ? t("github.title") : t("home.title")
      }
      sidebar={<Sidebar />}
      panel={session ? <RightPanel /> : undefined}
    >
      <Outlet />
    </AppLayout>
  );
}
