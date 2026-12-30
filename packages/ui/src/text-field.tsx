import { useId, type InputHTMLAttributes, type Ref, type TextareaHTMLAttributes } from "react";

type NativeInput = Omit<InputHTMLAttributes<HTMLInputElement>, "className" | "style" | "id">;

/** Un campo de texto, siempre con nombre. `error` se lee junto al campo. */
export function TextField({
  label,
  hideLabel = false,
  error,
  ...rest
}: NativeInput & {
  label: string;
  /** El nombre solo lo dice el lector de pantalla. */
  hideLabel?: boolean;
  error?: string | undefined;
}) {
  const id = useId();
  const errorId = `${id}-error`;
  return (
    <div className="flex min-w-0 flex-1 flex-col gap-1">
      <label htmlFor={id} className={hideLabel ? "sr-only" : "font-bold"}>
        {label}
      </label>
      <input
        {...rest}
        id={id}
        aria-invalid={error ? true : undefined}
        aria-describedby={error ? errorId : undefined}
        className={`h-13 w-full rounded-full border-muted bg-ground px-5 text-ink placeholder:text-muted placeholder:opacity-100 ${error ? "border-3" : "border-[1.5px]"}`}
      />
      {error ? (
        <p id={errorId} role="alert" className="font-bold">
          {error}
        </p>
      ) : null}
    </div>
  );
}

type NativeArea = Omit<
  TextareaHTMLAttributes<HTMLTextAreaElement>,
  "className" | "style" | "id" | "aria-describedby"
>;

/** Un texto de varias líneas. `hint` se lee junto al campo. */
export function TextArea({
  label,
  hint,
  ...rest
}: NativeArea & {
  label: string;
  hint?: string | undefined;
  ref?: Ref<HTMLTextAreaElement>;
}) {
  const id = useId();
  const hintId = `${id}-hint`;
  return (
    <div className="flex flex-col gap-1">
      <label htmlFor={id} className="font-bold">
        {label}
      </label>
      <textarea
        {...rest}
        id={id}
        dir="auto"
        aria-describedby={hint === undefined ? undefined : hintId}
        className="w-full rounded-3xl border-[1.5px] border-muted bg-ground px-5 py-3 text-ink"
      />
      {hint === undefined ? null : (
        <p id={hintId} className="text-right text-sm text-muted">
          {hint}
        </p>
      )}
    </div>
  );
}
