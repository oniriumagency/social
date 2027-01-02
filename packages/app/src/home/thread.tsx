import {
  Bubble,
  Button,
  IconButton,
  Post,
  TextArea,
  useTranslator,
  type PostContent,
} from "@social/ui";
import { useEffect, useRef, useState } from "react";

import type { GatewayClient } from "../client.ts";
import type { ListStatus } from "../list.ts";
import type { ModAction } from "../mod-actions.ts";
import { readPost, type FeedPost } from "../posts.ts";
import { countLetters, MAX_LETTERS, type Publisher } from "../publish.ts";
import { codeOf } from "../welcome/errors.ts";
import { Failure, Notice, useTask } from "../welcome/parts.tsx";
import { isInside } from "../zone-ladder.ts";
import type { Catalog } from "../zone-picker.tsx";
import { zoneName } from "../zone-search.ts";
import { publicThreadPath } from "../public/index.tsx";
import { CopyLink } from "./copy-link.tsx";
import { Pictures } from "./picture.tsx";
import { Options } from "./options.tsx";
import type { Social } from "./social.tsx";

const PAGE = 50;

interface Pages {
  posts: readonly FeedPost[];
  /** Lo que falta y tiene lápida, con quién la firmó. */
  deleted: ReadonlyMap<string, string>;
  /** Lo que falta por moderación. */
  moderated: ReadonlyMap<string, ModAction>;
  next: string | undefined;
  state: "loading" | "ready" | "failed";
  code: string | undefined;
}

const EMPTY: Pages = {
  posts: [],
  deleted: new Map(),
  moderated: new Map(),
  next: undefined,
  state: "loading",
  code: undefined,
};

/** Lo que se había leído de cada conversación, para encontrarla igual al volver. */
export type KeptThreads = Map<string, { pages: Pages; own: readonly FeedPost[] }>;

