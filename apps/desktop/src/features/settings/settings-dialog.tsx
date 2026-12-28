/** The settings dialog: sections on the left, the chosen one on the right. Every change saves at once. */
import {
  BellIcon,
  BotIcon,
  CodeIcon,
  GitPullRequestIcon,
  HardDriveIcon,
  InfoIcon,
  MessageSquareIcon,
  MicIcon,
  PaletteIcon,
  SearchIcon,
  WrenchIcon,
} from "lucide-react";
import { Fragment, useCallback, useMemo, useState } from "react";
import type { ComponentType } from "react";

import type { MessageKey } from "@kira/i18n";
import { Dialog, DialogContent, DialogHeader, DialogTitle } from "@kira/ui/components/dialog";
import { InputGroup, InputGroupAddon, InputGroupInput } from "@kira/ui/components/input-group";
import { Separator } from "@kira/ui/components/separator";
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@kira/ui/components/tabs";

import { useLayout } from "../../layouts/store";
import { useText } from "../preferences/store";
import { AboutSection } from "./sections/about-section";
import { AgentsSection } from "./sections/agents-section";
import { AppearanceSection } from "./sections/appearance-section";
import { DictationSection } from "./sections/dictation-section";
import { EditorSection } from "./sections/editor-section";
import { GitHubSection } from "./sections/github-section";
import { NotificationsSection } from "./sections/notifications-section";
import { SessionsSection } from "./sections/sessions-section";
import { StorageSection } from "./sections/storage-section";
import { ToolsSection } from "./sections/tools-section";

interface Section {
  id: string;
  /** Sections of a group sit together, with a line between groups. */
  group: number;
  title: MessageKey;
  /** What the search also matches: the titles of the section's rows. */
  terms: MessageKey[];
  icon: ComponentType;
  Content: ComponentType;
}

const sections: Section[] = [
  {
    id: "appearance",
    group: 0,
    title: "settings.appearance",
    terms: [
      "theme.label",
      "settings.appearance.tint",
      "settings.appearance.tintStrength",
      "language.label",
    ],
    icon: PaletteIcon,
    Content: AppearanceSection,
  },
  {
    id: "notifications",
    group: 0,
    title: "settings.notifications",
    terms: ["settings.notifications.sessions"],
    icon: BellIcon,
    Content: NotificationsSection,
  },
  {
    id: "github",
    group: 0,
    title: "settings.github",
    terms: ["settings.github.check"],
    icon: GitPullRequestIcon,
    Content: GitHubSection,
  },
  {
    id: "agents",
    group: 1,
    title: "settings.agents",
    terms: ["onboarding.checkAgain"],
    icon: BotIcon,
    Content: AgentsSection,
  },
  {
    id: "sessions",
    group: 1,
    title: "settings.sessions",
    terms: ["onboarding.model", "onboarding.permissionMode", "settings.sessions.effort"],
    icon: MessageSquareIcon,
    Content: SessionsSection,
  },
  {
    id: "editor",
    group: 1,
    title: "settings.editor",
    terms: ["onboarding.editor"],
    icon: CodeIcon,
    Content: EditorSection,
  },
  {
    id: "dictation",
    group: 1,
    title: "settings.dictation",
    terms: ["settings.dictation.model", "settings.dictation.language"],
    icon: MicIcon,
    Content: DictationSection,
  },
  {
    id: "tools",
    group: 2,
    title: "settings.tools",
    terms: ["onboarding.tools.git", "onboarding.tools.gh"],
    icon: WrenchIcon,
    Content: ToolsSection,
  },
  {
    id: "storage",
    group: 2,
    title: "settings.storage",
    terms: [
      "settings.storage.database",
      "settings.storage.statistics",
      "settings.storage.all",
      "settings.storage.worktrees",
    ],
    icon: HardDriveIcon,
    Content: StorageSection,
  },
  {
    id: "about",
    group: 2,
    title: "settings.about",
    terms: ["settings.about.version", "settings.about.updates"],
    icon: InfoIcon,
    Content: AboutSection,
  },
];

/** The dialog's content. It exists only while open, so the search starts empty each time. */
function Body() {
  const t = useText();
  const [query, setQuery] = useState("");
  // The dialog exists only while open, so the section asked for is read once, when it opens.
  const [active, setActive] = useState(
    () => useLayout.getState().settingsSection ?? sections[0]?.id ?? "",
  );

  const found = useMemo(() => {
    const searched = query.trim().toLocaleLowerCase();
    return searched === ""
      ? sections
      : sections.filter((section) =>
          [section.title, ...section.terms].some((key) =>
            t(key).toLocaleLowerCase().includes(searched),
          ),
        );
  }, [query, t]);
  // A search that hides the open section shows the first one found.
  const shown = found.find((section) => section.id === active) ?? found[0];

  return (
    <Tabs
      orientation="vertical"
      value={shown?.id ?? null}
      onValueChange={(value) => setActive(String(value))}
      className="min-h-0 flex-1 gap-0"
    >
      <nav
        aria-label={t("settings.title")}
        className="flex w-60 shrink-0 [scrollbar-gutter:stable] flex-col gap-3 overflow-auto border-r p-3"
      >
        <InputGroup>
          <InputGroupAddon>
            <SearchIcon />
          </InputGroupAddon>
          <InputGroupInput
            type="search"
            aria-label={t("settings.search")}
            placeholder={t("settings.search")}
            value={query}
            onChange={(event) => setQuery(event.target.value)}
          />
        </InputGroup>
        <TabsList className="w-full items-stretch gap-0.5 bg-transparent p-0">
          {found.map((section, index) => {
            const Icon = section.icon;
            const startsGroup = index > 0 && found[index - 1]?.group !== section.group;
            return (
              <Fragment key={section.id}>
                {startsGroup && <Separator className="my-2" />}
                <TabsTrigger value={section.id} className="h-8 flex-none px-2">
                  <Icon />
                  {t(section.title)}
                </TabsTrigger>
              </Fragment>
            );
          })}
        </TabsList>
        {found.length === 0 && (
          <p className="px-2 text-sm text-muted-foreground">{t("settings.noResults")}</p>
        )}
      </nav>
      {shown && (
        <TabsContent
          value={shown.id}
          className="min-w-0 [scrollbar-gutter:stable] overflow-auto px-6 py-5"
        >
          <shown.Content />
        </TabsContent>
      )}
    </Tabs>
  );
}

/** The settings dialog, opened from the menu bar, the palette or its shortcut. */
export function SettingsDialog() {
  const t = useText();
  const open = useLayout((state) => state.settingsOpen);
  const setOpen = useLayout((state) => state.setSettingsOpen);
  const onOpenChange = useCallback((next: boolean) => setOpen(next), [setOpen]);

  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent className="flex h-[min(40rem,85vh)] flex-col gap-0 overflow-hidden p-0 sm:max-w-4xl">
        <DialogHeader className="border-b px-5 py-3.5">
          <DialogTitle>{t("settings.title")}</DialogTitle>
        </DialogHeader>
        <Body />
      </DialogContent>
    </Dialog>
  );
}
