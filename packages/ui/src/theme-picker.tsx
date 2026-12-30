import type { MessageKey } from "@social/i18n";
import { useId, type ReactNode } from "react";

import { hexagon } from "./hexagon.ts";
import { useTranslator } from "./i18n.tsx";
import { MODES, PALETTES, type Theme } from "./theme.ts";

const CARD =
  "relative flex items-center gap-3 rounded-2xl border-2 border-line px-4 py-3 has-checked:border-ink has-checked:font-bold has-focus-visible:outline-3 has-focus-visible:outline-offset-2 has-focus-visible:outline-ink";

function Option(props: {
  name: string;
  checked: boolean;
  onChoose: () => void;
  children: ReactNode;
}) {
  return (
    <label className={CARD}>
      <input
        type="radio"
        name={props.name}
        checked={props.checked}
        onChange={props.onChoose}
        className="absolute inset-0 size-full cursor-pointer opacity-0"
      />
      {props.children}
    </label>
  );
}

const SWATCH = [
  ["fill-mark", hexagon(11, 12, 10)],
  ["fill-here", hexagon(30, 12, 10)],
  ["fill-far", hexagon(49, 12, 10)],
] as const;

/** Para escoger el color y si se ve claro u oscuro. Se aplica al tocarlo. */
export function ThemePicker(props: { theme: Theme; onChange: (theme: Theme) => void }) {
  const t = useTranslator();
  const id = useId();
  const { theme, onChange } = props;
  return (
    <div className="flex flex-col gap-6">
      <fieldset>
        <legend className="mb-2 font-bold">{t.text("theme.palette")}</legend>
        <div className="grid grid-cols-[repeat(auto-fill,minmax(min(100%,11rem),1fr))] gap-2.5">
          {PALETTES.map((palette) => (
            <Option
              key={palette}
              name={`${id}-palette`}
              checked={palette === theme.palette}
              onChoose={() => onChange({ ...theme, palette })}
            >
              {/* `data-palette` hace que la muestra use sus propios colores. */}
              <svg
                aria-hidden="true"
                data-palette={palette}
                className="flex-none"
                width="60"
                height="24"
                viewBox="0 0 60 24"
              >
                {SWATCH.map(([fill, d]) => (
                  <path key={fill} d={d} className={fill} />
                ))}
              </svg>
              {t.text(`theme.palette.${palette}` satisfies MessageKey)}
            </Option>
          ))}
        </div>
      </fieldset>
      <fieldset>
        <legend className="mb-2 font-bold">{t.text("theme.mode")}</legend>
        <div className="flex flex-wrap gap-2.5">
          {MODES.map((mode) => (
            <Option
              key={mode}
              name={`${id}-mode`}
              checked={mode === theme.mode}
              onChoose={() => onChange({ ...theme, mode })}
            >
              {t.text(`theme.mode.${mode}` satisfies MessageKey)}
            </Option>
          ))}
        </div>
      </fieldset>
    </div>
  );
}
