// The LP0 receive port of the sample pool on the Digitone II: the block that the flashed part (core/sample-pool, boot-window.s) keeps and
// the receiver of the samples service (loaded from the card) works on. It outlives the service: a receiver loaded later finds the port
// open and goes on from the counters here. The flashed object names each word; the receiver imports only
// `_sp_descriptor` and adds these byte offsets.
#ifndef DK_SAMPLE_PORT_INC
#define DK_SAMPLE_PORT_INC
#define DK_SP_STATE 4
#define DK_SP_RX 8
#define DK_SP_BOOT_STATUS 12
#define DK_SP_STATUS 16
#define DK_SP_ERROR 20
#define DK_SP_ERRCOUNT 24
#define DK_SP_PAGES 28
#define DK_SP_LAST 32
#define DK_SP_HANDLE 36
// 1 once the port was opened and the flashed callback registered: once a boot.
#define DK_SP_OPENED 40
// 1 while a receive is submitted: a receiver that starts submits one only when none is.
#define DK_SP_ARMED 44
// The range of this core, fixed at its build: its first NW32 word address and its 4 KiB pages.
#define DK_SP_BASE 48
#define DK_SP_LIMIT 52
#endif
