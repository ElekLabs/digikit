/** Code for the statements of one function. */
import type { Checked } from '../checker/checked.ts';
import type { Stmt } from '../syntax-tree.ts';
import type { ExpressionEmitter } from './expression-emitter.ts';
import type { FunctionCode } from './function-code.ts';

export class StatementEmitter {
  readonly #checked: Checked;
  readonly #code: FunctionCode;
  readonly #expr: ExpressionEmitter;

  constructor(checked: Checked, code: FunctionCode, expr: ExpressionEmitter) {
    this.#checked = checked;
    this.#code = code;
    this.#expr = expr;
  }

  block(stmts: Stmt[]): void {
    this.#code.temps(() => stmts.forEach((s) => this.#statement(s)));
  }

  #statement(s: Stmt): void {
    switch (s.kind) {
      case 'let': {
        const slot = this.#slot(s, 1);
        this.#expr.into(s.init, slot, true);
        return;
      }
      case 'assign':
        this.#assign(s);
        return;
      case 'if': {
        const otherwise = this.#expr.test(s.test, false);
        this.block(s.yes);
        if (s.no) {
          const end = this.#code.jump('JMP');
          otherwise.forEach((site) => this.#code.land(site));
          this.block(s.no);
          this.#code.land(end);
        } else otherwise.forEach((site) => this.#code.land(site));
        return;
      }
      case 'for':
        this.#code.temps(() => this.#loop(s));
        return;
      case 'return':
        if (s.value) this.#code.temps(() => this.#code.op('RET', this.#expr.register(s.value!)));
        else this.#code.op('RETV');
        return;
      case 'expr':
        this.#code.temps(() => this.#expr.into(s.expr, this.#code.alloc(), true));
        return;
    }
  }

  /** The register the checker gave the local that `s` declares. */
  #slot(s: Stmt, width: number): number {
    const slot = this.#code.alloc(width);
    if (slot !== this.#checked.declared.get(s)!.slot)
      throw new Error('the emitter and the checker disagree on a register');
    return slot;
  }

  #loop(s: Stmt & { kind: 'for' }): void {
    const slot = this.#slot(s, 2);
    this.#expr.into(s.from, slot, true);
    this.#expr.into(s.to, slot + 1, true);
    const check = this.#code.jump('FORCHK', slot);
    const body = this.#code.here();
    this.block(s.body);
    const next = this.#code.jump('FORNEXT', slot);
    this.#code.land(next, body);
    this.#code.land(check);
    this.#code.loop(body, next, this.#checked.loopMax.get(s)!);
  }

  #assign(s: Stmt & { kind: 'assign' }): void {
    const target = s.target;
    if (target.kind === 'name') {
      const ref = this.#checked.info.get(target)!.ref!;
      if (ref.k !== 'local') throw new Error('an assignment to something that is no local');
      const slot = ref.local.slot;
      if (s.op !== '=') {
        this.#code.temps(() => this.#expr.arithmetic(operatorOf(s.op), slot, slot, s.value));
      } else if (this.#expr.overwrites(s.value, ref.local)) {
        this.#code.temps(() => {
          const temporary = this.#code.alloc();
          this.#expr.into(s.value, temporary, true);
          this.#code.op('MOV', slot, temporary);
        });
      } else this.#expr.into(s.value, slot, false);
    } else if (target.kind === 'index') {
      this.#code.temps(() => {
        const list = this.#expr.register(target.obj);
        const index = this.#expr.register(target.index);
        if (s.op === '=') this.#code.op('SETIDX', list, index, this.#expr.register(s.value));
        else {
          const current = this.#code.alloc();
          this.#code.op('IDX', current, list, index);
          this.#expr.arithmetic(operatorOf(s.op), current, current, s.value);
          this.#code.op('SETIDX', list, index, current);
        }
      });
    }
  }
}

const operatorOf = (assign: '+=' | '-=' | '*=' | '=') => assign[0] as '+' | '-' | '*';
