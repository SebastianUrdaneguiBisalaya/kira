import { ClaudeAI, CodexDark } from "@ridemountainpig/svgl-react";
import Link from "next/link";

import { AppWindow } from "#components/app-window/app-window";
import { buttonVariants } from "@kira/ui/components/button";
import { cn } from "@kira/ui/lib/utils";

/** The first screen: the headline, centred, and the app right under it. */
export function Hero() {
  return (
    <section id="top" className="px-[max(4vw,1rem)] pb-24">
      <div className="flex flex-col items-center pt-[clamp(3rem,9vh,5.5rem)] pb-[clamp(3rem,7vh,4.5rem)] text-center">
        <h1 className="max-w-[15em] font-heading text-[clamp(2.25rem,5vw,4.25rem)] leading-[1.08] font-semibold tracking-[-0.04em] text-balance">
          The desktop app I use to run{" "}
          <span className="whitespace-nowrap">
            <ClaudeAI aria-hidden="true" className="inline-block size-[0.8em] align-[-0.06em]" />{" "}
            Claude Code
          </span>{" "}
          and{" "}
          <span className="whitespace-nowrap">
            <CodexDark aria-hidden="true" className="inline-block size-[0.8em] align-[-0.06em]" />{" "}
            Codex
          </span>
        </h1>
        <p className="mt-6 max-w-[35em] text-lg text-balance text-muted-foreground">
          One issue, one worktree, one session, and several of them at once. It runs the Claude Code
          and the Codex you already have installed.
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
      <AppWindow />
    </section>
  );
}
