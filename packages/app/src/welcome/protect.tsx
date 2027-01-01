import type { MessageKey } from "@social/i18n";
import { Button, useTranslator } from "@social/ui";

import type { PendingAccount } from "../keyring.ts";
import { DEVICE_LABEL } from "./services.ts";
import { Actions, Failure, Notice, Step, useTask } from "./parts.tsx";

/** Guarda la cuenta en este navegador, con huella o PIN si se puede. */
export function Protect(props: {
  account: PendingAccount;
  onDone: () => Promise<void>;
  /** Para qué servirá, si no es una cuenta personal. */
  texts?: { body: MessageKey; withoutHint: MessageKey };
}) {
  const t = useTranslator();
  const task = useTask();
  const finish = (passkey: boolean) => () =>
    task.run(async () => {
      await props.account.finish({ label: DEVICE_LABEL, passkey });
      await props.onDone();
    });
  return (
    <Step title={t.text("welcome.protect.title")}>
      <p>{t.text(props.texts?.body ?? "welcome.protect.body")}</p>
      <Notice>{t.text("welcome.protect.manager")}</Notice>
      <Failure code={task.code} />
      <Actions>
        <Button disabled={task.busy} onClick={finish(true)}>
          {t.text("welcome.protect.passkey")}
        </Button>
        <Button kind="secondary" disabled={task.busy} onClick={finish(false)}>
          {t.text("welcome.protect.without")}
        </Button>
        <p className="text-muted">
          {t.text(props.texts?.withoutHint ?? "welcome.protect.withoutHint")}
        </p>
      </Actions>
    </Step>
  );
}
