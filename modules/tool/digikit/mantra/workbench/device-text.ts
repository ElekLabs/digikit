import type { QueryError } from '@digi/module-ui';

/** A failed request in a short sentence for the page. */
export function queryErrorText(error: QueryError): string {
  switch (error.kind) {
    case 'busy':
      return 'The device is busy. Try again in a moment.';
    case 'timeout':
      return 'The device did not answer.';
    case 'unavailable':
      return 'The device is not reachable.';
    case 'refused':
      return 'The device did not accept that.';
    case 'unknown-method':
      return 'The mantra on the device is another version than this page. Install it again.';
    case 'too-big':
    case 'format':
      return 'The device sent a reply the page could not read.';
  }
}
