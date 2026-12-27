import type { CSSProperties, ReactNode, Ref } from "react";

import type { WindowVariant } from "#hooks/use-fit-scale";
import { cn } from "@kira/ui/lib/utils";

import { Chat } from "./chat";
import { MenuBar } from "./menu-bar";
import { Panel } from "./panel";
import { Sidebar } from "./sidebar";
import { StatusBar } from "./status-bar";

/** What the window shows: the agent working, a comment on its diff, or the work shared between agents. */
export type Scene = "working" | "comments" | "guest";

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
      <MenuBar compact={narrow} />
      <div className="flex min-h-0 flex-1">
        {/* Hidden to have the conversation and the panel side by side in less room. */}
        {!narrow && scene !== "guest" && <Sidebar />}
        <Chat scene={scene} />
        {variant === "full" && <Panel scene={scene} />}
      </div>
      <StatusBar narrow={narrow} />
      {children}
    </div>
  );
}
