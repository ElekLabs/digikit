import { errorText } from '@digi/error-text';
// Helpers for errors and sizes shared by the Transfer pane and its backend (errors from the native commands and from the TypeScript
// protocol client). Written without TS-only runtime syntax so node can import it.

/** A readable line for an error from either backend: the status name first, then its meaning. */
export function errorLine(e: unknown): string {
  const raw = errorText(e);
  try {
    const j = JSON.parse(raw);
    if (j && typeof j.error === 'string') return j.error;
  } catch {
    /* plain text */
  }
  return raw;
}

/** The control error code `cancelled` (method `job.cancel`); see docs/CONTROL.md. */
const CONTROL_CANCELLED = 10;

/** Whether an error is the user's cancel. */
export function isCancelled(e: unknown): boolean {
  const raw = errorText(e);
  return (
    (e as { kind?: string })?.kind === 'cancelled' ||
    (e as { code?: number })?.code === CONTROL_CANCELLED ||
    raw.includes('"kind":"cancelled"') ||
    raw.endsWith(`(code ${CONTROL_CANCELLED})`)
  );
}

/** Whether an error is "no reply" (the device never answered). */
export function isTimeout(e: unknown): boolean {
  const raw = errorText(e);
  return (e as { kind?: string })?.kind === 'timeout' || /"kind":\s*"timeout"/.test(raw);
}

/** The user stopped the job (`isCancelled`). */
export class CancelledError extends Error {
  readonly kind = 'cancelled';
}

/** The target answers, or is known to run, without the digikit runtime: no digikit request can succeed until it has one. */
export class NoRuntimeError extends Error {
  readonly kind = 'noruntime';
}
export function isNoRuntime(e: unknown): boolean {
  return (e as { kind?: string } | null)?.kind === 'noruntime';
}

export function formatBytes(n: number): string {
  if (n < 1024) return `${n} B`;
  if (n < 1024 * 1024) return `${(n / 1024).toFixed(1)} KiB`;
  return `${(n / 1024 / 1024).toFixed(2)} MiB`;
}

/** The free space of a store: in GiB from 1 GiB up, else bytes, KiB or MiB. */
export function freeText(bytes: number): string {
  return bytes >= 2 ** 30 ? `${(bytes / 2 ** 30).toFixed(2)} GiB` : formatBytes(bytes);
}
