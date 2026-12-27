import type { CSSProperties } from "react";

import type { Project } from "@kira/ipc";
import { Avatar, AvatarFallback, AvatarImage } from "@kira/ui/components/avatar";

import { usePictures } from "./pictures";

/** The golden angle: however many projects there are, their hues stay apart. */
const HUE_STEP = 137.508;

/** The first letters of the first two words of a name, or the first two of its only word. */
function initialsOf(name: string) {
  const [first = "", second] = name
    .replaceAll(/(\p{Ll})(\p{Lu})/gu, "$1 $2")
    .split(/[^\p{L}\p{N}]+/u)
    .filter(Boolean);
  const letters = second ? [...first].slice(0, 1).concat([...second].slice(0, 1)) : [...first];
  return letters.slice(0, 2).join("").toUpperCase();
}

/**
 * What tells a project apart at a glance: the picture of the organization that owns its repository,
 * or its initials on a color of its own. Shown next to its name, so it says nothing by itself.
 */
export function ProjectIcon({ project }: { project: Project }) {
  const picture = usePictures((state) => state[project.id]);
  const color = { "--project-hue": (project.color * HUE_STEP) % 360 } as CSSProperties;
  return (
    <Avatar aria-hidden="true" className="size-4 rounded-sm after:rounded-sm">
      {picture && <AvatarImage src={picture} alt="" className="rounded-sm" />}
      <AvatarFallback
        style={color}
        className="rounded-sm bg-project text-[0.5rem] leading-none font-bold text-project-foreground"
      >
        {initialsOf(project.name)}
      </AvatarFallback>
    </Avatar>
  );
}
