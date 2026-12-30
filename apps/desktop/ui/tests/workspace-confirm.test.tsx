// @vitest-environment happy-dom
// The workspace's question (WorkspaceConfirm.tsx): an answer that says what staying keeps is the default button.
import { createComponent } from 'solid-js';
import { render } from 'solid-js/web';
import { expect, test } from 'vitest';
import WorkspaceConfirm from '../src/workspace/WorkspaceConfirm';
import { createWorkspaceConfirm } from '../src/workspace/workspace-confirm';

test('a question with a stay answer focuses it, and it answers as Cancel', async () => {
  const confirm = createWorkspaceConfirm();
  const root = document.createElement('div');
  document.body.append(root);
  const dispose = render(() => createComponent(WorkspaceConfirm, { confirm }), root);
  const answer = confirm.ask('Being sent.', 'Quit', undefined, 'Keep Sending');
  await Promise.resolve();
  expect(document.activeElement?.textContent).toBe('Keep Sending');
  (document.activeElement as HTMLButtonElement).click();
  expect(await answer).toBe(false);
  dispose();
  root.remove();
});
