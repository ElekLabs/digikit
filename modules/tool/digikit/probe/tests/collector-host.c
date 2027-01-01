#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include "probe.c"

static void (*the_cb)(const volatile u16 *);
static int32_t (*the_cmd)(u32, u32, const void *, u32, void *);
static int token;
int32_t dk_dsp_link_open(dk_module_ctx *ctx, dk_dsp_link **out)
{
    (void)ctx;
    *out = (dk_dsp_link *)&token;
    return 0;
}
int32_t dk_dsp_link_set_tick(dk_dsp_link *dl, uint8_t *cb)
{
    (void)dl;
    the_cb = (void (*)(const volatile u16 *))cb;
    return 0;
}
void dk_log(u32 level, const char *m, u32 v)
{
    (void)level;
    (void)m;
    (void)v;
}
int32_t dk_host_register(u32 first, u32 count, dk_host_cmd_fn *h)
{
    the_cmd = (int32_t (*)(u32, u32, const void *, u32, void *))h;
    printf("reg %u %u\n", first, count);
    return 0;
}

/* The layout of the fake records: 0 as a core with [dsp.reply] writes them, 1 as a core of before. */
static int before;

static void setw(u16 *rec, u32 j, u32 v)
{
    u32 i, h = DK_REPLY_BEFORE_DIAG_BYTE(j) / 2u;
    if (before) {
        rec[h] = (u16)v;
        rec[h + 1] = (u16)(v >> 16);
        return;
    }
    rec[2u * DK_REPLY_HDR_STATE] = DK_REPLY_STATE_MAGIC;
    for (i = 0; i < 4u; i++)
        ((u8 *)rec)[DK_REPLY_BYTE(DK_REPLY_DIAG + j, i)] = (u8)(v >> (8u * i));
}

int main(void)
{
    dk_module_ctx *ctx = (dk_module_ctx *)&token;
    char line[4096];
    static u16 rec[0x800];
    printf("init %d\n", dk_module.init(ctx));
    while (fgets(line, sizeof line, stdin)) {
        unsigned a, b, c, d, e;
        char hex[2048];
        if (sscanf(line, "rec %u %u %u %u %u", &a, &b, &c, &d, &e) == 5) {
            /* beat, master calls, send calls, step, record address */
            setw(rec, 0, DG_MAGIC);
            setw(rec, 1, a);
            setw(rec, 26, b);
            setw(rec, 27, c);
            setw(rec, 25, d);
            setw(rec, 29, e);
            the_cb(rec);
        } else if (sscanf(line, "cmd %u %2047s", &a, hex) == 2 || sscanf(line, "cmd %u", &a) == 1) {
            u8 body[200], out[1024];
            u32 len = 0, i;
            if (sscanf(line, "cmd %u %2047s", &a, hex) != 2)
                hex[0] = 0;
            for (i = 0; hex[2 * i] && hex[2 * i + 1]; i++) {
                unsigned v;
                sscanf(hex + 2 * i, "%2x", &v);
                body[len++] = (u8)v;
            }
            int32_t r = the_cmd(a, 0, body, len, out);
            printf("reply %d ", r);
            for (i = 0; r > 0 && i < (u32)r; i++)
                printf("%02x", out[i]);
            printf("\n");
        } else if (!strncmp(line, "before", 6)) {
            before = 1;
        } else if (!strncmp(line, "fini", 4)) {
            dk_module.fini(ctx);
            printf("fini %d\n", the_cb == NULL);
        }
    }
    return 0;
}