/** Una conversación: la publicación que la abre, las respuestas y dónde responder. */
export function Thread(props: {
  /** Cualquier publicación de la conversación. */
  id: string;
  gateway: GatewayClient;
  publisher: Publisher;
  catalog: Catalog;
  social: Social;
  account: string;
  status: ListStatus;
  /** Desde dónde se responde. */
  zone: string;
  /** Lo que se está escribiendo. */
  draft: string;
  onDraft: (text: string) => void;
  onBack: () => void;
  kept: KeptThreads;
  /** Se llegó volviendo atrás. */
  isBack: boolean;
  /** Hora actual, en segundos. */
  now: () => number;
}) {
  const t = useTranslator();
  const { id, gateway, catalog, social, account, status, draft, onDraft } = props;
  const { zones } = catalog;
  const { kept } = props;
  const [before] = useState(() => (props.isBack ? kept.get(id) : undefined));
  const [pages, setPages] = useState<Pages>(before?.pages ?? EMPTY);
  const [round, setRound] = useState(0);
  const [own, setOwn] = useState<readonly FeedPost[]>(before?.own ?? []);
  /** A qué se responde, si no es a la primera. */
  const [target, setTarget] = useState<FeedPost>();
  const [asking, setAsking] = useState<string>();
  const [said, setSaid] = useState<"sent" | "removed">();
  const more = useRef<AbortController>(null);
  const heading = useRef<HTMLHeadingElement>(null);
  const field = useRef<HTMLTextAreaElement>(null);
  const sending = useTask();
  const removing = useTask();
  const { learn } = social;

  useEffect(() => {
    heading.current?.focus({ preventScroll: true });
  }, [id]);
  useEffect(() => {
    if (pages.state === "ready") kept.set(id, { pages, own });
  }, [kept, id, pages, own]);

  const read = async (old: Pages, signal: AbortSignal): Promise<Pages> => {
    const page = await gateway.thread(
      id,
      { limit: PAGE, ...(old.next === undefined ? {} : { cursor: old.next }) },
      signal,
    );
    const posts = [...old.posts, ...[...page.path, ...page.replies].map(readPost)].filter(
      (post) => post !== undefined,
    );
    const root = posts.find((post) => post.id === id)?.reply?.root ?? id;
    const deleted = new Map(old.deleted);
    for (const { account: signer, content } of page.deleted) {
      if (typeof content["target"] === "string") deleted.set(content["target"], signer);
    }
    learn(page);
    return {
      // Lo de otra conversación no se cuela en esta (I-9).
      posts: posts.filter((post) => (post.reply?.root ?? post.id) === root),
      deleted,
      moderated: new Map([...old.moderated, ...page.moderated.map((m) => [m.target, m] as const)]),
      next: page.next,
      state: "ready",
      code: undefined,
    };
  };
  const load = (old: Pages, stop: AbortController) => {
    setPages({ ...old, state: "loading", code: undefined });
    read(old, stop.signal).then(
      (page) => {
        if (!stop.signal.aborted) setPages(page);
      },
      (err: unknown) => {
        if (!stop.signal.aborted) setPages({ ...old, state: "failed", code: codeOf(err) });
      },
    );
  };
  useEffect(() => {
    if (round === 0 && before !== undefined) return;
    const stop = new AbortController();
    more.current?.abort();
    load(EMPTY, stop);
    return () => {
      stop.abort();
      more.current?.abort();
    };
    // `load` solo depende de esto.
  }, [gateway, id, round, learn, before]);

  const all = new Map([...pages.posts, ...own].map((post) => [post.id, post]));
  const rootId = all.get(id)?.reply?.root ?? id;
  const isGone = (post: string) => {
    const signer = pages.deleted.get(post);
    // Si la publicación llegó, solo la pudo borrar su cuenta (I-9).
    const isDeleted = signer !== undefined && (all.get(post)?.account ?? signer) === signer;
    return isDeleted || social.isRemoved(post);
  };
  /** Por qué falta, si fue por moderación. Lo que sí llegó no falta (I-9). */
  const moderated = (post: string) => (all.has(post) ? undefined : pages.moderated.get(post));
  const isBlocked = (post: FeedPost | undefined) =>
    post !== undefined && social.hiddenAs(post.account) === "blocked";
  const first = isGone(rootId) ? undefined : all.get(rootId);
  const root = isBlocked(first) ? undefined : first;
  const replies = [...all.values()]
    .filter((post) => post.reply !== undefined && !isGone(post.id) && !isBlocked(post))
    .sort((a, b) => a.createdAt - b.createdAt || (a.id < b.id ? -1 : 1));
  // Aquello a lo que se responde puede haberse borrado mientras tanto.
  const to = target === undefined || isGone(target.id) || isBlocked(target) ? root : target;

  const nameOf = (zoneId: string) => {
    const zone = zones.find((z) => z.id === zoneId);
    return zone && zoneName(zone, t.locale);
  };
  const about = (post: FeedPost): PostContent => {
    const near =
      root === undefined ||
      isInside(zones, post.zone, root.zone) ||
      isInside(zones, root.zone, post.zone);
    return {
      author: social.author(post),
      text: post.text,
      lang: post.lang,
      createdAt: post.createdAt,
      mode: near ? post.mode : "remote",
      place: post.id !== rootId && post.zone === root?.zone ? undefined : nameOf(post.zone),
    };
  };
  const answers = ({ reply }: FeedPost) => {
    if (reply === undefined || reply.to === rootId) return undefined;
    if (isGone(reply.to)) return t.text("thread.answersGone");
    const parent = all.get(reply.to);
    if (moderated(reply.to) !== undefined) return t.text("thread.answersModerated");
    if (parent === undefined) return t.text("thread.answersMissing");
    if (isBlocked(parent)) return t.text("thread.answersBlocked");
    return parent.account === account
      ? t.text("thread.answersYou")
      : t.text("thread.answers", { name: social.nameOf(parent.account) });
  };
  const actionsOf = (post: FeedPost) => ({
    onReply: () => {
      setTarget(post);
      field.current?.focus();
    },
    onLike: () => {
      social.toggleLike(post.id);
    },
    onRepost: () => {
      social.toggleRepost(post.id);
    },
    onRemove:
      post.account === account
        ? () => {
            removing.clear();
            setSaid(undefined);
            setAsking(post.id);
          }
        : undefined,
    onMore:
      post.account === account
        ? undefined
        : () => {
            setAsking(asking === post.id ? undefined : post.id);
          },
  });
  const confirm = (post: FeedPost) =>
    asking !== post.id ? null : post.account !== account ? (
      <Options
        account={post.account}
        post={post.id}
        social={social}
        publisher={props.publisher}
        onClose={() => {
          setAsking(undefined);
        }}
      />
    ) : (
      <Confirm
        busy={removing.busy}
        code={removing.code}
        onCancel={() => {
          setAsking(undefined);
        }}
        onConfirm={() => {
          removing.run(async () => {
            await social.remove(post);
            setAsking(undefined);
            setSaid("removed");
            heading.current?.focus();
          });
        }}
      />
    );

  const now = props.now() * 1000;
  const letters = countLetters(draft);
  const early = status.validFrom > props.now();
  const known = pages.state === "ready" || all.size > 0;
  const taken = isGone(rootId) ? undefined : moderated(rootId);

  return (
    <main className="mx-auto flex max-w-150 flex-col gap-4 px-4 pt-2 pb-8">
      <div className="flex items-center gap-1">
        <IconButton icon="back" label={t.text("action.back")} onClick={props.onBack} />
        <h1 ref={heading} tabIndex={-1} className="text-xl font-bold outline-none">
          {t.text("thread.title")}
        </h1>
      </div>
      {root !== undefined ? (
        <>
          <Post
            open
            post={about(root)}
            now={now}
            media={<Pictures gateway={gateway} cids={root.media} />}
            counts={social.counts(root.id)}
            liked={social.isLiked(root.id)}
            reposted={social.isReposted(root.id)}
            actions={actionsOf(root)}
          />
          {confirm(root)}
          <CopyLink path={publicThreadPath(rootId)} />
        </>
      ) : known ? (
        <Notice>
          {taken !== undefined
            ? t.text(taken.action === "hide" ? "thread.hidden" : "thread.takenDown", {
                reason: t.text(`report.reason.${taken.reason}`),
              })
            : t.text(
                first !== undefined
                  ? "thread.blocked"
                  : isGone(rootId)
                    ? "thread.gone"
                    : "thread.missing",
              )}
        </Notice>
      ) : null}
      <ul aria-label={t.text("thread.replies")} className="flex flex-col gap-2.5">
        {replies.map((post) => (
          <li key={post.id} className="flex flex-col gap-2.5">
            <Bubble
              own={post.account === account}
              post={about(post)}
              now={now}
              answers={answers(post)}
              media={<Pictures gateway={gateway} cids={post.media} />}
              counts={social.counts(post.id)}
              liked={social.isLiked(post.id)}
              actions={actionsOf(post)}
            />
            {confirm(post)}
          </li>
        ))}
      </ul>
      <p role="status">
        {pages.state === "loading"
          ? t.text("feed.loading")
          : pages.state === "ready" && root !== undefined && replies.length === 0
            ? t.text("thread.empty")
            : null}
      </p>
      <Failure code={pages.code} />
      {pages.state === "failed" ? (
        <Button
          kind="secondary"
          onClick={() => {
            setRound(round + 1);
          }}
        >
          {t.text("action.retry")}
        </Button>
      ) : pages.state === "ready" && pages.next !== undefined ? (
        <Button
          kind="secondary"
          onClick={() => {
            more.current = new AbortController();
            load(pages, more.current);
          }}
        >
          {t.text("feed.more")}
        </Button>
      ) : null}
      {to === undefined ? null : early ? (
        <Notice>{t.text("compose.from", { when: t.moment(status.validFrom * 1000) })}</Notice>
      ) : (
        <form
          className="flex flex-col gap-2 border-t-2 border-line pt-4"
          onSubmit={(event) => {
            event.preventDefault();
            sending.run(async () => {
              setSaid(undefined);
              const post = await props.publisher.publish({
                text: draft,
                lang: t.locale,
                zone: { id: props.zone, mode: "home" },
                images: [],
                reply: { to: to.id, root: rootId },
              });
              setOwn((old) => [...old, post]);
              social.answered(to.id);
              setTarget(undefined);
              onDraft("");
              setSaid("sent");
            });
          }}
        >
          <TextArea
            ref={field}
            label={
              to.account === account
                ? t.text("thread.reply")
                : t.text("thread.replyTo", { name: social.nameOf(to.account) })
            }
            rows={3}
            value={draft}
            disabled={sending.busy}
            aria-invalid={letters > MAX_LETTERS || undefined}
            hint={
              letters > MAX_LETTERS
                ? t.text("compose.over", { count: letters - MAX_LETTERS })
                : t.text("compose.letters", { count: letters, max: MAX_LETTERS })
            }
            onChange={(event) => {
              onDraft(event.target.value);
            }}
          />
          <Failure code={sending.code} />
          <div className="flex items-center gap-2.5">
            <p className="flex-1 text-sm text-muted">
              {t.text("compose.place", { zone: nameOf(props.zone) ?? props.zone })}
            </p>
            {to === root ? null : (
              <Button
                kind="quiet"
                disabled={sending.busy}
                onClick={() => {
                  setTarget(undefined);
                }}
              >
                {t.text("action.cancel")}
              </Button>
            )}
            <IconButton
              type="submit"
              icon="send"
              accent
              label={t.text("action.send")}
              disabled={sending.busy || letters === 0 || letters > MAX_LETTERS}
            />
          </div>
        </form>
      )}
      <p role="status" className="sr-only">
        {said === undefined ? null : t.text(`thread.${said}`)}
      </p>
    </main>
  );
}

/** Borrar no tiene vuelta atrás, y no alcanza a las copias de otros (ADR-055). */
function Confirm(props: {
  busy: boolean;
  code: string | undefined;
  onCancel: () => void;
  onConfirm: () => void;
}) {
  const t = useTranslator();
  const text = useRef<HTMLParagraphElement>(null);
  useEffect(() => {
    text.current?.focus();
  }, []);
  return (
    <div className="flex flex-col gap-3 rounded-3xl border-2 border-ink px-5 py-4">
      <p ref={text} tabIndex={-1} className="outline-none">
        {t.text("thread.remove")}
      </p>
      <Failure code={props.code} />
      <div className="flex flex-wrap gap-2.5">
        <Button disabled={props.busy} onClick={props.onConfirm}>
          {t.text(props.busy ? "thread.removing" : "action.remove")}
        </Button>
        <Button kind="quiet" disabled={props.busy} onClick={props.onCancel}>
          {t.text("action.cancel")}
        </Button>
      </div>
    </div>
  );
}
