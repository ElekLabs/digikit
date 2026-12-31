// The owner of what an update keeps on the card: the record, the staged package and the old files (update-state.ts says which paths and which
// moves). Everything is on the card, so any Workbench and the command line can go on with an update or take the way back. It needs only what the
// flashed core does without a system package: LIST, READ, writes, DELETE and RENAME.
import { fileHashHex, storeSpace, type DkInfoFull, type DkSession } from '@digi/dk-session';
import { listModules, listPorts, listServices, readStoreFile } from '../modules/card-store.ts';
import { SYSTEM_PACKAGE_PATH } from '../runtime/system-package.ts';
import { freeText } from '../transfer/transfer-core.ts';
import {
  cleanupMoves,
  keepMoves,
  RECORD_PATH,
  STAGED_PACKAGE,
  swapMoves,
  unkeepMoves,
  type Begun,
  type Card,
  type Move,
} from './update-state.ts';

export function createUpdateRecord(session: DkSession) {
  async function card(): Promise<Card> {
    return new Map((await session.list()).map((e) => [e.path, e.hash]));
  }

  async function read(): Promise<Begun | undefined> {
    if (!(await card()).has(RECORD_PATH)) return undefined;
    return JSON.parse(new TextDecoder().decode(await readStoreFile(session, RECORD_PATH))) as Begun;
  }

  async function run(moves: readonly Move[]): Promise<void> {
    for (const move of moves)
      if ('delete' in move) await session.delete(move.delete);
      else await session.rename(move.rename, move.to);
  }

  const write = (begun: Begun) => session.put(RECORD_PATH, new TextEncoder().encode(JSON.stringify(begun)));

  return {
    card,
    read,
    run,
    /** Put back each file that was kept and not yet replaced. */
    async unkeep(): Promise<void> {
      const begun = await read();
      if (begun) await run(unkeepMoves(begun, await card()));
    },
    /**
     * Before the card files at `paths` are replaced by an update to the package `to`: write the record, then keep the old files. A record that is
     * there keeps its `from`. Without one, `from` is the card's package when the device runs it (`runs`); else there is nothing to come back to.
     */
    async keep(to: string, paths: readonly string[], runs: boolean): Promise<void> {
      const held = await read();
      const now = await card();
      const from = held?.from ?? (runs ? now.get(SYSTEM_PACKAGE_PATH) : undefined);
      if (from === undefined || from === to) return;
      await write({ from, to, files: [...new Set([...(held?.files ?? []), ...paths])] });
      await run(keepMoves(paths, now));
    },
    /** Upload the new package beside the live one; nothing is sent when it is there already. */
    async stage(bytes: Uint8Array, onProgress?: (sent: number, total: number) => void): Promise<void> {
      if ((await card()).get(STAGED_PACKAGE) !== fileHashHex(bytes))
        await session.put(STAGED_PACKAGE, bytes, onProgress);
    },
    async verifyStaged(bytes: Uint8Array): Promise<void> {
      if ((await session.verify(STAGED_PACKAGE)) !== fileHashHex(bytes))
        throw new Error(`Verification failed for ${STAGED_PACKAGE}.`);
    },
    /** The staged package to the live path. */
    async swap(): Promise<void> {
      await run(swapMoves(await read(), await card()));
    },
    /**
     * Before anything is written: the card holds the old and the new files side by side. The new card files are not known yet, so the room asked
     * for is that of the files that are there, with a quarter for growth.
     */
    async requireRoom(info: DkInfoFull, bytes: Uint8Array): Promise<void> {
      const held = [
        ...(await listModules(session, info)),
        ...(await listServices(session, info)),
        ...(await listPorts(session, info)),
      ];
      const need = bytes.length + Math.ceil(held.reduce((n, f) => n + f.size, 0) * 1.25);
      const { free } = await storeSpace(session, info);
      if (need > free)
        throw new Error(`Not enough card space. ${freeText(need - free)} more is necessary. Nothing was changed.`);
    },
    /** Remove the old files and the record: the update is complete, or the way back is. */
    async clear(): Promise<void> {
      await run(cleanupMoves(await card()));
    },
  };
}
export type UpdateRecord = ReturnType<typeof createUpdateRecord>;
