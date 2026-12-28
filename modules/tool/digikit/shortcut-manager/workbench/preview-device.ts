// A sample instrument that answers the shortcut queries as a device does: a save changes the list, a check names what the keys are
// used for, and the choices of a project stay apart from those of every project. Its rules are a stand-in for the runtime's.
import type { ServiceHandlers } from '@digi/module-ui';
import { Refusal, Scope, type Shortcuts } from './gen/shortcuts_pb.js';
import type { Keys, SampleAction, SampleInstrument } from './preview-data';

interface Entry extends SampleAction {
  module: number;
  action: number;
  every?: Keys;
  project?: Keys;
}

const LIST_PAGE = 7;
const KEYS_PAGE = 16;

const same = (a: Keys, b: Keys) => a.hold === b.hold && a.first === b.first && a.count === b.count;
const overlap = (a: Keys, b: Keys) => a.hold === b.hold && a.first < b.first + b.count && b.first < a.first + a.count;

export class SampleDevice {
  readonly #instrument: SampleInstrument;
  readonly #entries: Entry[];
  #revision = 1;
  /** False: no project can take a change. */
  project = true;
  /** A refusal that every write gets, for the tests and the pictures. */
  refuse = Refusal.NONE;

  constructor(instrument: SampleInstrument, actions: readonly SampleAction[] = instrument.actions) {
    this.#instrument = instrument;
    const modules = [...new Set(actions.map((a) => a.moduleId))];
    this.#entries = actions.map((a, i) => ({ ...a, module: modules.indexOf(a.moduleId) + 1, action: 100 + i }));
  }

  /** The module is not loaded any more. */
  unload(moduleId: string): void {
    for (let i = this.#entries.length - 1; i >= 0; i--)
      if (this.#entries[i]!.moduleId === moduleId) this.#entries.splice(i, 1);
    this.#revision++;
  }

  keysOf(label: string): Keys | undefined {
    const entry = this.#entries.find((e) => e.label === label);
    return entry && this.#effective(entry);
  }

  readonly handlers: ServiceHandlers<typeof Shortcuts> = {
    list: ({ first }) => ({
      revision: this.#revision,
      actions: this.#entries.slice(first, first + LIST_PAGE).map((e) => this.#listed(e)),
      next: this.#entries.length > first + LIST_PAGE ? first + LIST_PAGE : 0,
    }),
    keys: ({ first }) => {
      const { keys } = this.#instrument;
      return { keys: keys.slice(first, first + KEYS_PAGE), next: keys.length > first + KEYS_PAGE ? first + KEYS_PAGE : 0 };
    },
    check: ({ module, action, hold, press }) => {
      const entry = this.#find(module, action);
      if (!entry) return { refusal: Refusal.MODULE_GONE };
      if (hold === press) return { refusal: Refusal.SAME_KEY };
      const keys = this.#pair(entry, hold, press);
      if (!keys) return { refusal: Refusal.TRY_AGAIN };
      const other = this.#entries.find((e) => e !== entry && overlap(this.#effective(e), keys));
      return {
        clash: !!other,
        clashLabel: other?.label ?? '',
        clashModuleId: other?.moduleId ?? '',
        stockName: this.#stockName(keys),
        project: this.project,
        refusal: Refusal.NONE,
      };
    },
    save: ({ module, action, hold, press, scope }) => {
      const entry = this.#find(module, action);
      if (!entry) return { refusal: Refusal.MODULE_GONE };
      if (hold === press) return { refusal: Refusal.SAME_KEY };
      const keys = this.#pair(entry, hold, press);
      if (!keys) return { refusal: Refusal.TRY_AGAIN };
      if (this.refuse !== Refusal.NONE) return { refusal: this.refuse };
      if (scope === Scope.THIS_PROJECT && !this.project) return { refusal: Refusal.NO_PROJECT };
      const changed = !same(this.#effective(entry), keys);
      let saveProject = scope === Scope.THIS_PROJECT;
      if (scope === Scope.THIS_PROJECT) entry.project = keys;
      else {
        saveProject = !!entry.project;
        entry.every = keys;
        delete entry.project;
      }
      if (changed) this.#revision++;
      return { refusal: Refusal.NONE, saveProject };
    },
    reset: ({ module, action }) => {
      const entry = this.#find(module, action);
      if (!entry) return { refusal: Refusal.MODULE_GONE };
      if (this.refuse !== Refusal.NONE) return { refusal: this.refuse };
      const saveProject = !!entry.project;
      if (entry.project || entry.every) this.#revision++;
      delete entry.project;
      delete entry.every;
      return { refusal: Refusal.NONE, saveProject };
    },
  };

  #find(module: number, action: number) {
    return this.#entries.find((e) => e.module === module && e.action === action);
  }

  #effective(entry: Entry): Keys {
    return entry.project ?? entry.every ?? entry.keys;
  }

  #pair(entry: Entry, hold: number, press: number): Keys | undefined {
    const pressed = this.#instrument.keys.find((k) => k.code === press && k.press);
    const held = this.#instrument.keys.find((k) => k.code === hold && k.hold);
    const fits = pressed && pressed.count > 1 === this.#effective(entry).count > 1;
    return fits && held ? { hold, first: pressed.first, count: pressed.count } : undefined;
  }

  #stockName(keys: Keys): string {
    return this.#instrument.stock.find((stock) => overlap(stock, keys))?.name ?? '';
  }

  #listed(entry: Entry) {
    const keys = this.#effective(entry);
    // the first owner of the keys keeps them: the user's keys come before the modules'
    const order = this.#entries.toSorted((a, b) => Number(!!(b.project ?? b.every)) - Number(!!(a.project ?? a.every)));
    const earlier = order.slice(0, order.indexOf(entry));
    return {
      module: entry.module,
      action: entry.action,
      hold: keys.hold,
      press: keys.first,
      pressCount: keys.count,
      label: entry.label,
      moduleId: entry.moduleId,
      stockName: this.#stockName(keys),
      clash: earlier.some((other) => overlap(this.#effective(other), keys)),
      pageOnly: entry.pageOnly ?? false,
      changed: !!(entry.project ?? entry.every),
    };
  }
}
