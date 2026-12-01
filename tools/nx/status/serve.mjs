// `mise run status -- --serve [--port N]`: the sampler over the real collectors, and the server on 127.0.0.1.
import { readLanes } from '../gate-history/lanes.mjs';
import { headRefCache, mergeLane } from './mergelane.mjs';
import { readMergeSlot } from './mergeslot.mjs';
import { Sampler, TICK_MS } from './sampler.mjs';
import { createHandler, listen } from './server.mjs';
import { takeSnapshot } from './snapshot.mjs';
import { SampleStore } from './store.mjs';
import { collectDeps, ghHeadRef, listWorktreeBranches, realIo } from './system.mjs';

export const startServe = async ({ port } = {}) => {
  const first = await collectDeps(0, { lsof: false });
  let cwds = {};
  let extra = {};
  const headRef = headRefCache(ghHeadRef);
  const sampler = new Sampler({
    store: new SampleStore(first.statusDir),
    readLanes: (worktrees, since) => readLanes(worktrees, since),
    collect: async (heavy) => {
      const deps = await collectDeps(500, { cwds, extra, lsof: heavy });
      cwds = deps.cwds;
      extra = deps.extra;
      const snapshot = takeSnapshot(deps);
      const slot = readMergeSlot({ io: realIo, commonDir: deps.commonDir });
      const lane =
        slot.state === 'held'
          ? mergeLane({
              mergeSlot: slot,
              worktrees: listWorktreeBranches(),
              sessions: snapshot.sessions,
              headRef: slot.branch || !slot.pr ? undefined : headRef(slot.pr),
            })
          : undefined;
      return {
        snapshot,
        mergeSlot: { ...slot, lane },
        worktrees: deps.worktrees,
      };
    },
  });
  sampler.restore();
  await sampler.tick();
  const { port: bound } = await listen(createHandler({ sampler }), port);
  const loop = async () => {
    const started = Date.now();
    try {
      await sampler.tick();
    } catch (error) {
      console.error(`status: sample failed: ${error.message}`);
    }
    setTimeout(loop, Math.max(0, TICK_MS - (Date.now() - started)));
  };
  setTimeout(loop, TICK_MS);
  console.log(`digikit status dashboard: http://127.0.0.1:${bound}/  (samples in ${first.statusDir}; Ctrl-C stops)`);
};
