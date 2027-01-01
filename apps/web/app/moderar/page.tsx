import type { Metadata } from "next";

import { ModerationApp } from "./moderation.tsx";

export const metadata: Metadata = { title: "Moderar Social", robots: { index: false } };

export default function Page() {
  return <ModerationApp />;
}
