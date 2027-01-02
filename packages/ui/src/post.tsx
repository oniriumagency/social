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
    /** Su foto. Es de adorno: el nombre ya dice quién es. */
    picture?: ReactNode;
    /** Dónde se ve su perfil. */
    href?: string | undefined;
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

function Byline({
  post,
  now,
  href,
}: {
  post: PostContent;
  now: number;
  href?: string | undefined;
}) {
  const t = useTranslator();
  const ago = t.ago(post.createdAt, now);
  // Un día escrito en el servidor puede no ser el mismo en la hora de quien lee.
  const time = (
    <time dateTime={new Date(post.createdAt).toISOString()} suppressHydrationWarning>
      {ago}
    </time>
  );
  const name = (
    <>
      {post.author.picture}
      {/* `bdi`: un nombre con texto de derecha a izquierda no desordena lo demás. */}
      <bdi className="max-w-full truncate font-bold">{post.author.name}</bdi>
    </>
  );
  return (
    <>
      <div className="flex flex-wrap items-center gap-x-2">
        {post.author.href === undefined ? (
          name
        ) : (
          // Por encima del enlace que ocupa toda la publicación.
          <a
            href={post.author.href}
            className="relative z-1 flex min-h-7 max-w-full min-w-0 items-center gap-x-2 underline-offset-4 hover:underline"
          >
            {name}
          </a>
        )}
        {post.author.level === undefined ? null : <LevelBadge level={post.author.level} />}
        <span className="ml-auto flex-none text-sm text-muted">
          {href === undefined ? (
            time
          ) : (
            // El enlace ocupa toda la publicación: se abre al tocar en cualquier parte.
            <a
              href={href}
              aria-label={t.text("post.open", { ago })}
              suppressHydrationWarning
              className="after:absolute after:inset-0"
            >
              {time}
            </a>
          )}
        </span>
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
  /** Solo en las propias. */
  onRemove?: (() => void) | undefined;
  /** Silenciar, bloquear y reportar: solo en las de otras personas. */
  onMore?: (() => void) | undefined;
}

function Action(props: {
  icon: IconName;
  action: MessageKey;
  count?: number;
  pressed?: boolean;
  onClick: () => void;
}) {
  const t = useTranslator();
  const count = props.count === undefined ? undefined : t.count(props.count);
  const action = t.text(props.action);
  return (
    <button
      type="button"
      aria-label={count === undefined ? action : t.text("action.withCount", { action, count })}
      aria-pressed={props.pressed}
      onClick={props.onClick}
      className="flex h-11 min-w-11 items-center gap-1.5 rounded-full px-2.5 text-sm text-muted aria-pressed:font-bold aria-pressed:text-ink"
    >
      <Icon name={props.icon} size={19} filled={props.pressed === true && props.icon === "like"} />
      {count === undefined ? null : <span>{count}</span>}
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
  /** Dónde se lee su conversación. */
  href?: string;
}) {
  const { post, counts, actions } = props;
  return (
    <article
      className={
        props.open
          ? ""
          : `relative border-b border-line pt-3.5 ${actions === undefined ? "pb-3.5" : "pb-1"}`
      }
    >
      <Byline post={post} now={props.now} href={props.href} />
      <Body
        post={post}
        className={props.open ? "mt-1.5 text-[1.375rem] leading-snug font-medium" : "mt-0.5"}
      />
      {/* Por encima del enlace, para que las fotos y los botones hagan lo suyo. */}
      {props.media === undefined ? null : <div className="relative z-1">{props.media}</div>}
      {counts === undefined || actions === undefined ? null : (
        <div className="relative z-1 -ml-2.5 flex w-fit gap-1">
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
          {actions.onRemove === undefined ? null : (
            <Action icon="remove" action="action.remove" onClick={actions.onRemove} />
          )}
          {actions.onMore === undefined ? null : (
            <Action icon="more" action="action.more" onClick={actions.onMore} />
          )}
        </div>
      )}
    </article>
  );
}

/** Una respuesta, en globo. El color dice si se habla desde la zona o desde lejos. */
export function Bubble(props: {
  post: PostContent;
  now: number;
  own?: boolean;
  /** A quién responde, si no es a la que abre la conversación. */
  answers?: string | undefined;
  /** Sus fotos. */
  media?: ReactNode;
  /** Sin contadores y acciones, la respuesta solo se lee. */
  counts?: Pick<PostCounts, "replies" | "likes">;
  liked?: boolean;
  actions?: Omit<PostActions, "onRepost">;
}) {
  const { post, own = false, answers, counts, actions } = props;
  const quote =
    answers === undefined ? null : <p className="mb-0.5 text-sm wrap-anywhere">{answers}</p>;
  const tone = post.mode === "remote" ? "bg-far" : "bg-here";
  return (
    <article className={`flex flex-col ${own ? "items-end" : "items-start"}`}>
      {own ? (
        <div className="w-fit max-w-[85%] rounded-3xl rounded-br-lg bg-ink px-4 py-3 text-ground">
          {quote}
          <Body post={post} className="" />
          {props.media}
        </div>
      ) : (
        <div className={`w-[85%] max-w-100 rounded-3xl rounded-bl-lg px-4 pt-2.5 pb-3 ${tone}`}>
          <Byline post={post} now={props.now} />
          {quote}
          <Body post={post} className="mt-0.5" />
          {props.media}
        </div>
      )}
      {counts === undefined || actions === undefined ? null : (
        <div className="flex gap-1">
          <Action
            icon="reply"
            action="action.reply"
            count={counts.replies}
            onClick={actions.onReply}
          />
          <Action
            icon="like"
            action="action.like"
            count={counts.likes}
            pressed={props.liked ?? false}
            onClick={actions.onLike}
          />
          {actions.onRemove === undefined ? null : (
            <Action icon="remove" action="action.remove" onClick={actions.onRemove} />
          )}
          {actions.onMore === undefined ? null : (
            <Action icon="more" action="action.more" onClick={actions.onMore} />
          )}
        </div>
      )}
    </article>
  );
}
