# 195. Web transfer on a Syntakt: WebUSB fast link and site flash

2026-12-11. One real Syntakt (`st`, OS 1.42), runtime 0.17.0, image id `8769f0282bc72ea4` flashed from the site's Firmware page (patch set `device`), Chrome on macOS, site dev server. Routes: [finding 42](42-usb-transfer-routes.md); throughput on SysEx: [finding 43](43-digikit-upload.md); plans: [usb-fast](../plans/usb-fast.md), [usb-winusb](../plans/usb-winusb.md). Marks: **[D]** measured or read once, **[O]** open. Everything below is one session, one run each; nothing is **[V]**.

## USB descriptor through WebUSB **[D]**

VID 0x1935, PID 0x104a, one configuration.

| Interfaces | Class/subclass | Endpoints |
| --- | --- | --- |
| 0 to 3 | 1/1 and 1/2 (audio control and streaming) | isochronous alternate settings |
| 4 | 1/3 (MIDI streaming) | bulk OUT 1 and IN 1, 512 bytes |
| 5 | 255/0 (vendor) | one bulk OUT endpoint 2, 512 bytes; no IN endpoint |

Interface 5 is the OUT-only form of the USB AUDIO/MIDI bulk interface in usb-winusb.md. The device cannot answer on it; replies come over SysEx.

## Claiming interface 5 on macOS **[D]**

In Chrome on macOS, `navigator.usb.requestDevice({filters:[{vendorId:0x1935}]})`, then `open()` and `claimInterface(5)` succeed while the OS owns the audio and MIDI interfaces. `releaseInterface` and `close()` end cleanly. This answers the macOS claim question of usb-fast.md (section 7 and open question 4). Open: Windows (WinUSB binding, usb-winusb.md) and Linux.

## Samples upload rate **[D]**

With `digikit/usb-fast` loaded, the web Samples page chose the bulk link (badge "FAST USB", "via Fast USB") for a folder of 315 WAV files into the digikit sample pool. It ran at about 1.5 MB/s. The same folder over SysEx measured 199 KB/s on average. Both are the page's own displayed rates.

- **[O]** The bulk rate is about a third of the DT2's 4.0 to 4.4 MB/s (usb-fast.md, finding 134). Likely causes, not separated: the OUT-only interface with SysEx replies (one round trip per request on the slower route); the device; 315 small files against one large file. No ceiling or A/B was run.
- **[O]** The SysEx rate is about a third of the 0.6 MB/s documented for SysEx in finding 43 (0.857 MB/s was the cap measured on a Digitone II there).

## Gaps found on the way **[O]**

Each is observed behaviour of this session.

- The web page had no UI that requested WebUSB access: `TransferBulk.requestAccess` was never called, so the page used only devices `getDevices()` already returned. A fix is in progress in the same branch (`feat/web-samples`).
- After the site flash, the system package setup failed on the restart: the web MIDI transport's lost-port error was not retryable. Fixed in the same branch: a lost port is a transport `DkError`.
- A module that needs `core/usb-bulk` (a firmware-image service) shows "needs Service 0xf9d7754e", because the page names only library services.
- The page reported "Loaded: digikit/shot" after a restart while the device's module list did not contain it.
- On `st`, a load refused with `E_NO_DSP` while the machines service was not running reads "this firmware has no DSP loader".
