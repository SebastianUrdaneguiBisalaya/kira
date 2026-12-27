import { ClaudeAI } from "@ridemountainpig/svgl-react";
import {
  ArrowUpIcon,
  BotIcon,
  ChevronDownIcon,
  MicIcon,
  PaperclipIcon,
  SquareIcon,
} from "lucide-react";

import { Button } from "@kira/ui/components/button";
import {
  InputGroup,
  InputGroupAddon,
  InputGroupButton,
  InputGroupTextarea,
} from "@kira/ui/components/input-group";
import { Progress } from "@kira/ui/components/progress";

import { subagents } from "./sample-data";
import type { Scene } from "./window-frame";

/** The running subagents of the agent, the usage of the session and the message box. */
export function Composer({ scene, working }: { scene: Scene; working: boolean }) {
  return (
    <div data-part="composer" className="mx-auto w-full max-w-3xl shrink-0 px-4 pb-4">
      {scene === "working" && (
        <ul data-part="subagent-bar" className="flex flex-col gap-1">
          {subagents.map((subagent) => (
            <li key={subagent.name} className="flex items-center gap-2 text-muted-foreground">
              <BotIcon className="size-3.5 shrink-0" />
              <span className="min-w-0 shimmer truncate motion-reduce:shimmer-none">
                {subagent.name}
              </span>
              <Button variant="ghost" size="icon-xs" aria-label={`Stop ${subagent.name}`}>
                <SquareIcon />
              </Button>
            </li>
          ))}
        </ul>
      )}
      <div className="mb-1.5 flex justify-end">
        <div
          data-part="usage"
          className="flex items-center gap-3 rounded-lg border bg-card px-2.5 py-1 text-2xs text-muted-foreground tabular-nums"
        >
          <span className="flex items-center gap-1.5">
            <Progress value={38} className="w-16" aria-label="Context window" />
            38%
          </span>
          <span>12.4k in · 3.1k out</span>
          <span>$0.42</span>
        </div>
      </div>
      <InputGroup className="rounded-xl">
        <InputGroupTextarea
          readOnly
          aria-label="Message"
          placeholder="Ask anything. @ for files, / for commands."
          className="max-h-48 min-h-12 text-sm md:text-sm"
        />
        <InputGroupAddon align="block-end">
          <InputGroupButton size="icon-xs" aria-label="Attach">
            <PaperclipIcon />
          </InputGroupButton>
          <InputGroupButton size="icon-xs" aria-label="Dictate">
            <MicIcon />
          </InputGroupButton>
          <span className="ml-auto flex items-center gap-1">
            <Button
              variant="ghost"
              size="sm"
              className="gap-1.5 px-2 text-xs font-normal text-muted-foreground"
            >
              <ClaudeAI aria-hidden="true" className="size-3.5" />
              Opus · Ask
              <ChevronDownIcon className="size-3" />
            </Button>
            {working && (
              <InputGroupButton
                size="icon-sm"
                variant="secondary"
                aria-label="Stop"
                className="size-7 rounded-full"
              >
                <SquareIcon />
              </InputGroupButton>
            )}
            <InputGroupButton
              size="icon-sm"
              variant="default"
              aria-label="Send"
              className="size-7 rounded-full"
            >
              <ArrowUpIcon />
            </InputGroupButton>
          </span>
        </InputGroupAddon>
      </InputGroup>
    </div>
  );
}
