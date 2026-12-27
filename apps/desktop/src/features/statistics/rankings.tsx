import {
  CircleCheckIcon,
  CircleHelpIcon,
  CircleStopIcon,
  CircleXIcon,
  PlugIcon,
  SparklesIcon,
} from "lucide-react";
import { memo, useMemo } from "react";

import { ProviderIcon } from "#components/provider-icon";
import { findModel } from "#lib/models";
import type { Spent, Statistics } from "@kira/ipc";

import { useProviders } from "../agents/store";
import { useText } from "../preferences/store";
import { tokensOf, useFormats } from "./format";
import type { Formats } from "./format";
import { Ranking } from "./ranking";
import type { RankingRow } from "./ranking";

/** The figures of a row that spent tokens, with its cost if it was reported. */
function spentRow({ usage }: Spent, formats: Formats) {
  const amount = tokensOf(usage);
  return {
    amount,
    value: formats.compact(amount),
    extra: usage.costUsd === null ? undefined : formats.cost(usage.costUsd),
  };
}

/** How turns ended. The icon and the text tell them apart, not only the color. */
const results = [
  { id: "completed", icon: <CircleCheckIcon className="text-success" /> },
  { id: "failed", icon: <CircleXIcon className="text-destructive" /> },
  { id: "stopped", icon: <CircleStopIcon className="text-muted-foreground" /> },
  { id: "unknown", icon: <CircleHelpIcon className="text-muted-foreground" /> },
] as const;

/** What the use was for: projects, models, results of the turns, skills and MCP tools. */
export const Rankings = memo(function Rankings({ spent }: { spent: Statistics }) {
  const t = useText();
  const formats = useFormats();
  const agents = useProviders();

  const projects = useMemo(
    () =>
      spent.projects.map((item) =>
        Object.assign(spentRow(item.spent, formats), {
          id: item.project?.path ?? "",
          label: item.project?.name ?? t("statistics.projects.rest"),
          detail: item.project?.path,
        }),
      ),
    [spent.projects, formats, t],
  );
  const models = useMemo(
    () =>
      spent.models.map(({ provider, model, spent: used }) => {
        const found = model && findModel(agents?.providers ?? [], { provider, model });
        return Object.assign(spentRow(used, formats), {
          id: `${provider}:${model ?? ""}`,
          icon: <ProviderIcon provider={provider} />,
          label: (found ? found.name : model) ?? t("statistics.models.rest"),
          detail: agents?.names[provider] ?? provider,
        });
      }),
    [spent.models, agents, formats, t],
  );
  const endings = useMemo(
    () =>
      results
        .map(({ id, icon }): RankingRow => ({
          id,
          icon,
          label: t(`statistics.results.${id}`),
          amount: spent.results[id],
          value: formats.number(spent.results[id]),
        }))
        .filter((row) => row.amount > 0),
    [spent.results, formats, t],
  );
  const extensions = useMemo(
    () =>
      spent.extensions.flatMap(({ tool, count }): RankingRow[] => {
        if (tool.kind === "builtin") {
          return [];
        }
        const skill = tool.kind === "skill";
        const label = skill ? tool.name : `${tool.server}/${tool.tool}`;
        return [
          {
            id: `${tool.kind}:${tool.plugin ?? ""}:${label}`,
            icon: skill ? <SparklesIcon /> : <PlugIcon />,
            label,
            detail: tool.plugin ?? undefined,
            amount: count,
            value: formats.number(count),
          },
        ];
      }),
    [spent.extensions, formats],
  );

  return (
    <>
      <Ranking title={t("statistics.projects")} rows={projects} />
      <Ranking title={t("statistics.models")} rows={models} />
      <Ranking title={t("statistics.results")} rows={endings} />
      <Ranking
        title={t("statistics.extensions")}
        rows={extensions}
        empty={t("statistics.extensions.none")}
      />
    </>
  );
});
