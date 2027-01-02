/**
 * The script in the editor: a document with its text, its name and what of it is saved.
 * An example, an opened script and a new name each make a new document. A save or an open takes time, so its result
 * names the document that it was asked for (`Ticket`), and changes no other one.
 */
import { cell } from '../cell';

export interface Ticket {
  readonly document: number;
  /** The text at the time of the request. */
  readonly text: string;
  /** The number of the last open, so that only that one lands. */
  readonly open: number;
}

export class ScriptDraft {
  readonly #text: ReturnType<typeof cell<string>>;
  /** the text as it was saved, opened or started from; undefined when the device has it nowhere */
  readonly #kept: ReturnType<typeof cell<string | undefined>>;
  readonly #name = cell('');
  /** the saved script that the text belongs to */
  readonly #saved = cell<string | undefined>(undefined);
  readonly #justSaved = cell(false);
  readonly #behind = cell<string | undefined>(undefined);
  #document = 0;
  #opens = 0;

  constructor(text: string) {
    this.#text = cell(text);
    this.#kept = cell<string | undefined>(text);
  }

  text = () => this.#text.get();
  name = () => this.#name.get();
  /** True when a replaced text would lose the user's work. */
  changed = () => this.#text.get() !== this.#kept.get();
  /** True from a save until the next change. */
  justSaved = () => this.#justSaved.get() && !this.changed();
  /** Why the device does not play the opened text, until it is saved. */
  behind = () => this.#behind.get();
  /** True when the text is that of the saved script `name`, changed or not. */
  isOf = (name: string) => this.#saved.get() === name;

  edit(text: string) {
    this.#text.set(text);
  }

  rename(name: string) {
    if (name === this.#name.get()) return;
    this.#document++;
    this.#name.set(name);
    this.#justSaved.set(false);
    this.#behind.set(undefined);
  }

  /** For a save of the text as it is now. */
  ticket(): Ticket {
    return { document: this.#document, text: this.#text.get(), open: this.#opens };
  }

  /** For a new open, which replaces one that still reads. */
  opening(): Ticket {
    this.#opens++;
    return this.ticket();
  }

  /** An example: a text with no name yet. */
  startFrom(text: string) {
    this.#take(text, '', undefined, undefined);
  }

  /**
   * Puts the opened script in place. `edited`: the user typed while it was read, so nothing changed. `late`: another
   * document or a newer open has taken its place, so nothing changed.
   */
  opened(ticket: Ticket, name: string, opened: { text: string; behind: string | undefined }): 'taken' | 'edited' | 'late' {
    if (ticket.document !== this.#document || ticket.open !== this.#opens) return 'late';
    if (ticket.text !== this.#text.get()) return 'edited';
    this.#take(opened.text, name, name, opened.behind);
    return 'taken';
  }

  /**
   * The text of `ticket` is on the card as `name`; the editor can be further by now. It counts as saved when the device
   * has it (`played`).
   */
  saved(ticket: Ticket, { name, played }: { name: string; played: boolean }) {
    if (ticket.document !== this.#document) return;
    this.#name.set(name);
    this.#saved.set(name);
    if (!played) return;
    this.#kept.set(ticket.text);
    this.#behind.set(undefined);
    this.#justSaved.set(true);
  }

  /** The files of the saved script `name` are gone. */
  deleted(name: string) {
    if (!this.isOf(name)) return;
    this.#saved.set(undefined);
    this.#kept.set(undefined);
    this.#behind.set(undefined);
    this.#justSaved.set(false);
  }

  #take(text: string, name: string, saved: string | undefined, behind: string | undefined) {
    this.#document++;
    this.#text.set(text);
    this.#kept.set(behind ? undefined : text);
    this.#name.set(name);
    this.#saved.set(saved);
    this.#behind.set(behind);
    this.#justSaved.set(false);
  }
}
