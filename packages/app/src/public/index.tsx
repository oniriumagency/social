import type { Translator } from "@social/i18n";
import { Bubble, Icon, LevelBadge, Post, useTranslator, type PostContent } from "@social/ui";
import type { ReactNode } from "react";

import { accountHref, threadHref } from "../home/places.ts";
import { Notice } from "../welcome/parts.tsx";
import type { PublicAccount, PublicAuthor, PublicPost, PublicThread } from "./read.ts";

/**
 * Páginas para leer sin cuenta (ADR-066). Se leen sin JavaScript: todo son enlaces y nada
 * depende del navegador.
 */

export const publicThreadPath = (id: string) => `/p/${id}`;
export const publicAccountPath = (account: string) => `/u/${account}`;
const photoPath = (cid: string) => `/foto/${cid}`;
const LINK = "w-fit py-2.5 font-medium underline underline-offset-4";

function Frame(props: { title: ReactNode; inApp: string; children: ReactNode }) {
  const t = useTranslator();
  return (
    <main className="mx-auto flex max-w-150 flex-col gap-4 px-4 pt-2 pb-8">
      <div className="flex flex-wrap items-center justify-between gap-x-4 border-b-2 border-line">
        <h1 className="text-xl font-bold">{props.title}</h1>
        <a href={`/${props.inApp}`} className={LINK}>
          {t.text("public.enter")}
        </a>
      </div>
      {props.children}
    </main>
  );
}

const nameOf = (t: Translator, { name, account }: PublicAuthor) =>
  name ?? t.text("post.account", { code: account.slice(0, 8) });

function Photo(props: { cid: string | undefined; big?: boolean }) {
  return (
    <span
      className={`flex-none overflow-hidden rounded-full bg-map ${props.big ? "size-20" : "size-7"}`}
    >
      {props.cid === undefined ? null : (
        <img src={photoPath(props.cid)} alt="" className="size-full object-cover" />
      )}
    </span>
  );
}

function Photos({ cids }: { cids: readonly string[] }) {
  const t = useTranslator();
  const total = cids.length;
  if (total === 0) return null;
  return (
    <div className={`mt-2.5 grid gap-1.5 ${total === 1 ? "" : "grid-cols-2"}`}>
      {cids.map((cid, at) => (
        <a
          // La misma foto puede ir dos veces.
          key={`${String(at)}-${cid}`}
          href={photoPath(cid)}
          className={`overflow-hidden rounded-2xl bg-map ${total === 1 ? "min-h-40" : "aspect-square"}`}
        >
          <img
            src={photoPath(cid)}
            loading="lazy"
            alt={t.text("post.photo", { number: at + 1, total })}
            className={total === 1 ? "mx-auto max-h-130 object-contain" : "size-full object-cover"}
          />
        </a>
      ))}
    </div>
  );
}

function contentOf(t: Translator, { post, author, level, place }: PublicPost): PostContent {
  return {
    author: {
      name: nameOf(t, author),
      level,
      href: publicAccountPath(author.account),
      picture: author.avatar === undefined ? undefined : <Photo cid={author.avatar} />,
    },
    text: post.text,
    lang: post.lang,
    createdAt: post.createdAt,
    mode: post.mode,
    place,
  };
}

const MISSING = {
  gone: "thread.answersGone",
  moderated: "thread.answersModerated",
  missing: "thread.answersMissing",
} as const;

/** Una conversación. */
export function PublicThreadPage({ thread, now }: { thread: PublicThread; now: number }) {
  const t = useTranslator();
  const { root, absent, replies, next, rootId } = thread;
  return (
    <Frame title={t.text("thread.title")} inApp={threadHref(rootId)}>
      {root === undefined ? (
        <Notice>
          {typeof absent === "object"
            ? t.text(absent.action === "hide" ? "thread.hidden" : "thread.takenDown", {
                reason: t.text(`report.reason.${absent.reason}`),
              })
            : t.text(absent === "gone" ? "thread.gone" : "thread.missing")}
        </Notice>
      ) : (
        <Post open post={contentOf(t, root)} now={now} media={<Photos cids={root.post.media} />} />
      )}
      {replies.length === 0 ? (
        root === undefined ? null : (
          <p>{t.text("thread.empty")}</p>
        )
      ) : (
        <ul aria-label={t.text("thread.replies")} className="flex flex-col gap-2.5">
          {replies.map((reply) => {
            const { answers } = reply;
            return (
              <li key={reply.post.id}>
                <Bubble
                  post={contentOf(t, reply)}
                  now={now}
                  answers={
                    answers === undefined
                      ? undefined
                      : typeof answers === "string"
                        ? t.text(MISSING[answers])
                        : t.text("thread.answers", { name: nameOf(t, answers) })
                  }
                  media={<Photos cids={reply.post.media} />}
                />
              </li>
            );
          })}
        </ul>
      )}
      <More next={next} />
    </Frame>
  );
}

/** Una cuenta y lo que publica. */
export function PublicAccountPage({ about, now }: { about: PublicAccount; now: number }) {
  const t = useTranslator();
  const { author, level, followers, posts } = about;
  return (
    <Frame
      title={<bdi className="wrap-anywhere">{nameOf(t, author)}</bdi>}
      inApp={accountHref(author.account)}
    >
      <div className="flex items-center gap-4">
        <Photo big cid={author.avatar} />
        <p className="flex flex-wrap items-center gap-x-3 text-sm text-muted">
          {level === undefined ? null : <LevelBadge level={level} />}
          <span>
            {t.text(followers === 1 ? "profile.follower" : "profile.followers", {
              count: t.count(followers),
            })}
          </span>
        </p>
      </div>
      {about.bio === "" ? null : (
        <p dir="auto" className="whitespace-pre-wrap wrap-anywhere">
          {about.bio}
        </p>
      )}
      {about.suspended === undefined ? null : (
        <Notice>
          {t.text("public.suspended", { reason: t.text(`report.reason.${about.suspended}`) })}
        </Notice>
      )}
      {posts.length === 0 ? (
        <p>{t.text("profile.empty")}</p>
      ) : (
        <ul aria-label={t.text("feed.posts")}>
          {posts.map((entry) => (
            <li key={`${entry.by === undefined ? "" : "r-"}${entry.post.id}`}>
              {entry.by === undefined ? null : (
                <p className="-mb-2.5 flex items-center gap-1.5 pt-3 text-sm wrap-anywhere text-muted">
                  <Icon name="repost" size={15} />
                  {t.text("post.reposted", { name: nameOf(t, entry.by) })}
                </p>
              )}
              <Post
                post={contentOf(t, entry)}
                now={now}
                media={<Photos cids={entry.post.media} />}
                href={publicThreadPath(entry.post.id)}
              />
            </li>
          ))}
        </ul>
      )}
      <More next={about.next} />
    </Frame>
  );
}

function More({ next }: { next: string | undefined }) {
  const t = useTranslator();
  if (next === undefined) return null;
  return (
    <a href={`?${new URLSearchParams({ desde: next }).toString()}`} className={LINK}>
      {t.text("feed.more")}
    </a>
  );
}

/** La pasarela o la lista no contestan. */
export function PublicFailure() {
  const t = useTranslator();
  return (
    <Frame title={t.text("public.unavailable")} inApp="">
      <Notice>{t.text("public.failed")}</Notice>
    </Frame>
  );
}
