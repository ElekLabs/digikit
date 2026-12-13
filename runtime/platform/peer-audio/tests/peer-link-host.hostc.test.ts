import { execFileSync } from "node:child_process";
import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { expect, test } from "vitest";

const directory = import.meta.dirname;

test("PeerLink moves through offline, booting, running, lost and recovering, fences epochs, watches the heartbeat and bounds the wait", () => {
  const build = mkdtempSync(join(tmpdir(), "peer-audio-peer-link-host-"));
  try {
    const binary = join(build, "peer-link-host");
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
        join(directory, "peer-link-host.c"),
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
