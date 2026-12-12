import { GitHubDark, GitHubLight } from "@ridemountainpig/svgl-react";
import { CircleDotIcon, GlobeIcon, TagIcon } from "lucide-react";
import { useCallback, useState } from "react";
import type { MouseEvent } from "react";

import { IconButton } from "#components/icon-button";
import { useOnMount } from "#hooks/use-on-mount";
import { links, updates } from "@kira/ipc";
import { Button } from "@kira/ui/components/button";

import logo from "../../../../../../public/kira.png";
import { useText } from "../../preferences/store";
import { useUpdates } from "../../updates/store";
import { SettingRow, SettingsSection } from "../setting-row";

const AUTHOR_URL = "https://sebastianurdanegui.com";
const REPOSITORY_URL = "https://github.com/SebastianUrdaneguiBisalaya/kira";
const ISSUES_URL = `${REPOSITORY_URL}/issues`;
const RELEASES_URL = `${REPOSITORY_URL}/releases`;
/** The product site; it is not online yet. */
const WEBSITE_URL = "https://kira.sebastianurdanegui.com";

/** Opens a link in the system browser, logging a failure. */
function openLink(url: string) {
  links.open(url).catch((error: unknown) => console.error("open link failed", error));
}

/** The anchor to the author's site: it leaves the app through the system browser. */
function onAuthorClick(event: MouseEvent<HTMLAnchorElement>) {
  event.preventDefault();
  openLink(AUTHOR_URL);
}

/** Who made Kira, where to find it, the version running now and the check for a new one. */
export function AboutSection() {
  const t = useText();
  const [version, setVersion] = useState<string | null>(null);
  const checking = useUpdates((state) => state.checking);
  const checkFailed = useUpdates((state) => state.checkFailed);
  const checked = useUpdates((state) => state.checked);
  const available = useUpdates((state) => state.available);
  const check = useUpdates((state) => state.check);
  const setOpen = useUpdates((state) => state.setOpen);

  useOnMount(async () => setVersion(await updates.current()));

  const onClick = useCallback(() => {
    if (available) {
      setOpen(true);
    } else {
      void check(true);
    }
  }, [available, check, setOpen]);
  const onRepository = useCallback(() => openLink(REPOSITORY_URL), []);
  const onIssues = useCallback(() => openLink(ISSUES_URL), []);
  const onReleases = useCallback(() => openLink(RELEASES_URL), []);
  const onWebsite = useCallback(() => openLink(WEBSITE_URL), []);

  let status = t("settings.about.updates.hint");
  if (checking) {
    status = t("settings.about.updates.checking");
  } else if (checkFailed) {
    status = t("settings.about.updates.failed");
  } else if (available) {
    status = t("settings.about.updates.available", { version: available.version });
  } else if (checked) {
    status = t("settings.about.updates.upToDate");
  }

  return (
    <SettingsSection title={t("settings.about")}>
      <div className="flex flex-col items-center gap-2 pb-5 text-center">
        {/* The logo is white: it is inverted in the light theme. */}
        <img src={logo} alt="" className="size-14 invert dark:invert-0" />
        <h4 className="font-heading text-lg font-semibold">Kira</h4>
        <p className="max-w-sm text-sm text-muted-foreground">{t("settings.about.description")}</p>
        <p className="text-sm text-muted-foreground">
          {t("settings.about.createdBy")}{" "}
          <a
            href={AUTHOR_URL}
            onClick={onAuthorClick}
            className="font-medium text-foreground underline-offset-4 hover:underline"
          >
            {t("settings.about.author")}
          </a>
        </p>
        <div className="flex items-center gap-1">
          <IconButton label={t("settings.about.repository")} onClick={onRepository}>
            <GitHubLight aria-hidden="true" className="dark:hidden" />
            <GitHubDark aria-hidden="true" className="hidden dark:block" />
          </IconButton>
          <IconButton label={t("settings.about.issues")} onClick={onIssues}>
            <CircleDotIcon />
          </IconButton>
          <IconButton label={t("settings.about.releases")} onClick={onReleases}>
            <TagIcon />
          </IconButton>
          <IconButton label={t("settings.about.website")} onClick={onWebsite}>
            <GlobeIcon />
          </IconButton>
        </div>
      </div>
      <SettingRow title={t("settings.about.version")}>
        <span className="font-mono text-sm text-muted-foreground">{version ?? "…"}</span>
      </SettingRow>
      <SettingRow title={t("settings.about.license")}>
        <span className="text-sm text-muted-foreground">{t("settings.about.licenseValue")}</span>
      </SettingRow>
      <SettingRow title={t("settings.about.updates")} description={status}>
        <Button variant="outline" disabled={checking} onClick={onClick}>
          {t(available ? "settings.about.updates.view" : "settings.about.updates.check")}
        </Button>
      </SettingRow>
    </SettingsSection>
  );
}
