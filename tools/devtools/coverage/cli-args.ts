// The command line of the coverage tools: flags, options and repeated options, each taken out of the list as it is read.
export class CliArgs {
  readonly rest: string[];

  constructor(argv: string[]) {
    this.rest = [...argv];
  }

  flag(name: string): boolean {
    const i = this.rest.indexOf(name);
    if (i >= 0) this.rest.splice(i, 1);
    return i >= 0;
  }

  option(name: string, fallback: string): string {
    const i = this.rest.indexOf(name);
    return i < 0 ? fallback : this.rest.splice(i, 2)[1]!;
  }

  options(name: string): string[] {
    const found: string[] = [];
    for (let i = this.rest.indexOf(name); i >= 0; i = this.rest.indexOf(name)) found.push(this.rest.splice(i, 2)[1]!);
    return found;
  }

  /** `name A B C`: the values up to the next `--` option, for each time the name occurs. */
  list(name: string): string[] {
    const found: string[] = [];
    for (let i = this.rest.indexOf(name); i >= 0; i = this.rest.indexOf(name)) {
      this.rest.splice(i, 1);
      while (this.rest[i] && !this.rest[i]!.startsWith('--')) found.push(this.rest.splice(i, 1)[0]!);
    }
    return found;
  }
}
