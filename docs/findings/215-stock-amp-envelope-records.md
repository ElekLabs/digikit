# 215: the stock amp envelope's records of a voice, per device (DT2 1.17, DN2 1.12, ST 1.42)

Read for a voice-ending feature of SHOT that is parked (branch `parked/loop-end-amp-fade`, commit 3086cf33b6; plan [syntakt-pages](../plans/syntakt-pages.md)). Marks: **[D]** read once or observed once in the emulator (the three observe logs of that session, kept outside the repository), **[O]** open. No second reader checked these against image bytes, so nothing here is **[V]**. Emulator observations only; no real-device run.

## Why

A looping SHOT voice never returns done, so the voice host has no reason to end it. The stock engines keep an amp envelope per voice that releases and fades; a voice whose envelope has been released and has faded below a floor could be ended, which saves the render cost of a silent loop.

**Stock keeps rendering every voice.** The stock engines do not end a voice when its envelope has faded: the stock DT2 playhead keeps moving on a silent loop (seen on a real Digitakt II). Ending the voice would therefore be our rule on top of stock, not a copy of it.

## Records

| | DT2 1.17 | DN2 1.12 (and 1.11) | ST 1.42 |
| --- | --- | --- | --- |
| CPU | SHARC | SHARC | the peer ColdFire |
| Base address | 0x24e8cc (engine pointer word 0x2412c8 plus 0xd604; anchor `dsp.voice.value.amp_record_base`, source word 0x28382c80) **[D]** | 0x2547a0 (pointer 0x241298 plus 0x13508; source word 0x28382944; same on 1.11) **[D]** | 0x800049e0 in the peer's RAM (`PeerAmp`, ports/fw/peer.toml) **[D]** |
| Voices | 32 | 16 | 8 |
| Stride | 44 bytes (11 words) | 44 bytes (11 words) | 12 bytes (3 words) |
| Phase | word 7 | word 7 | word 0 (u32) |
| Gain | word 10, float32, -1.0 full, magnitude falling to 0 | word 10, same | word 2, negative Q31 (0x80000000 full, 0 silent) |
| Other | | | word 1 the hold counter |
| Phases seen | 3, 4, 5 | 1, 2, 4, 5 | 0, 1, 2 (release not seen) |

The stock amp function on the peer (FUN_4000168e) runs after the voice host in the same interrupt, so the host reads the state the previous block left **[D]**. The SHARC values were found as the engine pointer that the stock code loads, plus a fixed offset, which is why the parked branch states them as values with a relocation rule and not as addresses.

Phase numbers: the peer's header names 0 hold, 1 decay or sustain, 2 attack, 4 release, 5 declick, 6 kill **[D]**. On the SHARC devices the observed phases fit the same reading: gain -1.0 in phase 3 (6 samples on DT2), a fall to 0 in phase 4 (the release, or a decay to 0), 0 in phase 5. DN2 also showed phase 1 (gain -0.99 to -0.79) and phase 2 (-0.36). The ST log shows phases 0, 1 and 2 only with the gain at full, because its voice was held; a release was not captured there **[O]**.

## Observed rates (emulator, phase 4, a log sample every 3.79 ms emulated)

- DT2: the gain falls from -1.757e-2 to -1.749e-2 over one sample, about 0.46 % per 3.79 ms (a time constant near 0.8 s at that level), and was still -8.1e-4 about 17 s later **[D]**. The release is slow near the end, so a fixed "faded" floor decides how soon a voice ends.
- DN2: about 5.3 % per 3.79 ms (a time constant near 70 ms); the gain reaches 1e-35 and does not become exactly 0 within the log, so only a floor (the branch used -96 dB, one constant in `devgen.rs`, a float32 on the SHARC devices and a Q31 on the peer) ends it **[D]**.
- ST: not measured (see above) **[O]**.

## Open points

- The ST release phase and its rate; the phases 6 (kill) and 5 (declick) as an ending signal.
- AHD and the default amp mode of the Syntakt: whether a voice with another amp mode releases through phase 4 at all.
- Legato, retrig and envelope resets: a retrigger puts the record back to attack; an ended voice must not end a retriggered one.
- The measured saving of ending a silent loop (none was measured before the branch was parked).
- The 11-word record layout beyond words 7 and 10 on the SHARC devices is not read.
