import { ChatPage } from "../features/chat/chat-page";
import { useText } from "../features/preferences/store";
import { Sidebar } from "../features/sidebar/sidebar";
import { AppLayout } from "../layouts/app-layout";

/** The main page, shown once onboarding is done: the chat. */
export function HomePage() {
  const t = useText();
  return (
    <AppLayout title={t("home.title")} sidebar={<Sidebar />}>
      <ChatPage />
    </AppLayout>
  );
}
