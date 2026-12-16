import { armViewObserver, type DkSession, type RuntimeEvent } from '@digi/dk-session';
import type { Clock } from '@digi/dk-session';
import { viewClassOf } from '../boot-window.ts';
import type { Device } from '../firmware-inputs.ts';

/** What `RuntimeViews` needs of the session: the observer's calls (`DkSession`). */
type ViewDk = Pick<DkSession, 'info' | 'viewObserver' | 'setViewObserver'> & { clock: Clock };

/**
 * The view observer of a test runtime, and the named views of its device (`[ui.views]` of the device file). A wait for a view (`{ view: 'settings' }` of `Ui`) ends on the
 * firmware's VIEW_CHANGED to that class; the observer is armed before the input that causes it (`arm`, idempotent: a restart that dropped it arms it again), so the
 * event is never missed. Needs digikit/debug on the card; without it `arm` throws before a key is sent.
 */
export class RuntimeViews {
  private readonly dk: ViewDk;
  private readonly device: Device;

  constructor(dk: ViewDk, device: Device) {
    this.dk = dk;
    this.device = device;
  }

  /** The class of the named view of this device; a name the device file lacks throws. */
  classOf(name: string): number {
    return viewClassOf(this.device, name);
  }

  /** Arms the observer if it is not armed; returns the generation of its events. */
  async arm(): Promise<number> {
    return (await armViewObserver(this.dk, { reuse: true })).generation;
  }

  /** The VIEW_CHANGED of observer generation `generation` into the view `name` (the object changed: a new view of that class on top). */
  matchView(name: string, generation: number): (e: RuntimeEvent) => boolean {
    const classId = this.classOf(name);
    return (e) => {
      const [oldView, view, , cls, gen] = e.args as [number, number, number, number, number];
      return gen === generation && cls === classId && view !== oldView;
    };
  }
}
