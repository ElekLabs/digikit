/**
 * The saved scripts of the target: the files `<name>.gen` (the text) and `<name>.script` (compiled) in mantra's folder
 * of the card. A save writes the text first; a delete removes the compiled file first. So a break between the two
 * leaves at most a newer text, and never a script with no text. Saving or deleting again completes either.
 */
import type { ModuleFileClient, QueryOutcome } from '@digi/module-ui';
import { compile } from '@digi/script-lang';
import { cell } from '../cell.ts';
import type { Clock } from '../clock.ts';
import { COMPILED, TEXT, scriptsIn, type SavedScript } from './saved-listing.ts';
import { sameName } from './script-name.ts';

/** The device reads no more compiled scripts than this. */
export const MAX_SAVED = 8;
/** A save or delete that takes longer shows that it runs. */
export const SLOW_MS = 500;

export const MESSAGES = {
  device: 'Reading the device…',
  listing: 'Reading the saved scripts…',
  unlisted: 'The saved scripts could not be read. Check the connection.',
  unopened: 'The script could not be opened. Check the connection, then try again.',
  old: 'Update Mantra on the device to use saved scripts.',
  older: 'The device plays an older version. Save to update it.',
  unplayed: 'The device cannot play it yet. Save to update it.',
  unsaved: 'The script was not saved. Check the connection, then save again.',
  textOnly: 'Only the text was saved, so the device does not play this version. Save again.',
  busy: 'The card was busy, so the device still has the old version. Save again.',
  refused:
    'The device did not take the script, so tracks that use it play all their trigs. Update Mantra on the device or restart it, then save again.',
  lost: 'The script is on the card, but the device stopped answering. Save again when it answers.',
  undeleted: 'The script was not deleted. Check the connection, then delete it again.',
  unconfirmed: 'The script is deleted from the card, but the device stopped answering.',
  stillThere: 'The script is deleted from the card, but the device still has it. Restart the device.',
} as const;

/** How a reading of the card ended. `silent`: the device stopped answering. */
export type ReadingEnd = 'complete' | 'failed' | 'silent';

/** What the library asks of the mantra on the device. */
export interface DeviceScripts {
  /** False for an older mantra, which cannot say when it has read its card; undefined before the device has said. */
  tellsReading(): boolean | undefined;
  /** Asks the device to read its card again. */
  reload(): Promise<QueryOutcome<unknown>>;
  /** The end of that reading, from a state that the device sends after this call. */
  readingEnd(): Promise<ReadingEnd>;
  /** The compiled bytes that the device now has for `name`; value is undefined when it has none. */
  script(name: string): Promise<QueryOutcome<Uint8Array | undefined>>;
}

/** The text is on the card as `name`. `played`: the device has its compiled script. */
export interface Saved {
  name: string;
  played: boolean;
}

export interface Opened {
  text: string;
  /** Why the device does not play this text, or undefined when it does. */
  behind: string | undefined;
}

/** The compiled file that a text saves as, or undefined when the text has errors. */
export function compiledBytes(text: string): Uint8Array | undefined {
  const out = compile(text);
  return out.ok ? out.bytes : undefined;
}

const sameBytes = (a: Uint8Array | undefined, b: Uint8Array) => a?.length === b.length && a.every((v, i) => v === b[i]);

export class ScriptLibrary {
  readonly #files: ModuleFileClient;
  readonly #device: DeviceScripts;
  readonly #clock: Clock;

  /** undefined before the first listing */
  readonly #scripts = cell<readonly SavedScript[] | undefined>(undefined);
  /** The last listing failed. */
  readonly #unlisted = cell(false);
  readonly #error = cell<string | undefined>(undefined);
  readonly #busy = cell(false);
  readonly #slow = cell<string | undefined>(undefined);
  /** The number of the last listing, so that an older answer is dropped. */
  #listing = 0;

  constructor(deps: { files: ModuleFileClient; device: DeviceScripts; clock: Clock }) {
    this.#files = deps.files;
    this.#device = deps.device;
    this.#clock = deps.clock;
  }

  scripts = (): readonly SavedScript[] | undefined => this.#scripts.get();
  unlisted = (): boolean => this.#unlisted.get();
  /** What failed last. */
  error = (): string | undefined => this.#error.get();
  /** A save or delete runs. */
  busy = (): boolean => this.#busy.get();
  /** What runs, once it takes long. */
  slow = (): string | undefined => this.#slow.get();

  /** Why no script can be saved or deleted on this device, or undefined. */
  unusable(): string | undefined {
    const tells = this.#device.tellsReading();
    if (tells === undefined) return MESSAGES.device;
    return tells ? undefined : MESSAGES.old;
  }

