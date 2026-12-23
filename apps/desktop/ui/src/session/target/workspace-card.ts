// The card of the open workspace's emulator, and the one owner of its state: the card mounted for a start that has not booted, the card the
// emulator runs with the choices it booted with, and the baseline digest of that card. The emulator target changes them only through these
// methods, and everything outside the target reads them through the target's own accessors.
import { createSignal } from 'solid-js';
import type { WorkspaceHost } from '@digi/workbench-core/host/workspace.ts';

/** A card that was mounted for a start. */
export interface Mounted {
  card: string;
  /** Where the workspace's firmware file is now (it may have moved). */
  firmwarePath: string;
}

/**
 * What the emulator booted with. `card`: the workspace's working card, from the first boot's success on until it is cleared; none for an emulator the
 * launcher loaded (adopted), which loads its file again with the app's choices and none of a card's. `runtime`, `dsp`: the choices it booted
 * with (a changed choice drops the image pin at the next load).
 */
export interface BootedWith {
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
  const [bootedWith, setBootedWith] = createSignal<BootedWith>();
  /** The digest of the live card when its workspace started: what "unchanged" means while no checkpoint exists yet. */
  let baseline: string | undefined;

  /** A card whose start ended without running is let go, quietly. */
  const drop = (card: string) => host.release(card).catch(() => {});

  return {
    /** The working card the emulator runs, from the first boot's success on. */
    mount,
    starting,
    /** The card (if any) and the runtime and DSP choices the emulator booted with: what a reload compares; not whether it runs. */
    bootedWith,
    /** The card holds something to let go of: it runs or it starts. */
    active: () => !!mount() || !!starting(),
    /** The card a write captures: the mounted one, or the one that starts (its first checkpoint is written before it is the workspace's card). */
    held: () => mount() ?? starting()?.card,
    /** The choices the mounted card booted with; none while no card runs. */
    choices: () => (mount() ? bootedWith() : undefined),

    /** The card is mounted and about to boot. */
    begin: (mounted: Mounted) => setStarting({ card: mounted.card, firmwarePath: mounted.firmwarePath }),
    /** The start is over, whatever came of it. */
    endStart: () => setStarting(undefined),

    /** The emulator runs `card` with these choices: its baseline is the digest it has now. */
    hold(card: string, choices: { runtime: boolean; dsp: boolean }): Promise<void> {
      setBootedWith({ card, ...choices });
      setMount(card);
      return host.digest(card).then(
        (digest) => void (baseline = digest),
        () => void (baseline = undefined),
      );
    },
    /** The emulator the launcher loaded runs with these choices and has no card. */
    holdLauncher: (choices: { runtime: boolean; dsp: boolean }) => setBootedWith({ card: undefined, ...choices }),
    /** A reload booted the running card with other choices; a detach that ended the reload left no card, so nothing is recorded. */
    choose: (choices: { runtime: boolean; dsp: boolean }) => {
      const current = bootedWith();
      if (current?.card !== undefined) setBootedWith({ card: current.card, ...choices });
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
        await drop(pending.card);
      }
    },
    drop,
    /** Let go of `card`: the host refuses it while an emulator holds it, and the refusal is the caller's. */
    release: (card: string) => host.release(card),
    /** The card no longer runs: the state is forgotten. Returns the card to release, when there was one. */
    forget(): string | undefined {
      const card = mount();
      setMount(undefined);
      setBootedWith(undefined);
      baseline = undefined;
      return card;
    },
  };
}

export type WorkspaceCard = ReturnType<typeof createWorkspaceCard>;
