import { Outlet } from "@tanstack/react-router";

import { useText } from "../features/preferences/store";
import { Sidebar } from "../features/sidebar/sidebar";
import { AppLayout } from "../layouts/app-layout";

/** The main page, shown once onboarding is done: the sidebar and the chat route inside the layout. */
export function HomePage() {
  const t = useText();
  return (
    <AppLayout title={t("home.title")} sidebar={<Sidebar />}>
      <Outlet />
    </AppLayout>
  );
}