  /** Why no script can be saved now, or undefined. A save needs the list, for the names that are there. */
  notReady(): string | undefined {
    return this.unusable() ?? (this.unlisted() ? MESSAGES.unlisted : this.scripts() ? undefined : MESSAGES.listing);
  }

  find(name: string): SavedScript | undefined {
    return this.scripts()?.find((script) => sameName(script.name, name));
  }

  /** True when the device has no room for another script called `name`. */
  full(name: string): boolean {
    const others = (this.scripts() ?? []).filter((s) => s.hasScript && !sameName(s.name, name));
    return others.length >= MAX_SAVED;
  }

  async refresh(): Promise<void> {
    const listing = ++this.#listing;
    try {
      const files = await this.#files.list();
      if (listing !== this.#listing) return;
      this.#scripts.set(scriptsIn(files.map((f) => f.name)));
      this.#unlisted.set(false);
    } catch {
      if (listing === this.#listing) this.#unlisted.set(true);
    }
  }

  /** The text of the saved script `name`, and whether the device plays it. */
  async open(name: string): Promise<Opened | undefined> {
    this.#error.set(undefined);
    const files = this.find(name)?.files ?? [];
    const textFile = files.find((f) => f.endsWith(TEXT));
    const scriptFile = files.find((f) => f.endsWith(COMPILED));
    if (!textFile) return undefined;
    try {
      const text = new TextDecoder().decode(await this.#files.read(textFile));
      if (!scriptFile) return { text, behind: MESSAGES.unplayed };
      const bytes = compiledBytes(text);
      const played = bytes && sameBytes(await this.#files.read(scriptFile), bytes);
      return { text, behind: played ? undefined : MESSAGES.older };
    } catch {
      this.#error.set(MESSAGES.unopened);
      return undefined;
    }
  }

  /**
   * Saves the script and asks the device to take it. A name that is saved already keeps its spelling, because a track
   * stores the name. Returns undefined when nothing was written. `error` says why the device does not have it.
   */
  async save(name: string, text: string): Promise<Saved | undefined> {
    const bytes = compiledBytes(text);
    if (!bytes) return undefined;
    const stored = this.find(name)?.name ?? name;
    const card = { hasText: false };
    const played = await this.#change('Saving…', async () => {
      try {
        await this.#files.send(stored + TEXT, new TextEncoder().encode(text), () => {});
      } catch {
        return MESSAGES.unsaved;
      }
      card.hasText = true;
      try {
        await this.#files.send(stored + COMPILED, bytes, () => {});
      } catch {
        return MESSAGES.textOnly;
      }
      const now = await this.#reread(stored);
      if (!now) return MESSAGES.lost;
      if (sameBytes(now.bytes, bytes)) return undefined;
      return now.failed ? MESSAGES.busy : MESSAGES.refused;
    });
    return card.hasText ? { name: stored, played } : undefined;
  }

  /** Deletes the saved script. Returns true when the card no longer has its compiled file, whatever the device says. */
  async delete(name: string): Promise<boolean> {
    let gone = false;
    await this.#change('Deleting…', async () => {
      const script = this.find(name);
      if (!script) return undefined;
      try {
        for (const file of script.files) {
          await this.#files.remove(file);
          gone = true;
        }
      } catch {
        await this.#device.reload();
        return MESSAGES.undeleted;
      }
      const now = await this.#reread(script.name);
      if (!now) return MESSAGES.unconfirmed;
      return now.bytes ? MESSAGES.stillThere : undefined;
    });
    return gone;
  }

  /** Has the device read its card, then looks once at `name`. undefined when the device stops answering. */
  async #reread(name: string): Promise<{ bytes: Uint8Array | undefined; failed: boolean } | undefined> {
    if (!(await this.#device.reload()).ok) return undefined;
    const end = await this.#device.readingEnd();
    if (end === 'silent') return undefined;
    const script = await this.#device.script(name);
    return script.ok ? { bytes: script.value, failed: end === 'failed' } : undefined;
  }

  /** One save or delete at a time. `run` returns what failed. */
  async #change(doing: string, run: () => Promise<string | undefined>): Promise<boolean> {
    if (this.busy()) return false;
    this.#busy.set(true);
    this.#error.set(undefined);
    const stop = this.#clock.after(SLOW_MS, () => this.#slow.set(doing));
    // an older mantra gets no files
    const failed = this.unusable() ?? (await run());
    await this.refresh();
    stop();
    this.#slow.set(undefined);
    this.#busy.set(false);
    if (failed) this.#error.set(failed);
    return !failed;
  }
}
