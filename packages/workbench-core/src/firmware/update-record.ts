// The owner of what an update keeps on the card: the record, the staged package, the old files and the saved ones. update-state.ts holds the rules;
// this reads the card, writes the record and does the moves. Everything is on the card, so any Workbench can go on with an update or take the way
// back. It needs only what the flashed core does without a system package: LIST, READ, writes, DELETE and RENAME.
import { fileHashHex, hasCap, isFolderEntry, storeSpace, type DkInfoFull, type DkSession } from '@digi/dk-session';
import { isDamagedRead, readStoreFile } from '../card/read.ts';
import { listModules, listPorts, listServices } from '../card/paths.ts';
import { freeText } from '../modules/backend.ts';
import { isSaved, type Card, type Move } from './card-moves.ts';
import {
  beginRecord,
  cleanupMoves,
  healMoves,
  isUpdateFolder,
  keepStep,
  placed,
  RECORD_PATH,
  STAGED_PACKAGE,
  stageMoves,
  swapMoves,
  takenPlaces,
  wroteRecord,
  type Begun,
  type Running,
  updateOpen,
} from './update-state.ts';

export function createUpdateRecord(session: DkSession) {
  const saved: string[] = [];

  /** The files of the card. A folder with nothing in it is an entry too, which the rules do not see. */
  async function card(): Promise<Map<string, string>> {
    return new Map((await session.list()).flatMap((e) => (isFolderEntry(e) ? [] : [[e.path, e.hash] as const])));
  }

  async function read(): Promise<Begun | undefined> {
    if (!(await card()).has(RECORD_PATH)) return undefined;
    return JSON.parse(new TextDecoder().decode(await readStoreFile(session, RECORD_PATH))) as Begun;
  }

  const write = (begun: Begun) => session.put(RECORD_PATH, new TextEncoder().encode(JSON.stringify(begun)));

  async function run(moves: readonly Move[]): Promise<void> {
    for (const move of moves)
      if ('delete' in move) await session.delete(move.delete);
      else {
        await session.rename(move.rename, move.to);
        if (isSaved(move.to)) saved.push(move.to);
      }
  }

  /** The listing, with each file that a delete counts on read back from the card. */
  async function verified(): Promise<Card> {
    const now = await card();
    if (!hasCap(await session.info(), 'VERIFY')) return now;
    for (const path of takenPlaces(now))
      try {
        now.set(path, await session.verify(path));
      } catch (e) {
        if (!isDamagedRead(e)) throw e;
        now.delete(path);
      }
    return now;
  }

  async function change(rule: (begun: Begun, now: Card) => Begun): Promise<void> {
    const begun = await read();
    if (begun) await write(rule(begun, await card()));
  }

  return {
    card,
    read,
    run,
    /** The names of the files that were saved and not deleted, so far. */
    saved: (): readonly string[] => saved,
    /** Put each kept file back whose place is empty. Before anything else is done with an update. */
    async heal(): Promise<void> {
      await run(healMoves(await card()));
    },
    /** Write the record of an update to the package `to`, before its first change of the card. */
    async begin(to: string, running: Running): Promise<Begun> {
      const begun = beginRecord(await read(), to, await card(), running);
      await write(begun);
      return begun;
    },
    /** Keep the old files at `paths`: the record first, then the renames. */
    async keep(paths: readonly string[]): Promise<void> {
      const step = keepStep((await read())!, paths, await card());
      await write(step.begun);
      await run(step.moves);
    },
    /** The card step ended: what it wrote is the update's, and what stands at each path takes the old file's place. */
    wrote: (written: readonly string[]) => change((begun, now) => wroteRecord(begun, written, now)),
    /** A restart for the package of the record is asked now. */
    tried: () => change((begun) => ({ ...begun, tried: begun.to })),
    /** Upload the new package beside the live one; nothing is sent when it is there already. */
    async stage(bytes: Uint8Array, onProgress?: (sent: number, total: number) => void): Promise<void> {
      await run(stageMoves((await read())!, await card()));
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
     * Before an update writes its first file: the card holds the old and the new files side by side. The new card files are not known yet, so the
     * room asked for is that of the files that are there, with a quarter for growth. An update that goes on has most of them; each write asks for
     * its own room.
     */
    async requireRoom(info: DkInfoFull, bytes: Uint8Array): Promise<void> {
      if ((await read())?.to === fileHashHex(bytes)) return;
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
    /**
     * Remove the old files and the record: the update is complete, the way back is, or the user keeps what is there. A move leaves the folder that it
     * empties; those go too, and the record goes last. `keep`: the user keeps what is on the card, so it takes the places of the old files.
     */
    async clear({ keep = false } = {}): Promise<void> {
      const begun = await read();
      if (!begun) return;
      const now = await verified();
      await run(cleanupMoves(keep ? placed(begun, now) : begun, now));
      for (const e of await session.list())
        if (isFolderEntry(e) && isUpdateFolder(e.path)) await session.delete(e.path);
      await session.delete(RECORD_PATH);
    },
  };
}
export type UpdateRecord = ReturnType<typeof createUpdateRecord>;

/** The answer to `mayReplace` of everyone who writes card files and is not an update's own step. */
export const mayReplaceFiles =
  (session: DkSession) =>
  async (info: DkInfoFull): Promise<boolean> => {
    const files = await session.list(hasCap(info, 'FOLDERS') ? RECORD_PATH : undefined);
    return !updateOpen(new Map(files.map((e) => [e.path, e.hash])));
  };

/** For a person: the files that were not deleted. */
export const savedLines = (record: UpdateRecord): string[] =>
  record.saved().length ? [`Not deleted, now on the card as: ${record.saved().join(', ')}.`] : [];
