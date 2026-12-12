import { ImageResponse } from "next/og";

import { site } from "./site";

export const alt = site.title;
export const size = { width: 1200, height: 630 };
export const contentType = "image/png";

/** The card shown when the site is shared. */
export default function OpenGraphImage() {
  return new ImageResponse(
    <div
      style={{
        width: "100%",
        height: "100%",
        display: "flex",
        flexDirection: "column",
        justifyContent: "center",
        padding: 96,
        background: "#0a0a0a",
        color: "#ededed",
      }}
    >
      <div style={{ fontSize: 128 }}>{site.name}</div>
      <div style={{ fontSize: 44, color: "#a3a3a3" }}>
        A local-first desktop environment for coding agents
      </div>
    </div>,
    size,
  );
}
