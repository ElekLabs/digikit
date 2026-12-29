# sampler service

A sampling profiler of the main ColdFire on the Digitakt II and Digitone II: which code runs, and where the time goes, seen from
a timer interrupt. It is off until a computer asks for it.

## Owns

PIT1, its vector word and interrupt level while a run is on, and the table of that run. The owner `Sampler` (`src/sampler.rs`)
starts and ends a run; the interrupt writes only the block of the run (`src/capture.rs`).

## Offers

The `Command` part, on the owner in the UI task (`src/wire.rs` has the bytes):

| Operation | Request | Reply |
| --- | --- | --- |
| start (0x100) | u16 samples a second, 100 to 4000 | state |
| stop (0x101) | | state |
| state (0x102) | | state |
| read (0x103) | u32 newest window the reader has, u16 first row | state, five counters, u16 rows, u16 first, rows of (u32 address, u32 count) |

A state is u8 version (1), u8 status (0 off, 1 running, 2 ended because nobody read, 3 ended because the firmware took the
timer), u16 rate, u32 window. A read with first row 0 closes the running window when no newer one is closed yet, so a repeated
request answers the same window; the other pages come from that window. The host side is `packages/dk-session/src/sampler.ts`.

A sample sees tasks and interrupt handlers below level 6, not code that masks every interrupt. Its address says what was seen;
a function without a sample may have run.

## Limits

One run. 2048 addresses a window (a sample that finds no slot is counted as dropped). A run ends by itself after 5 s of samples
without a read. Start is refused when somebody else runs PIT1 or the memory of the table (32 KiB) is not free.

## Firmware

No hook and no fill. The vector table (`cf.rtos.value.vector_table`) and the chip's registers (`src/pit.rs`).

## Needs

Memory of the firmware's heap while a run is on. No other service.

## Files

```text
src/lib.rs                docs, `mod` lines and `pub use`
src/sampler.rs            the owner: start, stop, tick, read (tests in src/sampler/tests.rs)
src/provider.rs           the owner as a service: lifecycle, Command, Tick
src/capture.rs            what the interrupt and the owner share: banks, period, lease
src/bank.rs               the table of one window
src/period.rs             the period of a rate and its variation
src/idle.rs               whether an address is in an idle loop
src/pit.rs                claim and release of PIT1, in order
src/chip.rs               what the owner needs of the device
src/wire.rs               the operations and their bytes
dks/src/handler.s         the interrupt's shim
dks/src/hooks.rs          the C function it calls
dks/src/device.rs         volatile access, the handler's address, memory
```

## Check

`mise run module:check -- service/sampler`.
