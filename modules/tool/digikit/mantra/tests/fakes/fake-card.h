/* A fake data folder of the card (a host folder), and the module arena. */
#ifndef FAKE_CARD_H
#define FAKE_CARD_H
#include <stdint.h>

/* The host folder that is data/digikit/mantra, or 0 when the card has none. */
extern const char *fake_card_folder;
/* The answer to the next listing: 0, or DK_E_BUSY. */
extern int32_t fake_card_list_result;
/* The answer to every read: 0 reads, else a negative error. */
extern int32_t fake_card_read_result;
extern uint32_t fake_card_reads;
/* The blocks of the arena in use. */
extern uint32_t fake_card_blocks;
/* A result for each poll of a listing, or 0. */
extern int32_t fake_card_poll_result;
/* One more name that the listing returns first, or 0. */
extern const char *fake_card_twin;

#endif
