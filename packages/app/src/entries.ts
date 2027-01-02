import type { TimelinePage } from "./client.ts";
import { readPost, type FeedPost } from "./posts.ts";

export interface Entry {
  post: FeedPost;
  /** Quien la republicó, si se lee por eso. */
  by?: string | undefined;
}

/** Junta cada republicación con lo que cita. Lo que no es de quien se pidió no sale. */
export function toEntries(page: TimelinePage, isFrom: (account: string) => boolean): Entry[] {
  const cited = new Map(page.reposted.map((event) => [event.id, readPost(event)]));
  return page.events.flatMap((event) => {
    if (!isFrom(event.account)) return [];
    if (event.kind === "post.create") {
      const post = readPost(event);
      return post === undefined || post.reply !== undefined ? [] : [{ post }];
    }
    const { target } = event.content;
    const post = typeof target === "string" ? cited.get(target) : undefined;
    return post === undefined ? [] : [{ post, by: event.account }];
  });
}
