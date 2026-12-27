"use client";

import Link from "next/link";

import { GraniteCanvas } from "#components/granite-canvas";
import { buttonVariants } from "@kira/ui/components/button";
import { cn } from "@kira/ui/lib/utils";

import { slabLayout, slabLight } from "./slab-layout";

/** The whole screen of an unknown address: the message, centred on the granite slab. */
export function NotFound() {
  return (
    <main className="granite relative flex min-h-svh w-full items-center justify-center overflow-hidden bg-background px-5">
      <GraniteCanvas layout={slabLayout} light={slabLight} className="absolute inset-0 size-full" />
      <div className="relative flex flex-col items-center text-center">
        <p className="font-mono text-sm text-primary">404</p>
        <h1 className="mt-3 font-heading text-[clamp(2.25rem,4.8vw,4.5rem)] leading-[1.05] font-medium tracking-[-0.035em] text-balance">
          Page not found
        </h1>
        <p className="mt-5 max-w-[28em] text-lg text-pretty text-[#d0ccc7]">
          The page you are looking for doesn’t exist or has been moved.
        </p>
        <div className="mt-8 flex flex-wrap items-center justify-center gap-[26px]">
          <Link
            href="/"
            className={cn(
              buttonVariants(),
              "h-12 rounded-[11px] px-[22px] text-[1.0625rem] font-semibold hover:bg-[#f8cfc2]",
            )}
          >
            Back to home
          </Link>
          <Link href="/docs" className="underline underline-offset-4">
            Read the docs
          </Link>
        </div>
      </div>
    </main>
  );
}
