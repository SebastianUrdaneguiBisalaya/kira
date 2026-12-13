import type { BaseLayoutProps } from "fumadocs-ui/layouts/shared";

import { KiraMark } from "#components/kira-mark";

import { site } from "../../app/site";

/** The header of the docs: the mark and name of Kira, and the repository. */
export const layoutOptions: BaseLayoutProps = {
  githubUrl: site.repository,
  nav: {
    title: (
      <>
        <KiraMark className="size-5" />
        <span className="font-heading text-lg font-medium tracking-tight">Kira</span>
      </>
    ),
    url: "/docs",
  },
};
