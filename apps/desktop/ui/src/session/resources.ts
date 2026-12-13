// What a command, a run and another owner's job hold: the resources the session orders them by. Two of them wait for one another when one holds
// what the other holds or reads; two that only read the same resource do not. The queue and the planner's admission read nothing else of a command.
//
// - `document`: which workspace is open. Only a leave replaces it; every other command reads it, so a pure edit runs beside anything but a leave
//   that has not committed.
// - `card`: the workspace's card and its mount.
// - `selection`: the app's selected target and the document's target field.
// - `library`: the app's library, which an import or a module build changes.
// - `target:emulator`, `target:device`: a target's own life: the emulator session (a boot, a reload, a stop) and the device connection.

export type TargetId = 'emulator' | 'device';
export type Resource = 'document' | 'card' | 'selection' | 'library' | `target:${TargetId}`;

/** What a holder needs: `holds` is taken for itself alone, `reads` only needs that nobody else holds it. */
export interface Claims {
  holds: readonly Resource[];
  reads: readonly Resource[];
}

export const EMULATOR: Resource = 'target:emulator';
export const DEVICE: Resource = 'target:device';

/** Every resource: what a switch of the app's target, and a leave that replaces the workspace, take. */
export const EVERYTHING: readonly Resource[] = ['document', 'card', 'selection', 'library', EMULATOR, DEVICE];

/** The claims of a holder that takes `holds` and reads `reads`. */
export const claims = (holds: readonly Resource[], reads: readonly Resource[] = []): Claims => ({ holds, reads });

/** What a run holds while its boot step runs: the emulator's own life, and nothing else of the workspace. */
export const BOOTING: Claims = claims([EMULATOR], ['document']);

const meets = (a: readonly Resource[], b: readonly Resource[]) => a.some((resource) => b.includes(resource));

/** The two cannot hold their resources at once. */
export const clash = (a: Claims, b: Claims): boolean =>
  meets(a.holds, b.holds) || meets(a.holds, b.reads) || meets(a.reads, b.holds);

/** The claims of a job of the target `id` that the app has selected: it keeps the library, the selection and that target. */
export const targetJob = (id: TargetId): Claims => claims(['library', 'selection', `target:${id}`], ['document']);

/** A job of the emulator group (a load, a reload, a rebuild) holds the emulator's life. */
export const EMULATOR_JOB: Claims = claims([EMULATOR]);
/** A job of the library group, and a span recording, hold the library. */
export const LIBRARY_JOB: Claims = claims(['library']);
/** A switch of the app's target settles everything. */
export const SWITCHING: Claims = claims(EVERYTHING);

/** `held` holds `resource`. */
export const takes = (held: Claims, resource: Resource): boolean => held.holds.includes(resource);

/** The two hold and read the same resources: events with the same claims are the same kind of thing to the queue, and only the newest of them waits. */
export const sameClaims = (a: Claims, b: Claims): boolean =>
  [a.holds, a.reads].every((list, index) => {
    const other = index === 0 ? b.holds : b.reads;
    return list.length === other.length && list.every((resource) => other.includes(resource));
  });
