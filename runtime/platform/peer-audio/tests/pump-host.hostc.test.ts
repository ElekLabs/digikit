import { execFileSync } from "node:child_process";
import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { expect, test } from "vitest";

const directory = import.meta.dirname;

test("the block interrupt posts the queued sample chunks to the mailbox one for each peer answer, and the task's commands wait only for their own entry's chunks", () => {
  const build = mkdtempSync(join(tmpdir(), "peer-audio-pump-host-"));
  try {
    const binary = join(build, "pump-host");
    execFileSync(
      "cc",
      [
        "-std=c11",
        "-Wall",
        "-Wextra",
        "-Werror",
        "-I",
        join(directory, "../../../../sdk/include"),
        "-I",
        join(directory, "../../../../ports/bindings/include"),
        join(directory, "pump-host.c"),
        join(directory, "../src/main/transport.c"),
        join(directory, "../src/main/pump.c"),
        join(directory, "../src/main/peer_link.c"),
        join(directory, "../src/main/peer_heartbeat.c"),
        "-o",
        binary,
      ],
    );
    expect(() => execFileSync(binary, { timeout: 120_000 })).not.toThrow();
  } finally {
    rmSync(build, { recursive: true, force: true });
  }
});
