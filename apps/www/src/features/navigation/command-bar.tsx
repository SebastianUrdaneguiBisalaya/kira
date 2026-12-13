"use client";

import { useHotkeys } from "@usehotkeys/react";
import { useCallback, useRef, useState } from "react";
import type { FocusEvent, KeyboardEvent } from "react";

import { KiraMark } from "#components/kira-mark";
import { scrollToSection } from "#lib/scroll-to-section";
import { buttonVariants } from "@kira/ui/components/button";
import { Command, CommandInput, CommandItem, CommandList } from "@kira/ui/components/command";
import { cn } from "@kira/ui/lib/utils";

import { site } from "../../app/site";
import { sections } from "./sections";
import { useCurrentSection } from "./use-current-section";

/** The navigation: a message box like the app's, fixed at the bottom. `/` focuses it. */
export function CommandBar() {
  const input = useRef<HTMLInputElement>(null);
  const [query, setQuery] = useState("");
  const [available, setAvailable] = useState<readonly (typeof sections)[number][] | null>(null);
  const current = useCurrentSection();
  const open = available !== null;

  useHotkeys(
    "/",
    useCallback((event) => {
      event.preventDefault();
      input.current?.focus();
    }, []),
  );

  const show = () => setAvailable(sections.filter(({ id }) => document.getElementById(id)));
  const close = () => {
    setAvailable(null);
    setQuery("");
  };
  const run = (action: () => void) => {
    close();
    input.current?.blur();
    action();
  };
  const onBlur = (event: FocusEvent) => {
    if (!event.currentTarget.contains(event.relatedTarget)) close();
  };
  const onKeyDown = (event: KeyboardEvent) => {
    if (event.key === "Escape") run(() => {});
  };
  return (
    // Slides out of the way of the app window; focusing it with `/` brings it back.
    <header className="fixed bottom-4 left-1/2 z-50 w-[min(520px,calc(100%-24px))] -translate-x-1/2 transition-[translate,opacity] duration-300 [html[data-showcase]_&:not(:focus-within)]:pointer-events-none [html[data-showcase]_&:not(:focus-within)]:translate-y-[150%] [html[data-showcase]_&:not(:focus-within)]:opacity-0">
      <Command
        label="Go to a section"
        onBlur={onBlur}
        onKeyDown={onKeyDown}
        className="h-auto rounded-2xl! border border-white/15 p-0 shadow-[0_14px_44px_#000a] focus-within:border-white/35"
      >
        {open && (
          // Keeps the focus in the input while an item is pressed.
          <CommandList
            onMouseDown={(event) => event.preventDefault()}
            className="max-h-none border-b p-[7px]"
          >
            {available.map(({ id, label }) => (
              <CommandItem
                key={id}
                value={`/${id} ${label}`}
                onSelect={() => run(() => scrollToSection(id))}
                className="min-h-11 justify-between gap-4 rounded-[9px]! px-3 py-2.5 text-[15px] [&>svg]:hidden"
              >
                <code className="font-mono">/{id}</code>
                <span className="text-muted-foreground">{label}</span>
              </CommandItem>
            ))}
            <CommandItem
              value="/docs Documentation"
              onSelect={() => run(() => window.location.assign("/docs"))}
              className="min-h-11 justify-between gap-4 rounded-[9px]! px-3 py-2.5 text-[15px] [&>svg]:hidden"
            >
              <code className="font-mono">/docs</code>
              <span className="text-muted-foreground">Documentation</span>
            </CommandItem>
            <CommandItem
              value="/github Source code"
              onSelect={() => run(() => window.open(site.repository, "_blank", "noopener"))}
              className="min-h-11 justify-between gap-4 rounded-[9px]! px-3 py-2.5 text-[15px] [&>svg]:hidden"
            >
              <code className="font-mono">/github</code>
              <span className="text-muted-foreground">Source code</span>
            </CommandItem>
          </CommandList>
        )}
        <div className="flex items-center gap-1 p-[7px]">
          <a
            href="#top"
            aria-label="Kira, back to the top"
            onClick={(event) => {
              event.preventDefault();
              scrollToSection("top");
            }}
            className={cn(buttonVariants({ variant: "ghost" }), "size-11 rounded-[10px]")}
          >
            <KiraMark className="size-6" />
          </a>
          {/* The design has a bare field: no border, fill or search icon around the text. */}
          <div className="min-w-0 flex-1 **:data-[slot=command-input-wrapper]:p-0 **:data-[slot=input-group]:h-11! **:data-[slot=input-group]:border-0! **:data-[slot=input-group]:bg-transparent! **:data-[slot=input-group]:ring-0! **:data-[slot=input-group-addon]:hidden!">
            <CommandInput
              ref={input}
              value={query}
              onValueChange={setQuery}
              onFocus={show}
              placeholder={current === "top" ? "Type / to navigate" : `/${current}`}
              className="px-1 font-mono text-base placeholder:text-[#b9b4ae]"
            />
          </div>
          <a
            href="#download"
            onClick={(event) => {
              event.preventDefault();
              scrollToSection("download");
            }}
            className={cn(
              buttonVariants(),
              "h-11 rounded-[10px] px-[17px] text-base font-semibold hover:bg-[#f8cfc2]",
            )}
          >
            Download
          </a>
        </div>
      </Command>
    </header>
  );
}
