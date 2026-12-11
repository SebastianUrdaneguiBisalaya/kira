import { useHotkeyAction } from "@usehotkeys/react";
import { ArrowUpIcon, ImagePlusIcon, SquareIcon, XIcon } from "lucide-react";
import { useRef, useState } from "react";
import type { ClipboardEvent, KeyboardEvent } from "react";

import { sessions } from "@kira/ipc";
import type { PermissionMode, ProjectId, SessionId, Workspace } from "@kira/ipc";
import { Button } from "@kira/ui/components/button";
import {
  InputGroup,
  InputGroupAddon,
  InputGroupButton,
  InputGroupTextarea,
} from "@kira/ui/components/input-group";

import { usePreferences, useText } from "../preferences/store";
import { useSidebar } from "../sidebar/store";
import { ContextMeter } from "./context-meter";
import { ModeSelect } from "./mode-select";
import { ModelSelect } from "./model-select";
import type { ModelChoice } from "./model-select";
import { sendMessage } from "./send";
import { useChat } from "./store";
import { SubagentBar } from "./subagent-bar";
import { Suggestions } from "./suggestions";
import { TargetRow } from "./target-row";
import { thumbnail } from "./thumbnail";
import { useProjectList, useSessionRecord, useSuggestedWorkspace } from "./use-composer-data";
import { useProviders } from "./use-providers";
import { tokenAt, useSuggestions } from "./use-suggestions";
import type { Suggestion } from "./use-suggestions";

interface Attachment {
  id: number;
  preview: string;
}

/** Sends an image to the backend, which keeps it until the message goes. */
async function upload(blob: Blob): Promise<Attachment> {
  const [buffer, preview] = await Promise.all([blob.arrayBuffer(), thumbnail(blob)]);
  return { id: await sessions.attachImage(new Uint8Array(buffer)), preview };
}

