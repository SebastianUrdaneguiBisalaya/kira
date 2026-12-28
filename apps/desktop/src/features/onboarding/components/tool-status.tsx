import type { MessageKey } from "@kira/i18n";
import type { GhState, Tools } from "@kira/ipc";
import { Badge } from "@kira/ui/components/badge";
import {
  Field,
  FieldDescription,
  FieldError,
  FieldGroup,
  FieldTitle,
} from "@kira/ui/components/field";

import { useText } from "../../preferences/store";

/** Where to get each tool Kira needs. */
const toolSites = { git: "git-scm.com", gh: "cli.github.com" } as const;

const ghStatuses: Record<GhState, MessageKey> = {
  missing: "onboarding.tools.missing",
  signedOut: "onboarding.tools.signedOut",
  signedIn: "onboarding.tools.signedIn",
};

/** The tools dimmed, as they are shown while they are checked. */
function LoadingTools() {
  const t = useText();
  return (
    <FieldGroup>
      {(["onboarding.tools.git", "onboarding.tools.gh"] as const).map((name) => (
        <Field key={name} orientation="horizontal" className="opacity-50">
          <FieldTitle>{t(name)}</FieldTitle>
          <Badge variant="outline">{t("onboarding.loading")}</Badge>
        </Field>
      ))}
    </FieldGroup>
  );
}

/** Whether `git` and `gh` are ready, and how to get them if not. `null` while checking. */
export function ToolStatus({ tools }: { tools: Tools | null }) {
  const t = useText();
  if (tools === null) {
    return <LoadingTools />;
  }
  const ghStatus = ghStatuses[tools.gh];
  const missing = [
    ...(tools.git ? [] : [{ name: t("onboarding.tools.git"), site: toolSites.git }]),
    ...(tools.gh === "missing" ? [{ name: t("onboarding.tools.gh"), site: toolSites.gh }] : []),
  ];
  return (
    <FieldGroup>
      <Field orientation="horizontal">
        <FieldTitle>{t("onboarding.tools.git")}</FieldTitle>
        <Badge variant={tools.git ? "secondary" : "destructive"}>
          {t(tools.git ? "onboarding.tools.ready" : "onboarding.tools.missing")}
        </Badge>
      </Field>
      <Field orientation="horizontal">
        <FieldTitle>{t("onboarding.tools.gh")}</FieldTitle>
        <Badge variant={tools.gh === "missing" ? "destructive" : "secondary"}>{t(ghStatus)}</Badge>
      </Field>
      {missing.map((tool) => (
        <FieldError key={tool.site}>{t("onboarding.tools.install", tool)}</FieldError>
      ))}
      {tools.gh === "signedOut" && (
        <FieldDescription>{t("onboarding.tools.signIn")}</FieldDescription>
      )}
    </FieldGroup>
  );
}
