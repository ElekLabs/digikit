import type { SavedWorkspace, WorkspaceDocument } from '@digi/workbench-core/host/workspace.ts';
import { expect, test, vi } from 'vitest';
import { createWorkspaceDocument } from '../src/workspace-document';
import { withName } from '../src/workspace-edits';
import { createWorkspaceSaver, type SaveRequest } from '../src/workspace-saver';

const base: WorkspaceDocument = {
  schema: 'dk.workspace/3',
  id: 'w',
  name: 'W',
  device: 'model-a',
  target: 'hardware',
  hardware: { port: 'A' },
  attachments: [],
};

/** A saver on a fake host whose writes the test finishes by hand. */
function setup() {
  const document = createWorkspaceDocument();
  document.open({ root: '/w', document: base });
  const writes: {
    root: string;
    doc: WorkspaceDocument;
    request: SaveRequest;
    finish: () => void;
    fail: (e: Error) => void;
  }[] = [];
  const write = vi.fn(
    (root: string, doc: WorkspaceDocument, request: SaveRequest) =>
      new Promise<SavedWorkspace>((resolve, reject) =>
        writes.push({ root, doc, request, finish: () => resolve({ root, document: doc }), fail: reject }),
      ),
  );
  return { document, write, writes, saver: createWorkspaceSaver({ document, write }) };
}
const rename = (document: ReturnType<typeof createWorkspaceDocument>, name: string) =>
  document.edit((doc) => withName(doc, name));
const settle = () => new Promise((resolve) => setTimeout(resolve, 0));

test('one save runs at a time, and requests made meanwhile collapse into one follow-up of the latest document', async () => {
  const { saver, document, write, writes } = setup();
  rename(document, 'One');
  const first = saver.save({ card: false, resume: false });
  await settle();
  expect(write).toHaveBeenCalledTimes(1);
  rename(document, 'Two');
  const second = saver.save({ card: true, resume: false });
  rename(document, 'Three');
  const third = saver.save({ card: false, resume: true });
  await settle();
  expect(write, 'nothing starts while the first runs').toHaveBeenCalledTimes(1);
  writes[0]!.finish();
  await settle();
  expect(write).toHaveBeenCalledTimes(2);
  expect(writes[1]!.doc.name).toBe('Three');
  expect(writes[1]!.request, 'the follow-up asks for what the requests asked for').toEqual({
    card: true,
    resume: true,
  });
  writes[1]!.finish();
  await Promise.all([first, second, third]);
  expect(write).toHaveBeenCalledTimes(2);
  expect(document.changed()).toBe(false);
  // idle again: the next save starts at once
  void saver.save({ card: false, resume: false });
  await settle();
  expect(write).toHaveBeenCalledTimes(3);
});

test('a failed save keeps the document changed, drops the waiting request and lets the next save run', async () => {
  const { saver, document, writes } = setup();
  rename(document, 'One');
  const failed = saver.save({ card: false, resume: false });
  const joined = saver.save({ card: false, resume: false });
  await settle();
  writes[0]!.fail(new Error('disk full'));
  await expect(failed).rejects.toThrow('disk full');
  await expect(joined).rejects.toThrow('disk full');
  expect(document.changed()).toBe(true);
  expect(writes).toHaveLength(1);
  const retry = saver.save({ card: false, resume: false });
  await settle();
  expect(writes).toHaveLength(2);
  writes[1]!.finish();
  await retry;
  expect(document.changed()).toBe(false);
});

test('an edit made while a save runs stays changed after it', async () => {
  const { saver, document, writes } = setup();
  rename(document, 'One');
  const running = saver.save({ card: false, resume: false });
  await settle();
  rename(document, 'Two');
  writes[0]!.finish();
  await running;
  expect(document.current()?.name).toBe('Two');
  expect(document.changed()).toBe(true);
});

test('Save As waits for a running save, copies the latest document, and later saves go to the copy', async () => {
  const { saver, document, write, writes } = setup();
  rename(document, 'One');
  const running = saver.save({ card: false, resume: false });
  await settle();
  rename(document, 'Two');
  const create = vi.fn(async (doc: WorkspaceDocument | undefined, root: string | undefined) => ({
    root: '/copy',
    document: { ...doc!, id: 'copy', name: `${doc!.name} Copy` },
    from: root,
  }));
  const copy = saver.saveAs(create);
  await settle();
  expect(create, 'the copy waits for the save').not.toHaveBeenCalled();
  writes[0]!.finish();
  await running;
  const created = await copy;
  expect(create).toHaveBeenCalledWith(expect.objectContaining({ name: 'Two' }), '/w');
  expect(created?.root).toBe('/copy');
  expect(document.root()).toBe('/copy');
  expect(document.changed()).toBe(false);
  void saver.save({ card: false, resume: false });
  await settle();
  expect(write).toHaveBeenLastCalledWith('/copy', expect.objectContaining({ id: 'copy' }), expect.anything());
  // a cancelled Save As changes nothing
  writes[1]!.finish();
  expect(await saver.saveAs(async () => undefined)).toBeUndefined();
  expect(document.root()).toBe('/copy');
});