/** The message box, always at the bottom. With no session open, its first message creates one. */
export function Composer({ session }: { session: SessionId | null }) {
  const t = useText();
  const saved = usePreferences((state) => state.saved);
  const sidebarProject = useSidebar((state) => state.project);
  const chat = useChat((state) => (session ? state.chats[session] : undefined));
  const [record, setRecord] = useSessionRecord(session);
  const providers = useProviders();
  const projects = useProjectList();

  const [text, setText] = useState("");
  const [caret, setCaret] = useState(0);
  const [attachments, setAttachments] = useState<Attachment[]>([]);
  const [sending, setSending] = useState(false);
  const [failed, setFailed] = useState(false);
  const [active, setActive] = useState(0);
  const [closedAt, setClosedAt] = useState<number | null>(null);
  const [projectPick, setProjectPick] = useState<ProjectId | null>(null);
  const [workspacePick, setWorkspacePick] = useState<Workspace | null>(null);
  const [choicePick, setChoicePick] = useState<ModelChoice | null>(null);
  const [modePick, setModePick] = useState<PermissionMode | null>(null);
  const box = useRef<HTMLTextAreaElement>(null);
  const files = useRef<HTMLInputElement>(null);

  // The project and the place of a new session.
  const project =
    (projectPick && projects.some((item) => item.id === projectPick) ? projectPick : null) ??
    (sidebarProject && projects.some((item) => item.id === sidebarProject)
      ? sidebarProject
      : null) ??
    projects[0]?.id ??
    null;
  const suggested = useSuggestedWorkspace(session ? null : project);
  const workspace = workspacePick ?? suggested ?? "projectFolder";

  // The model and the mode: the session's own, or the defaults of a new one.
  const firstProvider = providers?.providers.find((item) => item.models.length > 0);
  const firstModel = firstProvider?.models[0];
  const defaultChoice: ModelChoice | null =
    saved?.sessionProvider && saved.sessionModel
      ? { provider: saved.sessionProvider, model: saved.sessionModel }
      : firstProvider && firstModel
        ? { provider: firstProvider.id, model: firstModel.id }
        : null;
  const choice: ModelChoice | null = record
    ? { provider: record.provider, model: record.model }
    : (choicePick ?? defaultChoice);
  const mode: PermissionMode =
    record?.permissionMode ?? modePick ?? saved?.sessionPermissionMode ?? "ask";
  const capabilities = providers?.providers.find(
    (item) => item.id === choice?.provider,
  )?.capabilities;

  const state = chat?.state ?? "done";
  const busy = state !== "done";
  const dir = record?.workingDir ?? projects.find((item) => item.id === project)?.path ?? null;

  // Suggestions for the word at the caret.
  const token = tokenAt(text, caret);
  const suggestions = useSuggestions(
    token,
    dir,
    choice?.provider ?? null,
    capabilities?.commands ?? false,
  );
  const open = token !== null && closedAt !== token.start && suggestions.length > 0;
  const highlighted = Math.min(active, Math.max(0, suggestions.length - 1));

  const canSend =
    !sending && !busy && (text.trim() !== "" || attachments.length > 0) && (session || project);

  const pick = (item: Suggestion) => {
    if (!token) {
      return;
    }
    const inserted = `${item.kind === "command" ? "/" : "@"}${item.value} `;
    const next = text.slice(0, token.start) + inserted + text.slice(caret);
    setText(next);
    setCaret(token.start + inserted.length);
    setActive(0);
    box.current?.focus();
  };

  const submit = () => {
    if (!canSend) {
      return;
    }
    const message = text.trim();
    const sent = attachments.map((item) => item.id);
    const target = project
      ? { project, workspace, choice: choicePick ?? defaultChoice, mode: modePick ?? mode }
      : null;
    setSending(true);
    setFailed(false);
    sendMessage(session, message, sent, session ? null : target).then(
      () => {
        setText("");
        setCaret(0);
        setAttachments([]);
        setSending(false);
        return undefined;
      },
      (error: unknown) => {
        console.error(error);
        setFailed(true);
        setSending(false);
      },
    );
  };

  const stop = () => {
    if (session && busy) {
      sessions.stop(session).catch((error: unknown) => console.error(error));
    }
  };

  const change = (next: { choice?: ModelChoice; mode?: PermissionMode }) => {
    const model = next.choice ?? choice;
    const permission = next.mode ?? mode;
    if (!record || !model) {
      if (next.choice) {
        setChoicePick(next.choice);
      }
      if (next.mode) {
        setModePick(next.mode);
      }
      return;
    }
    sessions.setSettings(record.id, model.model, permission).then(
      () => {
        setRecord({ ...record, model: model.model, permissionMode: permission });
        return undefined;
      },
      (error: unknown) => console.error(error),
    );
  };

  const attach = (blobs: Blob[]) => {
    for (const blob of blobs) {
      upload(blob).then(
        (image) => {
          setAttachments((others) => [...others, image]);
          return undefined;
        },
        (error: unknown) => console.error(error),
      );
    }
  };

  const onKeyDown = (event: KeyboardEvent<HTMLTextAreaElement>) => {
    if (open) {
      const last = suggestions.length - 1;
      if (event.key === "ArrowDown" || event.key === "ArrowUp") {
        event.preventDefault();
        const step = event.key === "ArrowDown" ? 1 : -1;
        setActive(
          highlighted + step < 0 ? last : highlighted + step > last ? 0 : highlighted + step,
        );
        return;
      }
      const chosen = suggestions[highlighted];
      if ((event.key === "Enter" || event.key === "Tab") && !event.shiftKey && chosen) {
        event.preventDefault();
        pick(chosen);
        return;
      }
      if (event.key === "Escape" && token) {
        event.preventDefault();
        setClosedAt(token.start);
        return;
      }
    }
    if (event.key === "Enter" && !event.shiftKey && !event.nativeEvent.isComposing) {
      event.preventDefault();
      submit();
    }
  };

  const onPaste = (event: ClipboardEvent<HTMLTextAreaElement>) => {
    const images = [...event.clipboardData.files].filter((file) => file.type.startsWith("image/"));
    if (images.length > 0 && capabilities?.images) {
      event.preventDefault();
      attach(images);
    }
  };

  useHotkeyAction("focusComposer", () => box.current?.focus(), {
    label: t("keymap.focusComposer"),
  });
  useHotkeyAction("stopSession", stop, { label: t("keymap.stopSession") });

  return (
    <div className="mx-auto w-full max-w-3xl shrink-0 px-4 pb-4">
      {session && chat && (
        <SubagentBar
          session={session}
          subagents={chat.subagents}
          canStop={capabilities?.stop_subagents ?? false}
        />
      )}
      {!session && project && (
        <TargetRow
          projects={projects}
          project={project}
          workspace={workspace}
          onProject={setProjectPick}
          onWorkspace={setWorkspacePick}
        />
      )}
      <div className="relative">
        {open && <Suggestions items={suggestions} active={highlighted} onPick={pick} />}
        <InputGroup className="rounded-xl">
          {attachments.length > 0 && (
            <InputGroupAddon align="block-start" className="flex-wrap">
              {attachments.map((item) => (
                <span key={item.id} className="relative">
                  <img src={item.preview} alt="" className="size-12 rounded-md object-cover" />
                  <Button
                    variant="secondary"
                    size="icon-xs"
                    aria-label={t("chat.attachment.remove")}
                    className="absolute -top-1.5 -right-1.5 size-4 rounded-full"
                    onClick={() =>
                      setAttachments((others) => others.filter((other) => other.id !== item.id))
                    }
                  >
                    <XIcon className="size-3" />
                  </Button>
                </span>
              ))}
            </InputGroupAddon>
          )}
          <InputGroupTextarea
            ref={box}
            value={text}
            placeholder={
              project || session ? t("chat.composer.placeholder") : t("chat.composer.noProject")
            }
            className="max-h-48 min-h-12 text-[13px]"
            aria-invalid={failed || undefined}
            onChange={(event) => {
              setText(event.target.value);
              setCaret(event.target.selectionStart);
              setActive(0);
              setClosedAt(null);
              setFailed(false);
            }}
            onSelect={(event) => setCaret(event.currentTarget.selectionStart)}
            onKeyDown={onKeyDown}
            onPaste={onPaste}
          />
          <InputGroupAddon align="block-end">
            {capabilities?.images && (
              <>
                <input
                  ref={files}
                  type="file"
                  accept="image/png,image/jpeg,image/gif,image/webp"
                  multiple
                  hidden
                  onChange={(event) => {
                    attach([...(event.target.files ?? [])]);
                    event.target.value = "";
                  }}
                />
                <InputGroupButton
                  size="icon-xs"
                  aria-label={t("chat.attach")}
                  onClick={() => files.current?.click()}
                >
                  <ImagePlusIcon />
                </InputGroupButton>
              </>
            )}
            {providers && (
              <ModelSelect
                choice={choice}
                providers={providers}
                only={record?.provider}
                disabled={busy}
                onChange={(next) => change({ choice: next })}
              />
            )}
            {capabilities && (
              <ModeSelect
                mode={mode}
                modes={capabilities.permission_modes}
                disabled={busy}
                onChange={(next) => change({ mode: next })}
              />
            )}
            <span className="ml-auto flex items-center gap-1">
              {chat && <ContextMeter totals={chat.totals} />}
              {busy ? (
                <InputGroupButton
                  size="icon-xs"
                  variant="secondary"
                  aria-label={t("chat.stop")}
                  onClick={stop}
                >
                  <SquareIcon />
                </InputGroupButton>
              ) : (
                <InputGroupButton
                  size="icon-xs"
                  variant="default"
                  aria-label={t("chat.send")}
                  disabled={!canSend}
                  onClick={submit}
                >
                  <ArrowUpIcon />
                </InputGroupButton>
              )}
            </span>
          </InputGroupAddon>
        </InputGroup>
      </div>
      {failed && <p className="mt-1 text-destructive">{t("chat.send.failed")}</p>}
    </div>
  );
}
