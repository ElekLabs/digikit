import { C_SANITIZE_FLAGS } from "@digi/test-support/c-harness";
import { execFileSync } from "node:child_process";
import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { expect, test } from "vitest";

const directory = import.meta.dirname;
const root = join(directory, "../../../../..");
const peerAudio = join(root, "runtime/platform/peer-audio");

test("a store sample published into SHOT's pool is audible through the real peer frame code once SHOT is bound, and the frame word of SMP and a takeover by the pool owner keeps it", () => {
  const build = mkdtempSync(join(tmpdir(), "shot-peer-frame-"));
  try {
    const binary = join(build, "peer-frame-host");
    execFileSync(
      "cc",
      [
        "-std=c11",
        "-fno-strict-aliasing",
        "-Wall",
        "-Wextra",
        "-Werror",
        ...C_SANITIZE_FLAGS,
        "-DPEER_AUDIO_HOST_TEST",
        "-I",
        join(root, "sdk/include"),
        "-I",
        join(root, "ports/bindings/include"),
        "-I",
        join(directory, "../src"),
        join(directory, "peer-frame-host.c"),
        join(peerAudio, "src/peer/frame.c"),
        join(peerAudio, "src/main/transport.c"),
        join(peerAudio, "src/main/pump.c"),
        join(peerAudio, "src/main/peer_link.c"),
        join(peerAudio, "src/main/peer_heartbeat.c"),
        join(directory, "../src/voice/peer/shot.c"),
        "-lm",
        "-o",
        binary,
      ],
    );
    expect(() => execFileSync(binary, { timeout: 120_000 })).not.toThrow();
  } finally {
    rmSync(build, { recursive: true, force: true });
  }
});
