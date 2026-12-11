import { useText } from "../preferences/store";
import { useLive } from "../sessions/live";
import { ChangesSection } from "./changes-section";
import { SubagentsSection } from "./subagents-section";
import { WorkspaceSection } from "./workspace-section";

/** The right panel: the open session's workspace, its subagents and what it changed. */
export function RightPanel() {
  const t = useText();
  const hasSession = useLive((state) => state.session !== null);
  if (!hasSession) {
    return <p className="p-3 text-xs text-muted-foreground">{t("panel.empty")}</p>;
  }
  return (
    <>
      <WorkspaceSection />
      <SubagentsSection />
      <ChangesSection />
    </>
  );
}
