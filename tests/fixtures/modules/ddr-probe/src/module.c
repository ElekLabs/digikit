/* test/ddr-probe: the ColdFire side. The per-block callback of core/dsp-link keeps the last report word of each kind (the module step of the DSP
   reply, record row 13, +0x48); the module's tick logs them: a "ddr pass" line for each pass read back, with the count of wrong words and the first
   wrong DDR address. `wb log` (or the log screen) shows them. docs/design/dn2-sample-pool.md 9.5. */
#include <dk/core/log.h>
#include <dk/core/module.h>
#include <dk/dsp_link/gen/imports.h>
#include <dk/platform/declaration.h>
#include <dk/platform/dsp_link.h>

/* the module step word of the record: slot row 13 (rows of 0x54 bytes from 0x1c), byte 0x48, low half first */
#define STEP_HALF ((0x1c + 0x54 * 13 + 0x48) / 2)
/* [adapter.sample_pool] ddr_base: the address of word offset 0 */
#define RANGE_BASE 0x80531000u

static dk_dsp_link *link;
static volatile uint32_t word[5]; /* index: the tag */
static uint32_t logged_pass, logged_bad;

static void block(const volatile uint16_t *rec)
{
    uint32_t v = rec[STEP_HALF] | (uint32_t)rec[STEP_HALF + 1] << 16;
    uint32_t tag = v >> 28;
    if (tag >= 1 && tag <= 4)
        word[tag] = v & 0x0fffffffu;
}

static int32_t init(dk_module_ctx *ctx)
{
    int32_t rc = dk_dsp_link_open(ctx, &link);
    if (rc != 0)
        return rc;
    logged_pass = logged_bad = 0;
    return dk_dsp_link_set_tick(link, (uint8_t *)block);
}

static void fini(dk_module_ctx *ctx)
{
    (void)ctx;
    if (link)
        dk_dsp_link_set_tick(link, 0);
}

static void tick(dk_module_ctx *ctx)
{
    uint32_t pass = word[1], bad = word[2], first = word[3];
    (void)ctx;
    if (pass == logged_pass && bad == logged_bad)
        return;
    logged_pass = pass;
    logged_bad = bad;
    dk_log(0, "ddr pass", pass);
    dk_log(0, "ddr wrong words", bad);
    dk_log(0, "ddr first wrong", first ? RANGE_BASE + 4u * (first - 1u) : 0u);
}

const dk_module_def dk_module = {.init = init, .fini = fini, .tick = tick};

const dk_effect_def dk_module_effects[] = {
    {.size = sizeof(dk_effect_def), .id = "ddr", .label = "DDR probe", .short_label = "DDR"},
};
const uint32_t dk_module_effects_count = sizeof dk_module_effects / sizeof dk_module_effects[0];
