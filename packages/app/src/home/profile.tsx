import {
  Button,
  Icon,
  IconButton,
  LevelBadge,
  TextArea,
  TextField,
  useTranslator,
} from "@social/ui";
import { useEffect, useRef, useState, type ReactNode } from "react";

import type { AccountInfo, GatewayClient, TimelinePage } from "../client.ts";
import { prepareAvatar, type PreparedImage } from "../images.ts";
import type { ListStatus } from "../list.ts";
import { suspendedUntil } from "../mod-actions.ts";
import type { Profile as Written } from "../profiles.ts";
import { countLetters, MAX_BIO, MAX_NAME, type Publisher } from "../publish.ts";
import { codeOf } from "../welcome/errors.ts";
import { Actions, Failure, Notice, Step, useTask } from "../welcome/parts.tsx";
import { publicAccountPath } from "../public/index.tsx";
import { Avatar } from "./avatar.tsx";
import { CopyLink } from "./copy-link.tsx";
import { Options } from "./options.tsx";
import { HREFS } from "./places.ts";
import type { Social } from "./social.tsx";
import { Timeline, type Reading } from "./timeline.tsx";

type Known =
  | { state: "loading" }
  | { state: "ready"; level: AccountInfo["level"]; suspended: AccountInfo["suspended"] }
  | { state: "failed"; code: string };

/** Lo de una cuenta que no ha hecho nada todavía. */
const NOTHING: TimelinePage = { events: [], reposted: [], info: new Map(), authors: new Map() };

/** Pregunta por una cuenta y anota su perfil. */
function useAccount(gateway: GatewayClient, account: string, social: Social) {
  const [known, setKnown] = useState<Known>({ state: "loading" });
  const [round, setRound] = useState(0);
  const { learnAccount, isOwn } = social;
  const own = isOwn(account);
  useEffect(() => {
    const stop = new AbortController();
    setKnown({ state: "loading" });
    gateway.account(account, stop.signal).then(
      (info) => {
        if (stop.signal.aborted) return;
        learnAccount(account, info);
        setKnown({ state: "ready", level: info.level, suspended: info.suspended });
      },
      (err: unknown) => {
        if (stop.signal.aborted) return;
        const code = codeOf(err);
        // La propia puede no haber hecho nada todavía.
        if (own && code === "E_NOT_FOUND") {
          setKnown({ state: "ready", level: undefined, suspended: undefined });
        } else setKnown({ state: "failed", code });
      },
    );
    return () => {
      stop.abort();
    };
  }, [gateway, account, own, learnAccount, round]);
  const retry = () => {
    setRound(round + 1);
  };
  return { known, retry };
}

function Unknown(props: { known: Known; retry: () => void }) {
  const t = useTranslator();
  const { known } = props;
  if (known.state === "ready") return null;
  return (
    <>
      <p role="status">{known.state === "loading" ? t.text("feed.loading") : null}</p>
      <Failure
        code={known.state === "failed" ? known.code : undefined}
        known={{ E_NOT_FOUND: "profile.missing" }}
      />
      {known.state === "failed" ? (
        <Button kind="secondary" onClick={props.retry}>
          {t.text("action.retry")}
        </Button>
      ) : null}
    </>
  );
}

