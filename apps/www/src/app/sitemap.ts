import type { MetadataRoute } from "next";

import { source } from "../features/docs/source";
import { site } from "./site";

export default function sitemap(): MetadataRoute.Sitemap {
  return [
    { url: new URL("/", site.url).toString(), changeFrequency: "monthly", priority: 1 },
    ...source.getPages().map((page) => ({
      url: new URL(page.url, site.url).toString(),
      changeFrequency: "monthly" as const,
      priority: 0.7,
    })),
  ];
}
