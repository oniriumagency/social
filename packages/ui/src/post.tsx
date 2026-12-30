import type { MessageKey } from "@social/i18n";
import type { ReactNode } from "react";

import { Icon, type IconName } from "./icon.tsx";
import { useTranslator } from "./i18n.tsx";
import { LevelBadge, type Level } from "./level-badge.tsx";

/** De dónde sale la zona de una publicación (`docs/07` §5). */
export type ZoneMode = "home" | "live" | "remote";

export interface PostContent {
  author: {
    name: string;
    /** Falta mientras no se sepa. */
    level?: Level | undefined;
  };
  text: string;
  /** Idioma que declara el autor, para que un lector de pantalla lo pronuncie bien. */
  lang?: string | undefined;
  /** En milisegundos. */
  createdAt: number;
  mode: ZoneMode;
  /** Nombre de la zona, si hace falta decirlo. */
  place?: string | undefined;
}

function Byline({ post, now }: { post: PostContent; now: number }) {
  const t = useTranslator();
  return (
    <>
      <div className="flex flex-wrap items-center gap-x-2">
        {/* `bdi`: un nombre con texto de derecha a izquierda no desordena lo demás. */}
        <bdi className="max-w-full truncate font-bold">{post.author.name}</bdi>
        {post.author.level === undefined ? null : <LevelBadge level={post.author.level} />}
        <time
          dateTime={new Date(post.createdAt).toISOString()}
          className="ml-auto flex-none text-sm text-muted"
        >
          {t.ago(post.createdAt, now)}
        </time>
      </div>
      {post.place === undefined ? null : (
        <p className="mt-0.5 text-sm wrap-anywhere text-muted">{post.place}</p>
      )}
      {post.mode === "remote" ? (
        <p className="mt-0.5 flex items-center gap-1.5 text-sm text-muted">
          <Icon name="far" size={15} />
          {t.text("post.fromAfar")}
        </p>
      ) : null}
    </>
  );
}

function Body({ post, className }: { post: PostContent; className: string }) {
  // Una publicación puede llevar solo fotos.
  if (post.text === "") return null;
  return (
    <p lang={post.lang} dir="auto" className={`whitespace-pre-wrap wrap-anywhere ${className}`}>
      {post.text}
    </p>
  );
}

export interface PostCounts {
  replies: number;
  reposts: number;
  likes: number;
}

export interface PostActions {
  onReply: () => void;
  onRepost: () => void;
  onLike: () => void;
}

function Action(props: {
  icon: IconName;
  action: MessageKey;
  count: number;
  pressed?: boolean;
  onClick: () => void;
}) {
  const t = useTranslator();
  const count = t.count(props.count);
  return (
    <button
      type="button"
      aria-label={t.text("action.withCount", { action: t.text(props.action), count })}
      aria-pressed={props.pressed}
      onClick={props.onClick}
      className="flex h-11 min-w-11 items-center gap-1.5 rounded-full px-2.5 text-sm text-muted aria-pressed:font-bold aria-pressed:text-ink"
    >
      <Icon name={props.icon} size={19} filled={props.pressed === true && props.icon === "like"} />
      <span>{count}</span>
    </button>
  );
}

/** Una publicación en la lista, o abierta y más grande encima de su conversación. */
export function Post(props: {
  post: PostContent;
  now: number;
  /** Sus fotos. */
  media?: ReactNode;
  /** Sin contadores y acciones, la publicación solo se lee. */
  counts?: PostCounts;
  liked?: boolean;
  reposted?: boolean;
  actions?: PostActions;
  /** La publicación que abre una conversación. */
  open?: boolean;
}) {
  const { post, counts, actions } = props;
  return (
    <article
      className={
        props.open ? "" : `border-b border-line pt-3.5 ${actions === undefined ? "pb-3.5" : "pb-1"}`
      }
    >
      <Byline post={post} now={props.now} />
      <Body
        post={post}
        className={props.open ? "mt-1.5 text-[1.375rem] leading-snug font-medium" : "mt-0.5"}
      />
      {props.media}
      {counts === undefined || actions === undefined ? null : (
        <div className="-ml-2.5 flex gap-1">
          <Action
            icon="reply"
            action="action.reply"
            count={counts.replies}
            onClick={actions.onReply}
          />
          <Action
            icon="repost"
            action="action.repost"
            count={counts.reposts}
            pressed={props.reposted ?? false}
            onClick={actions.onRepost}
          />
          <Action
            icon="like"
            action="action.like"
            count={counts.likes}
            pressed={props.liked ?? false}
            onClick={actions.onLike}
          />
        </div>
      )}
    </article>
  );
}

/** Una respuesta, en globo. El color dice si se habla desde la zona o desde lejos. */
export function Bubble(props: { post: PostContent; now: number; own?: boolean }) {
  const { post } = props;
  if (props.own) {
    return (
      <article className="ml-auto w-fit max-w-[85%] rounded-3xl rounded-br-lg bg-ink px-4 py-3 text-ground">
        <Body post={post} className="" />
      </article>
    );
  }
  const tone = post.mode === "remote" ? "bg-far" : "bg-here";
  return (
    <article className={`w-[85%] max-w-100 rounded-3xl rounded-bl-lg px-4 pt-2.5 pb-3 ${tone}`}>
      <Byline post={post} now={props.now} />
      <Body post={post} className="mt-0.5" />
    </article>
  );
}
