import { ChangesSection } from "./changes-section";
import { GitSection } from "./git-section";
import { PullRequestSection } from "./pull-request/pull-request-section";
import { SubagentsSection } from "./subagents-section";
import { WorkspaceSection } from "./workspace-section";

/** The right panel, shown only with an open session: its workspace, its subagents and what it changed. */
export function RightPanel() {
  return (
    <>
      <WorkspaceSection />
      <SubagentsSection />
      <ChangesSection />
      <GitSection />
      <PullRequestSection />
    </>
  );
}
