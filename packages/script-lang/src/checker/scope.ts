/** The names visible inside one function, and the registers its locals take: a block's registers are free again when it ends. */
import { ScriptError, type Span } from '../diagnostic.ts';
import type { Ty } from '../ty.ts';
import type { Local } from './checked.ts';

const MAX_LOCAL_REGISTERS = 200;

export class Scope {
  #blocks: Map<string, Local>[];
  #top: number;

  constructor(args: Local[]) {
    this.#blocks = [new Map(args.map((a) => [a.name, a]))];
    this.#top = args.length;
  }

  lookup(name: string): Local | undefined {
    for (let i = this.#blocks.length - 1; i >= 0; i--) {
      const local = this.#blocks[i]!.get(name);
      if (local) return local;
    }
    return undefined;
  }

  /** All names that `lookup` finds, outer blocks first. */
  visible(): Local[] {
    return [...new Map(this.#blocks.flatMap((block) => [...block])).values()];
  }

  /** `width` registers: a loop counter keeps its limit beside it. */
  declare(name: string, ty: Ty, mutable: boolean, width: number, at: Span): Local {
    const block = this.#blocks.at(-1)!;
    if (block.has(name)) throw new ScriptError('duplicate', `'${name}' is already declared in this block`, at);
    const local: Local = { name, ty, slot: this.#top, mutable, assigned: false };
    block.set(name, local);
    this.#top += width;
    if (this.#top > MAX_LOCAL_REGISTERS) throw new ScriptError('limit', 'too many variables in one function', at);
    return local;
  }

  block<T>(body: () => T): T {
    const top = this.#top;
    this.#blocks.push(new Map());
    const result = body();
    this.#blocks.pop();
    this.#top = top;
    return result;
  }
}
