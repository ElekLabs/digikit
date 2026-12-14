import { describe, expect, it, vi } from 'vitest';
import type { WorkspaceDocument } from '@digi/workbench-core/host/workspace.ts';
import { createWorkspaceCard } from '../src/session/target/workspace-card';

const doc = {} as WorkspaceDocument;

function setup(digests: Record<string, string> = {}) {
  const host = {
    mount: vi.fn(async (_root: string, _doc: WorkspaceDocument, _fw?: string) => ({
      card: 'card-1',
      firmwarePath: '/fw.syx',
    })),
    release: vi.fn(async (_card: string) => {}),
    preserve: vi.fn(async () => {}),
    digest: vi.fn(async (card: string) => digests[card] ?? 'd0'),
  };
  return { host, card: createWorkspaceCard({ host }) };
}

describe('WorkspaceCard', () => {
  it('holds a mounted card as starting, then as the workspace card once it runs', async () => {
    const { host, card } = setup();
    const mounted = await host.mount('/ws', doc, undefined);
    expect(host.mount).toHaveBeenCalledWith('/ws', doc, undefined);
    card.begin(mounted);
    expect(card.active()).toBe(true);
    expect(card.mount()).toBeUndefined();
    expect(card.held()).toBe('card-1');
    await card.hold('card-1', { runtime: true, dsp: false });
    card.endStart();
    expect(card.mount()).toBe('card-1');
    expect(card.choices()).toEqual({ card: 'card-1', runtime: true, dsp: false });
  });

  it('takes the baseline when the card runs, and reports a change against it', async () => {
    const digests: Record<string, string> = { c: 'a' };
    const { card } = setup(digests);
    await card.hold('c', { runtime: true, dsp: true });
    expect(await card.changed(undefined)).toBeUndefined();
    digests.c = 'b';
    expect(await card.changed(undefined)).toBe('b');
    // a checkpoint replaces the baseline as the reference
    expect(await card.changed('b')).toBeUndefined();
  });

  it('forgets the card and its baseline on release', async () => {
    const { host, card } = setup();
    await card.hold('c', { runtime: true, dsp: true });
    const gone = card.forget();
    expect(gone).toBe('c');
    await host.release(gone!);
    expect(host.release).toHaveBeenCalledWith('c');
    expect(card.loaded()).toBe(false);
    expect(await card.changed(undefined)).toBeUndefined();
  });

  it('lets go of a card mounted for a start that never began', async () => {
    const { host, card } = setup();
    card.begin(await host.mount('/ws', doc, undefined));
    await card.releasePending();
    expect(host.release).toHaveBeenCalledWith('card-1');
    expect(card.active()).toBe(false);
  });

  it("keeps a launcher emulator without a card, and a reload changes only a card's choices", async () => {
    const { card } = setup();
    card.holdLauncher({ runtime: false, dsp: false });
    card.choose({ runtime: true, dsp: true });
    expect(card.running()).toEqual({ card: undefined, runtime: false, dsp: false });
    expect(card.loaded()).toBe(true);
    expect(card.active()).toBe(false);
  });

  it('records the choices a reload booted a running card with', async () => {
    const { card } = setup();
    await card.hold('c', { runtime: false, dsp: false });
    card.choose({ runtime: true, dsp: true });
    expect(card.running()).toEqual({ card: 'c', runtime: true, dsp: true });
    expect(card.choices()).toEqual({ card: 'c', runtime: true, dsp: true });
  });

  it('records nothing when a detach ended the reload', async () => {
    const { card } = setup();
    await card.hold('c', { runtime: false, dsp: false });
    card.forget();
    card.choose({ runtime: true, dsp: true });
    expect(card.running()).toBeUndefined();
    expect(card.loaded()).toBe(false);
  });
});
