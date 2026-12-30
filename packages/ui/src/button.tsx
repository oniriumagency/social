import type { ButtonHTMLAttributes, ReactNode } from "react";

import { Icon, type IconName } from "./icon.tsx";

type NativeButton = Omit<ButtonHTMLAttributes<HTMLButtonElement>, "className" | "style">;

const KINDS = {
  primary: "bg-action text-on-action",
  secondary: "border-2 border-ink text-ink",
  quiet: "text-ink underline underline-offset-4",
} as const;

export function Button({
  kind = "primary",
  type = "button",
  ...rest
}: NativeButton & { kind?: keyof typeof KINDS; children: ReactNode }) {
  return (
    <button
      {...rest}
      type={type}
      className={`min-h-13 rounded-full px-6 font-bold disabled:opacity-50 ${KINDS[kind]}`}
    />
  );
}

/** Un botón que solo muestra un dibujo. `label` es lo que dice un lector de pantalla. */
export function IconButton({
  icon,
  label,
  accent = false,
  type = "button",
  ...rest
}: Omit<NativeButton, "children" | "aria-label"> & {
  icon: IconName;
  label: string;
  /** La acción principal de la pantalla: con color y forma de globo. */
  accent?: boolean;
}) {
  const look = accent
    ? "size-13 rounded-full rounded-bl-lg bg-action text-on-action"
    : "size-11 rounded-full text-ink";
  return (
    <button
      {...rest}
      type={type}
      aria-label={label}
      className={`grid flex-none place-items-center disabled:opacity-50 ${look}`}
    >
      <Icon name={icon} size={24} bold={accent} />
    </button>
  );
}
