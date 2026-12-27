/**
 * The document of the message box: plain text, one paragraph per line, where an agent is a single
 * piece drawn as a pill. Its text is what is stored, so the pills are always worked out from it.
 */
import { Extension, Node } from "@tiptap/core";
import type { Editor } from "@tiptap/core";
import { Document } from "@tiptap/extension-document";
import { Paragraph } from "@tiptap/extension-paragraph";
import { Text } from "@tiptap/extension-text";
import { UndoRedo } from "@tiptap/extensions/undo-redo";
import { Fragment, Slice } from "@tiptap/pm/model";
import type { Node as DocumentNode, Schema } from "@tiptap/pm/model";
import { EditorState, Plugin, PluginKey, Selection } from "@tiptap/pm/state";
import type { Transaction } from "@tiptap/pm/state";
import type { EditorView } from "@tiptap/pm/view";
import { ReactNodeViewRenderer } from "@tiptap/react";
import type { ReactNodeViewProps } from "@tiptap/react";
import type { ComponentType } from "react";

import type { ProviderId } from "@kira/ipc";

import { findMentions } from "./mentions";

type Agents = ReadonlySet<ProviderId>;

/**
 * Keeps the agents whose mentions are pills. A change marked with them makes a pill of every
 * mention, also of the one the caret is in.
 */
const mentionable = new PluginKey<Agents>("agentMentions");

const agentsIn = (state: EditorState): Agents => mentionable.getState(state) ?? new Set();

/** Stands for a pill where only its place matters. It is no letter or space, so no word goes past it. */
const PILL = "\uFFFC";

const agentOf = (node: DocumentNode): ProviderId => String(node.attrs.agent);
const mentionText = (node: DocumentNode) => (node.isText ? "" : `@${agentOf(node)}`);

/** The plain text of a document or a line, with agents as `@codex`. */
const textOf = (node: DocumentNode) => node.textBetween(0, node.content.size, "\n", mentionText);

/** One paragraph for each line. */
const paragraphs = (schema: Schema, text: string) =>
  text
    .split(/\r\n?|\n/)
    .map((line) => schema.node("paragraph", null, line === "" ? [] : [schema.text(line)]));

/** Those lines, to be put inside others. */
const sliceOf = (schema: Schema, text: string) =>
  new Slice(Fragment.from(paragraphs(schema, text)), 1, 1);

/**
 * Makes the pills match the text: each mention of these agents is one, and nothing else is.
 * The word being typed at `caret` is left alone. `null` if they already match.
 */
function matchPills(state: EditorState, caret: number | null): Transaction | null {
  const agents = agentsIn(state);
  const changes: { from: number; to: number; node: DocumentNode }[] = [];
  state.doc.forEach((line, offset) => {
    const mentions = findMentions(textOf(line), agents);
    /** How much of the text of the line is before the current piece. */
    let written = 0;
    line.forEach((piece, place) => {
      const from = offset + 1 + place;
      const text = piece.isText ? (piece.text ?? "") : mentionText(piece);
      const end = written + text.length;
      if (piece.isText) {
        for (const mention of mentions) {
          const start = from + mention.start - written;
          const stop = from + mention.end - written;
          const typing = caret !== null && caret > start && caret <= stop;
          if (mention.start >= written && mention.end <= end && !typing) {
            const node = state.schema.node("agentMention", { agent: mention.agent });
            changes.push({ from: start, to: stop, node });
          }
        }
      } else if (!mentions.some((mention) => mention.start === written && mention.end === end)) {
        changes.push({ from, to: from + piece.nodeSize, node: state.schema.text(text) });
      }
      written = end;
    });
  });
  if (changes.length === 0) {
    return null;
  }
  const { tr } = state;
  for (const { from, to, node } of changes) {
    // Where they are after the changes before them.
    tr.replaceWith(tr.mapping.map(from), tr.mapping.map(to), node);
  }
  return tr;
}

