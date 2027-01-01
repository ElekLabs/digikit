// The owner of what an update keeps on the card: the record, the staged package, the old files and the saved ones. update-state.ts holds the rules;
// this reads the card, writes the record and does the moves. Everything is on the card, so any Workbench can go on with an update or take the way
// back. It needs only what the flashed core does without a system package: LIST, READ, writes, DELETE and RENAME.
import {
  DkError,
  fileHashHex,
  hasCap,
  isFolderEntry,
  storeSpace,
  type DkInfoFull,
  type DkSession,
} from '@digi/dk-session';
import { listModules, listPorts, listServices, MODULES_FOLDER } from '../card/paths.ts';
import { readRecord } from '../card/kept-update.ts';
import { isDamagedRead } from '../card/read.ts';
import { freeText } from '../modules/backend.ts';
import { isSaved, type Card, type Move } from './card-moves.ts';
import { followMoves } from './followed-moves.ts';
import {
  ALL_FOLDERS,
  BACK_PATH,
  BEFORE_PATH,
  beginRecord,
  cleanupMoves,
  hasWayBack,
  healMoves,
  isKept,
  isUpdateFolder,
  keepStep,
  oldFolder,
  placed,
  RECORD_PATH,
  reopenMoves,
  replaces,
  STAGED_FOLDER,
  STAGED_PACKAGE,
  stagedRecord,
  stageMoves,
  standing,
  swapMoves,
  takenPlaces,
  wroteRecord,
  type Begun,
  type Running,
} from './update-state.ts';

