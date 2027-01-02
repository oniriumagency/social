import { GatewayError } from "@social/app";
import { readThread } from "@social/app/public/read";
import type { Metadata } from "next";
import { notFound } from "next/navigation";

import { cursorOf, places, requestLocale, serverGateway } from "../../../reading.ts";
import { Reader, type Reading } from "../../reader.tsx";

// Fuera de los buscadores: sus copias seguirían ahí después de borrar (ADR-066).
export const metadata: Metadata = { title: "Conversación · Social", robots: { index: false } };

async function read(props: PageProps<"/p/[id]">): Promise<Reading | undefined> {
  try {
    const gateway = await serverGateway();
    if (gateway === undefined) return { kind: "closed" };
    const { id } = await props.params;
    const thread = await readThread(
      gateway,
      await places(),
      id,
      await cursorOf(props.searchParams),
    );
    return thread && { kind: "thread", thread, now: Date.now() };
  } catch (err) {
    if (!(err instanceof GatewayError)) throw err;
    return { kind: "failed" };
  }
}

export default async function Page(props: PageProps<"/p/[id]">) {
  const reading = await read(props);
  if (reading === undefined) notFound();
  return <Reader locale={await requestLocale()} reading={reading} />;
}
