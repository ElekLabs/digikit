import { execFileSync } from "node:child_process";
import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { expect, test } from "vitest";

const directory = import.meta.dirname;

test("the MAIN drain of the peer events gives each step and record once, gates on the listener and restarts with a new boot", () => {
  const build = mkdtempSync(join(tmpdir(), "peer-events-host-"));
  try {
    const binary = join(build, "events-host");
    execFileSync("cc", [
      "-std=c11",
      "-Wall",
      "-Wextra",
      "-Werror",
      "-I",
      join(directory, "../../../../sdk/include"),
      join(directory, "events-host.c"),
      join(directory, "../src/main/events.c"),
      "-o",
      binary,
    ]);
    expect(() => execFileSync(binary, { timeout: 60_000 })).not.toThrow();
  } finally {
    rmSync(build, { recursive: true, force: true });
  }
});