export function createUpdateRecord(session: DkSession) {
  const saved: string[] = [];

  /** The files of the card. A folder with nothing in it is an entry too, which the rules do not see. */
  async function card(): Promise<Map<string, string>> {
    return new Map((await session.list()).flatMap((e) => (isFolderEntry(e) ? [] : [[e.path, e.hash] as const])));
  }

  /** The record, with the moves since the update followed. */
  async function read(): Promise<Begun | undefined> {
    const now = await card();
    const held = await readRecord(session, now);
    return held && followMoves(held, now).begun;
  }

  /** The kept old files to where their modules are now. Renames only. */
  async function follow(): Promise<void> {
    const begun = await read();
    if (begun) await run(followMoves(begun, await card()).renames);
  }

  /** `before` and `back` are not written: the names of the files say them. */
  const put = (path: string, begun: Begun) =>
    session.put(path, new TextEncoder().encode(JSON.stringify({ ...begun, before: undefined, back: undefined })));
  const write = async (begun: Begun) => {
    await put(RECORD_PATH, begun);
    await drop(BACK_PATH);
  };

  const drop = async (path: string) => {
    if ((await card()).has(path)) await session.delete(path);
  };

  async function run(moves: readonly Move[]): Promise<void> {
    for (const move of moves)
      if ('delete' in move) await session.delete(move.delete);
      else {
        await session.rename(move.rename, move.to);
        if (isSaved(move.to)) saved.push(move.to);
      }
  }

  /** The listing, with each file that a delete counts on read back from the card. */
  async function verified(folders: readonly string[]): Promise<Card> {
    const now = await card();
    if (!hasCap(await session.info(), 'VERIFY')) return now;
    for (const path of takenPlaces(now, folders))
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

  /** A move never makes a folder go: those of an update that are empty go here. */
  async function dropFolders(): Promise<void> {
    for (const e of await session.list()) if (isFolderEntry(e) && isUpdateFolder(e.path)) await session.delete(e.path);
  }

  /** Write the record of an update to `to`, before its first change of the card. */
  async function begin(to: string, running: Running): Promise<Begun> {
    const held = await read();
    if (held && !replaces(held, to, await card(), running)) {
      await follow();
      await run(reopenMoves(held, await card()));
    }
    const begun = beginRecord(held, to, await card(), running);
    if (begun.before) await put(BEFORE_PATH, begun.before);
    await write(begun);
    return begun;
  }

  /** Remove the old files of the complete update that this one takes the place of. What stands at each path now takes the old file's place. */
  async function dropBefore(): Promise<void> {
    const begun = await read();
    if (!begun?.before) return;
    const folders = [oldFolder(begun.before)];
    const now = await verified(folders);
    await run(cleanupMoves(placed(begun.before, now), now, folders));
    await dropFolders();
    await session.delete(BEFORE_PATH);
  }

  /** The complete update that the newer one was to take the place of is the state again: only deletes and renames. */
  async function abandon(): Promise<void> {
    const begun = (await read())!;
    const folders = [oldFolder(begun), STAGED_FOLDER];
    const now = await verified(folders);
    await run(cleanupMoves(begun, now, folders));
    await dropFolders();
    await drop(RECORD_PATH);
    await drop(BACK_PATH);
    await session.rename(BEFORE_PATH, RECORD_PATH);
  }

  /**
   * Remove all old files and the record: the way back is done, or the user keeps what is there. The record goes last. `keep`: the user keeps what
   * is on the card, so it takes the places of the old files.
   */
  async function clear({ keep = false } = {}): Promise<void> {
    await dropBefore();
    const begun = await read();
    if (!begun) return;
    const now = await verified(ALL_FOLDERS);
    await run(cleanupMoves(keep ? placed(begun, now) : begun, now));
    await dropFolders();
    // a copy that a stop left goes first: alone it would be read as the update
    await drop(BEFORE_PATH);
    await drop(RECORD_PATH);
    await drop(BACK_PATH);
  }

  return {
    card,
    read,
    run,
    begin,
    dropBefore,
    clear,
    abandon,
    /** The names of the files that were saved and not deleted, so far. */
    saved: (): readonly string[] => saved,
    /**
     * Before anything else is done with an update: one that has changed nothing gives way to the complete one it was to replace, and each kept file
     * whose place is empty goes back.
     */
    async heal(): Promise<void> {
      const held = await read();
      const stands = standing(held, await card());
      // a way back that took no step is taken back by a rename; a newer update that changed nothing is taken away
      if (held?.back && !stands?.back) await session.rename(BACK_PATH, RECORD_PATH);
      else if (stands !== held) await abandon();
      await run(healMoves(await read(), await card()));
    },
    /**
     * The way back begins: the old files follow the modules that digikit moved, modules deleted since are saved, so that they do not come back,
     * and the record of a complete update says that it has begun. Renames only.
     */
    async goingBack(): Promise<void> {
      await follow();
      const begun = await read();
      if (!begun || !isKept(begun)) return;
      await run(reopenMoves(begun, await card(), (path) => path.startsWith(MODULES_FOLDER)));
      await drop(BACK_PATH);
      await session.rename(RECORD_PATH, BACK_PATH);
    },
    /** The new package runs and the modules loaded. The old files are kept, unless there is nothing to go back to. */
    async complete(): Promise<void> {
      const begun = await read();
      if (!begun || isKept(begun)) return;
      if (!hasWayBack(begun, await card())) return clear();
      await dropBefore();
      const { tried: _, ...done } = (await read())!;
      // on a full card the update stays open, and a later run completes it
      await write({ ...done, complete: true }).catch((e: unknown) => {
        if (!(e instanceof DkError && e.status === 'E_FULL')) throw e;
      });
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
    /**
     * Upload the new package beside the live one; nothing is sent when it is there already. A complete update stays as it is: it is replaced only
     * when a card file changes (`begin`).
     */
    async stage(
      bytes: Uint8Array,
      running: Running,
      onProgress?: (sent: number, total: number) => void,
    ): Promise<void> {
      const to = fileHashHex(bytes);
      const held = await read();
      if (held && isKept(held)) await write(stagedRecord(held, to));
      else await begin(to, running);
      await run(stageMoves((await read())!, to, await card()));
      if ((await card()).get(STAGED_PACKAGE) !== to) await session.put(STAGED_PACKAGE, bytes, onProgress);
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
      const held = await read();
      if (held?.to === fileHashHex(bytes)) return;
      const files = [
        ...(await listModules(session, info)),
        ...(await listServices(session, info)),
        ...(await listPorts(session, info)),
      ];
      const need = bytes.length + Math.ceil(files.reduce((n, f) => n + f.size, 0) * 1.25);
      const { free } = await storeSpace(session, info);
      if (need <= free) return;
      const room = held && isKept(held) ? ' Remove Old Files gives more room.' : '';
      throw new Error(`Not enough card space. ${freeText(need - free)} more is necessary. Nothing was changed.${room}`);
    },
  };
}
export type UpdateRecord = ReturnType<typeof createUpdateRecord>;

/** For a person: the files that were not deleted. */
export const savedLines = (record: UpdateRecord): string[] =>
  record.saved().length ? [`Not deleted, now on the card as: ${record.saved().join(', ')}.`] : [];
