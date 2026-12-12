import { CloneDialog } from "./clone-dialog";
import { CreateDialog } from "./create-dialog";
import { DeleteRepositoryDialog } from "./delete-repository-dialog";
import { PublishDialog } from "./publish-dialog";
import { RemoveDialog } from "./remove-dialog";
import { WorktreesDialog } from "./worktrees-dialog";

/** The dialogs to create, clone, remove and publish projects, to delete their repositories and to manage their worktrees. Mounted once. */
export function ProjectDialogs() {
  return (
    <>
      <CreateDialog />
      <CloneDialog />
      <RemoveDialog />
      <WorktreesDialog />
      <PublishDialog />
      <DeleteRepositoryDialog />
    </>
  );
}
