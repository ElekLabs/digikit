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
}

/** What the runner says about one module on one device. */
export interface Declaration {
  module: string;
  device: string;
  kind: 'effect' | 'machine';
  playsSamples: boolean;
  parameters: Parameter[];
  /** The module's folder in this repository, where its test files are; absent for a module from elsewhere. */
  folder?: string;
  /** Why the module could not be declared. It then has no parameters, and its own tests cannot be made. */
  error?: string;
}

export interface Module extends Omit<Declaration, 'module' | 'folder' | 'parameters' | 'error'> {
  id: string;
  parameters: Parameter[];
  /** The parameter with this name, as declared or as on the screen; any case. */
  parameter(name: string): Parameter;
}

export function moduleOf(declared: Declaration): Module {
  const { module, folder: _folder, error: _error, ...rest } = declared;
  return {
    ...rest,
    id: module,
    parameter(name) {
      const same = (other?: string) => other?.toLowerCase() === name.toLowerCase();
      const found = declared.parameters.find((p) => same(p.name) || same(p.short));
      if (!found)
        throw new Error(
          `${module} has no parameter ${JSON.stringify(name)}. It has ${declared.parameters.map((p) => p.short ?? p.name).join(', ')}.`,
        );
      return found;
    },
  };
}
