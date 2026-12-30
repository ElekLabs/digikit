// Whether a crash record belongs to the image that runs. A record is read at a start after the crash and names no
// image, so the CrashWatch knows it only from watching: one image since one start of it, and the records that were
// there when watching began. A record that appears later, while the image stayed, is a crash of that image.
// It is `not-watching` (nothing seen, or the image is not known) or `watching` one subject; `observe` is its only
// transition. A lost connection is not one: the next reading says whether the image is still the same.
import type { Fault } from '@digi/dk-session';

export type CrashWatch =
  { state: 'not-watching' } | { state: 'watching'; subject: string; before: ReadonlySet<string> };

export const NOT_WATCHING: CrashWatch = { state: 'not-watching' };

/**
 * What is watched: the flashed image (INFO `image_id`) since one start of it. `start` changes when the emulator is
 * started again, reloaded or resumed from a checkpoint, or gets another card; a device has none. None: not known.
 */
export const watchSubject = (imageId: string | null | undefined, start = 0): string | undefined =>
  imageId && !/^0+$/.test(imageId) ? `${imageId} ${start}` : undefined;

/** The identity of the record the card keeps. */
export const cardRecord = (fault: Fault): string => JSON.stringify(fault);

/** One reading of the target: what runs, and every crash record that is there. */
export function observe(watch: CrashWatch, subject: string | undefined, records: readonly string[]): CrashWatch {
  if (!subject) return NOT_WATCHING;
  if (watch.state === 'watching' && watch.subject === subject) return watch;
  return { state: 'watching', subject, before: new Set(records) };
}

export const crashedWhileWatched = (watch: CrashWatch, subject: string | undefined, record: string): boolean =>
  watch.state === 'watching' && watch.subject === subject && !watch.before.has(record);
