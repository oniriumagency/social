import { useTranslator, type PostContent, type PostCounts } from "@social/ui";
import { useCallback, useEffect, useRef, useState } from "react";

import type { AccountInfo, GatewayClient, PostInfo, Surroundings } from "../client.ts";
import type { HiddenAccount, HiddenStore } from "../hidden.ts";
import type { FeedPost } from "../posts.ts";
import type { Profile } from "../profiles.ts";
import type { Publisher } from "../publish.ts";
import { codeOf } from "../welcome/errors.ts";
import { Avatar } from "./avatar.tsx";
import { accountHref, HREFS } from "./places.ts";

/** Lo que se sabe de las publicaciones y sus autores, y lo que esta persona hace con ellas. */
export interface Social {
  /** Anota lo que trajo una página. */
  learn: (page: Surroundings) => void;
  learnAccount: (account: string, about: AccountInfo) => void;
  learnProfile: (profile: Profile) => void;
  isOwn: (account: string) => boolean;
  profileOf: (account: string) => Profile | undefined;
  /** El nombre de una cuenta que no se ha puesto ninguno. */
  codeName: (account: string) => string;
  /** Cuánta gente la sigue, si se sabe. */
  followers: (account: string) => number | undefined;
  isFollowing: (account: string) => boolean;
  /** Puede salir en el feed de seguidos. Mientras no se sepa a quién se sigue, cualquiera. */
  mayFollow: (account: string) => boolean;
  toggleFollow: (account: string) => void;
  /** Una foto de perfil. */
  load: (cid: string) => Promise<string>;
  /** Cómo se llama una cuenta. */
  nameOf: (account: string) => string;
  author: (post: FeedPost) => PostContent["author"];
  counts: (id: string) => PostCounts;
  isLiked: (id: string) => boolean;
  isReposted: (id: string) => boolean;
  isRemoved: (id: string) => boolean;
  toggleLike: (id: string) => void;
  toggleRepost: (id: string) => void;
  /** Borra una publicación propia. Falla con el código de la pasarela. */
  remove: (post: FeedPost) => Promise<void>;
  /** Esta persona acaba de responder a `id`. */
  answered: (id: string) => void;
  /** Las cuentas que esta persona silenció o bloqueó. */
  hidden: readonly HiddenAccount[];
  hiddenAs: (account: string) => HiddenAccount["how"] | undefined;
  /** Silencia o bloquea, o deja de hacerlo. Bloquear también deja de seguir. */
  hide: (account: string, how: HiddenAccount["how"] | undefined) => void;
  /** Lo que se acaba de hacer, y cómo deshacerlo. */
  notice: { text: string; undo: () => void } | undefined;
  dismiss: () => void;
  /** Por qué falló el último «me gusta», republicar o seguir. */
  code: string | undefined;
  clear: () => void;
}

const NOTHING: PostInfo = { level: 1, replies: 0, reposts: 0, likes: 0 };

