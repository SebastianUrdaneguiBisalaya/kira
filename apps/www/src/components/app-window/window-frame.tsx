import type { CSSProperties, ReactNode, Ref } from "react";

import type { WindowVariant } from "#hooks/use-fit-scale";
import { cn } from "@kira/ui/lib/utils";

import { Chat } from "./chat";
import { MenuBar } from "./menu-bar";
import { Panel } from "./panel";
import { busyLists, sessionLists } from "./sample-data";
import { Sidebar } from "./sidebar";
import { StatisticsPage } from "./statistics-page";
import { StatusBar } from "./status-bar";

/**
 * What the window shows: the agent working, a comment on its diff, the work shared between agents,
 * the review of another agent, the statistics page, or a whole team on a busy day.
 */
export type Scene = "working" | "comments" | "guest" | "review" | "statistics" | "team";

/** Whether `scene` leaves the sidebar out, to show all of the rest in less room. */
export const hidesSidebar = (scene?: Scene) =>
  scene === "guest" || scene === "review" || scene === "statistics";

/**
 * The window itself, at a logical size, placed by `style`. It is a picture: nothing in it takes
 * focus or input. `children` are drawn over it.
 */
export function WindowFrame({
  variant,
  scene = "working",
  style,
  frameRef,
  className,
  children,
}: {
  variant: WindowVariant;
  scene?: Scene;
  style: CSSProperties;
  frameRef?: Ref<HTMLDivElement>;
  className?: string;
  children?: ReactNode;
}) {
  const narrow = variant === "narrow";
  const lists = scene === "team" ? busyLists : sessionLists;
  return (
    <div
      ref={frameRef}
      inert
      // The app's neutral dark theme and heading font, whatever the page around it uses.
      data-tint="neutral"
      style={
        {
          ...style,
          "--font-title": '"Space Grotesk Variable", ui-sans-serif, sans-serif',
        } as CSSProperties
      }
      className={cn(
        "absolute top-0 left-0 flex origin-top-left flex-col overflow-hidden rounded-xl border bg-background text-sm text-foreground",
        className,
      )}
    >
      <MenuBar compact={narrow} scene={scene} />
      <div className="flex min-h-0 flex-1">
        {!narrow && !hidesSidebar(scene) && <Sidebar lists={lists} />}
        {scene === "statistics" ? (
          <StatisticsPage />
        ) : (
          <>
            <Chat scene={scene} />
            {variant === "full" && <Panel scene={scene} />}
          </>
        )}
      </div>
      <StatusBar narrow={narrow} running={lists.working.length} />
      {children}
    </div>
  );
}
