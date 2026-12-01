import { mountWorkbench } from './mount-workbench';
import { createWorkbenchEnvironment } from './workbench-environment';

/** A failed start shows its error in the window: a blank window tells nothing. */
function showStartupError(error: unknown) {
  const box = document.createElement('pre');
  box.setAttribute('role', 'alert');
  box.style.cssText = 'margin:1rem;white-space:pre-wrap;font:14px monospace;color:#c00';
  box.textContent = `Workbench could not start.\n\n${error instanceof Error ? (error.stack ?? error.message) : String(error)}`;
  document.body.replaceChildren(box);
}

createWorkbenchEnvironment()
  .then(({ host, apps, options }) => mountWorkbench(host, apps, options))
  .catch(showStartupError);
