// The one heavy-run place of a gate's host part (tools/devtools/heavy_admission.py): taken before its first call that needs one,
// kept until `release`. The holder is a benchlock run whose command reads a pipe of the gate, so a gate that is gone frees it.
// No gate blocks itself: a device call takes its place before its Nx starts, so while it waits it holds nothing the host needs.
import { spawn } from 'node:child_process';
import { createInterface } from 'node:readline';
import { benchlockCommand } from './bench-lock.mjs';
import { graphArgs, heavyByName, needsHeavySlot, nxCommand, nxEnv, queryNx } from './nx.mjs';
import { heavySlots } from './resources.mjs';

const HOLD = ['sh', '-c', 'printf "%s\\n" "$DIGI_HEAVY_HOLDER"; exec cat'];
const never = () => new Promise(() => {});

export class HeavyPlace {
  #label;
  #cwd;
  #env;
  #say; // takes each line benchlock writes
  #child; // the graph query or the holder, while it runs
  #ended; // the exit status of #child
  #holder; // DIGI_HEAVY_HOLDER, once the place is held
  #closed = false;
  #waitedMs = 0;

  constructor(label, { cwd, env, say }) {
    this.#label = label;
    this.#cwd = cwd;
    this.#env = env;
    this.#say = say;
  }

  /** What the call `nx <args>` adds to its environment, after the wait for the place when it is the first to need one. Throws when
   * benchlock ends without giving it; never settles once the place is closed, as the gate is then on its way out. */
  async envFor(args) {
    if (this.#holder) return { DIGI_HEAVY_HOLDER: this.#holder };
    const command = benchlockCommand('heavy', this.#label, HOLD, this.#env);
    // No place with BENCHLOCK=0 (CI sets it) or inside another holder.
    if (!command || this.#env.DIGI_HEAVY_HOLDER) return {};
    const env = nxEnv(this.#env, this.#cwd);
    if (!heavyByName(args, queryNx(env))) return {};
    // Not queryNx: the other part of the gate runs at the same time, so this query must not block.
    const graph = await this.#ask(graphArgs(args), env);
    if (this.#closed) return never();
    const answer = () => {
      if (graph.status) throw new Error(graph.stderr);
      return graph.stdout;
    };
    if (!needsHeavySlot(args, answer, console.error)) return {};
    await this.#take(command);
    return { DIGI_HEAVY_HOLDER: this.#holder };
  }

  /** Frees the place, or stops the wait for it. The promise of the end of its process; undefined when none runs. */
  release() {
    if (this.#holder) this.#closed = true;
    else this.abandon();
    if (!this.#child) return undefined;
    this.#child.stdin?.end();
    return this.#ended;
  }

  /** Stops a query or a wait, at once. A held place stays: it is free when the gate has exited. */
  abandon() {
    this.#closed = true;
    if (!this.#child || this.#holder) return;
    try {
      process.kill(-this.#child.pid, 'SIGTERM');
    } catch {
      /* the group is already gone */
    }
  }

  waitedLine() {
    if (this.#waitedMs < 60_000) return undefined;
    const minutes = Math.round(this.#waitedMs / 60_000);
    return `gate: waited ${minutes} min for a place among the ${heavySlots(this.#env)} heavy runs`;
  }

  // Its own process group: a signal from a terminal reaches it only through the gate.
  #start([file, ...argv], options) {
    const child = spawn(file, argv, { cwd: this.#cwd, detached: true, ...options });
    this.#child = child;
    this.#ended = new Promise((done) => {
      child.on('error', () => {});
      child.on('close', (status) => {
        if (this.#child === child) this.#child = undefined;
        done(status ?? 1);
      });
    });
    return child;
  }

  async #ask(query, env) {
    const child = this.#start(nxCommand(query), { env, stdio: ['ignore', 'pipe', 'pipe'] });
    const out = { stdout: '', stderr: '' };
    for (const name of ['stdout', 'stderr'])
      child[name].setEncoding('utf8').on('data', (chunk) => (out[name] += chunk));
    return { status: await this.#ended, ...out };
  }

  #take(command) {
    const began = Date.now();
    const child = this.#start(command, { env: this.#env, stdio: 'pipe' });
    createInterface({ input: child.stderr }).on('line', this.#say);
    return new Promise((done, failed) => {
      createInterface({ input: child.stdout }).once('line', (holder) => {
        this.#holder = holder;
        this.#waitedMs = Date.now() - began;
        done();
      });
      this.#ended.then((status) => {
        if (this.#holder || this.#closed) return;
        failed(new Error(`no heavy-run place: benchlock ended with status ${status} before it gave one`));
      });
    });
  }
}
