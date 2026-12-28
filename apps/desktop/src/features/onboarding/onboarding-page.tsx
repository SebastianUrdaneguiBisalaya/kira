import { useState } from "react";

import { KiraLogo } from "#components/kira-logo";
import { useOnMount } from "#hooks/use-on-mount";
import { firstChoice } from "#lib/models";
import type { ModelChoice } from "#lib/models";
import { localeNames, locales } from "@kira/i18n";
import { editors, notifications } from "@kira/ipc";
import type { Editor, PermissionMode, Theme } from "@kira/ipc";
import { Button } from "@kira/ui/components/button";
import {
  Field,
  FieldContent,
  FieldDescription,
  FieldError,
  FieldGroup,
  FieldLabel,
  FieldLegend,
  FieldSet,
  FieldTitle,
} from "@kira/ui/components/field";
import {
  Select,
  SelectContent,
  SelectGroup,
  SelectItem,
  SelectLabel,
  SelectTrigger,
  SelectValue,
} from "@kira/ui/components/select";
import { Switch } from "@kira/ui/components/switch";
import { ToggleGroup, ToggleGroupItem } from "@kira/ui/components/toggle-group";

import { AgentChip } from "../agents/agent-chip";
import { useAgents } from "../agents/store";
import { usePreferences, useText } from "../preferences/store";
import { ToolStatus } from "./components/tool-status";
import { useDetection } from "./use-detection";

const themes: Theme[] = ["system", "dark", "light"];
const permissionModes: PermissionMode[] = ["ask", "acceptEdits", "plan"];

/** One select value for a provider's model. Ids never contain a newline. */
const modelKey = (choice: ModelChoice) => `${choice.provider}\n${choice.model}`;

