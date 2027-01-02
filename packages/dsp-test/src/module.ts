// The module under test as a test file sees it, made from what the runner declares of it.

/** A parameter as the module declares it. */
export interface Parameter {
  name: string;
  /** The name on the device's screen, where it differs. */
  short?: string;
  min: number;
  max: number;
  default: number;
  /** A choice: it moves in steps. */
  stepped: boolean;
  pitch: boolean;
  /** It is on the TUNE knob of the device, so a step of it is a semitone. */
  stockTune?: boolean;
}

/** The voice that plays a machine on the device. */
export interface Voice {
  channels: 1 | 2;
  /** Blocks that the voice puts out before the first block of a note. */
  delay: number;
}

/** What the runner says about one module on one device. */
export interface Declaration {
  module: string;
  device: string;
  kind: 'effect' | 'machine';
  playsSamples: boolean;
  parameters: Parameter[];
  /** Of a machine. */
  voice?: Voice;
  /** The instructions a block of one voice that a machine claims in its module.toml for the device. */
  voiceCost?: number;
  /** The module's folder in this repository, where its test files are; absent for a module from elsewhere. */
  folder?: string;
  /** Why the module could not be declared. It then has no parameters, and its own tests cannot be made. */
  error?: string;
}

export interface Module extends Omit<Declaration, 'module' | 'folder' | 'parameters' | 'error' | 'voice'> {
  id: string;
  /** An effect has both channels and no delay. */
  voice: Voice;
  parameters: Parameter[];
  /** The parameter with this name, as declared or as on the screen; any case. */
  parameter(name: string): Parameter;
}

export function moduleOf(declared: Declaration): Module {
  const { module, folder: _folder, error: _error, voice, ...rest } = declared;
  return {
    ...rest,
    voice: voice ?? { channels: 2, delay: 0 },
    id: module,
    parameter(name) {
      // the TUNE of the device is listed with a mark, a test file names it as the screen does
      const plain = (text?: string) => text?.replace(/ \(stock\)$/, '').toLowerCase();
      const same = (other?: string) => plain(other) === plain(name);
      const found = declared.parameters.find((p) => same(p.name) || same(p.short));
      if (!found)
        throw new Error(
          `${module} has no parameter ${JSON.stringify(name)}. It has ${declared.parameters.map((p) => p.short ?? p.name).join(', ')}.`,
        );
      return found;
    },
  };
}
