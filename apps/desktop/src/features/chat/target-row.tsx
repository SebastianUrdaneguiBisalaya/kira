import { FolderIcon, GitBranchIcon } from "lucide-react";

import type { Project, ProjectId, Workspace } from "@kira/ipc";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@kira/ui/components/select";
import { ToggleGroup, ToggleGroupItem } from "@kira/ui/components/toggle-group";

import { useText } from "../preferences/store";

/** Where a new session works: which project, and its folder or a new worktree. */
export function TargetRow({
  projects,
  project,
  workspace,
  onProject,
  onWorkspace,
}: {
  projects: Project[];
  project: ProjectId;
  workspace: Workspace;
  onProject: (project: ProjectId) => void;
  onWorkspace: (workspace: Workspace) => void;
}) {
  const t = useText();
  const items = projects.map((item) => ({ value: item.id, label: item.name }));
  return (
    <div className="mb-2 flex items-center gap-2 text-muted-foreground">
      <Select
        items={items}
        value={project}
        onValueChange={(value) => {
          if (value) {
            onProject(value);
          }
        }}
      >
        <SelectTrigger size="sm" aria-label={t("chat.target.project")} className="w-auto text-xs">
          <SelectValue />
        </SelectTrigger>
        <SelectContent>
          {items.map((item) => (
            <SelectItem key={item.value} value={item.value} className="text-xs">
              {item.label}
            </SelectItem>
          ))}
        </SelectContent>
      </Select>
      <ToggleGroup
        size="sm"
        spacing={1}
        value={[workspace]}
        onValueChange={(value) => {
          const next = value[0];
          // A group with nothing pressed is not an answer: keep the current one.
          if (next === "projectFolder" || next === "newWorktree") {
            onWorkspace(next);
          }
        }}
      >
        <ToggleGroupItem
          value="projectFolder"
          aria-label={t("chat.target.folder")}
          className="text-xs"
        >
          <FolderIcon />
          {t("chat.target.folder")}
        </ToggleGroupItem>
        <ToggleGroupItem
          value="newWorktree"
          aria-label={t("chat.target.worktree")}
          className="text-xs"
        >
          <GitBranchIcon />
          {t("chat.target.worktree")}
        </ToggleGroupItem>
      </ToggleGroup>
    </div>
  );
}
