"use client";

import { GraniteCanvas } from "#components/granite-canvas";

import { site } from "../../app/site";
import { downloads, projectLinks, releases } from "./downloads";
import { slabLayout, slabLight } from "./slab-layout";

/** The slab again, with the downloads cut across it, and who made this. */
export function DownloadFooter() {
  return (
    <footer
      id="download"
      className="relative overflow-hidden bg-background pt-[clamp(5rem,13vh,8.75rem)] pb-[120px]"
    >
      <GraniteCanvas layout={slabLayout} light={slabLight} className="absolute inset-0 size-full" />
      <div className="relative px-[max(5vw,1.25rem)]">
        <h2 className="font-heading text-[clamp(1.875rem,min(3.6vw,7vh),3.5rem)] leading-[1.08] font-medium tracking-[-0.035em]">
          Download
        </h2>
        <ul className="mt-11 border-b border-white/15">
          {downloads.map((download) => (
            <li key={download.system}>
              <a
                href={releases}
                target="_blank"
                rel="noreferrer"
                className="flex min-h-[clamp(3.75rem,8vh,4.75rem)] flex-wrap items-center justify-between gap-x-6 gap-y-2 border-t border-white/15 py-3 transition-[padding,color] duration-250 hover:pl-6 hover:text-primary focus-visible:pl-6 focus-visible:text-primary motion-reduce:transition-none"
              >
                <span className="font-heading text-[clamp(1.25rem,2vw,1.75rem)] leading-tight font-medium tracking-[-0.02em]">
                  {download.system}
                </span>
                <code className="font-mono text-sm text-[#c9c4be]">{download.file}</code>
              </a>
            </li>
          ))}
        </ul>
        <div className="mt-[52px] flex flex-wrap justify-between gap-x-12 gap-y-[22px] text-sm text-[#dad5cf]">
          <p className="max-w-[44em] text-pretty">
            Made by{" "}
            <a
              href={site.author.url}
              target="_blank"
              rel="noreferrer"
              className="underline underline-offset-4"
            >
              {site.author.name}
            </a>
            . Apache 2.0 with the Commons Clause: use it, change it and share it, but don’t sell it.
            Kira is independent and not affiliated with or endorsed by Anthropic.
          </p>
          <nav aria-label="Project" className="flex flex-wrap gap-x-6 gap-y-2">
            {projectLinks.map((link) => (
              <a
                key={link.label}
                href={link.href}
                target="_blank"
                rel="noreferrer"
                className="py-1.5 underline underline-offset-4"
              >
                {link.label}
              </a>
            ))}
          </nav>
        </div>
      </div>
    </footer>
  );
}
