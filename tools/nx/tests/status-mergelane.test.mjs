// The lane of the merge-slot holder (tools/nx/status/mergelane.mjs): by the PR's head branch, else by name or session.
import { describe, expect, it } from 'vitest';
import { headRefCache, mergeLane, parseWorktreeBranches } from '../status/mergelane.mjs';

const worktrees = [
  { path: '/r/digitakt2', branch: 'main' },
  { path: '/r/lanes/wb-compiler', branch: 'tools/wb-compiler' },
  { path: '/r/lanes/other', branch: 'tools/other' },
];
const held = (extra = {}) => ({ state: 'held', holder: 'digitakt2-1b', pr: 910, ...extra });

describe('merge gate lane', () => {
  it('uses the branch of merge-slot.json, else the PR head branch, over a misleading holder name', () => {
    expect(mergeLane({ mergeSlot: held({ branch: 'tools/wb-compiler' }), worktrees })).toBe('/r/lanes/wb-compiler');
    expect(mergeLane({ mergeSlot: held(), worktrees, headRef: 'tools/other' })).toBe('/r/lanes/other');
  });
  it('falls back to the holder as a lane name, then as a session pid', () => {
    expect(mergeLane({ mergeSlot: held({ holder: 'other' }), worktrees })).toBe('/r/lanes/other');
    const sessions = [{ pid: 77, lane: '/r/digitakt2', lanes: ['/r/lanes/wb-compiler'] }];
    expect(mergeLane({ mergeSlot: held({ holder: '77' }), worktrees, sessions })).toBe('/r/lanes/wb-compiler');
    expect(mergeLane({ mergeSlot: held(), worktrees, sessions })).toBeUndefined();
    expect(mergeLane({ mergeSlot: { state: 'free' }, worktrees })).toBeUndefined();
  });
  it('parses worktree branches and caches the PR lookup for ten minutes', () => {
    expect(
      parseWorktreeBranches('worktree /r/a\nHEAD x\nbranch refs/heads/feat/a\n\nworktree /r/b\nHEAD y\ndetached\n'),
    ).toEqual([
      { path: '/r/a', branch: 'feat/a' },
      { path: '/r/b', branch: undefined },
    ]);
    let t = 0;
    let calls = 0;
    const head = headRefCache(
      () => ((calls += 1), 'b'),
      600_000,
      () => t,
    );
    head(1);
    t = 599_000;
    head(1);
    expect(calls).toBe(1);
    t = 601_000;
    head(1);
    expect(calls).toBe(2);
  });
});
