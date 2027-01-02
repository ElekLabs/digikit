/* The helpers of <dk/core/text.h> that few modules need: a module that calls one links it. The others are the system package's. */
#include <dk/core/text.h>
#include <stdint.h>

int dk_text_equal(const char *a, const char *b)
{
    uint32_t i = 0;
    while (a[i] && a[i] == b[i])
        i++;
    return a[i] == b[i];
}

uint32_t dk_text_itoa(char *out, int32_t v)
{
    if (v < 0) {
        out[0] = '-';
        return 1u + dk_text_utoa(out + 1, 0u - (uint32_t)v);
    }
    return dk_text_utoa(out, (uint32_t)v);
}

void dk_text_size(char *out, uint32_t bytes)
{
    uint32_t k = bytes / 1024 + (bytes % 1024 ? 1u : 0u);
    uint32_t n;
    if (k <= 999) {
        n = dk_text_utoa(out, k);
        out[n] = 'K';
        out[n + 1] = 0;
    } else {
        uint32_t tenths = (bytes / 52429u + 1) / 2; /* 0.1 MiB, rounded */
        n = dk_text_utoa(out, tenths / 10);
        out[n++] = '.';
        out[n++] = (char)('0' + tenths % 10);
        out[n++] = 'M';
        out[n] = 0;
    }
}

void dk_text_secs(char *out, uint32_t frames, uint32_t rate)
{
    /* 64-bit: frames * 10 does not fit 32 bits for long sounds. Above 9999 s the text stays "9999s" (at most 6 characters and the NUL). */
    uint64_t tenths = rate ? ((uint64_t)frames * 10u + rate / 2u) / rate : 0;
    uint32_t n;
    if (tenths < 1000) {
        n = dk_text_utoa(out, (uint32_t)(tenths / 10));
        out[n++] = '.';
        out[n++] = (char)('0' + tenths % 10);
    } else {
        uint64_t secs = (tenths + 5) / 10;
        n = dk_text_utoa(out, secs > 9999u ? 9999u : (uint32_t)secs);
    }
    out[n++] = 's';
    out[n] = 0;
}
