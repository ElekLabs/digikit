// The saved scripts over a fake card folder and a fake mantra.
import type { ModuleFileClient } from '@digi/module-ui';
import { describe, expect, it } from 'vitest';
import { MESSAGES, SLOW_MS, ScriptLibrary, compiledBytes, type DeviceScripts, type ReadingEnd } from '../workbench/script-editor/script-library';
import { scriptNameProblem } from '../workbench/script-editor/script-name';
import { FakeClock, settle } from './page-support/fake-device';

const bytesOf = (text: string) => new TextEncoder().encode(text);
const source = (result: string) => `fn generate(ctx: ctx) -> bools { return ${result}; }`;
const ONE = source('ctx.none()');
const TWO = source('ctx.trigs.copy()');

/** A card folder, and a mantra that takes the compiled files on `reload`. */
function device(names: string[] = []) {
  const card = new Map<string, Uint8Array>(names.map((name) => [name, bytesOf(name)]));
  let taken = new Map<string, Uint8Array>();
  const fake = {
    card,
    writes: [] as string[],
    reloads: 0,
    /** a write of this file fails, as on a lost link */
    failsOn: undefined as string | undefined,
    listFails: false,
    /** the mantra keeps what it had */
    keeps: false,
    /** how the next reading ends */
    ends: 'complete' as ReadingEnd,
    tells: true as boolean | undefined,
    /** holds the end of the reading back */
    hold: undefined as Promise<void> | undefined,
    get taken() {
      return [...taken.keys()].toSorted();
    },
    load() {
      taken = new Map([...card].flatMap(([name, bytes]) => (name.endsWith('.script') ? [[name.slice(0, -'.script'.length), bytes] as const] : [])));
    },
  };
  const write = (name: string) => {
    fake.writes.push(name);
    if (fake.failsOn === name) throw new Error('lost');
  };
  const files: ModuleFileClient = {
    list: async () => {
      if (fake.listFails) throw new Error('lost');
      return [...card].map(([name, bytes]) => ({ name, size: bytes.length }));
    },
    read: async (name) => card.get(name)!,
    send: async (name, bytes) => (write(name), void card.set(name, bytes)),
    remove: async (name) => (write(name), void card.delete(name)),
  };
  const scripts: DeviceScripts = {
    tellsReading: () => fake.tells,
    reload: async () => {
      fake.reloads++;
      if (!fake.keeps) fake.load();
      return { ok: true, value: undefined };
    },
    readingEnd: async () => {
      await fake.hold;
      return fake.ends;
    },
    script: async (name) => ({ ok: true, value: taken.get(name) }),
  };
  const clock = new FakeClock();
  const library = new ScriptLibrary({ files, device: scripts, clock });
  fake.load();
  const save = async (name: string, text = ONE) => {
    await library.refresh();
    return library.save(name, text);
  };
  return { fake, clock, library, save };
}

const listed = (library: ScriptLibrary) => library.scripts()!.map((s) => [s.name, s.hasText, s.hasScript]);

describe('the name of a saved script', () => {
  it('says what is wrong, in any letter case for a shipped name', () => {
    const problem = (name: string) => scriptNameProblem(name, ['wander']);
    expect(problem('My steps_2-b')).toBeUndefined();
    expect(['', '  ', 'a'.repeat(21), 'a.b', 'née', 'WANDER'].map(problem)).not.toContain(undefined);
    expect(problem('a'.repeat(20))).toBeUndefined();
  });
});

describe('what stops a save', () => {
  it('is a list that is not there yet or could not be read, until it is', async () => {
    const { fake, library } = device();
    expect(library.notReady()).toBe(MESSAGES.listing);
    fake.listFails = true;
    await library.refresh();
    expect(library.notReady()).toBe(MESSAGES.unlisted);
    fake.listFails = false;
    await library.refresh();
    expect(library.notReady()).toBeUndefined();
  });

  it('is a mantra that cannot say when it has read the card, which gets no files', async () => {
    const { fake, library, save } = device();
    fake.tells = undefined;
    expect(library.notReady()).toBe(MESSAGES.device);
    fake.tells = false;
    expect(await save('Mine')).toBeUndefined();
    expect([fake.writes, library.error()]).toEqual([[], MESSAGES.old]);
  });
});

