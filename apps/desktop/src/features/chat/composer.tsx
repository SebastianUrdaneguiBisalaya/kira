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

import { changeGuest, defaultChoice, findModel } from "#lib/models";
import type { GuestChoice, ModelChoice } from "#lib/models";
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
import { Button } from "@kira/ui/components/button";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from "@kira/ui/components/dropdown-menu";
import { InputGroup, InputGroupAddon, InputGroupButton } from "@kira/ui/components/input-group";

import { useLayout } from "../../layouts/store";
import { chooseGuestModel } from "../agents/guest-models";
import { useEnabledProviders, useProviders } from "../agents/store";
import { useTaskAgents } from "../agents/use-guests";
import type { GuestOption } from "../agents/use-guests";
import { useDictation } from "../dictation/use-dictation";
import { usePreferences, useText } from "../preferences/store";
import { useProjects } from "../projects/store";
import { useNewSessionProject, useOpenSession, useStartNew } from "../sessions/navigation";
import { useSidebar } from "../sidebar/store";
import { EMPTY_DRAFT, NEW_SESSION, useDrafts } from "./draft-store";
import type { Attachment, Draft } from "./draft-store";
import { findMentions, withoutMentions } from "./mentions";
import { MessageEditor } from "./message-editor";
import type { MessageEditorHandle } from "./message-editor";
import { ModelMenu } from "./model-menu";
import { sendMessage, stopSession } from "./send";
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
  const { text, attachments, failed } = useDrafts((state) => state.drafts[draftKey] ?? EMPTY_DRAFT);
  const updateDraft = useDrafts((state) => state.update);
  const write = useCallback(
    (change: Partial<Draft>) => updateDraft(draftKey, () => change),
    [draftKey, updateDraft],
  );
  const setSettingsOpen = useLayout((state) => state.setSettingsOpen);
  const [beforeCaret, setBeforeCaret] = useState<string | null>(null);
  const [sending, setSending] = useState(false);
  const [active, setActive] = useState(0);
  const [closedAt, setClosedAt] = useState<number | null>(null);
  // The suggestions were those of another draft.
  const [shownKey, setShownKey] = useState(draftKey);
  if (shownKey !== draftKey) {
    setShownKey(draftKey);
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
  const box = useRef<MessageEditorHandle>(null);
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

  // The agents a message can mention. The one of the session gives them their tasks, so it needs
  // the tools of Kira; one like itself can do a task too.
  const provider = choice?.provider ?? null;
  const ownModel = choice?.model ?? null;
  const own = useMemo(
    (): GuestChoice | null => (provider && ownModel ? { provider, model: ownModel, effort } : null),
    [provider, ownModel, effort],
  );
  const able = useTaskAgents(session, own);
  const givesTasks = capabilities?.tools ?? false;
  const agents = useMemo(() => (givesTasks ? able : []), [givesTasks, able]);
  const agentIds = useMemo(() => new Set(agents.map((item) => item.id)), [agents]);
  const mentions = findMentions(text, agentIds);
  // In the order of the message, each once.
  const mentioned = [...new Set(mentions.map(({ agent }) => agent))].flatMap(
    (id) => agents.find((item) => item.id === id) ?? [],
  );
  const acceptsImages = capabilities?.images ?? false;

  // Suggestions for the word at the caret.
  const token = beforeCaret === null ? null : tokenAt(beforeCaret);
  const { items: suggestions, ready } = useSuggestions(
    token,
    dir,
    choice?.provider ?? null,
    capabilities?.commands ?? false,
    agents,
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

  // Naming an agent asks it nothing yet.
  const written = withoutMentions(text, mentions) !== "";
  const canSend = !sending && (written || attachments.length > 0) && (session || project);

  const pick = (item: Suggestion) => {
    if (!token) {
      return;
    }
    box.current?.replaceBeforeCaret(
      token.query.length + 1,
      `${item.kind === "command" ? "/" : "@"}${item.value} `,
    );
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
    // Where the message goes back if it is not delivered: the new session, once there is one.
    let origin = draftKey;
    const openCreated = (id: SessionId) => {
      origin = id;
      openSession(id);
    };
    sendMessage(
      session,
      message,
      sent,
      session ? null : target,
      openCreated,
      mentioned.map((item) => item.id),
    ).then(
      () => setSending(false),
      (error: unknown) => {
        console.error(error);
        updateDraft(origin, (draft) => ({
          text: rejoin(message, draft.text),
          attachments: [...attachments, ...draft.attachments],
          failed: true,
        }));
        setSending(false);
      },
    );
  };

  const stop = () => {
    if (session && busy) {
      stopSession(session).then(giveBack, (error: unknown) => console.error(error));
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

  const changeAgentModel = (agent: GuestOption, next: Partial<AgentModel>) => {
    if (enabledProviders) {
      chooseGuestModel(session, changeGuest(enabledProviders.providers, agent.choice, next));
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
          const paths = picked.map((path) => `@${path} `).join("");
          const separator = text === "" || text.endsWith(" ") ? "" : " ";
          const joined = `${text}${separator}${paths}`;
          write({ text: joined });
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

  /** The keys the box uses itself, before the text gets them. */
  const onKeyDown = (event: KeyboardEvent) => {
    if (open && suggestions.length > 0) {
      const last = suggestions.length - 1;
      if (event.key === "ArrowDown" || event.key === "ArrowUp") {
        const step = event.key === "ArrowDown" ? 1 : -1;
        setActive(
          highlighted + step < 0 ? last : highlighted + step > last ? 0 : highlighted + step,
        );
        return true;
      }
      const chosen = suggestions[highlighted];
      if ((event.key === "Enter" || event.key === "Tab") && !event.shiftKey && chosen) {
        pick(chosen);
        return true;
      }
      if (event.key === "Escape" && token) {
        setClosedAt(token.start);
        return true;
      }
    }
    if (event.key === "Enter" && !event.shiftKey) {
      submit();
      return true;
    }
    return false;
  };

  const onPasteFiles = (pasted: File[]) => {
    const images = pasted.filter((file) => file.type.startsWith("image/"));
    if (images.length === 0 || !acceptsImages) {
      return false;
    }
    attach(images);
    return true;
  };

  const onWrite = useCallback(() => {
    setActive(0);
    setClosedAt(null);
  }, []);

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
          <MessageEditor
            ref={box}
            draftKey={draftKey}
            agents={agentIds}
            empty={text === ""}
            placeholder={
              project || session ? t("chat.composer.placeholder") : t("chat.composer.noProject")
            }
            invalid={failed}
            onWrite={onWrite}
            onCaret={setBeforeCaret}
            onKeyDown={onKeyDown}
            onPasteFiles={onPasteFiles}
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
            <span className="ml-auto flex min-w-0 flex-wrap items-center justify-end gap-1">
              {providers && capabilities && (
                <ModelMenu
                  main={{
                    choice,
                    providers,
                    only: record?.provider,
                    effort,
                    mode,
                    modes: capabilities.permission_modes,
                    disabled: busy,
                    onChoice: (next) => change({ choice: next }),
                    onEffort: (next) => change({ effort: next }),
                    onMode: (next) => change({ mode: next }),
                  }}
                  guests={
                    enabledProviders
                      ? mentioned.map((agent) => ({
                          id: agent.id,
                          choice: agent.choice,
                          providers: enabledProviders,
                          only: agent.id,
                          effort: agent.choice.effort,
                          onChoice: (next) => changeAgentModel(agent, { model: next.model }),
                          onEffort: (next) => changeAgentModel(agent, { effort: next }),
                        }))
                      : []
                  }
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
                  aria-label={busy ? t("chat.send.queue") : t("chat.send")}
                  title={busy ? t("chat.send.queue") : undefined}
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
