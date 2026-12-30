import { describe, expect, it } from 'vitest';
import { crashedWhileWatched, NOT_WATCHING, observe, watchSubject, type CrashWatch } from '../../src/log/crash-watch';

const x = watchSubject('aa11', 1);

/** One reading: what runs, the records there, and of the last of them whether it is a crash of what runs. */
type Reading = [subject: string | undefined, records: string[], linked: boolean];

describe('the crash watch', () => {
  it.each<[string, Reading[]]>([
    [
      'a crash while watched',
      [
        [x, [], false],
        [x, ['f1'], true],
      ],
    ],
    [
      'the Workbench opened after the crash, which stays unlinked',
      [
        [x, ['f1'], false],
        [x, ['f1'], false],
      ],
    ],
    [
      'a flash between',
      [
        [x, [], false],
        [watchSubject('bb22', 1), ['f1'], false],
      ],
    ],
    [
      'two crashes in a row',
      [
        [x, ['f0'], false],
        [x, ['f1'], true],
        [x, ['f2'], true],
      ],
    ],
    [
      'a reconnect of the same device',
      [
        [x, [], false],
        [x, ['f1'], true],
        [x, ['f1'], true],
      ],
    ],
    [
      'an emulator reload, a checkpoint or another card',
      [
        [x, [], false],
        [watchSubject('aa11', 2), ['f1'], false],
        [watchSubject('aa11', 2), ['f2'], true],
      ],
    ],
    [
      'an image that is not known',
      [
        [x, [], false],
        [watchSubject('0000000000000000', 1), ['f1'], false],
        [x, ['f1'], false],
      ],
    ],
  ])('%s', (_name, readings) => {
    let watch: CrashWatch = NOT_WATCHING;
    for (const [subject, records, linked] of readings) {
      watch = observe(watch, subject, records);
      const last = records.at(-1);
      expect(last !== undefined && crashedWhileWatched(watch, subject, last)).toBe(linked);
    }
  });
});