/** What the message box is made of, with the component that draws an agent. */
export function messageExtensions(pill: ComponentType<ReactNodeViewProps>) {
  return [
    Document,
    Paragraph,
    Text,
    UndoRedo,
    Node.create({
      name: "agentMention",
      group: "inline",
      inline: true,
      atom: true,
      addAttributes: () => ({ agent: { default: "", rendered: false } }),
      // Read back as text, which becomes a pill again.
      renderHTML: ({ node }) => ["span", mentionText(node)],
      renderText: ({ node }) => mentionText(node),
      addNodeView: () => ReactNodeViewRenderer(pill),
    }),
    Extension.create({
      name: "agentMentions",
      addProseMirrorPlugins() {
        const { editor } = this;
        return [
          new Plugin<Agents>({
            key: mentionable,
            state: {
              init: () => new Set(),
              apply: (tr, agents) => (tr.getMeta(mentionable) as Agents | undefined) ?? agents,
            },
            appendTransaction: (transactions, _before, state) => {
              // Changing the text would break what an input method is composing.
              if (editor.view.composing) {
                return null;
              }
              const every = transactions.some((tr) => tr.getMeta(mentionable) !== undefined);
              const caret = !every && state.selection.empty ? state.selection.head : null;
              return matchPills(state, caret);
            },
          }),
        ];
      },
    }),
  ];
}

/** The plain text of the message box. */
export const readText = (editor: Editor) => textOf(editor.state.doc);

/** What is written before the caret, with each pill as one character; `null` while text is selected. */
export function textBeforeCaret({ state }: Editor) {
  const { empty, head } = state.selection;
  return empty ? state.doc.textBetween(0, head, "\n", PILL) : null;
}

/** Changes the agents whose mentions are pills. It is no change of the user. */
export function showAgents({ state, view }: Editor, agents: Agents) {
  view.dispatch(
    state.tr
      .setMeta(mentionable, agents)
      .setMeta("addToHistory", false)
      .setMeta("preventUpdate", true),
  );
}

/** Replaces everything, with the caret at the end and nothing to undo. */
export function resetText(editor: Editor, text: string) {
  const { schema, plugins } = editor.state;
  const agents = agentsIn(editor.state);
  const doc = schema.topNodeType.create(null, paragraphs(schema, text));
  editor.view.updateState(EditorState.create({ doc, selection: Selection.atEnd(doc), plugins }));
  showAgents(editor, agents);
}

/** Shows a text that changed outside the box. One that only grew keeps the caret and can be undone. */
export function showText(editor: Editor, text: string) {
  const { state, view } = editor;
  const next = text.replace(/\r\n?/g, "\n");
  const current = textOf(state.doc);
  if (next === current) {
    return;
  }
  if (current === "" || !next.startsWith(current)) {
    resetText(editor, next);
    return;
  }
  const end = state.doc.content.size - 1;
  view.dispatch(
    state.tr
      .replace(end, end, sliceOf(state.schema, next.slice(current.length)))
      .setMeta(mentionable, agentsIn(state))
      .setMeta("preventUpdate", true),
  );
}

/** Inserts text in place of the selection, without any format. */
export function pasteText({ state, dispatch }: EditorView, text: string) {
  dispatch(
    state.tr
      .replaceSelection(sliceOf(state.schema, text))
      .setMeta(mentionable, agentsIn(state))
      .setMeta("paste", true)
      .scrollIntoView(),
  );
}

/** Replaces the `length` characters before the caret. */
export function replaceBeforeCaret({ state, view }: Editor, length: number, text: string) {
  const { head } = state.selection;
  view.dispatch(state.tr.insertText(text, head - length, head).scrollIntoView());
}

/** Deletes the pill next to the caret, whole. Returns whether there was one. */
export function deletePill({ state, dispatch }: EditorView, side: "before" | "after") {
  const { empty, $head, head } = state.selection;
  const node = side === "before" ? $head.nodeBefore : $head.nodeAfter;
  if (!empty || !node || node.isText) {
    return false;
  }
  const from = side === "before" ? head - node.nodeSize : head;
  dispatch(state.tr.delete(from, from + node.nodeSize).scrollIntoView());
  return true;
}