/** The first page Kira shows, once, on one page without steps. */
export function OnboardingPage() {
  const t = useText();
  const { theme, locale, saved, change } = usePreferences();
  const { agents, checkingAgents, tools, retrying, detect } = useDetection();
  const usable = useAgents((state) => state.usable);
  // `null` while looking.
  const [installedEditors, setInstalledEditors] = useState<Editor[] | null>(null);
  // `undefined` until the user picks one; until then the first found is shown.
  const [pickedEditor, setEditor] = useState<string | null | undefined>(saved?.editor ?? undefined);
  const [pickedModel, setModel] = useState<ModelChoice | null>(
    saved?.sessionProvider && saved.sessionModel
      ? { provider: saved.sessionProvider, model: saved.sessionModel }
      : null,
  );
  const [permissionMode, setPermissionMode] = useState<PermissionMode>(
    saved?.sessionPermissionMode ?? "ask",
  );
  // `null` until the system says whether they are allowed.
  const [allowedNotify, setNotify] = useState<boolean | null>(null);
  const notify = allowedNotify ?? false;
  const [blocked, setBlocked] = useState(false);

  useOnMount(async () => {
    await Promise.all([
      editors.list().then(setInstalledEditors),
      notifications
        .isAllowed()
        .catch((error: unknown) => {
          // The user can still turn them on, which asks the system again.
          console.error(error);
          return false;
        })
        .then((allowed) => setNotify(allowed && (saved?.notifications ?? true))),
    ]);
  });

  const editor = pickedEditor === undefined ? (installedEditors?.[0]?.id ?? null) : pickedEditor;
  const providers = usable?.providers ?? [];
  const model = pickedModel ?? firstChoice(providers);

  const toggleNotifications = async (on: boolean) => {
    if (!on) {
      setNotify(false);
      return;
    }
    const allowed = (await notifications.isAllowed()) || (await notifications.requestPermission());
    setBlocked(!allowed);
    setNotify(allowed);
    if (allowed) {
      notifications.show(
        t("onboarding.notifications.firstTitle"),
        t("onboarding.notifications.firstBody"),
      );
    }
  };

  const hasAgent = !checkingAgents && (agents?.some((agent) => agent.installed) ?? false);
  const hasTools = tools !== null && tools.git && tools.gh !== "missing";
  const checking = checkingAgents || tools === null;
  const canContinue = saved !== null && hasAgent && hasTools;

  const finish = () => {
    change({
      editor,
      sessionProvider: model?.provider ?? null,
      sessionModel: model?.model ?? null,
      sessionPermissionMode: permissionMode,
      notifications: notify,
      onboarded: true,
    }).catch((error: unknown) => console.error(error));
  };

  // One group per provider, named as the detected agent.
  const modelGroups = providers.map((provider) => ({
    id: provider.id,
    name: usable?.names[provider.id] ?? provider.id,
    items: provider.models.map((item) => ({
      value: modelKey({ provider: provider.id, model: item.id }),
      label: item.name,
    })),
  }));
  const modelItems = modelGroups.flatMap((group) => group.items);
  // Empty while looking, so the select says so instead of "None".
  const editorItems = installedEditors
    ? [
        { value: null, label: t("onboarding.editor.none") },
        ...installedEditors.map((item) => ({ value: item.id, label: item.name })),
      ]
    : [];
  const modeItems = permissionModes.map((mode) => ({
    value: mode,
    label: t(`permissionMode.${mode}`),
  }));

  return (
    <main className="h-screen [scrollbar-gutter:stable] overflow-y-auto bg-background text-foreground">
      <div className="mx-auto flex w-full max-w-2xl flex-col gap-10 px-6 py-16">
        <header className="flex flex-col items-center gap-4 text-center">
          <KiraLogo className="size-14" />
          <h1 className="font-heading text-3xl font-semibold">{t("onboarding.title")}</h1>
          <p className="text-sm text-muted-foreground">{t("onboarding.description")}</p>
        </header>

        <output className="sr-only">{checking ? t("onboarding.checking") : ""}</output>

        <FieldSet>
          <FieldLegend>{t("onboarding.agents")}</FieldLegend>
          <FieldDescription>{t("onboarding.agents.hint")}</FieldDescription>
          <ul aria-busy={checkingAgents} className="flex min-h-9 flex-wrap gap-2">
            {agents?.map((agent) => (
              <AgentChip key={agent.id} agent={agent} checking={checkingAgents} />
            ))}
          </ul>
          {!checkingAgents && !hasAgent && (
            <FieldError>{t("onboarding.agents.required")}</FieldError>
          )}
        </FieldSet>

        <FieldSet>
          <FieldLegend>{t("onboarding.tools")}</FieldLegend>
          <ToolStatus tools={tools} />
          {(retrying || (!checking && (!hasAgent || !hasTools))) && (
            <Button
              variant="outline"
              size="sm"
              className="self-start"
              disabled={retrying}
              onClick={detect}
            >
              {t("onboarding.checkAgain")}
            </Button>
          )}
        </FieldSet>

        <FieldSet>
          <FieldLegend>{t("onboarding.preferences")}</FieldLegend>
          <FieldGroup>
            <Field orientation="horizontal">
              <FieldTitle>{t("language.label")}</FieldTitle>
              <ToggleGroup
                aria-label={t("language.label")}
                size="sm"
                value={[locale]}
                disabled={!saved}
                onValueChange={([value]) => {
                  const chosen = locales.find((option) => option === value);
                  if (chosen) {
                    change({ locale: chosen }).catch((error: unknown) => console.error(error));
                  }
                }}
              >
                {locales.map((option) => (
                  <ToggleGroupItem key={option} value={option} lang={option}>
                    {localeNames[option]}
                  </ToggleGroupItem>
                ))}
              </ToggleGroup>
            </Field>
            <Field orientation="horizontal">
              <FieldTitle>{t("theme.label")}</FieldTitle>
              <ToggleGroup
                aria-label={t("theme.label")}
                size="sm"
                value={[theme]}
                disabled={!saved}
                onValueChange={([value]) => {
                  const chosen = themes.find((option) => option === value);
                  if (chosen) {
                    change({ theme: chosen }).catch((error: unknown) => console.error(error));
                  }
                }}
              >
                {themes.map((option) => (
                  <ToggleGroupItem key={option} value={option}>
                    {t(`theme.${option}`)}
                  </ToggleGroupItem>
                ))}
              </ToggleGroup>
            </Field>
            <Field orientation="horizontal">
              <FieldContent>
                <FieldLabel htmlFor="onboarding-notifications">
                  {t("onboarding.notifications")}
                </FieldLabel>
                <FieldDescription>{t("onboarding.notifications.hint")}</FieldDescription>
              </FieldContent>
              <Switch
                id="onboarding-notifications"
                checked={notify}
                disabled={allowedNotify === null}
                onCheckedChange={(on) => {
                  toggleNotifications(on).catch((error: unknown) => console.error(error));
                }}
              />
            </Field>
            {blocked && (
              <Field orientation="horizontal">
                <FieldDescription>{t("onboarding.notifications.blocked")}</FieldDescription>
                <Button
                  variant="outline"
                  size="sm"
                  onClick={() => {
                    notifications
                      .openSystemSettings()
                      .catch((error: unknown) => console.error(error));
                  }}
                >
                  {t("onboarding.notifications.openSettings")}
                </Button>
              </Field>
            )}
            <Field orientation="horizontal">
              <FieldLabel htmlFor="onboarding-editor">{t("onboarding.editor")}</FieldLabel>
              <Select
                items={editorItems}
                value={installedEditors ? editor : null}
                disabled={installedEditors === null}
                onValueChange={setEditor}
              >
                <SelectTrigger id="onboarding-editor" className="w-56">
                  <SelectValue placeholder={t("onboarding.loading")} />
                </SelectTrigger>
                <SelectContent>
                  {editorItems.map((item) => (
                    <SelectItem key={item.value ?? ""} value={item.value}>
                      {item.label}
                    </SelectItem>
                  ))}
                </SelectContent>
              </Select>
            </Field>
            <Field orientation="horizontal">
              <FieldLabel htmlFor="onboarding-model">{t("onboarding.model")}</FieldLabel>
              <Select
                items={modelItems}
                value={model ? modelKey(model) : null}
                disabled={modelItems.length === 0}
                onValueChange={(value) => {
                  const [provider, id] = value?.split("\n") ?? [];
                  const found = providers.find((item) => item.id === provider);
                  setModel(found && id ? { provider: found.id, model: id } : null);
                }}
              >
                <SelectTrigger id="onboarding-model" className="w-56">
                  <SelectValue placeholder={usable ? undefined : t("onboarding.loading")} />
                </SelectTrigger>
                <SelectContent>
                  {modelGroups.map((group) => (
                    <SelectGroup key={group.id}>
                      <SelectLabel>{group.name}</SelectLabel>
                      {group.items.map((item) => (
                        <SelectItem key={item.value} value={item.value}>
                          {item.label}
                        </SelectItem>
                      ))}
                    </SelectGroup>
                  ))}
                </SelectContent>
              </Select>
            </Field>
            <Field orientation="horizontal">
              <FieldLabel htmlFor="onboarding-permission-mode">
                {t("onboarding.permissionMode")}
              </FieldLabel>
              <Select
                items={modeItems}
                value={permissionMode}
                onValueChange={(value) => value && setPermissionMode(value)}
              >
                <SelectTrigger id="onboarding-permission-mode" className="w-56">
                  <SelectValue />
                </SelectTrigger>
                <SelectContent>
                  {modeItems.map((item) => (
                    <SelectItem key={item.value} value={item.value}>
                      {item.label}
                    </SelectItem>
                  ))}
                </SelectContent>
              </Select>
            </Field>
          </FieldGroup>
        </FieldSet>

        <Button size="lg" disabled={!canContinue} onClick={finish}>
          {t("onboarding.continue")}
        </Button>
      </div>
    </main>
  );
}
