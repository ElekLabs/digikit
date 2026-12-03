// What Settings › Symbols shows for one symbol file: the chip, and the error as one sentence with its raw text. The host reports a read failure as
// text ("<path>: <reason>"); a missing file is a failure for the databases but not for the SHARC catalog, which only adds the Open Catalog link.
import type { ProfileSymbolKind } from '@digi/workbench-core/host/host.ts';
import type { ChipTone } from '@digi/workbench-core/ui/settings/StatusChip.tsx';

export interface SymbolFileState {
  chip: { label: string; tone: ChipTone };
  /** The failure in one sentence; absent when the file read fine. */
  message?: string;
  /** The error text as the host gave it, for the disclosure. */
  detail?: string;
  /** Not a failure: show the message muted. */
  optionalMissing: boolean;
}

const NOT_FOUND =
  /no such file|os error 2\b|cannot find the (file|path)|(^|: )(catalog )?file is missing\.?$|not found/i;
const DENIED = /permission denied|os error 13\b|access is denied/i;

export const isNotFound = (error: string) => NOT_FOUND.test(error);

/** One short sentence for a raw read error: the reason when it is short and names no path, else a plain fallback. */
export function explainError(error: string, path: string): string {
  if (isNotFound(error)) return 'File not found.';
  if (DENIED.test(error)) return 'No permission to read this file.';
  const reason = (error.startsWith(path + ': ') ? error.slice(path.length + 2) : error).trim();
  const plain = reason.length > 0 && reason.length <= 90 && !/[\\/]/.test(reason);
  if (!plain) return 'The file could not be read.';
  return /[.!?]$/.test(reason) ? reason : reason + '.';
}

/** The state of a file of a firmware release: `error` is what the host reported for it, `custom` that the user chose it. */
export function symbolFileState(
  kind: ProfileSymbolKind,
  file: { path: string; custom: boolean; error?: string },
): SymbolFileState {
  if (!file.error)
    return { chip: { label: file.custom ? 'Custom' : 'Default', tone: 'neutral' }, optionalMissing: false };
  const missing = isNotFound(file.error);
  if (missing && kind === 'catalog') {
    return {
      chip: { label: 'Optional', tone: 'muted' },
      message: 'Optional, not found.',
      detail: file.error,
      optionalMissing: true,
    };
  }
  return {
    chip: { label: missing ? 'Missing' : 'Unreadable', tone: 'bad' },
    message: explainError(file.error, file.path),
    detail: file.error,
    optionalMissing: false,
  };
}
