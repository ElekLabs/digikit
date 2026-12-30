/**
 * @file dk/platform/usb_bulk.h
 *
 * USB bulk lets your module move data to and from the computer on a second USB interface, beside USB MIDI.
 *
 * Use it for large transfers. Call `dk_usb_bulk_open` in `init`. Then run an I/O job (<dk/platform/io.h>):
 *
 *   dk_usb_bulk_open(ctx, &ub);          // in init
 *   id = dk_io_post(step, done, 0);      // in init
 *   dk_usb_bulk_enable(ub, id);          // in the first step
 *   while (dk_usb_bulk_take(ub, &buf, &len)) { use(buf, len); dk_usb_bulk_release(ub, buf); }
 *   dk_usb_bulk_send(ub, reply, n);
 *   return DK_IO_WAIT;                   // the job is woken when there is work
 *
 * `dk_usb_bulk_enable` adds the interface (vendor class 0xFF, endpoint 2, 512-byte packets). In USB MIDI mode the device then connects to the computer again, one time.
 *
 * Data from the computer comes in buffers of up to 16 KiB. A buffer ends when it is full, or with a packet shorter than 512 bytes. So the computer must send an empty packet after a length that is a multiple of 512.
 * The adapter has 60, 28 or 8 receive buffers, as memory permits. When none is free, the computer waits. One message can use more than one buffer, so your protocol must join them.
 *
 * `dk_usb_bulk_send` copies up to 16 KiB into one of two send buffers and returns at once.
 * It returns DK_E_BUSY when both send buffers are in use: wait to be woken. `dk_usb_bulk_enable` returns DK_E_BUSY when another job owns the interface.
 *
 * The job is also woken about four times a second while the interface is on, and when the bus is reset.
 * A bus reset or a disconnect drops the queued transfers and the full buffers that you did not take. The reset count of the state word changes. Then stop each transfer that was in progress. A buffer that you took stays yours.
 *
 * Memory: from `dk_usb_bulk_enable` to `dk_usb_bulk_disable`, the buffers use a block of 1 MiB, 512 KiB or 256 KiB of firmware memory. A disconnect does not free them.
 *
 * Limits: it needs core/usb-bulk; without it, `dk_usb_bulk_open` returns DK_E_MISSING. One job owns the interface. Call `dk_usb_bulk_disable` in `fini`. */
#ifndef DK_USB_BULK_H
#define DK_USB_BULK_H
/* For maintainers: the buffers are four 4 KiB pages each, the pointer is in the uncached alias of DDR; the adapter allocates 160 KiB in a 256 KiB block of the firmware's allocator and drops empty buffers.
   take-over (dk_usb_bulk_takeover/giveback) is removed: both return E_STATE and the imports stay so that the table does not change. */

#include <dk/core/module.h>
#include <dk/core/status.h>

#define DK_USB_BULK_ENABLED 0x1u   /**< `dk_usb_bulk_enable` was called */
#define DK_USB_BULK_CONNECTED 0x2u /**< the computer has set up the interface */
#define DK_USB_BULK_WRONG_MODE                                                                     \
    0x4u /**< the USB mode has no bulk interface: not USB MIDI, and not USB AUDIO/MIDI with core/usb-bulk-audio */
#define DK_USB_BULK_TAKEN 0x8u /**< never set */
#define DK_USB_BULK_LIVE 0x10u /**< the buffers are allocated */
#define DK_USB_BULK_NOMEM                                                                          \
    0x20u /**< there was no memory for the buffers at the last `dk_usb_bulk_enable` */
#define DK_USB_BULK_OUT_ONLY                                                                       \
    0x40u /**< USB AUDIO/MIDI with core/usb-bulk-audio: data only from the computer; `dk_usb_bulk_send` returns DK_E_STATE */
#define DK_USB_BULK_FULL(st)                                                                       \
    (((st) >> 8) & 0xffu) /**< full receive buffers that you did not take */
#define DK_USB_BULK_TX_BUSY(st) (((st) >> 16) & 0xffu) /**< send buffers that are being sent */
#define DK_USB_BULK_RESETS(st)                                                                     \
    (((st) >> 24) & 0xffu) /**< changes with each bus reset or disconnect */

#define DK_USB_BULK_E_STATE                                                                        \
    DK_E_STATE /**< `dk_usb_bulk_enable`: the USB mode has no bulk interface, or the device changes the mode. Call it again later. */
#define DK_USB_BULK_E_NOMEM DK_E_NOMEM /**< `dk_usb_bulk_enable`: no memory */
#define DK_USB_BULK_E_AGAIN                                                                        \
    DK_E_AGAIN /**< `dk_usb_bulk_send`: the send did not start; wait to be woken and call again */

/** The result of `dk_usb_bulk_ring`: the receive ring, up to 60 buffers of 16 KiB. */
#define DK_USB_BULK_RING_ON(r) ((r) & 1)          /**< the ring is on */
#define DK_USB_BULK_RING_HAVE(r) (((r) >> 1) & 1) /**< 0: there is no ring */
#define DK_USB_BULK_RING_WINDOW(r)                                                                 \
    (((r) >> 8) &                                                                                  \
     0xff) /**< the number of 64 KiB blocks that the buffers can receive now. 0: there are no buffers, or they hold less than 2 blocks; then keep at most 2 blocks in flight. */

#define DK_USB_BULK_RX_BYTES 16384u /**< the largest buffer that `dk_usb_bulk_take` gives */
#define DK_USB_BULK_TX_BYTES 16384u /**< the largest length of one `dk_usb_bulk_send` */

#endif
