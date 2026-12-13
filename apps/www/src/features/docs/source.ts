import { loader } from "fumadocs-core/source";
import { defineDocs } from "fumadocs-mdx/macro";

const docs = defineDocs({ dir: "content/docs" });

/** The docs pages and their tree, from the MDX files of `content/docs`. */
export const source = loader({ baseUrl: "/docs", source: docs.toFumadocsSource() });
