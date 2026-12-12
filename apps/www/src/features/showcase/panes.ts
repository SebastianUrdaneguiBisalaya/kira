/** One feature of the app: what it says and which part of the window shows it. */
export type Pane = {
  id: string;
  title: string;
  text: string;
  /** `data-part` names of the app window. */
  parts: readonly string[];
  label: string;
  /** `beside` puts the text on one side of the window, `above` over it. */
  layout: "beside" | "beside-reversed" | "above";
  background: string;
};

export const panes: Pane[] = [
  {
    id: "sessions",
    title: "Sessions that don’t touch each other",
    text: "Run several at once, in one project or across many. Each works in the project folder or in its own git worktree, and the list shows which are working, waiting or done.",
    parts: ["sidebar"],
    label: "The sidebar of Kira, listing sessions of two projects with their state and branch",
    layout: "beside",
    background: "bg-[#101012]",
  },
  {
    id: "permissions",
    title: "You decide how much it asks",
    text: "Every session has its own model and permission mode. Ask waits for your approval, Auto-accept edits lets file changes through, and Plan only proposes.",
    parts: ["approval"],
    label: "A request to run the tests, with Allow, Always allow and Deny",
    layout: "beside-reversed",
    background: "bg-[#47271f]",
  },
  {
    id: "subagents",
    title: "Subagents in plain sight",
    text: "When Claude splits the work, you see what each subagent is doing and for how long. Stop one without stopping the session.",
    parts: ["subagents"],
    label: "Two running subagents with their time and a button to stop each",
    layout: "above",
    background: "bg-[#1c3832]",
  },
  {
    id: "git",
    title: "From the diff to the merge, in one window",
    text: "Review, commit, push and open the pull request beside the conversation. Follow GitHub Actions and re-run the jobs that failed.",
    parts: ["git"],
    label: "The changed files, the commit message, the branch and its pull request",
    layout: "above",
    background: "bg-[#262a45]",
  },
  {
    id: "restore",
    title: "A way back",
    text: "Restore the files of a session to how they were before any message. Tokens, cost and the space left in the context window stay visible while you work.",
    parts: ["restore", "usage"],
    label: "The button that restores files under a message, and the usage of the session",
    layout: "beside",
    background: "bg-[#3b2f1c]",
  },
];
