import { useState } from "react";

import { KiraLogo } from "#components/kira-logo";
import { useOnMount } from "#hooks/use-on-mount";
import { localeNames, locales } from "@kira/i18n";
import { editors, notifications, sessions } from "@kira/ipc";
import type { Editor, ModelId, PermissionMode, ProviderId, ProviderInfo, Theme } from "@kira/ipc";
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

import { usePreferences, useText } from "../preferences/store";
import { AgentChip } from "./components/agent-chip";
import { ToolStatus } from "./components/tool-status";
import { useDetection } from "./use-detection";

const themes: Theme[] = ["system", "dark", "light"];
const permissionModes: PermissionMode[] = ["ask", "acceptEdits", "plan"];

interface ModelChoice {
  provider: ProviderId;
  model: ModelId;
}

/** One select value for a provider's model. Ids never contain a newline. */
const modelKey = (choice: ModelChoice) => `${choice.provider}\n${choice.model}`;

/** The first page Kira shows, once, on one page without steps. */
export function OnboardingPage() {
  const t = useText();
  const { theme, locale, saved, change } = usePreferences();
  const { agents, tools, detect } = useDetection();
  const [installedEditors, setInstalledEditors] = useState<Editor[]>([]);
  const [allProviders, setAllProviders] = useState<ProviderInfo[]>([]);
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
  const [notify, setNotify] = useState(false);
  const [blocked, setBlocked] = useState(false);

  useOnMount(async () => {
    const [foundEditors, foundProviders, allowed] = await Promise.all([
      editors.list(),
      sessions.providers(),
      notifications.isAllowed(),
    ]);
    setInstalledEditors(foundEditors);
    setAllProviders(foundProviders);
    setNotify(allowed && (saved?.notifications ?? true));
  });

  const editor = pickedEditor === undefined ? (installedEditors[0]?.id ?? null) : pickedEditor;
  // Models only of the supported agents that are installed.
  const usable = new Set(
    (agents ?? []).filter((agent) => agent.supported && agent.installed).map((agent) => agent.id),
  );
  const providers = allProviders.filter((provider) => usable.has(provider.id));
  const firstProvider = providers.find((provider) => provider.models.length > 0);
  const firstModel = firstProvider?.models[0];
  const model =
    pickedModel ??
    (firstProvider && firstModel ? { provider: firstProvider.id, model: firstModel.id } : null);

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

  const hasAgent = agents?.some((agent) => agent.supported && agent.installed) ?? false;
  const hasTools = tools !== null && tools.git && tools.gh !== "missing";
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
    name: agents?.find((agent) => agent.id === provider.id)?.name ?? provider.id,
    items: provider.models.map((item) => ({
      value: modelKey({ provider: provider.id, model: item.id }),
      label: item.name,
    })),
  }));
  const modelItems = modelGroups.flatMap((group) => group.items);
  const editorItems = [
    { value: null, label: t("onboarding.editor.none") },
    ...installedEditors.map((item) => ({ value: item.id, label: item.name })),
  ];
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

        <FieldSet>
          <FieldLegend>{t("onboarding.agents")}</FieldLegend>
          <FieldDescription>{t("onboarding.agents.hint")}</FieldDescription>
          {agents === null ? (
            <FieldDescription>{t("onboarding.checking")}</FieldDescription>
          ) : (
            <ul className="flex flex-wrap gap-2">
              {agents.map((agent) => (
                <AgentChip key={agent.id} agent={agent} />
              ))}
            </ul>
          )}
          {agents !== null && !hasAgent && (
            <FieldError>{t("onboarding.agents.required")}</FieldError>
          )}
        </FieldSet>

        <FieldSet>
          <FieldLegend>{t("onboarding.tools")}</FieldLegend>
          {tools === null ? (
            <FieldDescription>{t("onboarding.checking")}</FieldDescription>
          ) : (
            <ToolStatus tools={tools} />
          )}
          {(!hasAgent || !hasTools) && agents !== null && tools !== null && (
            <Button variant="outline" size="sm" className="self-start" onClick={detect}>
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
              <Select items={editorItems} value={editor} onValueChange={setEditor}>
                <SelectTrigger id="onboarding-editor" className="w-56">
                  <SelectValue />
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
                  <SelectValue />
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
