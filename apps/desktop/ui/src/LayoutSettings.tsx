// Settings › Layout: the two View commands (view-commands.ts) as buttons, for every platform (macOS has them in the View menu as well).
import { viewCommands } from './view-commands';

export default function LayoutSettings(props: { use(): void; reset(): void }) {
  return (
    <section id="settings-layout" aria-label="Layout">
      <h3>Layout</h3>
      <p class="note">Each workspace saves its dock and inspector. New workspaces start with the default layout.</p>
      <div class="acts">
        <button type="button" class="tb" onClick={props.use}>
          {viewCommands['use-layout-default'].label}
        </button>
        <button type="button" class="tb" onClick={props.reset}>
          {viewCommands['reset-layout'].label}
        </button>
      </div>
    </section>
  );
}
