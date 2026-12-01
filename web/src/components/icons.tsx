import type { CSSProperties } from "react";
export type IconName =
  | "search"
  | "compose"
  | "sidebar"
  | "star"
  | "chevron"
  | "selector"
  | "board"
  | "list"
  | "checklist"
  | "link"
  | "document"
  | "expand"
  | "projects"
  | "plus"
  | "person"
  | "lock"
  | "eye"
  | "eye-off"
  | "close"
  | "trash"
  | "calendar"
  | "settings"
  | "copy"
  | "filter"
  | "reload"
  | "arrow"
  | "download"
  | "upload"
  | "picture"
  | "alert"
  | "check";
// Paths mirror the native vector icons (src/design.rs) on the same 16-point grid.
const paths: Record<IconName, React.ReactNode> = {
  alert: (
    <>
      <circle cx="8" cy="8" r="6" />
      <path d="M8 5v3.6" />
      <circle cx="8" cy="11.2" r=".85" fill="currentColor" stroke="none" />
    </>
  ),
  check: <path d="M3 8.2 6.4 11.6 13 4.6" />,
  search: (
    <>
      <circle cx="7" cy="7" r="4.6" />
      <path d="m10.4 10.4 3.6 3.6" />
    </>
  ),
  compose: (
    <>
      <path d="M7.5 2.5H4A1.5 1.5 0 0 0 2.5 4v8A1.5 1.5 0 0 0 4 13.5h8a1.5 1.5 0 0 0 1.5-1.5V8.5" />
      <path d="M6.5 10 7 7.5 12.5 2l2 2L9 9.5Z" />
    </>
  ),
  sidebar: (
    <>
      <rect x="1.5" y="2.5" width="13" height="11" rx="2" />
      <path d="M6 2.5v11" />
    </>
  ),
  star: (
    <path d="M8 2 L9.76 6.07 L14.18 6.49 L10.85 9.43 L11.82 13.76 L8 11.5 L4.18 13.76 L5.15 9.43 L1.82 6.49 L6.24 6.07Z" />
  ),
  chevron: <path d="M3.5 5.75 8 10.25l4.5-4.5" />,
  selector: <path d="M5 6 8 3l3 3M5 10l3 3 3-3" />,
  board: (
    <>
      <rect x="2.25" y="2.5" width="4.75" height="11" rx="1.5" />
      <rect x="9" y="2.5" width="4.75" height="11" rx="1.5" />
    </>
  ),
  list: <path d="M2 4h12M2 8h12M2 12h8" />,
  checklist: <path d="m2 4 1.5 1.5L6 3M8 4.5h6m-12 7 1.5 1.5L6 10m2 1.5h6" />,
  link: (
    <path d="M6.5 4.8H4.2a3.2 3.2 0 0 0 0 6.4h2.3m3-6.4h2.3a3.2 3.2 0 0 1 0 6.4H9.5M5 8h6" />
  ),
  document: <path d="M3.5 2h6l3 3v9h-9Zm6 0v3h3M6 8h4m-4 3h4" />,
  expand: <path d="M5.5 2.5h-3v3m8-3h3v3m-11 5v3h3m8-3v3h-3" />,
  projects: (
    <>
      <rect x="2.25" y="2.25" width="4.75" height="4.75" rx="1.4" />
      <rect x="9" y="2.25" width="4.75" height="4.75" rx="1.4" />
      <rect x="2.25" y="9" width="4.75" height="4.75" rx="1.4" />
      <rect x="9" y="9" width="4.75" height="4.75" rx="1.4" />
    </>
  ),
  plus: <path d="M8 3v10M3 8h10" />,
  person: (
    <>
      <circle cx="8" cy="5" r="2.6" />
      <path d="M3.06 13.75a5 5 0 0 1 9.89 0" />
    </>
  ),
  lock: (
    <>
      <rect x="3" y="7" width="10" height="7.5" rx="1.8" />
      <path d="M4.8 7V4.6a3.2 3.2 0 0 1 6.4 0V7" />
      <circle cx="8" cy="10.6" r=".95" fill="currentColor" stroke="none" />
    </>
  ),
  eye: (
    <>
      <path d="M1.31 8A7.6 7.6 0 0 1 14.69 8A7.6 7.6 0 0 1 1.31 8Z" />
      <circle cx="8" cy="8" r="2" />
    </>
  ),
  "eye-off": (
    <>
      <path d="M1.31 8A7.6 7.6 0 0 1 14.69 8A7.6 7.6 0 0 1 1.31 8Z" />
      <circle cx="8" cy="8" r="2" />
      <path d="M2 14 14 2" />
    </>
  ),
  close: <path d="m3.5 3.5 9 9m0-9-9 9" />,
  trash: (
    <path d="M2.5 4.5h11M6 4.5V3l.8-.8h2.4L10 3v1.5m-6.2 0 .5 8.5.8.8h5.8l.8-.8.5-8.5M6.5 7.2v4m3-4v4" />
  ),
  calendar: (
    <>
      <rect x="2" y="3.5" width="12" height="10.5" rx="2" />
      <path d="M2 7h12M5 1.5V5m6-3.5V5" />
      <circle cx="5.5" cy="10.5" r="1" fill="currentColor" stroke="none" />
    </>
  ),
  settings: (
    <>
      <path d="M12.49 6.31 L14.27 6.73 L14.27 9.27 L12.49 9.69 L12.37 9.98 L13.33 11.54 L11.54 13.33 L9.98 12.37 L9.69 12.49 L9.27 14.27 L6.73 14.27 L6.31 12.49 L6.02 12.37 L4.46 13.33 L2.67 11.54 L3.63 9.98 L3.51 9.69 L1.73 9.27 L1.73 6.73 L3.51 6.31 L3.63 6.02 L2.67 4.46 L4.46 2.67 L6.02 3.63 L6.31 3.51 L6.73 1.73 L9.27 1.73 L9.69 3.51 L9.98 3.63 L11.54 2.67 L13.33 4.46 L12.37 6.02Z" />
      <circle cx="8" cy="8" r="2" />
    </>
  ),
  copy: (
    <>
      <rect x="6.5" y="6.5" width="7.5" height="7.5" rx="1.8" />
      <path d="M5 9.5H3.8a1.2 1.2 0 0 1-1.2-1.2V3.8a1.2 1.2 0 0 1 1.2-1.2h4.5a1.2 1.2 0 0 1 1.2 1.2V5" />
    </>
  ),
  filter: <path d="M2 3.5h12M4 8h8M6.5 12.5h3" />,
  reload: <path d="M13.5 8a5.5 5.5 0 1 1-1.61 -3.89L13.5 5.6m0-3.4v3.4h-3.4" />,
  arrow: <path d="M2.5 8h11m-4-4 4 4-4 4" />,
  download: <path d="M8 2.5v8m-3.5-3.5L8 10.5l3.5-3.5M3 13.5h10" />,
  upload: <path d="M8 10.5v-8m-3.5 3.5L8 2.5l3.5 3.5M3 13.5h10" />,
  picture: (
    <>
      <rect x="2" y="2.5" width="12" height="11" rx="2" />
      <circle cx="6" cy="6.5" r="1.2" />
      <path d="m2.5 12 3.8-3.8 2.7 2.7 1.8-1.8 2.7 2.7" />
    </>
  ),
};
export function Icon({
  name,
  size = 16,
  style,
  className = "",
}: {
  name: IconName;
  size?: number;
  style?: CSSProperties;
  className?: string;
}) {
  return (
    <svg
      aria-hidden="true"
      className={`icon ${className}`}
      width={size}
      height={size}
      viewBox="0 0 16 16"
      fill="none"
      stroke="currentColor"
      strokeWidth="1.35"
      strokeLinecap="round"
      strokeLinejoin="round"
      style={style}
    >
      {paths[name]}
    </svg>
  );
}
export function StatusIcon({ status }: { status: string }) {
  // Backlog is a ring of beads; Done closes into a disc with an ink check.
  return (
    <svg
      aria-hidden="true"
      className={`status-icon status-${status}`}
      width="16"
      height="16"
      viewBox="0 0 16 16"
      fill="none"
      stroke="currentColor"
      strokeWidth="1.4"
      strokeLinecap="round"
      strokeLinejoin="round"
    >
      {status === "Backlog" && (
        <g fill="currentColor" stroke="none">
          <circle key="0" cx="13.8" cy="8" r=".95" />
          <circle key="1" cx="12.69" cy="11.41" r=".95" />
          <circle key="2" cx="9.79" cy="13.52" r=".95" />
          <circle key="3" cx="6.21" cy="13.52" r=".95" />
          <circle key="4" cx="3.31" cy="11.41" r=".95" />
          <circle key="5" cx="2.2" cy="8" r=".95" />
          <circle key="6" cx="3.31" cy="4.59" r=".95" />
          <circle key="7" cx="6.21" cy="2.48" r=".95" />
          <circle key="8" cx="9.79" cy="2.48" r=".95" />
          <circle key="9" cx="12.69" cy="4.59" r=".95" />
        </g>
      )}
      {(status === "InProgress" || status === "InReview") && (
        <circle cx="8" cy="8" r="5.8" />
      )}
      {status === "InProgress" && (
        <path
          d="M8 3.6a4.4 4.4 0 0 1 4.4 4.4H8Z"
          fill="currentColor"
          stroke="none"
        />
      )}
      {status === "InReview" && (
        <path
          d="M8 3.6a4.4 4.4 0 1 1-4.4 4.4H8Z"
          fill="currentColor"
          stroke="none"
        />
      )}
      {status === "Done" && (
        <>
          <circle cx="8" cy="8" r="6.5" fill="currentColor" stroke="none" />
          <path
            d="m5.3 8.1 1.9 1.9 3.6-3.6"
            stroke="var(--ink)"
            strokeWidth="1.6"
          />
        </>
      )}
    </svg>
  );
}
/** Tackle's identifier tag; the hole takes the project's color. */
export function IdTag({
  text,
  color,
  className = "",
}: {
  text: string;
  color?: string;
  className?: string;
}) {
  return (
    <span
      className={`id-tag mono ${className}`}
      style={color ? ({ "--tag-hole": color } as CSSProperties) : undefined}
    >
      <svg className="id-tag-point" viewBox="0 0 8 19" aria-hidden="true">
        <path d="M8.5 .4H8L.4 9.5 8 18.6h.5" />
      </svg>
      <span className="id-tag-body">{text}</span>
    </span>
  );
}
export function PriorityIcon({
  priority,
  decorative = false,
  compact = false,
}: {
  priority: string;
  decorative?: boolean;
  compact?: boolean;
}) {
  const count =
    { Urgent: 3, High: 3, Medium: 2, Low: 1, None: 0 }[priority] ?? 0;
  return (
    <svg
      role={decorative ? undefined : "img"}
      aria-hidden={decorative || undefined}
      aria-label={decorative ? undefined : `${priority} priority`}
      className={`priority priority-${priority}`}
      width="16"
      height="16"
      viewBox={compact ? "0 0 13 13" : "0 0 16 16"}
    >
      {(compact ? [0, 1, 2, 3] : [0, 1, 2]).map((i) => (
        <rect
          key={i}
          x={compact ? i * 3.7 : 2 + i * 5}
          y={compact ? 8 - i * 2 : 10 - i * 3}
          width={compact ? 2.2 : 2}
          height={compact ? 3 + i * 2 : 4 + i * 3}
          rx={compact ? 1 : 0.7}
          fill={compact && i >= count ? "var(--filter-frame)" : "currentColor"}
          opacity={compact || i < count ? 1 : 0.15}
        />
      ))}
    </svg>
  );
}
