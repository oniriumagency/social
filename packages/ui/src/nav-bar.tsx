import type { MessageKey } from "@social/i18n";
import type { ComponentType, ReactNode } from "react";

import { IconButton } from "./button.tsx";
import { Icon } from "./icon.tsx";
import { useTranslator } from "./i18n.tsx";

const BEFORE = ["home", "search"] as const;
const AFTER = ["notifications", "profile"] as const;
export type Section = (typeof BEFORE)[number] | (typeof AFTER)[number];

export interface LinkProps {
  href: string;
  className: string;
  children: ReactNode;
  "aria-label": string;
  "aria-current"?: "page" | undefined;
}

const PlainLink = (props: LinkProps) => <a {...props} />;

export function NavBar(props: {
  current?: Section | undefined;
  /** Solo salen las secciones que tienen dirección. */
  hrefs: Readonly<Partial<Record<Section, string>>>;
  onPost: () => void;
  /** El enlace del enrutador de la app. Sin él, un enlace normal. */
  link?: ComponentType<LinkProps>;
}) {
  const t = useTranslator();
  const Link = props.link ?? PlainLink;
  const item = (section: Section) => {
    const href = props.hrefs[section];
    if (href === undefined) return null;
    const current = section === props.current;
    return (
      <Link
        key={section}
        href={href}
        aria-label={t.text(`nav.${section}` satisfies MessageKey)}
        aria-current={current ? "page" : undefined}
        className={`grid size-12 place-items-center rounded-full ${current ? "text-ink" : "text-muted"}`}
      >
        <Icon name={section} size={25} bold={current} />
      </Link>
    );
  };
  return (
    <nav
      aria-label={t.text("nav.label")}
      className="flex h-19 items-center justify-around border-t border-line bg-ground"
    >
      {BEFORE.map(item)}
      <IconButton icon="add" label={t.text("nav.post")} accent onClick={props.onPost} />
      {AFTER.map(item)}
    </nav>
  );
}
