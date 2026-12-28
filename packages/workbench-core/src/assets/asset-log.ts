// The Log lines of the background asset build (`asset-status.ts`): one when a group starts building, one when it ends with how long it took, and
// one when it fails (with the log to read) or is found not built (with the command that builds it).
import type { JobLogger } from '../jobs/jobs.ts';
import { ASSET_TEXT, type AssetGroup, type AssetStatus } from './asset-status.ts';

const took = (ms: number) => {
  const s = Math.round(ms / 1000);
  return s < 60 ? `${s} s` : `${Math.floor(s / 60)} min ${s % 60} s`;
};

export function logAssetBuilds(
  assets: Pick<AssetStatus, 'onChange'>,
  log: JobLogger,
  now: () => number = () => performance.now(),
) {
  /** When each build that runs was first seen. */
  const began = new Map<AssetGroup, number>();
  assets.onChange((group, next) => {
    const { name, failed, missing, build } = ASSET_TEXT[group];
    const line = (level: 'info' | 'warn' | 'error', text: string, detail?: string) =>
      log({ group: 'library', level, text, ...(detail !== undefined && { detail }) });
    const at = began.get(group);
    began.delete(group);
    if (next.state === 'building') {
      began.set(group, now());
      line('info', `${name} build started`);
    } else if (next.state === 'failed') line('error', failed, `See ${next.log}`);
    else if (next.state === 'missing') line('warn', `${missing}. Run \`${build}\`.`);
    else if (at !== undefined) line('info', `${name} build finished in ${took(now() - at)}`);
  });
}