export function useSocial(props: {
  gateway: GatewayClient;
  publisher: Publisher;
  account: string;
  hidden: HiddenStore;
  /** La cuenta ya puede firmar: antes no se le puede entregar lo suyo. */
  active: boolean;
}): Social {
  const { gateway, publisher, account, active, hidden: store } = props;
  const t = useTranslator();
  const [info, setInfo] = useState<ReadonlyMap<string, PostInfo>>(new Map());
  const [authors, setAuthors] = useState<ReadonlyMap<string, Profile>>(new Map());
  const [likes, setLikes] = useState<ReadonlyMap<string, boolean>>(new Map());
  /** Por publicación, las republicaciones que hay que borrar para deshacerla. */
  const [reposts, setReposts] = useState<ReadonlyMap<string, readonly string[]>>(new Map());
  const [follows, setFollows] = useState<ReadonlyMap<string, boolean>>(new Map());
  const [knowsFollows, setKnowsFollows] = useState(false);
  const [followers, setFollowers] = useState<ReadonlyMap<string, number>>(new Map());
  const [removed, setRemoved] = useState<ReadonlySet<string>>(new Set());
  const [code, setCode] = useState<string>();
  const [hidden, setHidden] = useState(() => store.load(account));
  const [notice, setNotice] = useState<Social["notice"]>();
  /** Lo que se está cambiando: hasta que acabe no se cambia otra vez. */
  const busy = useRef(new Set<string>());

  useEffect(() => {
    if (!active) return;
    const stop = new AbortController();
    publisher.mine(stop.signal).then(
      (mine) => {
        if (stop.signal.aborted) return;
        // Lo que se haya tocado mientras tanto es más nuevo.
        setLikes((now) => new Map([...mine.likes.map((id) => [id, true] as const), ...now]));
        setReposts((now) => {
          const all = new Map<string, readonly string[]>();
          for (const { id, target } of mine.reposts) {
            all.set(target, [...(all.get(target) ?? []), id]);
          }
          return new Map([...all, ...now]);
        });
      },
      // Sin esto se puede leer y publicar igual: solo no se ve marcado lo de otras veces.
      () => undefined,
    );
    publisher.following(stop.signal).then(
      (accounts) => {
        if (stop.signal.aborted) return;
        setFollows((now) => new Map([...accounts.map((id) => [id, true] as const), ...now]));
        setKnowsFollows(true);
      },
      () => undefined,
    );
    return () => {
      stop.abort();
    };
  }, [publisher, active]);

  const pictures = useRef(new Map<string, Promise<string>>());
  const load = useCallback(
    (cid: string) => {
      const known = pictures.current.get(cid);
      if (known !== undefined) return known;
      const made = gateway.image(cid).then((blob) => URL.createObjectURL(blob));
      pictures.current.set(cid, made);
      // Si falló por la conexión, la próxima vez se pide de nuevo.
      made.catch(() => pictures.current.delete(cid));
      return made;
    },
    [gateway],
  );

  const learn = useCallback((page: Surroundings) => {
    setInfo((now) => new Map([...now, ...page.info]));
    addProfiles([...page.authors.values()]);
  }, []);
  const addProfiles = (profiles: readonly Profile[]) => {
    setAuthors((now) => {
      const all = new Map(now);
      for (const profile of profiles) {
        // Una página que tardó puede traer uno más viejo.
        if ((all.get(profile.account)?.createdAt ?? 0) <= profile.createdAt) {
          all.set(profile.account, profile);
        }
      }
      return all;
    });
  };
  const learnAccount = useCallback((id: string, about: AccountInfo) => {
    setFollowers((now) => new Map(now).set(id, about.followers));
    if (about.profile !== undefined) addProfiles([about.profile]);
  }, []);

  const count = (id: string, what: "replies" | "reposts" | "likes", by: 1 | -1) => {
    setInfo((now) => {
      const old = now.get(id) ?? NOTHING;
      return new Map(now).set(id, { ...old, [what]: Math.max(0, old[what] + by) });
    });
  };
  /** Enseña el cambio ya, y lo deshace si la pasarela no lo acepta. */
  const change = (id: string, show: () => void, work: () => Promise<void>, undo: () => void) => {
    if (busy.current.has(id)) return;
    busy.current.add(id);
    setCode(undefined);
    show();
    work()
      .catch((err: unknown) => {
        undo();
        setCode(codeOf(err));
      })
      .finally(() => {
        busy.current.delete(id);
      });
  };

  const codeName = (who: string) => t.text("post.account", { code: who.slice(0, 8) });
  const nameOf = (who: string) =>
    who === account ? t.text("post.you") : (authors.get(who)?.name ?? codeName(who));
  const isFollowing = (who: string) => follows.get(who) ?? false;
  const toggleFollow = (who: string) => {
    const value = !isFollowing(who);
    const show = (following: boolean) => {
      setFollows((now) => new Map(now).set(who, following));
      setFollowers((now) =>
        new Map(now).set(who, Math.max(0, (now.get(who) ?? 0) + (following ? 1 : -1))),
      );
    };
    change(
      who,
      () => {
        show(value);
      },
      () => publisher.follow(who, value),
      () => {
        show(!value);
      },
    );
  };
  const hiddenAs = (who: string) => hidden.find((entry) => entry.account === who)?.how;
  /** Falso si el navegador no dejó guardarlo. */
  const mark = (who: string, how: HiddenAccount["how"] | undefined, name: string): boolean => {
    try {
      setHidden(store.set(account, who, how && { how, name }));
      return true;
    } catch (err) {
      setCode(codeOf(err));
      return false;
    }
  };
  const hide: Social["hide"] = (who, how) => {
    if (who === account) return;
    const before = hidden.find((entry) => entry.account === who);
    const name = before?.name ?? nameOf(who);
    setCode(undefined);
    if (!mark(who, how, name)) return;
    if (how === "blocked" && isFollowing(who)) toggleFollow(who);
    setNotice({
      text: t.text(how === undefined ? "hidden.doneShow" : `hidden.done.${how}`, { name }),
      // Lo que no vuelve solo es el seguir.
      undo: () => {
        setNotice(undefined);
        mark(who, before?.how, name);
      },
    });
  };
  const dismiss = useCallback(() => {
    setNotice(undefined);
  }, []);

  return {
    learn,
    learnAccount,
    learnProfile: (profile) => {
      addProfiles([profile]);
    },
    isOwn: (who) => who === account,
    profileOf: (who) => authors.get(who),
    codeName,
    followers: (who) => followers.get(who),
    isFollowing,
    mayFollow: (who) => !knowsFollows || isFollowing(who),
    toggleFollow,
    hidden,
    hiddenAs,
    hide,
    notice,
    dismiss,
    load,
    nameOf,
    author: (post) => {
      const avatar = authors.get(post.account)?.avatar;
      return {
        name: nameOf(post.account),
        href: post.account === account ? HREFS.profile : accountHref(post.account),
        level: info.get(post.id)?.level,
        picture: avatar === undefined ? undefined : <Avatar cid={avatar} load={load} />,
      };
    },
    counts: (id) => info.get(id) ?? NOTHING,
    isLiked: (id) => likes.get(id) ?? false,
    isReposted: (id) => (reposts.get(id)?.length ?? 0) > 0,
    isRemoved: (id) => removed.has(id),
    toggleLike: (id) => {
      const value = !(likes.get(id) ?? false);
      const show = (liked: boolean) => {
        setLikes((now) => new Map(now).set(id, liked));
        count(id, "likes", liked ? 1 : -1);
      };
      change(
        id,
        () => {
          show(value);
        },
        () => publisher.like(id, value),
        () => {
          show(!value);
        },
      );
    },
    toggleRepost: (id) => {
      const old = reposts.get(id) ?? [];
      const show = (ids: readonly string[], by: 1 | -1) => {
        setReposts((now) => new Map(now).set(id, ids));
        count(id, "reposts", by);
      };
      const by = old.length === 0 ? 1 : -1;
      change(
        id,
        () => {
          // Mientras llega su `id`, vale cualquiera: no se puede tocar.
          show(by === 1 ? [""] : [], by);
        },
        async () => {
          if (by === 1) {
            const made = await publisher.repost(id);
            setReposts((now) => new Map(now).set(id, [made]));
          } else {
            for (const repost of old) await publisher.remove(repost);
          }
        },
        () => {
          show(old, by === 1 ? -1 : 1);
        },
      );
    },
    remove: async (post) => {
      await publisher.remove(post.id);
      setRemoved((now) => new Set(now).add(post.id));
      if (post.reply !== undefined) count(post.reply.to, "replies", -1);
    },
    answered: (id) => {
      count(id, "replies", 1);
    },
    code,
    clear: () => {
      setCode(undefined);
    },
  };
}
