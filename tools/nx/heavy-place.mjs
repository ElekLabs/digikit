// The one heavy-run place of a gate's host part, kept from its first call that needs one until `release`. The holder is a benchlock
// run that reads a pipe of the gate, so the place is free when the gate is gone. No gate blocks itself: a device call takes its
// place before its Nx starts, so while it waits it holds nothing the host part needs.
import { spawn } from 'node:child_process';
import { once } from 'node:events';
import { createInterface } from 'node:readline';
import { benchlockCommand } from './bench-lock.mjs';
import { graphArgs, heavyByName, needsHeavySlot, nxCommand, nxEnv, queryNx } from './nx.mjs';
import { heavySlots } from './resources.mjs';

const HOLD = ['sh', '-c', 'printf "%s\\n" "$DIGI_HEAVY_HOLDER"; exec cat'];

export class HeavyPlace {
  #label;
  #cwd;
  #env;
  #say; // takes each line benchlock writes
  #pending; // the graph query, or the holder that has not given the place yet
  #holder; // the holder, once it gave the place
  #marker; // its DIGI_HEAVY_HOLDER
  #stopped = false;
  #waitedMs = 0;

  constructor(label, { cwd, env, say }) {
    [this.#label, this.#cwd, this.#env, this.#say] = [label, cwd, env, say];
  }

  /** What the call `nx <args>` adds to its environment, after the wait for the place when it is the first to need one.
   * Throws when there is no place to run under: benchlock ended, or the gate stops. */
  async envFor(args) {
    if (this.#holder) {
      const ended = this.#holder.exitCode ?? this.#holder.signalCode;
      if (ended !== null) throw new Error(`the heavy-run place is gone: benchlock ended (${ended})`);
      return { DIGI_HEAVY_HOLDER: this.#marker };
    }
    const command = benchlockCommand('heavy', this.#label, HOLD, this.#env);
    // No place with BENCHLOCK=0 (CI sets it), inside another holder, or for a gate that stops.
    if (!command || this.#env.DIGI_HEAVY_HOLDER || this.#stopped) return {};
    const env = nxEnv(this.#env, this.#cwd);
    if (!heavyByName(args, queryNx(env))) return {};
    if (!needsHeavySlot(args, await this.#ask(graphArgs(args), env), console.error)) return {};
    await this.#take(command);
    return { DIGI_HEAVY_HOLDER: this.#marker };
  }

  release() {
    this.#holder?.stdin.end();
  }

  /** Ends a query or a wait, at once. A held place needs nothing: it is free when the gate has exited. */
  stop() {
    this.#stopped = true;
    try {
      if (this.#pending) process.kill(-this.#pending.pid, 'SIGTERM');
    } catch {
      /* the group is already gone */
    }
  }

  waitedLine() {
    if (this.#waitedMs < 60_000) return undefined;
    const minutes = Math.round(this.#waitedMs / 60_000);
    return `gate: waited ${minutes} min for a place among the ${heavySlots(this.#env)} heavy runs`;
  }

  // Its own process group: a signal from a terminal reaches it only through `stop`.
  #start([file, ...argv], options) {
    const child = spawn(file, argv, { cwd: this.#cwd, detached: true, ...options });
    this.#pending = child;
    child.on('close', () => this.#pending === child && (this.#pending = undefined));
    return child;
  }

  // The graph query, not queryNx: the device part runs at the same time, so it must not block. Gives `run` of needsHeavySlot.
  async #ask(query, env) {
    const child = this.#start(nxCommand(query), { env, stdio: ['ignore', 'pipe', 'pipe'] });
    let stdout = '';
    let stderr = '';
    child.stdout.setEncoding('utf8').on('data', (chunk) => (stdout += chunk));
    child.stderr.setEncoding('utf8').on('data', (chunk) => (stderr += chunk));
    const [status] = await once(child, 'close');
    if (this.#stopped) throw new Error('stopped');
    return () => {
      if (status) throw new Error(stderr);
      return stdout;
    };
  }

  #take(command) {
    const began = Date.now();
    const child = this.#start(command, { env: this.#env, stdio: 'pipe' });
    createInterface({ input: child.stderr }).on('line', this.#say);
    return new Promise((done, failed) => {
      createInterface({ input: child.stdout }).once('line', (marker) => {
        [this.#holder, this.#marker, this.#pending] = [child, marker, undefined];
        this.#waitedMs = Date.now() - began;
        done();
      });
      child.on('error', failed).on('close', (status) => {
        failed(new Error(`no heavy-run place: benchlock ended with status ${status} before it gave one`));
      });
    });
  }
}
