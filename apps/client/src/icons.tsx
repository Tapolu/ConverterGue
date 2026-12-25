import type { ReactNode } from "react";
import type { Format } from "./bindings";

export type Kind = "image" | "document" | "video" | "audio" | "data" | "text" | "archive" | "folder";

const KINDS: Record<Format, Kind> = {
  png: "image", jpeg: "image", webp: "image", bmp: "image",
  heic: "image",
  pdf: "document",
  mp4: "video", mov: "video", webm: "video", mkv: "video",
  mp3: "audio", wav: "audio", flac: "audio", ogg: "audio", m4a: "audio",
  json: "data", csv: "data", toml: "data", yaml: "data",
  txt: "text", md: "text", html: "text",
  zip: "archive", tar: "archive", "tar.gz": "archive", gz: "archive",
  folder: "folder",
};

export const kindOf = (format: Format) => KINDS[format];

const PAGE = "M11.5 2.75H6.25a1.5 1.5 0 0 0-1.5 1.5v11.5a1.5 1.5 0 0 0 1.5 1.5h7.5a1.5 1.5 0 0 0 1.5-1.5V6.5zV6.5h3.75";

/** Digambar di kanvas 20x20, garis 1,5, jarak tepi 2 piksel. */
const SHAPES: Record<Kind | "unknown", ReactNode> = {
  image: (
    <>
      <rect x="2.75" y="3.75" width="14.5" height="12.5" rx="1.5" />
      <circle cx="7" cy="7.75" r="1.25" />
      <path d="m3 14 3.75-3.25 2.75 2.25 3.75-4 4 4" />
    </>
  ),
  video: (
    <>
      <rect x="2.75" y="3.75" width="14.5" height="12.5" rx="1.5" />
      <path d="M8.5 7.25v5.5l4.25-2.75z" />
    </>
  ),
  audio: (
    <>
      <path d="M7.75 14.5V4.75l8.5-1.5v9.5" />
      <circle cx="5.5" cy="14.5" r="2.25" />
      <circle cx="14" cy="12.75" r="2.25" />
    </>
  ),
  data: (
    <>
      <rect x="2.75" y="3.75" width="14.5" height="12.5" rx="1.5" />
      <path d="M2.75 8h14.5M8 8v8.25" />
    </>
  ),
  document: <path d={`${PAGE}M7.5 9.5h5M7.5 12h5M7.5 14.5h3`} />,
  text: <path d={`${PAGE}M7.5 10h5M7.5 13.25h3`} />,
  archive: (
    <>
      <rect x="2.75" y="3.25" width="14.5" height="4" rx="1" />
      <path d="M3.75 7.25v8a1.5 1.5 0 0 0 1.5 1.5h9.5a1.5 1.5 0 0 0 1.5-1.5v-8M8.25 10.5h3.5" />
    </>
  ),
  folder: (
    <path d="M2.75 5.25a1.5 1.5 0 0 1 1.5-1.5h3.5l2 2.25h6a1.5 1.5 0 0 1 1.5 1.5v7.25a1.5 1.5 0 0 1-1.5 1.5H4.25a1.5 1.5 0 0 1-1.5-1.5z" />
  ),
  unknown: <path d={PAGE} />,
};

/** Digambar di kanvas 16x16 untuk dipakai di samping teks. */
const SMALL = {
  arrow: "M2.75 8h10.5M9.5 4.25 13.25 8 9.5 11.75",
  close: "m4 4 8 8M12 4l-8 8",
  check: "m3 8.5 3.25 3.25L13 5",
  alert: "M14 8A6 6 0 1 1 2 8a6 6 0 0 1 12 0zM8 5v3.5M8 11v.01",
};

const svg = {
  fill: "none",
  stroke: "currentColor",
  strokeLinecap: "round",
  strokeLinejoin: "round",
  "aria-hidden": true,
} as const;

export function KindIcon({ kind }: { kind: Kind | undefined }) {
  return (
    <svg {...svg} viewBox="0 0 20 20" strokeWidth={1.5} className="size-5 shrink-0">
      {SHAPES[kind ?? "unknown"]}
    </svg>
  );
}

export function Icon({ name }: { name: keyof typeof SMALL }) {
  return (
    <svg {...svg} viewBox="0 0 16 16" strokeWidth={1.5} className="size-4 shrink-0">
      <path d={SMALL[name]} />
    </svg>
  );
}

/** Logo ConverterGue (sama dengan ikon app), diwarnai mengikuti template. */
export function Logo({ className }: { className: string }) {
  return (
    <svg viewBox="100 100 824 824" aria-hidden="true" className={`shrink-0 ${className}`}>
      <rect x="100" y="100" width="824" height="824" rx="185" className="fill-accent" />
      <path className="fill-on-accent opacity-60" d="M334 236h266a44 44 0 0 1 44 44v50H436a74 74 0 0 0-74 74v308h-28a44 44 0 0 1-44-44V280a44 44 0 0 1 44-44z" />
      <path className="fill-on-accent" d="M450 372h166l128 128v244a44 44 0 0 1-44 44H450a44 44 0 0 1-44-44V416a44 44 0 0 1 44-44z" />
      <path fill="none" className="stroke-accent" strokeWidth="52" strokeLinecap="round" strokeLinejoin="round" d="M486 628h170M588 560l68 68-68 68" />
    </svg>
  );
}
