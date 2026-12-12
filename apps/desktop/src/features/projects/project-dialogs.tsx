import { CloneDialog } from "./clone-dialog";
import { CreateDialog } from "./create-dialog";
import { RemoveDialog } from "./remove-dialog";
import { WorktreesDialog } from "./worktrees-dialog";

/** The dialogs to create, clone and remove projects and to manage their worktrees. Mounted once. */
export function ProjectDialogs() {
  return (
    <>
      <CreateDialog />
      <CloneDialog />
      <RemoveDialog />
      <WorktreesDialog />
    </>
  );
}
