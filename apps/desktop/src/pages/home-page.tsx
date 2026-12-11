import { AppearanceControls } from "../features/preferences/appearance-controls";
import { useText } from "../features/preferences/store";
import { Sidebar } from "../features/sidebar/sidebar";
import { AppLayout } from "../layouts/app-layout";

/** The main page, shown once onboarding is done. A placeholder until the interface is built. */
export function HomePage() {
  const t = useText();
  return (
    <AppLayout title={t("home.title")} sidebar={<Sidebar />}>
      <div className="flex h-full flex-col items-center justify-center gap-6">
        <h2 className="font-heading text-3xl font-semibold">Kira</h2>
        <AppearanceControls />
      </div>
    </AppLayout>
  );
}
