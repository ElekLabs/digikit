// The road into the DSP's memory on the Digitone II, as the flashed part (core/dsp-memory-port) gives it: the LP0 receive port block that
// boot-window.s keeps and that the page receiver (loaded from the card) works on. It outlives the service: a receiver loaded later finds
// the port open and goes on from the counters here. The flashed object names each word; the receiver imports only `_memory_port_block`
// and adds these byte offsets.
//
// The flashed part stays on a unit for a long time, so this grows at its end only: a new word goes after the last one and
// DK_MEMORY_BLOCK_BYTES grows with it. DK_MEMORY_VERSION_NUMBER changes only when a word changes its meaning. A card reads the words
// that it knows. The ColdFire table `memory_port_info` states the same numbers to the card, which refuses a port that it cannot work
// with (services/sound-memory/src/port_info.rs). This file is read by the SHARC+ and the ColdFire builds: `#define` lines only.
#ifndef DK_MEMORY_PORT_INC
#define DK_MEMORY_PORT_INC

#define DK_MEMORY_VERSION_NUMBER 1
#define DK_MEMORY_BLOCK_BYTES 92
// One receive buffer holds a frame of this many bytes: the 4,352 bytes of the noncacheable window less the buffer's offset of 192 in it.
#define DK_MEMORY_BUFFER_ROOM 4160
// Receive buffers ("slots") that the core reserves.
#define DK_MEMORY_BUFFER_COUNT 1

// The head: the block's own bytes and version, then what a buffer holds and how many there are.
#define DK_MEMORY_BYTES 0
#define DK_MEMORY_VERSION 4
#define DK_MEMORY_BUFFER_BYTES 8
#define DK_MEMORY_BUFFERS 12
// The first byte of the DMA window, where the driver's descriptor lies.
#define DK_MEMORY_DESCRIPTOR 16
#define DK_MEMORY_LINK_STATE 20
#define DK_MEMORY_BUFFER 24
#define DK_MEMORY_BOOT_STATUS 28
#define DK_MEMORY_STATUS 32
#define DK_MEMORY_ERROR 36
#define DK_MEMORY_ERROR_COUNT 40
#define DK_MEMORY_RECEIVED 44
#define DK_MEMORY_LAST_TAG 48
#define DK_MEMORY_HANDLE 52
// 1 once the port was opened and the flashed callback registered: once a boot.
#define DK_MEMORY_OPENED 56
// 1 while a receive is submitted: the flashed part keeps it so, also with no receiver, and a receiver that starts submits one only
// when none is.
#define DK_MEMORY_ARMED 60
// The memory of this core, fixed at its build: its first NW32 word address and its 4 KiB pages.
#define DK_MEMORY_BASE 64
#define DK_MEMORY_PAGE_COUNT 68
// Four words for the card's code, zero at boot: state that has to outlive a service file. No receiver of today uses them.
#define DK_MEMORY_SPARE 72
#define DK_MEMORY_SPARE_WORDS 4
// Frames that completed with no receiver in the slot `memory_page`, since boot: the flashed entry dropped each and submitted again.
#define DK_MEMORY_DROPPED 88
#endif