/** Quién es una cuenta y lo que publica. */
export function Profile(props: {
  account: string;
  reading: Reading;
  status: ListStatus;
  onBack: () => void;
}) {
  const t = useTranslator();
  const { account, reading, status } = props;
  const { gateway, social, go } = reading;
  const own = social.isOwn(account);
  const heading = useRef<HTMLHeadingElement>(null);
  const { known, retry } = useAccount(gateway, account, social);
  const profile = social.profileOf(account);
  const early = status.validFrom > reading.now();
  const following = social.isFollowing(account);
  const followers = social.followers(account);
  const hidden = social.hiddenAs(account);
  const [asking, setAsking] = useState(false);

  return (
    <main className="mx-auto max-w-150 px-4 pt-2 pb-8">
      <div className="flex min-h-11 items-center justify-between">
        {own ? (
          <span className="font-bold">{t.text("nav.profile")}</span>
        ) : (
          <IconButton icon="back" label={t.text("action.back")} onClick={props.onBack} />
        )}
        {own ? (
          <a href={HREFS.settings} className="py-2.5 font-medium underline underline-offset-4">
            {t.text("settings.title")}
          </a>
        ) : (
          <IconButton
            icon="more"
            label={t.text("action.more")}
            aria-expanded={asking}
            onClick={() => {
              setAsking(!asking);
            }}
          />
        )}
      </div>
      {asking ? (
        <Options
          account={account}
          social={social}
          publisher={reading.publisher}
          onClose={() => {
            setAsking(false);
          }}
        />
      ) : null}
      <header className="flex flex-col gap-3 border-b-2 border-line pt-2 pb-5">
        <div className="flex items-center gap-4">
          <Avatar big cid={profile?.avatar} load={social.load} />
          <div className="min-w-0 flex-1">
            <h1
              ref={heading}
              tabIndex={-1}
              className="text-2xl leading-tight font-bold wrap-anywhere outline-none"
            >
              <bdi>{profile?.name ?? social.codeName(account)}</bdi>
            </h1>
            <p className="mt-1 flex flex-wrap items-center gap-x-3 text-sm text-muted">
              {known.state === "ready" && known.level !== undefined ? (
                <LevelBadge level={known.level} />
              ) : null}
              {followers === undefined ? null : (
                <span>
                  {t.text(followers === 1 ? "profile.follower" : "profile.followers", {
                    count: t.count(followers),
                  })}
                </span>
              )}
            </p>
          </div>
        </div>
        {profile === undefined || profile.bio === "" ? null : (
          <p dir="auto" className="whitespace-pre-wrap wrap-anywhere">
            {profile.bio}
          </p>
        )}
        <details className="text-sm">
          <summary className="w-fit cursor-pointer py-1 text-muted">
            {t.text("profile.code", { code: account.slice(0, 8) })}
          </summary>
          <p className="pt-1 font-mono text-ink wrap-anywhere">
            {account.match(/.{4}/g)?.join(" ")}
          </p>
          <p className="pt-1 text-muted">{t.text("profile.codeHint")}</p>
        </details>
        <CopyLink path={publicAccountPath(account)} />
        {known.state !== "ready" || known.suspended === undefined ? null : (
          <Notice>
            {t.text(own ? "profile.suspendedOwn" : "profile.suspended", {
              until: t.moment(suspendedUntil(known.suspended) * 1000),
              reason: t.text(`report.reason.${known.suspended.reason}`),
            })}
          </Notice>
        )}
        {hidden === undefined ? null : (
          <>
            <Notice>{t.text(`profile.${hidden}`)}</Notice>
            <Button
              kind="secondary"
              onClick={() => {
                social.hide(account, undefined);
              }}
            >
              {t.text(hidden === "muted" ? "profile.unmute" : "profile.unblock")}
            </Button>
          </>
        )}
        {hidden === "blocked" ? null : early ? (
          <Notice>{t.text("profile.from", { when: t.moment(status.validFrom * 1000) })}</Notice>
        ) : own ? (
          <Button
            kind="secondary"
            disabled={known.state !== "ready"}
            onClick={() => {
              go(HREFS.edit);
            }}
          >
            {t.text("profile.edit")}
          </Button>
        ) : (
          <Button
            kind={following ? "secondary" : "primary"}
            disabled={known.state !== "ready"}
            onClick={() => {
              social.toggleFollow(account);
            }}
          >
            {t.text(following ? "profile.unfollow" : "profile.follow")}
          </Button>
        )}
      </header>
      {known.state === "failed" ? (
        <Unknown known={known} retry={retry} />
      ) : hidden === "blocked" ? null : (
        <Timeline
          about={account}
          reading={reading}
          heading={heading}
          read={async (options, signal) => {
            try {
              return await gateway.accountEvents(account, options, signal);
            } catch (err) {
              if (own && codeOf(err) === "E_NOT_FOUND") return NOTHING;
              throw err;
            }
          }}
          isFrom={(from) => from === account}
          empty={t.text(own ? "profile.emptyOwn" : "profile.empty")}
        />
      )}
    </main>
  );
}

/** Cambiar el nombre, la descripción y la foto. */
export function EditProfile(props: {
  account: string;
  gateway: GatewayClient;
  publisher: Publisher;
  social: Social;
  status: ListStatus;
  /** Hora actual, en segundos. */
  now: () => number;
  onDone: () => void;
}) {
  const t = useTranslator();
  const { account, gateway, social } = props;
  const { known, retry } = useAccount(gateway, account, social);
  // Sin saber el de ahora, guardar podría borrar algo que se escribió en otro navegador.
  return (
    <Step title={t.text("profile.edit")} onBack={props.onDone}>
      <Unknown known={known} retry={retry} />
      {known.state === "ready" ? <Form {...props} old={social.profileOf(account)} /> : null}
    </Step>
  );
}

