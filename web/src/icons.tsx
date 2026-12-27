// plan0 icon set.
//
// SHARED operations are drawn from the 0-suite kit's canonical action registry
// (`@forkable-co/ui/icons`) so a given operation looks identical in plan0 and
// every other suite app — restyle the suite's "delete" (etc.) once in the kit
// and plan0 moves with it. plan0-DOMAIN glyphs the kit does not own (branch,
// sparkle, task/editor marks, flags…) stay local, hand-drawn in the same
// lucide-style line weight so the two sources read as one set.
//
// Call sites are unchanged: everything still renders via `<Icon name="…" />`.
import type { ReactNode, SVGProps } from "react";
import { actionIcons, type ActionName } from "@forkable-co/ui/icons";

export type IconName =
  | "search"
  | "lock"
  | "unlock"
  | "globe"
  | "file"
  | "settings"
  | "logout"
  | "plus"
  | "hash"
  | "trash"
  | "close"
  | "back"
  | "chevronRight"
  | "users"
  | "key"
  | "mail"
  | "download"
  | "grid"
  | "layout"
  | "check"
  | "message"
  | "paperclip"
  | "share"
  | "branch"
  | "edit"
  | "sparkle"
  | "clipboard"
  | "bold"
  | "italic"
  | "strike"
  | "code"
  | "codeBlock"
  | "listBullet"
  | "listOrdered"
  | "checkSquare"
  | "quote"
  | "link"
  | "image"
  | "minus"
  | "eraser"
  | "calendar"
  | "target"
  | "flag";

// plan0 operation name -> shared registry operation. These glyphs are owned by
// the kit; plan0 draws exactly what the rest of the suite draws for them.
const SHELL: Partial<Record<IconName, ActionName>> = {
  search: "search",
  lock: "lock",
  unlock: "unlock",
  file: "file",
  settings: "settings",
  logout: "signOut",
  plus: "add",
  trash: "delete",
  close: "close",
  back: "back",
  chevronRight: "chevronRight",
  users: "users",
  key: "permissions",
  mail: "mail",
  download: "download",
  check: "check",
  message: "comment",
  share: "share",
  edit: "edit",
  link: "link",
  minus: "remove",
  image: "image",
  calendar: "calendar",
  bold: "bold",
  italic: "italic",
  strike: "strikethrough",
  listBullet: "bulletList",
  listOrdered: "numberedList",
};

// plan0-domain glyphs the kit does not own, kept local in the same line style.
const PATHS: Partial<Record<IconName, ReactNode>> = {
  globe: (
    <>
      <circle cx="12" cy="12" r="9" />
      <path d="M3 12h18M12 3a15 15 0 0 1 0 18M12 3a15 15 0 0 0 0 18" />
    </>
  ),
  hash: <path d="M4 9h16M4 15h16M10 3 8 21M16 3l-2 18" />,
  grid: (
    <>
      <rect x="3" y="3" width="7" height="7" rx="1" />
      <rect x="14" y="3" width="7" height="7" rx="1" />
      <rect x="14" y="14" width="7" height="7" rx="1" />
      <rect x="3" y="14" width="7" height="7" rx="1" />
    </>
  ),
  layout: (
    <>
      <rect x="3" y="3" width="18" height="18" rx="2" />
      <path d="M3 9h18M9 21V9" />
    </>
  ),
  paperclip: (
    <path d="M21.4 11.1 12.3 20.2a5 5 0 0 1-7.1-7.1l9-9a3.3 3.3 0 0 1 4.7 4.7l-9 9a1.7 1.7 0 0 1-2.4-2.4l8.5-8.4" />
  ),
  branch: (
    <>
      <circle cx="6" cy="5" r="2.5" />
      <circle cx="6" cy="19" r="2.5" />
      <circle cx="18" cy="7" r="2.5" />
      <path d="M6 7.5v9M18 9.5a6 6 0 0 1-6 6H8" />
    </>
  ),
  sparkle: (
    <path d="M12 3l1.9 5.1L19 10l-5.1 1.9L12 17l-1.9-5.1L5 10l5.1-1.9Z" />
  ),
  clipboard: (
    <>
      <rect x="8" y="3" width="8" height="4" rx="1" />
      <path d="M8 5H6a2 2 0 0 0-2 2v12a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V7a2 2 0 0 0-2-2h-2" />
    </>
  ),
  code: <path d="m16 18 6-6-6-6M8 6l-6 6 6 6" />,
  codeBlock: (
    <>
      <rect x="3" y="4" width="18" height="16" rx="2" />
      <path d="m9 10-2 2 2 2M15 10l2 2-2 2" />
    </>
  ),
  checkSquare: (
    <>
      <rect x="3" y="3" width="18" height="18" rx="2" />
      <path d="m8 12 3 3 5-6" />
    </>
  ),
  quote: (
    <path d="M3 21c3 0 7-1 7-8V5a2 2 0 0 0-2-2H4a2 2 0 0 0-2 2v6a2 2 0 0 0 2 2h4M14 21c3 0 7-1 7-8V5a2 2 0 0 0-2-2h-4a2 2 0 0 0-2 2v6a2 2 0 0 0 2 2h4" />
  ),
  target: (
    <>
      <circle cx="12" cy="12" r="9" />
      <circle cx="12" cy="12" r="5" />
      <circle cx="12" cy="12" r="1.5" />
    </>
  ),
  flag: (
    <>
      <path d="M4 22V4a1 1 0 0 1 .5-.9c3-1.7 6-.3 9 0 2 .2 3.4-.1 4.6-.7a.8.8 0 0 1 1.2.7v8.3a1 1 0 0 1-.5.9c-1.4.8-3 1-5.3.7-3-.3-6-1.7-9 0" />
    </>
  ),
  eraser: (
    <path d="M7 21H3M20 21 9 10l-5 5a2 2 0 0 0 0 3l3 3h6l7-7a2 2 0 0 0 0-3l-4-4a2 2 0 0 0-3 0l-4 4" />
  ),
};

export function Icon({
  name,
  size = 16,
  ...props
}: { name: IconName; size?: number } & SVGProps<SVGSVGElement>) {
  const shell = SHELL[name];
  if (shell) {
    // Glyph owned by the shared registry — matches the rest of the suite.
    const Glyph = actionIcons[shell];
    return (
      <Glyph
        size={size}
        strokeWidth={1.9}
        aria-hidden="true"
        {...(props as SVGProps<SVGSVGElement>)}
      />
    );
  }
  return (
    <svg
      width={size}
      height={size}
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      strokeWidth={1.9}
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
      {...props}
    >
      {PATHS[name]}
    </svg>
  );
}
