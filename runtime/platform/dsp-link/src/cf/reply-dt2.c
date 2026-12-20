#include "reply-dt2.h"

extern const volatile uint32_t wire_size_lit __asm__("cf.link.site.live_reply_wire_size_lit");
extern const volatile uint32_t stock_copy_lit __asm__("cf.link.site.live_reply_copy_lit");
extern const volatile uint32_t staging_lit __asm__("cf.link.site.live_reply_stage_lit");
extern const volatile uint32_t status_lit __asm__("cf.link.site.live_reply_status_lit");
extern int32_t original_reply_driver(uint32_t, const void *, uint32_t, void *);
volatile uint32_t dl_reply_extension[(DK_REPLY_RECORDER - DK_REPLY_STOCK) / 4];
volatile uint32_t dl_reply_generation;

int32_t dl_reply_driver(uint32_t command, const void *tx, uint32_t count, void *rx)
{
    if (command != 0x802u || count != DK_REPLY_STOCK || (uintptr_t)rx != stock_copy_lit)
        return original_reply_driver(command, tx, count, rx);

    volatile uint32_t *wire_size = (volatile uint32_t *)(uintptr_t)wire_size_lit;
    uint32_t previous = *wire_size;
    const volatile uint32_t *wire = 0;
    if ((previous == DK_REPLY_STOCK || previous == DK_REPLY_SIZE) &&
        (*(const volatile uint32_t *)(uintptr_t)status_lit & (1u << 28))) {
        if (previous == DK_REPLY_STOCK) {
            *wire_size = DK_REPLY_SIZE;
        } else {
            wire = (const volatile uint32_t *)(uintptr_t)staging_lit;
            ++dl_reply_generation;
            for (uint32_t i = 0; i < sizeof dl_reply_extension / sizeof dl_reply_extension[0]; ++i)
                dl_reply_extension[i] = wire[DK_REPLY_STOCK / 4u + i];
            ++dl_reply_generation;
        }
    }
    return original_reply_driver(command, tx, count, rx);
}