function Form(props: {
  old: Written | undefined;
  publisher: Publisher;
  social: Social;
  status: ListStatus;
  /** Hora actual, en segundos. */
  now: () => number;
  onDone: () => void;
}) {
  const t = useTranslator();
  const { old, social } = props;
  const [name, setName] = useState(old?.name ?? "");
  const [bio, setBio] = useState(old?.bio ?? "");
  /** La foto que se eligió ahora. */
  const [photo, setPhoto] = useState<{ image: PreparedImage; url: string }>();
  const [avatar, setAvatar] = useState(props.status.level < 2 ? undefined : old?.avatar);
  const picker = useRef<HTMLInputElement>(null);
  const saving = useTask();
  const preparing = useTask();
  const busy = saving.busy || preparing.busy;
  const url = photo?.url;
  useEffect(
    () => () => {
      if (url !== undefined) URL.revokeObjectURL(url);
    },
    [url],
  );

  const left = { name: MAX_NAME - countLetters(name), bio: MAX_BIO - countLetters(bio) };
  const hasPhoto = photo !== undefined || avatar !== undefined;
  const hint = (rest: number, max: number): string =>
    rest < 0
      ? t.text("compose.over", { count: -rest })
      : t.text("compose.letters", { count: max - rest, max });

  let picture: ReactNode = <Avatar big cid={avatar} load={social.load} />;
  if (url !== undefined) {
    picture = (
      <img src={url} alt="" className="size-20 flex-none rounded-full bg-map object-cover" />
    );
  }
  return (
    <form
      className="flex flex-col gap-5"
      onSubmit={(event) => {
        event.preventDefault();
        saving.run(async () => {
          const saved = await props.publisher.saveProfile({
            name,
            bio,
            avatar: photo?.image ?? avatar,
            after: old?.createdAt,
          });
          social.learnProfile(saved);
          props.onDone();
        });
      }}
    >
      <p>{t.text("profile.public")}</p>
      {props.status.level < 2 ? null : (
        <div className="flex flex-wrap items-center gap-4">
          {picture}
          <input
            ref={picker}
            type="file"
            accept="image/*"
            hidden
            onChange={(event) => {
              const file = event.target.files?.[0];
              event.target.value = "";
              if (file === undefined) return;
              preparing.run(async () => {
                const image = await prepareAvatar(file);
                const { bytes, type } = image;
                const made = URL.createObjectURL(new Blob([new Uint8Array(bytes)], { type }));
                setPhoto({ image, url: made });
              });
            }}
          />
          <Button kind="secondary" disabled={busy} onClick={() => picker.current?.click()}>
            <span className="inline-flex items-center gap-2">
              <Icon name="photo" />
              {t.text(
                preparing.busy
                  ? "compose.preparing"
                  : hasPhoto
                    ? "profile.changePhoto"
                    : "profile.addPhoto",
              )}
            </span>
          </Button>
          {hasPhoto ? (
            <Button
              kind="quiet"
              disabled={busy}
              onClick={() => {
                setPhoto(undefined);
                setAvatar(undefined);
              }}
            >
              {t.text("profile.removePhoto")}
            </Button>
          ) : null}
        </div>
      )}
      <Failure code={preparing.code} />
      <TextField
        label={t.text("profile.name")}
        autoComplete="nickname"
        value={name}
        disabled={saving.busy}
        error={left.name < 0 ? hint(left.name, MAX_NAME) : undefined}
        onChange={(event) => {
          setName(event.target.value);
        }}
      />
      <TextArea
        label={t.text("profile.bio")}
        rows={4}
        value={bio}
        disabled={saving.busy}
        aria-invalid={left.bio < 0 || undefined}
        hint={hint(left.bio, MAX_BIO)}
        onChange={(event) => {
          setBio(event.target.value);
        }}
      />
      <Failure
        code={saving.code}
        // El perfil anterior lleva una hora adelantada: solo hay que esperar a que pase.
        {...(old !== undefined && old.createdAt > props.now()
          ? { known: { E_CLOCK_SKEW: "profile.early" } }
          : {})}
      />
      <Actions>
        <Button
          type="submit"
          disabled={busy || left.name < 0 || left.name === MAX_NAME || left.bio < 0}
        >
          {t.text(saving.busy ? "profile.saving" : "profile.save")}
        </Button>
        <Button kind="quiet" disabled={saving.busy} onClick={props.onDone}>
          {t.text("action.cancel")}
        </Button>
      </Actions>
    </form>
  );
}
