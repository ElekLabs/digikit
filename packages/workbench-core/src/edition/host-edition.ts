// The edition of a running app: the host says which one runs (`Host.edition()`), asked once at start. Until it answers the user edition
// shows (no defaults), so nothing is installed by mistake.
import { createSignal } from 'solid-js';
import type { Host } from '../host/host.ts';
import { createEdition, type Edition, type EditionKind, type SupportsDevice } from './edition.ts';

export function hostEdition(host: Pick<Host, 'edition'>, supports: SupportsDevice): Edition {
  const [kind, setKind] = createSignal<EditionKind>('user');
  void host.edition().then(
    (e) => setKind(e.kind),
    () => {},
  );
  return createEdition(kind, supports);
}
