import { useHotkeyAction } from "@usehotkeys/react";
import {
  ArrowUpIcon,
  FileIcon,
  ImageIcon,
  MicIcon,
  MicOffIcon,
  PaperclipIcon,
  SquareIcon,
  XIcon,
} from "lucide-react";
import { useCallback, useMemo, useRef, useState } from "react";
import type { ClipboardEvent, KeyboardEvent } from "react";

import { changeGuest, defaultChoice, findModel } from "#lib/models";
import type { ModelChoice } from "#lib/models";
import { dialogs, sessions } from "@kira/ipc";
import type {
  AgentModel,
  Effort,
  PermissionMode,
  ProjectId,
  SessionId,
  Workspace,
} from "@kira/ipc";
import { Alert, AlertAction, AlertDescription } from "@kira/ui/components/alert";
import { Badge } from "@kira/ui/components/badge";
import { Button } from "@kira/ui/components/button";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from "@kira/ui/components/dropdown-menu";
import {
  InputGroup,
  InputGroupAddon,
  InputGroupButton,
  InputGroupTextarea,
} from "@kira/ui/components/input-group";

import { useLayout } from "../../layouts/store";
import { chooseGuestModel } from "../agents/guest-models";
import { useEnabledProviders, useProviders } from "../agents/store";
import { useGuests } from "../agents/use-guests";
import { useDictation } from "../dictation/use-dictation";
import { usePreferences, useText } from "../preferences/store";
import { useProjects } from "../projects/store";
import { useNewSessionProject, useOpenSession, useStartNew } from "../sessions/navigation";
import { useSidebar } from "../sidebar/store";
import { AgentName } from "./agent-name";
import { EMPTY_DRAFT, NEW_SESSION, useDrafts } from "./draft-store";
import type { Attachment, Draft } from "./draft-store";
import { ModelMenu } from "./model-menu";
import { askGuest, sendMessage, stopSession } from "./send";
import { SessionUsage } from "./session-usage";
import { useChat } from "./store";
import { SubagentBar } from "./subagent-bar";
import { Suggestions } from "./suggestions";
import { TargetRow } from "./target-row";
import { thumbnail } from "./thumbnail";
import { useSessionRecord, useSuggestedWorkspace } from "./use-composer-data";
import { tokenAt, useSuggestions } from "./use-suggestions";
import type { Suggestion } from "./use-suggestions";

/**
 * The group dims itself while any button in it is disabled. Here one often is, such as sending with
 * nothing written, and the box can still be used.
 */
const NEVER_DIMMED =
  "has-disabled:[&:not(:has([popover]_:disabled))]:bg-transparent has-disabled:[&:not(:has([popover]_:disabled))]:opacity-100 dark:has-disabled:[&:not(:has([popover]_:disabled))]:bg-input/30";

/** Sends an image to the backend, which keeps it until the message goes. */
async function upload(blob: Blob): Promise<Attachment> {
  const [buffer, preview] = await Promise.all([blob.arrayBuffer(), thumbnail(blob)]);
  return { id: await sessions.attachImage(new Uint8Array(buffer)), preview };
}

/** Text that was not delivered, before what was written since. */
const rejoin = (undelivered: string, written: string) =>
  [undelivered, written].filter((part) => part !== "").join("\n\n");

