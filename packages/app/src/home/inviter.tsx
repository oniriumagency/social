import { Button, useTranslator } from "@social/ui";
import { useEffect, useState } from "react";

import type { Invitations } from "../invitations.ts";
import { accountHref } from "./places.ts";
import type { Social } from "./social.tsx";

export type InviterMemory = Pick<Invitations, "inviter" | "forgetInviter">;

/**
 * Pregunta si se quiere seguir a quien dijo que invitaba. Enseña solo el código: pedir su
 * perfil diría a la pasarela quién invitó a quién, aunque la persona no quiera seguirla.
 */
export function Inviter(props: { memory: InviterMemory; social: Social }) {
  const t = useTranslator();
  const { memory, social } = props;
  const [account, setAccount] = useState<string>();
  useEffect(() => {
    let gone = false;
    memory.inviter().then(
      (id) => {
        if (!gone) setAccount(id);
      },
      // Solo se deja de preguntar.
      () => undefined,
    );
    return () => {
      gone = true;
    };
  }, [memory]);
  if (account === undefined || social.isOwn(account)) return null;
  if (social.isFollowing(account) || social.hiddenAs(account) !== undefined) return null;
  const forget = () => {
    setAccount(undefined);
    memory.forgetInviter().catch(() => undefined);
  };
  return (
    <section
      aria-labelledby="inviter"
      className="my-2 flex flex-col gap-3 rounded-3xl rounded-bl-lg bg-here px-5 py-4"
    >
      <h2 id="inviter" className="font-bold">
        {t.text("inviter.title")}
      </h2>
      <p>
        {t.text("inviter.body")}{" "}
        <a href={accountHref(account)} className="font-bold underline underline-offset-4">
          {social.nameOf(account)}
        </a>
      </p>
      <div className="flex flex-wrap gap-2.5">
        <Button
          onClick={() => {
            social.toggleFollow(account);
            forget();
          }}
        >
          {t.text("profile.follow")}
        </Button>
        <Button kind="quiet" onClick={forget}>
          {t.text("inviter.no")}
        </Button>
      </div>
    </section>
  );
}
