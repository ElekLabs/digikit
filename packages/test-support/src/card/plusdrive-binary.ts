import { plusdrivePath } from '../../../workbench-core/src/node/card-image.ts';
import { repoRoot } from '../firmware-inputs.ts';

/** The plusdrive CLI: `DIGI_PLUSDRIVE` (a lane that built its own), else the shared build. */
export function plusdriveBinary(): string {
  return plusdrivePath(repoRoot());
}
