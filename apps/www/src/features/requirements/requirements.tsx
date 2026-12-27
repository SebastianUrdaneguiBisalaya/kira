const lists = [
  {
    title: "What it needs",
    items: [
      "Claude Code, Codex, Antigravity CLI or OpenCode, installed and signed in. One is enough, and several work side by side.",
      "git",
      "GitHub CLI, signed in, for issues, pull requests and Actions.",
    ],
  },
  {
    title: "What to know first",
    items: [
      "Kira never reads or stores your Claude, Codex, Antigravity or OpenCode credentials, and it has no account or telemetry of its own.",
      "It is a beta, made by one developer for daily use.",
      "It has no code editor. You keep yours.",
      "It is not signed with an Apple or Microsoft certificate, so your system will warn you the first time.",
    ],
  },
];

/** What has to be installed, and what to expect. */
export function Requirements() {
  return (
    <section id="requirements" className="bg-background">
      <div className="mx-auto grid max-w-[calc(1240px+10vw)] gap-x-[7vw] gap-y-14 px-[max(5vw,1.25rem)] py-[clamp(5rem,14vh,9.5rem)] min-[900px]:grid-cols-2">
        {lists.map((list) => (
          <div key={list.title}>
            <h2 className="font-heading text-[clamp(1.875rem,3.2vw,2.875rem)] leading-[1.05] font-medium tracking-[-0.035em]">
              {list.title}
            </h2>
            <ul className="mt-7">
              {list.items.map((item) => (
                <li key={item} className="border-t py-[15px] text-pretty">
                  {item}
                </li>
              ))}
            </ul>
          </div>
        ))}
      </div>
    </section>
  );
}
