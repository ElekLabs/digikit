// The card of the open workspace's emulator, and the one owner of its state: the card mounted for a start that has not booted, the card the
// emulator runs with the choices it booted with, and the baseline digest of that card. The emulator target changes them only through these
// methods, and everything outside the target reads them through the target's own accessors.
import { createSignal } from 'solid-js';
import type { WorkspaceDocument, WorkspaceHost } from '@digi/workbench-core/host/workspace.ts';

/** A card that was mounted for a start. */
export interface Mounted {
  card: string;
  /** Where the workspace's firmware file is now (it may have moved). */
  firmwarePath: string;
}

/**
 * What the emulator runs. `card`: the workspace's working card, from the first boot's success on until it is cleared; none for an emulator the
 * launcher loaded (adopted), which loads its file again with the app's choices and none of a card's. `runtime`, `dsp`: the choices it booted
 * with (a changed choice drops the image pin at the next load).
 */
export interface Running {
  card: string | undefined;
  runtime: boolean;
  dsp: boolean;
}

export interface WorkspaceCardDeps {
  host: Pick<WorkspaceHost, 'mount' | 'release' | 'digest' | 'preserve'>;
}

export function createWorkspaceCard({ host }: WorkspaceCardDeps) {
  const [mount, setMount] = createSignal<string>();
  const [starting, setStarting] = createSignal<Mounted>();
  const [running, setRunning] = createSignal<Running>();
  /** The digest of the live card when its workspace started: what "unchanged" means while no checkpoint exists yet. */
  let baseline: string | undefined;

  return {
    /** The working card the emulator runs, from the first boot's success on. */
    mount,
    starting,
    running,
    /** The card holds something to let go of: it runs or it starts. */
    active: () => !!mount() || !!starting(),
    /** The card a write captures: the mounted one, or the one that starts (its first checkpoint is written before it is the workspace's card). */
    held: () => mount() ?? starting()?.card,
    /** The choices the mounted card booted with; none while no card runs. */
    choices: () => (mount() ? running() : undefined),
    /** The emulator runs something: a card, or the launcher's file. */
    loaded: () => !!mount() || !!running(),

    /** Build the working card from the document: its pin and its checkpoint, on the firmware `replacement` when given. */
    build: (root: string, document: WorkspaceDocument, replacement?: string): Promise<Mounted> =>
      host.mount(root, document, replacement),
    /** The card is mounted and about to boot. */
    begin: (mounted: Mounted) => setStarting({ card: mounted.card, firmwarePath: mounted.firmwarePath }),
    /** The start is over, whatever came of it. */
    endStart: () => setStarting(undefined),

    /** The emulator runs `card` with these choices: its baseline is the digest it has now. */
    hold(card: string, choices: { runtime: boolean; dsp: boolean }): Promise<void> {
      setRunning({ card, ...choices });
      setMount(card);
      return host.digest(card).then(
        (digest) => void (baseline = digest),
        () => void (baseline = undefined),
      );
    },
    /** The emulator the launcher loaded runs with these choices and has no card. */
    holdLauncher: (choices: { runtime: boolean; dsp: boolean }) => setRunning({ card: undefined, ...choices }),
    /** A reload booted `card` with other choices. */
    choose: (card: string | undefined, choices: { runtime: boolean; dsp: boolean }) => {
      if (card !== undefined) setRunning({ card, ...choices });
    },

    /** The card against the last checkpoint, or the baseline while none exists: the digest when it differs. */
    async changed(checkpoint: string | null | undefined): Promise<string | undefined> {
      const card = mount();
      if (!card) return undefined;
      const digest = await host.digest(card);
      return digest !== (checkpoint ?? baseline) ? digest : undefined;
    },
    /** The card's own state is kept for the next write of the running card. */
    async preserve() {
      const card = mount();
      if (card) await host.preserve(card);
    },

    /** A card that was mounted for a start that never began is let go. */
    async releasePending() {
      const pending = starting();
      if (pending) {
        setStarting(undefined);
        await host.release(pending.card).catch(() => {});
      }
    },
    /** A card whose start ended without running is let go, quietly. */
    drop: (card: string) => host.release(card).catch(() => {}),
    /** The card no longer runs: the state is forgotten. Returns the card to release, when there was one. */
    forget(): string | undefined {
      const card = mount();
      setMount(undefined);
      setRunning(undefined);
      baseline = undefined;
      return card;
    },
    /** Release a card that was forgotten. */
    release: (card: string) => host.release(card),
  };
}

export type WorkspaceCard = ReturnType<typeof createWorkspaceCard>;
