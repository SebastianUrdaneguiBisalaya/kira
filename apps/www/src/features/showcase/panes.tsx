import { ClaudeAI, OpenAIDark } from "@ridemountainpig/svgl-react";
import type { ComponentType, ReactNode, SVGProps } from "react";

import type { Scene } from "#components/app-window/window-frame";
import { Badge } from "@kira/ui/components/badge";

/** One feature of the app: what it says and which part of the window shows it. */
export type Pane = {
  id: string;
  title: string;
  text: ReactNode;
  /** What the app window shows; the agent working unless given. */
  scene?: Scene;
  /** `data-part` names of the app window. */
  parts: readonly string[];
  label: string;
};

/** An agent as it is mentioned in a message, inside a sentence. */
function Mention({ name, Icon }: { name: string; Icon: ComponentType<SVGProps<SVGSVGElement>> }) {
  return (
    <Badge variant="secondary" className="h-6 align-middle text-sm">
      <Icon aria-hidden="true" />@{name}
    </Badge>
  );
}

export const panes: Pane[] = [
  {
    id: "sessions",
    title: "Sessions that don’t touch each other",
    text: "Run several at once, in one project or across many. Each works in the project folder or in its own git worktree, and the list puts first the ones waiting for you, then those working, with the agent that runs each one.",
    parts: ["sidebar"],
    label:
      "The sidebar of Kira, listing by state the sessions of two projects, each with its branch and its agent",
  },
  {
    id: "permissions",
    title: "You decide how much it asks",
    text: "Every session has its own model, from Claude, Codex, Antigravity or OpenCode, and its own permission mode. Ask waits for your approval, Auto-accept edits lets file changes through, and Plan only proposes.",
    parts: ["approval"],
    label: "A request to run the tests, with Allow, Always allow and Deny",
  },
  {
    id: "subagents",
    title: "Subagents in plain sight",
    text: "When the agent splits the work, you see what each subagent is doing and for how long. With Claude and Codex, stop one without stopping the session.",
    parts: ["subagents"],
    label: "Two running subagents with their time and a button to stop each",
  },
  {
    id: "git",
    title: "From the diff to the merge, in one window",
    text: "Review, commit, push and open the pull request beside the conversation. Follow GitHub Actions and re-run the jobs that failed, or send the failed checks and the comments to the agent.",
    parts: ["git"],
    label: "The changed files, the commit message, the branch and its pull request",
  },
  {
    id: "comments",
    title: "Comment right on the diff",
    text: "Pick a line, or several, and write what should change. Your comments wait until you send them together, and the agent gets each one with its file, its lines and the code.",
    scene: "comments",
    parts: ["comment", "review-bar"],
    label: "A comment under a line of a diff, and the button that sends the comments to the agent",
  },
  {
    id: "shared-work",
    title: "One message, several agents",
    text: (
      <>
        Mention <Mention name="claude" Icon={ClaudeAI} /> and{" "}
        <Mention name="codex" Icon={OpenAIDark} /> to share the work. They do their parts at the
        same time, those that change files in their own git worktree, and you get the results
        together. Follow each one, or stop only that one.
      </>
    ),
    scene: "guest",
    parts: ["guest"],
    label: "A message that gives a task to Claude and another to Codex, and both working on them",
  },
  {
    id: "second-opinion",
    title: "A second opinion on the diff",
    text: "Have another agent review all the changes. It leaves its comments on the lines they are about, and you choose which ones go to the agent of the session.",
    scene: "review",
    parts: ["agent-comment", "agent-review"],
    label: "A comment by Codex under a line of the diff, and the button to choose what to send",
  },
  {
    id: "restore",
    title: "A way back",
    text: "Restore the files of a session to how they were before any message. Tokens, the space left in the context window and, when the agent reports it, the cost stay visible while you work.",
    parts: ["restore", "usage"],
    label: "The button that restores files under a message, and the usage of the session",
  },
  {
    id: "statistics",
    title: "See where your usage goes",
    text: "One page with your activity of the last year, and your turns, tokens and time worked of the last day, week, month or quarter, with the cost when the agent reports it. Compare agents, projects and models, also after deleting their sessions.",
    scene: "statistics",
    parts: ["statistics"],
    label: "The statistics page: a year of activity, the totals of a month and the tokens by agent",
  },
];
