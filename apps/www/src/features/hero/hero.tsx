"use client";

import { ClaudeAI, CodexDark } from "@ridemountainpig/svgl-react";
import Link from "next/link";
import { useRef } from "react";
import type { ReactNode } from "react";

import { GraniteCanvas } from "#components/granite-canvas";
import type { Granite } from "#lib/granite/renderer";
import { scrollToSection } from "#lib/scroll-to-section";
import { buttonVariants } from "@kira/ui/components/button";
import { cn } from "@kira/ui/lib/utils";

import { heroLayout } from "./hero-layout";
import { useHeroZoom } from "./use-hero-zoom";

/** The first screen: the headline on the slab, and `children` behind the mark. */
export function Hero({ children }: { children?: ReactNode }) {
  const section = useRef<HTMLElement>(null);
  const granite = useRef<Granite>(null);
  useHeroZoom(section, granite);

  return (
    <section
      ref={section}
      id="top"
      className="relative flex flex-col overflow-hidden bg-background motion-safe:h-svh"
    >
      <div
        data-hero="reveal"
        className="bg-[radial-gradient(90%_80%_at_50%_108%,#8d4f41,#4a2822_38%,#171012_78%)] motion-safe:absolute motion-safe:inset-0 motion-safe:opacity-0 motion-reduce:order-last"
      >
        {children}
      </div>
      <div data-hero="slab" className="pointer-events-none absolute inset-x-0 top-0 h-svh">
        <GraniteCanvas
          layout={heroLayout}
          light="mark"
          graniteRef={granite}
          className="size-full opacity-0 transition-opacity duration-300 data-painted:opacity-100"
        />
      </div>
      <div
        data-hero="copy"
        className="relative flex h-svh flex-col justify-end px-[max(5vw,1.25rem)] pt-14 pb-[130px] min-[821px]:justify-center"
      >
        <h1 className="max-w-[9.4em] font-heading text-[clamp(2.25rem,4.8vw,4.5rem)] leading-[0.99] font-medium tracking-[-0.035em] text-balance">
          The desktop app I use to run{" "}
          <span className="whitespace-nowrap">
            <ClaudeAI aria-hidden="true" className="inline-block size-[0.82em] align-[-0.06em]" />{" "}
            Claude
          </span>{" "}
          Code and{" "}
          <span className="whitespace-nowrap">
            <CodexDark aria-hidden="true" className="inline-block size-[0.82em] align-[-0.06em]" />{" "}
            Codex
          </span>
        </h1>
        <p className="mt-7 max-w-[31em] text-lg text-[#d0ccc7]">
          I built Kira around my own workflow: one issue, one worktree, one session, and several of
          them at once. It runs the Claude Code and the Codex you already have installed.
        </p>
        <div className="mt-[34px] flex flex-wrap items-center gap-[26px]">
          <a
            href="#download"
            onClick={(event) => {
              event.preventDefault();
              scrollToSection("download");
            }}
            className={cn(
              buttonVariants(),
              "h-12 rounded-[11px] px-[22px] text-[1.0625rem] font-semibold hover:bg-[#f8cfc2]",
            )}
          >
            Download the beta
          </a>
          <Link href="/docs" className="underline underline-offset-4">
            Read the documentation
          </Link>
        </div>
      </div>
    </section>
  );
}
