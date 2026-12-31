const PATHS = {
  add: "M12 5v14M5 12h14",
  back: "M15 5l-7 7 7 7",
  far: "M4 20L20 4M11 4h9v9",
  close: "M6 6l12 12M18 6L6 18",
  home: "M4 11l8-7 8 7v9H4z",
  like: "M12 20S4 15 4 9.2A4.2 4.2 0 0 1 12 7a4.2 4.2 0 0 1 8 2.2C20 15 12 20 12 20z",
  lock: "M6 11h12v9H6zM9 11V8a3 3 0 0 1 6 0v3",
  more: "M5 12h.01M12 12h.01M19 12h.01",
  notifications: "M6 17V11a6 6 0 0 1 12 0v6zM10 20h4",
  photo: "M4 5h16v14H4zM4 16l5-5 4 4 3-3 4 4M15 9h.01",
  profile: "M12 4a4 4 0 1 0 0 8 4 4 0 0 0 0-8zM4 21c1-5 4-7 8-7s7 2 8 7",
  remove: "M5 7h14M9 7V4h6v3M7 7l1 13h8l1-13",
  reply: "M4 5h16v11H9l-5 4z",
  repost: "M4 9h13l-3-3M20 15H7l3 3",
  search: "M11 4a7 7 0 1 0 0 14 7 7 0 0 0 0-14zM16 16l4 4",
  send: "M12 19V5M6 11l6-6 6 6",
} as const;

export type IconName = keyof typeof PATHS;

/** Un dibujo de adorno: lo que significa lo dice siempre el texto o el nombre del botón. */
export function Icon(props: { name: IconName; size?: number; bold?: boolean; filled?: boolean }) {
  const size = props.size ?? 20;
  return (
    <svg
      aria-hidden="true"
      className="flex-none"
      width={size}
      height={size}
      viewBox="0 0 24 24"
      fill={props.filled ? "currentColor" : "none"}
      stroke="currentColor"
      strokeWidth={props.bold ? 2.8 : 2}
      strokeLinecap="round"
      strokeLinejoin="round"
    >
      <path d={PATHS[props.name]} />
    </svg>
  );
}
