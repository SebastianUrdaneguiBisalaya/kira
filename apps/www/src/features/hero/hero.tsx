import { ClaudeAI, CodexDark, GoogleAntigravity, OpenCodeDark } from "@ridemountainpig/svgl-react";
import Link from "next/link";

import { AppWindow } from "#components/app-window/app-window";
import { buttonVariants } from "@kira/ui/components/button";
import { cn } from "@kira/ui/lib/utils";

/**
 * The logos around the headline. They have cells of their own, so they never cover it: beside it
 * on a wide screen, and above and below it on a narrow one. Each starts at another point of the
 * same movement.
 */
const logos = [
  {
    id: "claude",
    Icon: ClaudeAI,
    delay: "0s",
    className:
      "col-start-1 row-start-1 -rotate-6 justify-self-start min-[1000px]:mb-6 min-[1000px]:justify-self-center min-[1000px]:self-end",
  },
  {
    id: "codex",
    Icon: CodexDark,
    delay: "-3.5s",
    className:
      "col-start-2 row-start-1 rotate-6 justify-self-end min-[1000px]:col-start-3 min-[1000px]:mb-10 min-[1000px]:justify-self-center min-[1000px]:self-end",
  },
  {
    id: "antigravity",
    Icon: GoogleAntigravity,
    delay: "-5s",
    className:
      "col-start-1 row-start-3 rotate-6 justify-self-start min-[1000px]:row-start-2 min-[1000px]:mt-10 min-[1000px]:self-start",
  },
  {
    id: "opencode",
    Icon: OpenCodeDark,
    delay: "-1.5s",
    className:
      "col-start-2 row-start-3 -rotate-6 justify-self-end min-[1000px]:col-start-3 min-[1000px]:row-start-2 min-[1000px]:mt-6 min-[1000px]:self-start",
  },
];

/** The first screen: the headline, centred between the logos, and the app right under it. */
export function Hero() {
  return (
    <section id="top" className="px-[max(4vw,1rem)] pb-24">
      <div className="mx-auto grid max-w-[1240px] grid-cols-2 gap-x-6 gap-y-8 pt-[clamp(3rem,9vh,5.5rem)] pb-[clamp(3rem,7vh,4.5rem)] min-[1000px]:grid-cols-[minmax(5.5rem,1fr)_minmax(0,auto)_minmax(5.5rem,1fr)] min-[1000px]:gap-y-0">
        {logos.map(({ id, Icon, delay, className }) => (
          <span
            key={id}
            aria-hidden="true"
            style={{ animationDelay: delay }}
            className={cn("motion-safe:animate-float mx-[8vw] min-[1000px]:mx-0", className)}
          >
            <Icon className="size-10 min-[1000px]:size-14" />
          </span>
        ))}
        <div className="col-span-2 col-start-1 row-start-2 flex flex-col items-center text-center min-[1000px]:col-span-1 min-[1000px]:col-start-2 min-[1000px]:row-span-2 min-[1000px]:row-start-1">
          <h1 className="max-w-[12.5em] font-heading text-[clamp(2.25rem,5vw,4.25rem)] leading-[1.08] font-semibold tracking-[-0.04em] text-balance">
            One desktop app for all your coding agents
          </h1>
          <p className="mt-6 max-w-[35em] text-lg text-balance text-muted-foreground">
            One issue, one worktree, one session, and several of them at once. It runs the Claude
            Code, Codex, Antigravity CLI and OpenCode you already have installed.
          </p>
          <div className="mt-8 flex flex-wrap justify-center gap-3">
            <a
              href="#download"
              className={cn(
                buttonVariants(),
                "h-12 rounded-[11px] px-[22px] text-[1.0625rem] font-semibold",
              )}
            >
              Download the beta
            </a>
            <Link
              href="/docs"
              className={cn(
                buttonVariants({ variant: "outline" }),
                "h-12 rounded-[11px] px-[22px] text-[1.0625rem] font-semibold",
              )}
            >
              Read the documentation
            </Link>
          </div>
        </div>
      </div>
      <AppWindow />
    </section>
  );
}
