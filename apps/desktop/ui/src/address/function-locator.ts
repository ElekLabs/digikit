// Which function an address of running code is in, and so which page shows it. The firmware index answers; the
// FunctionLocator owns the rules that need no question, asks once for the addresses wanted in one turn, and keeps
// the answers. Resolving reads its generation and the databases' revision, so that whoever resolves inside an
// effect resolves again when a database was built or another file chosen.
import { createSignal } from 'solid-js';
import type { CodeAddress } from '@digi/dk-session/code-address';
import type {
  FirmwareAddress,
  FirmwareCpu,
  FirmwareLocated,
  FirmwareLocation,
} from '@digi/workbench-core/host/firmware-index.ts';

export interface FunctionAt {
  release: string;
  function: FirmwareLocated;
}

/**
 * Where the resolution of one address stands. `not-asked`: nothing to ask (no firmware index or release, or code
 * that no database holds), or the question did not get through.
 */
export type Resolution =
  | { state: 'not-asked' }
  | { state: 'asking' }
  | { state: 'found'; at: FunctionAt }
  | { state: 'unknown' }
  | { state: 'no-database' };

export const NOT_ASKED: Resolution = { state: 'not-asked' };
const ASKING: Resolution = { state: 'asking' };

export interface LocatorDeps {
  /** The firmware index of the host; none where it has none. */
  locate?(release: string, addresses: FirmwareAddress[]): Promise<FirmwareLocation[]>;
  /** Changes when the user chose other database files; reactive. */
  revision?(): number;
}

export type FunctionLocator = ReturnType<typeof createFunctionLocator>;

interface Question {
  address: FirmwareAddress;
  settle(answer: Resolution): void;
}

/** The processors that have a database: the peer's program has none. */
const DATABASE_CPU: Partial<Record<CodeAddress['cpu'], FirmwareCpu>> = { cf: 'coldfire', sharc: 'sharc' };

function resolution(release: string, answer: FirmwareLocation | undefined): Resolution {
  if (!answer) return NOT_ASKED;
  if (answer.state !== 'found') return { state: answer.state };
  const { state, ...found } = answer;
  return { state, at: { release, function: found } };
}

export function createFunctionLocator(deps: LocatorDeps) {
  const answers = new Map<string, Promise<Resolution>>();
  const waiting = new Map<string, Question[]>();
  const [generation, setGeneration] = createSignal(0);
  let answered = '';

  function send(release: string) {
    const questions = waiting.get(release) ?? [];
    waiting.delete(release);
    deps.locate!(
      release,
      questions.map((q) => q.address),
    ).then(
      (found) => questions.forEach((q, i) => q.settle(resolution(release, found[i]))),
      () => questions.forEach((q) => q.settle(NOT_ASKED)),
    );
  }

  function ask(release: string, address: FirmwareAddress): Promise<Resolution> {
    return new Promise((settle) => {
      let queue = waiting.get(release);
      if (!queue) {
        queue = [];
        waiting.set(release, queue);
        queueMicrotask(() => send(release));
      }
      queue.push({ address, settle });
    });
  }

  return {
    /** Tells `show` where the resolution of `code` stands: at once, and again when the answer comes. */
    resolve(code: CodeAddress, show: (resolution: Resolution) => void): void {
      const cpu = DATABASE_CPU[code.cpu];
      const release = code.release;
      if (!deps.locate || !cpu || !release || code.module) return show(NOT_ASKED);
      // the answers kept are those of one generation of one choice of databases
      const databases = `${generation()} ${deps.revision?.()}`;
      if (databases !== answered) {
        answered = databases;
        answers.clear();
      }
      const address = { cpu, address: code.addr, ret: !!code.ret };
      const key = `${release} ${cpu} ${code.addr} ${address.ret}`;
      let answer = answers.get(key);
      if (!answer) {
        const asked = ask(release, address);
        answers.set(key, asked);
        // a question that did not get through is asked again the next time
        void asked.then(({ state }) => state === 'not-asked' && answers.get(key) === asked && answers.delete(key));
        answer = asked;
      }
      show(ASKING);
      void answer.then(show);
    },
    /** A database was built: what was answered before no longer holds. */
    forget: () => void setGeneration((count) => count + 1),
  };
}