/** The message box, always at the bottom. With no session open, its first message creates one. */
export function Composer({ session }: { session: SessionId | null }) {
  const t = useText();
  const openSession = useOpenSession();
  const saved = usePreferences((state) => state.saved);
  const sidebarProject = useSidebar((state) => state.project);
  const chat = useChat((state) => (session ? state.chats[session] : undefined));
  const [record, setRecord] = useSessionRecord(session);
  // One turned off is not offered to new sessions, but its own go on.
  const allProviders = useProviders();
  const enabledProviders = useEnabledProviders();
  const providers = session ? allProviders : enabledProviders;
  const projects = useProjects((state) => state.available);

  // Kept outside the page, so leaving it loses nothing and sessions do not share it.
  const draftKey = session ?? NEW_SESSION;
  const {
    text,
    attachments,
    guest: guestPick,
    failed,
  } = useDrafts((state) => state.drafts[draftKey] ?? EMPTY_DRAFT);
  const updateDraft = useDrafts((state) => state.update);
  const write = useCallback(
    (change: Partial<Draft>) => updateDraft(draftKey, () => change),
    [draftKey, updateDraft],
  );
  const setSettingsOpen = useLayout((state) => state.setSettingsOpen);
  const [caret, setCaret] = useState(0);
  const [sending, setSending] = useState(false);
  const [active, setActive] = useState(0);
  const [closedAt, setClosedAt] = useState<number | null>(null);
  // The caret and the suggestions were those of another draft.
  const [shownKey, setShownKey] = useState(draftKey);
  if (shownKey !== draftKey) {
    setShownKey(draftKey);
    setCaret(0);
    setActive(0);
    setClosedAt(null);
  }
  const asked = useNewSessionProject();
  const startNew = useStartNew();
  // Chosen for one project: another one gets its own suggestion.
  const [workspacePick, setWorkspacePick] = useState<{
    project: ProjectId | null;
    workspace: Workspace;
  } | null>(null);
  const [choicePick, setChoicePick] = useState<ModelChoice | null>(null);
  const [modePick, setModePick] = useState<PermissionMode | null>(null);
  const [effortPick, setEffortPick] = useState<Effort | null>(null);
  const box = useRef<HTMLTextAreaElement>(null);
  const files = useRef<HTMLInputElement>(null);
  // Phrases are added to the end of the text, spaced from what is already there.
  const appendPhrase = useCallback(
    (phrase: string) =>
      updateDraft(draftKey, ({ text: previous }) => ({
        text: (previous === "" || /\s$/.test(previous) ? previous : `${previous} `) + phrase,
      })),
    [draftKey, updateDraft],
  );
  const dictation = useDictation(appendPhrase);

  // The project and the place of a new session.
  const project =
    (asked && projects.some((item) => item.id === asked) ? asked : null) ??
    (sidebarProject && projects.some((item) => item.id === sidebarProject)
      ? sidebarProject
      : null) ??
    projects[0]?.id ??
    null;
  const suggested = useSuggestedWorkspace(session ? null : project);
  const workspace =
    (workspacePick?.project === project ? workspacePick.workspace : null) ??
    suggested ??
    "projectFolder";

  // The model and the mode: the session's own, or the defaults of a new one.
  const offered = providers?.providers ?? null;
  const choice: ModelChoice | null = record
    ? { provider: record.provider, model: record.model }
    : choicePick && findModel(offered ?? [], choicePick)
      ? choicePick
      : defaultChoice(saved, offered);
  const mode: PermissionMode =
    record?.permissionMode ?? modePick ?? saved?.sessionPermissionMode ?? "ask";
  const effort: Effort | null = record ? record.effort : effortPick;
  const capabilities = providers?.providers.find(
    (item) => item.id === choice?.provider,
  )?.capabilities;

  const state = chat?.state ?? "done";
  const busy = state !== "done";
  const dir = record?.workingDir ?? projects.find((item) => item.id === project)?.path ?? null;

  // Other agents that can answer a message of this session: one at a time, and only reading.
  const own = record?.provider ?? null;
  const answering = chat?.guest ?? null;
  const available = useGuests(session, own);
  const guests = useMemo(() => (answering === null ? available : []), [answering, available]);
  const guest = guests.find((item) => item.id === guestPick) ?? null;
  const acceptsImages = (guest ?? capabilities)?.images ?? false;

  // Suggestions for the word at the caret.
  const token = tokenAt(text, caret);
  const { items: suggestions, ready } = useSuggestions(
    token,
    dir,
    choice?.provider ?? null,
    capabilities?.commands ?? false,
    guests,
  );
  const open = token !== null && closedAt !== token.start;
  // Said once the search ended, so the list does not flash "no matches" while it is read.
  const suggestionsMessage = !dir
    ? t("chat.composer.noProject")
    : token?.kind === "command" && !capabilities?.commands
      ? null
      : ready
        ? t("chat.suggestions.empty")
        : null;
  const highlighted = Math.min(active, Math.max(0, suggestions.length - 1));

  const canSend =
    !sending && (text.trim() !== "" || attachments.length > 0) && (session || project);

  const pick = (item: Suggestion) => {
    if (!token) {
      return;
    }
    if (item.kind === "agent") {
      write({ guest: item.value, text: text.slice(0, token.start) + text.slice(caret) });
      setCaret(token.start);
      setActive(0);
      box.current?.focus();
      return;
    }
    const inserted = `${item.kind === "command" ? "/" : "@"}${item.value} `;
    const next = text.slice(0, token.start) + inserted + text.slice(caret);
    write({ text: next });
    setCaret(token.start + inserted.length);
    setActive(0);
    box.current?.focus();
  };

  /** Puts back the text of messages the agent never read. */
  const giveBack = (unread: string) =>
    updateDraft(draftKey, (draft) => ({ text: rejoin(unread, draft.text) }));

  const submit = () => {
    if (!canSend) {
      return;
    }
    const message = text.trim();
    const sent = attachments.map((item) => item.id);
    const target = project
      ? {
          project,
          workspace,
          choice,
          mode: modePick ?? mode,
          effort: effortPick,
        }
      : null;
    // The message goes: what is still being said would land in the next one.
    if (dictation.listening) {
      void dictation.stop();
    }
    setSending(true);
    // Emptied right away, so what is typed or dictated while it goes is the next message.
    write(EMPTY_DRAFT);
    setCaret(0);
    // Where the message goes back if it is not delivered: the new session, once there is one.
    let origin = draftKey;
    const openCreated = (id: SessionId) => {
      origin = id;
      openSession(id);
    };
    const delivered =
      session && guest
        ? askGuest(session, guest.choice, message, sent)
        : sendMessage(session, message, sent, session ? null : target, openCreated);
    delivered.then(
      () => setSending(false),
      (error: unknown) => {
        console.error(error);
        updateDraft(origin, (draft) => ({
          text: rejoin(message, draft.text),
          attachments: [...attachments, ...draft.attachments],
          guest: guest?.id ?? null,
          failed: true,
        }));
        setSending(false);
      },
    );
  };

  const stop = () => {
    if (session && busy) {
      stopSession(session).then(giveBack, (error: unknown) => console.error(error));
    } else if (session && answering) {
      sessions.stopGuest(session).catch((error: unknown) => console.error(error));
    }
  };

  const change = (next: {
    choice?: ModelChoice;
    mode?: PermissionMode;
    effort?: Effort | null;
  }) => {
    const model = next.choice ?? choice;
    const permission = next.mode ?? mode;
    // Efforts belong to a model: another one keeps the chosen level only if it has it.
    const accepted = findModel(offered ?? [], model)?.efforts ?? [];
    const kept = !next.choice || (effort && accepted.includes(effort)) ? effort : null;
    const level = next.effort === undefined ? kept : next.effort;
    if (!record || !model) {
      if (next.choice) {
        setChoicePick(next.choice);
      }
      if (next.mode) {
        setModePick(next.mode);
      }
      setEffortPick(level);
      return;
    }
    sessions.setSettings(record.id, model.model, permission, level).then(
      () => {
        setRecord({ ...record, model: model.model, permissionMode: permission, effort: level });
        return undefined;
      },
      (error: unknown) => console.error(error),
    );
  };

  const changeGuestModel = (next: Partial<AgentModel>) => {
    if (session && guest && enabledProviders) {
      chooseGuestModel(session, changeGuest(enabledProviders.providers, guest.choice, next));
    }
  };

  /** Moves to the next permission mode the provider supports. */
  const cycleMode = () => {
    const modes = capabilities?.permission_modes ?? [];
    const next = modes[(modes.indexOf(mode) + 1) % Math.max(1, modes.length)];
    if (next && !busy) {
      change({ mode: next });
    }
  };

  /** Adds the files the user picked to the message as `@` mentions. */
  const mention = () => {
    dialogs.pickFiles(t("chat.pickFiles")).then(
      (picked) => {
        if (picked && picked.length > 0) {
          const mentions = picked.map((path) => `@${path} `).join("");
          const separator = text === "" || text.endsWith(" ") ? "" : " ";
          const joined = `${text}${separator}${mentions}`;
          write({ text: joined });
          setCaret(joined.length);
          box.current?.focus();
        }
        return undefined;
      },
      (error: unknown) => console.error(error),
    );
  };

  const attach = (blobs: Blob[]) => {
    for (const blob of blobs) {
      upload(blob).then(
        (image) => {
          updateDraft(draftKey, (draft) => ({ attachments: [...draft.attachments, image] }));
          return undefined;
        },
        (error: unknown) => console.error(error),
      );
    }
  };

  const onKeyDown = (event: KeyboardEvent<HTMLTextAreaElement>) => {
    if (open && suggestions.length > 0) {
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
    const { selectionStart, selectionEnd } = event.currentTarget;
    if (event.key === "Backspace" && guest && selectionStart === 0 && selectionEnd === 0) {
      event.preventDefault();
      write({ guest: null });
      return;
    }
    if (event.key === "Enter" && !event.shiftKey && !event.nativeEvent.isComposing) {
      event.preventDefault();
      submit();
    }
  };

  const onPaste = (event: ClipboardEvent<HTMLTextAreaElement>) => {
    const images = [...event.clipboardData.files].filter((file) => file.type.startsWith("image/"));
    if (images.length > 0 && acceptsImages) {
      event.preventDefault();
      attach(images);
    }
  };

  useHotkeyAction("focusComposer", () => box.current?.focus(), {
    label: t("keymap.focusComposer"),
  });
  useHotkeyAction("cycleMode", cycleMode, {
    label: t("keymap.cycleMode"),
    ignoreInputs: false,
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
          onProject={startNew}
          onWorkspace={(next) => setWorkspacePick({ project, workspace: next })}
        />
      )}
      <div className="relative">
        {open && (
          <Suggestions
            items={suggestions}
            active={highlighted}
            message={suggestionsMessage}
            onPick={pick}
          />
        )}
        {chat && (
          <div className="mb-1.5 flex justify-end">
            <SessionUsage totals={chat.totals} />
          </div>
        )}
        <InputGroup className={`rounded-xl ${NEVER_DIMMED}`}>
          {guest && (
            <InputGroupAddon align="block-start">
              <Badge variant="secondary" className="h-6 pr-0.5">
                <AgentName agent={guest.id} />
                <Button
                  variant="ghost"
                  size="icon-xs"
                  aria-label={t("chat.guest.remove", { name: guest.name })}
                  className="size-4 rounded-full"
                  onClick={() => {
                    write({ guest: null });
                    box.current?.focus();
                  }}
                >
                  <XIcon className="size-3" />
                </Button>
              </Badge>
            </InputGroupAddon>
          )}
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
                      write({ attachments: attachments.filter((other) => other.id !== item.id) })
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
            className="max-h-48 min-h-12 text-sm md:text-sm"
            aria-invalid={failed || undefined}
            onChange={(event) => {
              write({ text: event.target.value, failed: false });
              setCaret(event.target.selectionStart);
              setActive(0);
              setClosedAt(null);
            }}
            onSelect={(event) => setCaret(event.currentTarget.selectionStart)}
            onKeyDown={onKeyDown}
            onPaste={onPaste}
          />
          <InputGroupAddon align="block-end">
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
            <DropdownMenu>
              <DropdownMenuTrigger
                render={<InputGroupButton size="icon-xs" aria-label={t("chat.attach")} />}
              >
                <PaperclipIcon />
              </DropdownMenuTrigger>
              <DropdownMenuContent side="top" align="start" className="text-xs">
                {acceptsImages && (
                  <DropdownMenuItem onClick={() => files.current?.click()}>
                    <ImageIcon />
                    {t("chat.attach.image")}
                  </DropdownMenuItem>
                )}
                <DropdownMenuItem onClick={mention}>
                  <FileIcon />
                  {t("chat.attach.file")}
                </DropdownMenuItem>
              </DropdownMenuContent>
            </DropdownMenu>
            <InputGroupButton
              size="icon-xs"
              aria-label={dictation.listening ? t("chat.dictate.stop") : t("chat.dictate")}
              aria-pressed={dictation.listening}
              title={dictation.listening ? t("chat.dictate.stop") : t("chat.dictate")}
              className={dictation.listening ? "animate-pulse text-destructive" : undefined}
              onClick={dictation.toggle}
            >
              {dictation.listening ? <MicOffIcon /> : <MicIcon />}
            </InputGroupButton>
            <span className="ml-auto flex items-center gap-1">
              {session && guest && enabledProviders && (
                <ModelMenu
                  label={t("chat.guest.model", { name: guest.name })}
                  choice={guest.choice}
                  providers={enabledProviders}
                  only={guest.id}
                  effort={guest.choice.effort}
                  onChoice={({ model }) => changeGuestModel({ model })}
                  onEffort={(next) => changeGuestModel({ effort: next })}
                />
              )}
              {providers && capabilities && (
                <ModelMenu
                  label={t("chat.menu.model")}
                  choice={choice}
                  providers={providers}
                  only={record?.provider}
                  effort={effort}
                  mode={mode}
                  modes={capabilities.permission_modes}
                  disabled={busy}
                  onChoice={(next) => change({ choice: next })}
                  onEffort={(next) => change({ effort: next })}
                  onMode={(next) => change({ mode: next })}
                />
              )}
              {busy && (
                <InputGroupButton
                  size="icon-sm"
                  variant="secondary"
                  aria-label={t("chat.stop")}
                  className="size-7 rounded-full"
                  onClick={stop}
                >
                  <SquareIcon />
                </InputGroupButton>
              )}
              {/* While the agent works, sending is offered once there is something to send. */}
              {(!busy || canSend) && (
                <InputGroupButton
                  size="icon-sm"
                  variant="default"
                  aria-label={busy && !guest ? t("chat.send.queue") : t("chat.send")}
                  title={busy && !guest ? t("chat.send.queue") : undefined}
                  disabled={!canSend}
                  className="size-7 rounded-full"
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
      {dictation.problem && (
        <Alert variant="destructive" className="mt-2">
          <AlertDescription>
            {t(`chat.dictate.${dictation.problem}`)}{" "}
            {dictation.problem === "missingModel" && (
              <Button
                variant="link"
                size="sm"
                className="h-auto p-0"
                onClick={() => setSettingsOpen(true, "dictation")}
              >
                {t("chat.dictate.settings")}
              </Button>
            )}
          </AlertDescription>
          <AlertAction>
            <Button
              variant="ghost"
              size="icon-xs"
              aria-label={t("chat.dictate.dismiss")}
              onClick={dictation.dismiss}
            >
              <XIcon />
            </Button>
          </AlertAction>
        </Alert>
      )}
    </div>
  );
}
