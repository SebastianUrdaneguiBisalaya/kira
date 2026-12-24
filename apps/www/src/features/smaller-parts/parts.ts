/** What else the app does, with its shortcut when it has one. */
export const parts: { name: string; text: string; keys?: string }[] = [
  {
    name: "Command palette",
    text: "Find sessions, search inside their messages and run actions.",
    keys: "⌘ K",
  },
  { name: "Terminal", text: "Opens inside the window.", keys: "⌘ J" },
  { name: "New session", text: "In any project, from anywhere.", keys: "⌘ N" },
  { name: "Stop", text: "Ends what the session is doing.", keys: "⌘ ." },
  { name: "Permission mode", text: "Switch without leaving the message box.", keys: "⇧ Tab" },
  { name: "Message box", text: "@ for files, / for commands, plus images.", keys: "⌘ L" },
  { name: "Dictation", text: "Transcribed on your computer. The audio is never stored." },
  { name: "Editors", text: "Open any project in VS Code, Cursor, Zed and others." },
  { name: "Issues", text: "Create, edit, comment on and close them." },
  { name: "Appearance", text: "Light and dark, each with eleven colors." },
];
