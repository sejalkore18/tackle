import type { CSSProperties } from "react";
export type IconName =
  | "search"
  | "compose"
  | "sidebar"
  | "star"
  | "chevron"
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
  | "alert"
  | "check";
const paths: Record<IconName, React.ReactNode> = {
  alert: (
    <>
      <path d="M8 1.5 15 14H1Z" />
      <path d="M8 5.5v4M8 12h.01" />
    </>
  ),
  check: <path d="m3 8 3.2 3.2L13 4.5" />,
  search: (
    <>
      <circle cx="7" cy="7" r="4.5" />
      <path d="m10.5 10.5 3.5 3.5" />
    </>
  ),
  compose: (
    <>
      <path d="M7 2H2v12h12V9M6 10l1-4 6-5 2 2-6 6Z" />
    </>
  ),
  sidebar: (
    <>
      <rect x="2" y="3" width="12" height="10" rx="2" />
      <path d="M6 3v10" />
    </>
  ),
  star: (
    <path d="m8 1.5 2 4.2 4.5.6-3.3 3.3.8 4.6L8 12l-4 2.2.8-4.6L1.5 6.3 6 5.7Z" />
  ),
  chevron: <path d="m4 6 4 4 4-4" />,
  board: (
    <>
      <rect x="2" y="3" width="4" height="10" rx="1" />
      <rect x="10" y="3" width="4" height="10" rx="1" />
    </>
  ),
  list: <path d="M2 4h12M2 8h12M2 12h8" />,
  checklist: <path d="m2 4 1.5 1.5L6 3M8 4.5h6m-12 7 1.5 1.5L6 10m2 1.5h6" />,
  link: (
    <path d="m6 10 4-4M5.5 7l-2 2a2.5 2.5 0 0 0 3.5 3.5l2-2m-2-5 2-2A2.5 2.5 0 0 1 12.5 7l-2 2" />
  ),
  document: <path d="M9.5 2H3v12h10V5.5ZM9.5 2v3.5H13M5.5 8.5h5m-5 2.5h5" />,
  expand: <path d="M6 2H2v4m8-4h4v4M2 10v4h4m8-4v4h-4" />,
  projects: (
    <>
      <rect x="2" y="2" width="4" height="4" rx="1" />
      <rect x="10" y="2" width="4" height="4" rx="1" />
      <rect x="2" y="10" width="4" height="4" rx="1" />
      <rect x="10" y="10" width="4" height="4" rx="1" />
    </>
  ),
  plus: <path d="M8 2v12M2 8h12" />,
  person: (
    <>
      <circle cx="8" cy="5" r="2.5" />
      <path d="M3 14v-1a5 5 0 0 1 10 0v1" />
    </>
  ),
  lock: (
    <>
      <rect x="3" y="7" width="10" height="7" rx="1.5" />
      <path d="M5 7V5a3 3 0 0 1 6 0v2m-3 3v1.5" />
    </>
  ),
  eye: (
    <>
      <path d="M1.5 8s2.5-4 6.5-4 6.5 4 6.5 4-2.5 4-6.5 4-6.5-4-6.5-4Z" />
      <circle cx="8" cy="8" r="1.6" />
    </>
  ),
  "eye-off": (
    <path d="m2 2 12 12M6.1 4.3A6 6 0 0 1 8 4c4 0 6.5 4 6.5 4a13 13 0 0 1-2.1 2.3m-2.5 1.4A6 6 0 0 1 8 12c-4 0-6.5-4-6.5-4a13 13 0 0 1 2.1-2.3" />
  ),
  close: <path d="m3 3 10 10M13 3 3 13" />,
  trash: (
    <>
      <path d="M2 4h12M6 4V2h4v2M4 4l1 10h6l1-10M7 6v5M9 6v5" />
    </>
  ),
  calendar: (
    <>
      <rect x="2" y="3" width="12" height="11" rx="2" />
      <path d="M5 1v4M11 1v4M2 7h12M5 10h2" />
    </>
  ),
  settings: (
    <>
      <path d="m6 1-.5 2-2 .5L2 5l1 2v2l-1 2 1.5 1.5 2 .5.5 2h4l.5-2 2-.5L14 11l-1-2V7l1-2-1.5-1.5-2-.5-.5-2Z" />
      <circle cx="8" cy="8" r="2.5" />
    </>
  ),
  copy: (
    <>
      <rect x="6" y="6" width="8" height="8" rx="1" />
      <path d="M3 10H2V2h8v1" />
    </>
  ),
  filter: <path d="M2 4h12M4 8h8M6 12h4" />,
  reload: (
    <>
      <path d="M13 5a5.5 5.5 0 1 0 0 6M13 1v4H9" />
    </>
  ),
  arrow: <path d="M2 8h12m-5-5 5 5-5 5" />,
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
      strokeWidth="1.3"
      strokeLinecap="round"
      strokeLinejoin="round"
      style={style}
    >
      {paths[name]}
    </svg>
  );
}
export function StatusIcon({ status }: { status: string }) {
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
    >
      <circle
        cx="8"
        cy="8"
        r="6"
        strokeDasharray={status === "Backlog" ? "2 2" : undefined}
      />
      {status === "InProgress" && (
        <path d="M8 3a5 5 0 0 1 0 10Z" fill="currentColor" stroke="none" />
      )}
      {status === "InReview" && (
        <path d="M8 3a5 5 0 1 1-5 5h5Z" fill="currentColor" stroke="none" />
      )}
      {status === "Done" && <path d="m5 8 2 2 4-4" />}
    </svg>
  );
}
export function PriorityIcon({
  priority,
  decorative = false,
}: {
  priority: string;
  decorative?: boolean;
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
      viewBox="0 0 16 16"
    >
      {[0, 1, 2].map((i) => (
        <rect
          key={i}
          x={2 + i * 5}
          y={10 - i * 3}
          width="2"
          height={4 + i * 3}
          rx=".7"
          fill="currentColor"
          opacity={i < count ? 1 : 0.15}
        />
      ))}
    </svg>
  );
}
