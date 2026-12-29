// Which function an address of running code is in, and so which page shows it. The firmware index answers; this
// owns the rules that need no question, asks once for the addresses wanted in one turn, and keeps the answers.
import type { CodeAddress } from '@digi/dk-session/code-address';
import type { FirmwareAddress, FirmwareCpu, FirmwareLocated } from '@digi/workbench-core/host/firmware-index.ts';

export interface FunctionAt {
  release: string;
  function: FirmwareLocated;
}

export interface LocatorDeps {
  /** The firmware index of the host; none where it has none. */
  locate?(release: string, addresses: FirmwareAddress[]): Promise<(FirmwareLocated | null)[]>;
  /** Changes when the user chose other database files. */
  revision?(): number;
}

export type FunctionLocator = ReturnType<typeof createFunctionLocator>;

interface Question {
  address: FirmwareAddress;
  answer(found: FirmwareLocated | null): void;
  fail(): void;
}

/** The processors that have a database: the peer's program has none. */
const DATABASE_CPU: Partial<Record<CodeAddress['cpu'], FirmwareCpu>> = { cf: 'coldfire', sharc: 'sharc' };

export function createFunctionLocator(deps: LocatorDeps) {
  const answers = new Map<string, Promise<FunctionAt | undefined>>();
  const waiting = new Map<string, Question[]>();
  let revision = deps.revision?.();

  function send(release: string) {
    const questions = waiting.get(release) ?? [];
    waiting.delete(release);
    deps.locate!(
      release,
      questions.map((q) => q.address),
    ).then(
      (found) => questions.forEach((q, i) => q.answer(found[i] ?? null)),
      () => questions.forEach((q) => q.fail()),
    );
  }

  return {
    /** The function that holds it, or none: no database has it, or it is code that no database holds. */
    find(code: CodeAddress): Promise<FunctionAt | undefined> {
      const cpu = DATABASE_CPU[code.cpu];
      const release = code.release;
      if (!deps.locate || !cpu || !release || code.module) return Promise.resolve(undefined);
      if (revision !== deps.revision?.()) {
        revision = deps.revision?.();
        answers.clear();
      }
      const address = { cpu, address: code.addr, ret: !!code.ret };
      const key = `${release} ${cpu} ${code.addr} ${address.ret}`;
      const known = answers.get(key);
      if (known) return known;
      const answer = new Promise<FunctionAt | undefined>((resolve) => {
        let queue = waiting.get(release);
        if (!queue) {
          queue = [];
          waiting.set(release, queue);
          queueMicrotask(() => send(release));
        }
        queue.push({
          address,
          answer: (found) => resolve(found ? { release, function: found } : undefined),
          fail: () => {
            // asked again the next time
            answers.delete(key);
            resolve(undefined);
          },
        });
      });
      answers.set(key, answer);
      return answer;
    },
    /** Ask again from now on: a database was built or chosen. */
    forget: () => answers.clear(),
  };
}
