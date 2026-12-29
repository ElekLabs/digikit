/* PROBE, lane led-probe only, never merged. The addresses are read once from the images (DT2 1.17, DN2 1.12, Syntakt 1.42) and picked by the address
   of the View typeinfo, which the copied vtable carries. A product version takes them from the port declarations. */
#include "owner_call.h"
#include "probe_led_claim.h"
#include "view_pool.h"

typedef struct {
    uint32_t view_ti, led_ti, setter, manager;
} probe_device;

static const probe_device g_devices[] = {
    {0x4021df98u, 0x401ed8f0u, 0x400308e0u, 0x40199c02u}, /* DT2 1.17 */
    {0x40207964u, 0x401d5010u, 0x4002c318u, 0x4018ad9cu}, /* DN2 1.12 */
    {0x40241ebcu, 0x401c73a4u, 0x40008220u, 0x4016efa4u}, /* Syntakt 1.42 */
};

/* __vmi_class_type_info: vptr, name, flags, base count, then {base, (offset << 8) | public} per base. */
static uint32_t g_type_info[8];
static const char g_type_name[] = "N2dk13ProbeLedViewE";
static uint32_t
    g_led_vt[5]; /* offset_to_top, typeinfo, destructor, deleting destructor, the LED method */
static const probe_device *g_dev;

static void nothing(void *self)
{
    (void)self;
}

/* LedHandler slot 2: (this, the LEDs still free, out: the LEDs claimed), each a std::bitset of the LED ids (word 0: ids 0 to 31). */
static void probe_led_method(uint8_t *part, const uint32_t *free_leds, uint32_t *claimed)
{
    (void)free_leds;
    uint32_t e[4]; /* owner, can, LED id, value */
    uint32_t slot = *(uint32_t *)(part - 4);
    if (!ui_views_probe_led(ui_views_pool(), slot, e))
        return;
    if (e[1]) { /* `can` is module code: it runs as its module, as draw does */
        uint32_t token = ui_owner_enter(e[0]);
        int32_t yes = ((int32_t (*)(void))e[1])();
        ui_owner_leave(token);
        /* the callback may have ended the view */
        if (!yes || !ui_views_probe_led(ui_views_pool(), slot, e))
            return;
    }
    uint32_t led = e[2], value = e[3];
    void *manager = ((void *(*)(void))g_dev->manager)();
    ((void (*)(void *, uint32_t, uint32_t, uint32_t))g_dev->setter)(manager, led, 2, value);
    if (led < 64)
        claimed[led >> 5] |= 1u << (led & 31);
}

void probe_led_claim_attach(uint8_t *obj, uint32_t part_at, uint32_t *view_vt, uint32_t *enc_vt)
{
    uint32_t *part = (uint32_t *)(obj + part_at);
    part[0] = part[1] = part[2] = 0;
    if (!g_dev) {
        uint32_t view_ti = view_vt[1];
        for (uint32_t i = 0; i < sizeof g_devices / sizeof g_devices[0]; i++)
            if (g_devices[i].view_ti == view_ti)
                g_dev = &g_devices[i];
        if (!g_dev)
            return;
        g_type_info[0] = *(const uint32_t *)view_ti; /* View is a __vmi_class_type_info too */
        g_type_info[1] = (uint32_t)g_type_name;
        g_type_info[2] = 0;
        g_type_info[3] = 2;
        g_type_info[4] = view_ti;
        g_type_info[5] = 2;
        g_type_info[6] = g_dev->led_ti;
        g_type_info[7] = (part_at << 8) | 2;
        g_led_vt[0] = (uint32_t)-(int32_t)part_at;
        g_led_vt[1] = (uint32_t)g_type_info;
        g_led_vt[2] = (uint32_t)nothing;
        g_led_vt[3] = (uint32_t)nothing;
        g_led_vt[4] = (uint32_t)probe_led_method;
    }
    view_vt[1] = (uint32_t)g_type_info;
    enc_vt[1] = (uint32_t)g_type_info;
    part[0] = (uint32_t)&g_led_vt[2];
}