describe('saving', () => {
  it('writes the text first, then the compiled script, and asks the device once to read them', async () => {
    const { fake, library, save } = device();
    expect(await save('Mine')).toEqual({ name: 'Mine', played: true });
    expect(fake.writes).toEqual(['Mine.gen', 'Mine.script']);
    expect([fake.reloads, library.error()]).toEqual([1, undefined]);
    expect(listed(library)).toEqual([['Mine', true, true]]);
  });

  it('keeps the saved spelling of a name, because a track stores the name', async () => {
    const { fake, save } = device(['Mine.gen', 'Mine.script']);
    expect(await save('MINE')).toEqual({ name: 'Mine', played: true });
    expect([...fake.card.keys()]).toEqual(['Mine.gen', 'Mine.script']);
  });

  it('leaves the card as it was when the text is not written', async () => {
    const { fake, library, save } = device();
    fake.failsOn = 'Mine.gen';
    expect(await save('Mine')).toBeUndefined();
    expect([...fake.card]).toEqual([]);
    expect(library.error()).toBe(MESSAGES.unsaved);
  });

  it('leaves the old script playing under a newer text when the compiled file is not written, until the next save', async () => {
    const { fake, library, save } = device();
    await save('Mine', ONE);
    fake.failsOn = 'Mine.script';
    expect(await save('Mine', TWO)).toEqual({ name: 'Mine', played: false });
    expect(library.error()).toBe(MESSAGES.textOnly);
    expect(new TextDecoder().decode(fake.card.get('Mine.gen'))).toBe(TWO);
    expect(fake.card.get('Mine.script')).toEqual(compiledBytes(ONE));

    fake.failsOn = undefined;
    expect(await save('Mine', TWO)).toEqual({ name: 'Mine', played: true });
  });

  it('says how the reading ended when the device does not have these bytes', async () => {
    const { fake, library, save } = device();
    fake.keeps = true;
    const said = async (ends: ReadingEnd) => {
      fake.ends = ends;
      expect(await save('Mine')).toEqual({ name: 'Mine', played: false });
      return library.error();
    };
    expect(await said('complete')).toBe(MESSAGES.refused);
    expect(await said('failed')).toBe(MESSAGES.busy);
    expect(await said('silent')).toBe(MESSAGES.lost);
  });

  it('counts the script as taken when the device has it, although a later file was not read', async () => {
    const { fake, save } = device();
    fake.ends = 'failed';
    expect(await save('Mine')).toEqual({ name: 'Mine', played: true });
  });

  it('shows that it runs only after a while, and does one thing at a time', async () => {
    const { fake, clock, library } = device();
    await library.refresh();
    let read!: () => void;
    fake.hold = new Promise((resolve) => (read = resolve));
    const first = library.save('Mine', ONE);
    await clock.advance(SLOW_MS - 1);
    expect(library.slow()).toBeUndefined();
    await clock.advance(1);
    expect([library.slow(), library.busy()]).toEqual(['Saving…', true]);
    expect(await library.delete('Mine')).toBe(false);
    read();
    await settle();
    expect(await first).toEqual({ name: 'Mine', played: true });
    expect([library.slow(), library.busy()]).toEqual([undefined, false]);
  });

  it('counts the compiled scripts for the 8 that a device takes, without the one that is replaced', async () => {
    const eight = Array.from({ length: 8 }, (_, n) => `s${n}.script`);
    const { library } = device([...eight, 'text only.gen']);
    await library.refresh();
    expect(library.full('another')).toBe(true);
    expect(library.full('text only')).toBe(true);
    expect(library.full('S3')).toBe(false);
  });
});

describe('opening', () => {
  it('says when the device does not play the text', async () => {
    const { fake, library } = device(['Mine.gen', 'Mine.script']);
    await library.refresh();
    const behind = async (text: string, script: Uint8Array) => {
      fake.card.set('Mine.gen', bytesOf(text)).set('Mine.script', script);
      return (await library.open('Mine'))!.behind;
    };
    expect(await behind(ONE, compiledBytes(ONE)!)).toBeUndefined();
    expect(await behind(TWO, compiledBytes(ONE)!)).toBe(MESSAGES.older);
    expect(await behind('fn nothing', compiledBytes(ONE)!)).toBe(MESSAGES.older);
    fake.card.delete('Mine.script');
    await library.refresh();
    expect((await library.open('Mine'))!.behind).toBe(MESSAGES.unplayed);
  });
});

describe('deleting', () => {
  it('removes the compiled file first, in every spelling of the name', async () => {
    const { fake, library } = device(['mine.gen', 'Mine.script', 'Mine.gen']);
    await library.refresh();
    expect(listed(library)).toEqual([['Mine', true, true]]);
    expect(await library.delete('mine')).toBe(true);
    expect(fake.writes).toEqual(['Mine.script', 'Mine.gen', 'mine.gen']);
    expect(fake.taken).toEqual([]);
    expect([listed(library), library.error()]).toEqual([[], undefined]);
  });

  it('keeps the text when it breaks off, and a second delete removes it', async () => {
    const { fake, library } = device(['Mine.gen', 'Mine.script']);
    await library.refresh();
    fake.failsOn = 'Mine.gen';
    expect(await library.delete('Mine')).toBe(true);
    expect(library.error()).toBe(MESSAGES.undeleted);
    expect(listed(library)).toEqual([['Mine', true, false]]);

    fake.failsOn = undefined;
    expect(await library.delete('Mine')).toBe(true);
    expect(listed(library)).toEqual([]);
  });

  it('says that the files are gone when the device keeps the script or stops answering', async () => {
    const said = async (ends: ReadingEnd) => {
      const { fake, library } = device(['Mine.script']);
      await library.refresh();
      fake.keeps = true;
      fake.ends = ends;
      expect(await library.delete('Mine')).toBe(true);
      return library.error();
    };
    expect(await said('complete')).toBe(MESSAGES.stillThere);
    expect(await said('silent')).toBe(MESSAGES.unconfirmed);
  });
});
