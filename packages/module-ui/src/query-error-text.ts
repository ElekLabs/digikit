import type { QueryError } from './query-result.ts';

/** A failed request of a module's page in a short sentence; `module` is the module's name in a sentence, such as `shortcut manager`. */
export function queryErrorText(error: QueryError, module: string): string {
  switch (error.kind) {
    case 'busy':
      return 'The instrument is busy. Try again in a moment.';
    case 'timeout':
      return 'The instrument did not answer.';
    case 'unavailable':
      return 'The instrument is not reachable.';
    case 'refused':
      return 'The instrument did not accept that.';
    case 'unknown-method':
      return `The ${module} on the instrument is another version than this page. Install it again.`;
    case 'too-big':
    case 'format':
      return 'The instrument sent a reply that the page could not read.';
  }
}
