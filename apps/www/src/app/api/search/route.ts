import { createFromSource } from "fumadocs-core/search/server";

import { source } from "../../../features/docs/source";

/** The search of the docs dialog. */
export const { GET } = createFromSource(source);
