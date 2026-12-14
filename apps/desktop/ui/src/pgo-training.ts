// The "train PGO" action of a development run: it runs the one trainer (`wb pgo train`) through the Host and says what happens next.
import type { PgoHost, PgoTrainTarget } from '@digi/workbench-core/host/host.ts';

export interface PgoTraining {
  ok: boolean;
  /** What to tell the user. */
  message: string;
}

/** The running app keeps the build it started with; the profile applies to the next build, which `mise run wb` makes. */
export const TRAINED_NOTE = 'The running app keeps its old build. Restart `mise run wb` to build with the new profile.';

export async function trainPgo(
  host: PgoHost,
  target: PgoTrainTarget,
  onLine: (line: string) => void,
): Promise<PgoTraining> {
  try {
    const status = await host.train(target, onLine);
    return status === 0
      ? { ok: true, message: `Trained the ${target} PGO profile. ${TRAINED_NOTE}` }
      : { ok: false, message: `Training the ${target} PGO profile failed (exit ${status}); see its output.` };
  } catch (error) {
    return { ok: false, message: error instanceof Error ? error.message : String(error) };
  }
}
