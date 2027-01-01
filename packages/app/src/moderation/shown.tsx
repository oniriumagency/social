import { Post, useTranslator, type PostContent } from "@social/ui";

import type { GatewayClient, Reported } from "../client.ts";
import { Pictures } from "../home/picture.tsx";
import type { FeedPost } from "../posts.ts";

/** El nombre de una cuenta, con su código: los nombres se pueden repetir. */
export function useName(): (account: string, name?: string) => string {
  const t = useTranslator();
  return (account, name) => {
    const code = t.text("post.account", { code: account.slice(0, 8) });
    return name === undefined ? code : `${name} · ${code}`;
  };
}

/** Una publicación que solo se lee. */
export function ShownPost(props: {
  gateway: GatewayClient;
  post: FeedPost;
  name?: string | undefined;
  now: number;
  /** Las de lo ya oculto no se sirven a nadie. */
  hidePictures?: boolean;
}) {
  const nameOf = useName();
  const { post } = props;
  const shown: PostContent = {
    author: { name: nameOf(post.account, props.name) },
    text: post.text,
    lang: post.lang,
    createdAt: post.createdAt,
    mode: post.mode,
  };
  return (
    <Post
      post={shown}
      now={props.now * 1000}
      media={props.hidePictures ? null : <Pictures gateway={props.gateway} cids={post.media} />}
    />
  );
}

/** Una cuenta reportada: lo que dice su perfil. */
export function ShownAccount({ gateway, item }: { gateway: GatewayClient; item: Reported }) {
  const nameOf = useName();
  const { account, profile } = item;
  return (
    <div className="flex flex-col gap-1.5">
      <p className="font-bold wrap-anywhere">
        <bdi>{nameOf(account, profile?.name)}</bdi>
      </p>
      {profile === undefined || profile.bio === "" ? null : (
        <p dir="auto" className="whitespace-pre-wrap wrap-anywhere">
          {profile.bio}
        </p>
      )}
      {profile?.avatar === undefined ? null : (
        <Pictures gateway={gateway} cids={[profile.avatar]} />
      )}
    </div>
  );
}
