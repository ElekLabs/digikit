import {
  armViewObserver,
  type DkSession,
  type FirmwareView,
  type RuntimeEvent,
  type RuntimeEvents,
} from '@digi/dk-session';
import type { Clock } from '@digi/dk-session';
import { viewClassOf } from '../boot-window.ts';
import type { Device } from '../firmware-inputs.ts';
import type { Until } from './ui.ts';

/** What `RuntimeViews` needs of the session: the observer's calls (`DkSession`). */
type ViewDk = Pick<DkSession, 'info' | 'viewObserver' | 'setViewObserver'> & { clock: Clock };

/** An armed view observer (`withViewObserver`): the generation of its VIEW_CHANGED events and the top view now. */
export interface ViewWatch {
  readonly generation: number;
  current(): Promise<FirmwareView>;
}

/** The watch of an armed observer of generation `generation`. */
export function viewWatch(dk: Pick<DkSession, 'viewObserver'>, generation: number): ViewWatch {
  return {
    generation,
    async current() {
      const snapshot = (await dk.viewObserver())?.snapshot;
      if (!snapshot) throw new Error('the view observer has no snapshot');
      return snapshot;
    },
  };
}

/**
 * The view observer of a test runtime, and the named views of its device (`[ui.views]` of the device file). A wait for a view (`{ view: 'settings' }` of `Ui`) ends on the
 * firmware's VIEW_CHANGED to that class; the observer is armed before the input that causes it (`arm`, idempotent: a restart that dropped it arms it again), so the
 * event is never missed. A runtime without digikit/debug on the card has no observer (`loaded`): `Ui` then reads the top view of the stack from guest memory.
 */
export class RuntimeViews {
  private readonly dk: ViewDk;
  private readonly device: Device;
  private readonly listening: () => Promise<RuntimeEvents>;

  /** `listening`: the runtime's events, listening (the test's own `rt.listen()` cursor if it has one, else a new one). */
  constructor(dk: ViewDk, device: Device, listening: () => Promise<RuntimeEvents>) {
    this.dk = dk;
    this.device = device;
    this.listening = listening;
  }

  /** The events the VIEW_CHANGED of the observer arrive on. */
  events(): Promise<RuntimeEvents> {
    return this.listening();
  }

  /** The class of the named view of this device; a name the device file lacks throws. */
  classOf(name: string): number {
    return viewClassOf(this.device, name);
  }

  /** Is digikit/debug on the card now (its log is there): the observer exists only then. */
  async loaded(): Promise<boolean> {
    return Boolean((await this.dk.info()).log_sink);
  }

  /** Arms the observer if it is not armed; returns the generation of its events. */
  async arm(): Promise<number> {
    await this.listening(); // the log is read from here on before the observer is on, so no event of the next input is missed
    return (await armViewObserver(this.dk, { reuse: true })).generation;
  }

  /** The armed observer (armed here if it is not): its generation and, authoritatively, the top view now (the observer's snapshot). */
  async watch(): Promise<ViewWatch> {
    return viewWatch(this.dk, await this.arm());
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

/** VIEW_CHANGED of this watch's generation whose arguments (old view, view, old class, class) satisfy `match`. */
export function viewChanged(
  watch: Pick<ViewWatch, 'generation'>,
  match: (a: { oldView: number; view: number; oldClass: number; classId: number }) => boolean = () => true,
  withinMs = 5000,
): Until {
  return {
    event: 'VIEW_CHANGED',
    withinMs,
    match: (e: RuntimeEvent) => {
      const [oldView, view, oldClass, classId, generation] = e.args as [number, number, number, number, number];
      return generation === watch.generation && match({ oldView, view, oldClass, classId });
    },
  };
}
