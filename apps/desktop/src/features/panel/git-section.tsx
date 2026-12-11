import { useText } from "../preferences/store";
import { useLive } from "../sessions/live";
import { BranchPicker } from "./branch-section";
import { PushRow } from "./push-row";
import { PanelSection } from "./section";

/** The branch, to switch to a new one, and the push of its commits. */
export function GitSection() {
  const t = useText();
  const dir = useLive((state) => state.session?.workingDir ?? null);
  if (!dir) {
    return null;
  }
  return (
    <PanelSection title={t("panel.branch")}>
      <BranchPicker dir={dir} />
      <PushRow dir={dir} />
    </PanelSection>
  );
}
