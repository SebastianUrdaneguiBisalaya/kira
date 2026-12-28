import { splitBlock } from "@tiptap/pm/commands";
import { redo, undo } from "@tiptap/pm/history";
import type { EditorView } from "@tiptap/pm/view";
import { EditorContent, NodeViewWrapper, useEditor } from "@tiptap/react";
import type { ReactNodeViewProps } from "@tiptap/react";
import { useImperativeHandle, useLayoutEffect, useMemo, useRef, useState } from "react";
import type { Ref } from "react";

import type { ProviderId, SessionId } from "@kira/ipc";

import { AgentPill } from "./agent-pill";
import { useDrafts } from "./draft-store";
import {
  deletePill,
  messageExtensions,
  pasteText,
  readText,
  replaceBeforeCaret,
  resetText,
  showAgents,
  showText,
  textBeforeCaret,
} from "./message-document";

/** What the message box does when asked from outside. */
export interface MessageEditorHandle {
  focus: () => void;
  /** Replaces the `length` characters before the caret. */
  replaceBeforeCaret: (length: number, text: string) => void;
}

function MentionView({ node, selected }: ReactNodeViewProps) {
  return (
    <NodeViewWrapper as="span">
      <AgentPill agent={String(node.attrs.agent)} selected={selected} />
    </NodeViewWrapper>
  );
}

/** What the system's menus ask for: the message has its own undo, and no bold, italic or such. */
function beforeInput(view: EditorView, event: InputEvent) {
  const { inputType } = event;
  const history = inputType === "historyUndo" ? undo : inputType === "historyRedo" ? redo : null;
  if (history === null && !inputType.startsWith("format")) {
    return false;
  }
  event.preventDefault();
  history?.(view.state, view.dispatch);
  return true;
}

/** Copied lines keep one break between them. Shared, as a new object would set the editor up again. */
const COPIED_LINES = { clipboardTextSerializer: { blockSeparator: "\n" } };

const draftText = (key: SessionId) => useDrafts.getState().drafts[key]?.text ?? "";

/** The text field of the message box. It writes in the draft `draftKey` and shows what changes there. */
export function MessageEditor({
  ref,
  draftKey,
  agents,
  empty,
  placeholder,
  invalid,
  onWrite,
  onCaret,
  onKeyDown,
  onPasteFiles,
}: {
  ref: Ref<MessageEditorHandle>;
  draftKey: SessionId;
  /** The agents whose mentions are drawn as pills. */
  agents: ReadonlySet<ProviderId>;
  empty: boolean;
  placeholder: string;
  invalid: boolean;
  /** The user changed the text. */
  onWrite: () => void;
  /** What is before the caret now, with each pill as one character; `null` while text is selected. */
  onCaret: (before: string | null) => void;
  /** Returns whether the key was used, so it writes nothing. */
  onKeyDown: (event: KeyboardEvent) => boolean;
  /** Returns whether the files were taken, so no text is pasted. */
  onPasteFiles: (files: File[]) => boolean;
}) {
  // Read when something happens, so new callbacks never set the editor up again.
  const latest = useRef({ onKeyDown, onPasteFiles });
  useLayoutEffect(() => {
    latest.current = { onKeyDown, onPasteFiles };
  }, [onKeyDown, onPasteFiles]);

  const [extensions] = useState(() => messageExtensions(MentionView));
  // The draft the editor holds: what is typed always goes to it.
  const shown = useRef(draftKey);

  const editorProps = useMemo(
    () => ({
      attributes: {
        "data-slot": "input-group-control",
        "aria-label": placeholder,
        "aria-multiline": "true",
        // macOS would turn "--" into a dash and quotes into curly ones, which breaks commands.
        // WebKit only substitutes text where it checks spelling.
        spellcheck: "false",
        ...(invalid ? { "aria-invalid": "true" } : {}),
        class:
          "max-h-48 min-h-12 w-full overflow-y-auto px-2.5 py-2 text-sm wrap-anywhere whitespace-pre-wrap outline-none",
      },
      // Keys of an input method that is composing never get here.
      handleKeyDown: (view: EditorView, event: KeyboardEvent) => {
        if (latest.current.onKeyDown(event)) {
          return true;
        }
        if (event.key === "Enter") {
          return splitBlock(view.state, view.dispatch);
        }
        if ((event.key === "Backspace" || event.key === "Delete") && !event.metaKey) {
          return deletePill(view, event.key === "Backspace" ? "before" : "after");
        }
        return false;
      },
      handlePaste: (view: EditorView, event: ClipboardEvent) => {
        const data = event.clipboardData;
        if (data && !latest.current.onPasteFiles([...data.files])) {
          const text = data.getData("text/plain");
          if (text !== "") {
            pasteText(view, text);
          }
        }
        return true;
      },
      handleDOMEvents: { beforeinput: beforeInput },
    }),
    [placeholder, invalid],
  );

  const editor = useEditor({
    extensions,
    editorProps,
    enableInputRules: false,
    enablePasteRules: false,
    coreExtensionOptions: COPIED_LINES,
    onTransaction: ({ editor: current }) => onCaret(textBeforeCaret(current)),
    onUpdate: ({ editor: current }) => {
      const text = readText(current);
      useDrafts.getState().update(shown.current, () => ({ text, failed: false }));
      onWrite();
    },
  });

  // Before the next key, so nothing typed lands in the draft of another session.
  useLayoutEffect(() => {
    shown.current = draftKey;
    resetText(editor, draftText(draftKey));
    // Followed outside React: a render that is late would bring back an older text.
    return useDrafts.subscribe(() => showText(editor, draftText(draftKey)));
  }, [editor, draftKey]);

  useLayoutEffect(() => {
    showAgents(editor, agents);
  }, [editor, agents]);

  useImperativeHandle(
    ref,
    () => ({
      focus: () => editor.view.focus(),
      replaceBeforeCaret: (length, text) => replaceBeforeCaret(editor, length, text),
    }),
    [editor],
  );

  return (
    <div className="relative w-full min-w-0 flex-1">
      {empty && (
        <span
          aria-hidden="true"
          className="pointer-events-none absolute inset-x-2.5 top-2 truncate text-sm text-muted-foreground"
        >
          {placeholder}
        </span>
      )}
      <EditorContent editor={editor} />
    </div>
  );
}
