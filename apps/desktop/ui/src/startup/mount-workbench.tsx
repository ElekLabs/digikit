import { markStartup } from './startup-timing';
import { createAnalyzerWorkers } from '../workers';
import { createAppearance } from '../appearance';
import { ErrorBoundary, Show, createResource } from 'solid-js';
import { render } from 'solid-js/web';
import '@fontsource-variable/archivo/wdth.css';
import '@fontsource/jetbrains-mono/400.css';
import '@fontsource/jetbrains-mono/500.css';
import '@digi/workbench-core/ui/styles/site.css';
import '@digi/workbench-core/ui/styles/themes/slate.css';
import '@digi/workbench-core/ui/styles/palettes/amber.css';
import '@digi/workbench-core/ui/styles/palettes/violet.css';
import '@digi/workbench-core/ui/styles/palettes/soft-amber.css';
import '@digi/workbench-core/ui/styles/palettes/soft-coral.css';
import '@digi/workbench-core/ui/styles/palettes/soft-clay.css';
import '@digi/workbench-core/ui/styles/palettes/soft-rose.css';
import '@digi/workbench-core/ui/styles/palettes/soft-lilac.css';
import '@digi/workbench-core/ui/styles/palettes/soft-lavender.css';
import '@digi/workbench-core/ui/styles/palettes/soft-sky.css';
import '@digi/workbench-core/ui/styles/palettes/soft-sea.css';
import '@digi/workbench-core/ui/styles/palettes/soft-sage.css';
import '@digi/workbench-core/ui/styles/palettes/soft-steel.css';
import '@digi/workbench-core/ui/styles/palettes/fog.css';
import '@digi/workbench-core/ui/styles/palettes/sage.css';
import '@digi/workbench-core/ui/styles/palettes/lavender.css';
import '@digi/workbench-core/ui/styles/palettes/peach.css';
import '@digi/workbench-core/ui/styles/palettes/tide.css';
import '@digi/workbench-core/ui/styles/palettes/graphite.css';
import '@digi/workbench-core/ui/styles/palettes/phosphor.css';
import '@digi/workbench-core/ui/styles/palettes/solder.css';
import '@digi/workbench-core/ui/styles/palettes/copper.css';
import '@digi/workbench-core/ui/styles/palettes/signal.css';
import '@digi/workbench-core/ui/styles/palettes/oled.css';
import '@digi/workbench-core/ui/styles/palettes/midnight.css';
import '@digi/workbench-core/ui/styles/palettes/mint.css';
import '@digi/workbench-core/ui/styles/palettes/rose.css';
import '@digi/workbench-core/ui/styles/palettes/sand.css';
import '@digi/workbench-core/ui/styles/palettes/lime.css';
import '@digi/workbench-core/ui/styles/palettes/tangerine.css';
import '../console.css';
import '../native/native.css';
import '../notices/tooltip.css';
import WorkbenchShell, { type WorkbenchShellOptions } from '../WorkbenchShell';
import type { DesktopApps } from '../desktop-app';
import type { Host } from '@digi/workbench-core/host/host.ts';
import type { WorkbenchEnvironment } from './workbench-environment';
import { installNativeFeel } from '../native/native';
import { installTooltips } from '../notices/tooltip';
import AppProvider from '@digi/workbench-core/ui/transfer/AppProvider.tsx';

/**
 * Mounts at once and resolves the environment (the edition is asked of the host first, so nothing boots before the lists are known)
 * behind a loading screen, which shows only until the environment is ready and never again. A failed or silent edition call does not stop the app: it runs as the user edition and the environment carries the
 * failure (the `editionFailure` option of the shell) for an error notice. Any other startup failure shows its error in the window with Reload.
 */
export function mountWorkbench(createEnvironment: () => Promise<WorkbenchEnvironment>) {
  const container = document.getElementById('app')!;
  // the page's own first paint (index.html) is the loading screen: it stays in place until the app replaces it
  const loading = container.querySelector('.boot') ?? loadingScreen();
  container.replaceChildren();
  render(() => {
    const [environment] = createResource(createEnvironment);
    return (
      <ErrorBoundary fallback={(error) => <StartupError error={error} />}>
        <Show when={environment()} keyed fallback={loading}>
          {({ host, apps, options }) => <Booted host={host} apps={apps} options={options} />}
        </Show>
      </ErrorBoundary>
    );
  }, container);
  // the page's early catcher (index.html) stands down: from here a failure shows in the error boundary, then in the app's Log
  (window as { dkBootDone?: () => void }).dkBootDone?.();
  // a reload of this window shows no logo (index.html)
  try {
    sessionStorage.setItem('dk.started', '1');
  } catch {
    // no storage: a reload looks like a first start
  }
}

/** The loading screen when the page brought none of its own. */
function loadingScreen(): Element {
  return (
    <div class="boot" data-testid="boot-screen" role="status" aria-label="Starting digikit">
      <span class="boot-mark">Starting…</span>
    </div>
  ) as Element;
}

function StartupError(props: { error: unknown }) {
  const text = () => (props.error instanceof Error ? (props.error.stack ?? props.error.message) : String(props.error));
  return (
    <div class="boot">
      <pre role="alert" class="boot-error">
        {`Workbench could not start.\n\n${text()}`}
      </pre>
      <div class="boot-actions">
        <button type="button" onClick={() => void navigator.clipboard?.writeText(text())}>
          Copy
        </button>
        <button type="button" onClick={() => location.reload()}>
          Reload
        </button>
      </div>
    </div>
  );
}

function Booted(props: { host: Host; apps: DesktopApps; options?: WorkbenchShellOptions }) {
  markStartup('dk:env');
  const analyzerWorkers = createAnalyzerWorkers();
  const appearance = createAppearance(props.apps.app.storage, document.documentElement);
  installNativeFeel();
  installTooltips();
  return (
    <AppProvider app={props.apps.app} firmware={props.apps.firmware}>
      <WorkbenchShell
        {...props.options}
        appearance={appearance}
        host={props.host}
        analyzerWorkers={analyzerWorkers}
        tools={props.apps}
      />
    </AppProvider>
  );
}
