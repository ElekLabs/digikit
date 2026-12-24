/* The facts of one module for its INFO page (info_facts.h). */
#include <stdint.h>
#include <stddef.h>
#include <dk/platform/ui.h>
#include <dk_ui_core.h>
#include "dkrt.h"
#include "dkm_apply.h"
#include "info_facts.h"
#include "result_words.h"
#include "store.h"
#include "text_builder.h"

/* A size in bytes as <1K, 259K or 1.2M. */
static void bytes_text(txt *t, uint32_t n)
{
    if (n >= 1024 * 1024) {
        uint32_t tenth = (n / 1024 * 10) / 1024;
        t_num(t, tenth / 10);
        t_c(t, '.');
        t_num(t, tenth % 10);
        t_c(t, 'M');
    } else if (n < 1024) {
        t_s(t, "<1K");
    } else {
        t_num(t, n / 1024);
        t_c(t, 'K');
    }
}

/* The missing module of one this boot did not load (usb-bulk): its load failed with E_IMPORT and the runtime kept the name; 0 when not. */
static const uint8_t *row_needs(int i)
{
    dkm_entry e;
    entry_state(i, &e);
    int k = store_boot_index(i);
    if (e.mismatch != 1 || k < 0 || (uint32_t)k >= DKRT_BOOT_ROWS ||
        (uint32_t)k >= store_boot()->count)
        return 0;
    return store_boot()->results[k] == DKRT_E_IMPORT && store_boot()->needs[k][0]
               ? store_boot()->needs[k]
               : 0;
}

void info_gather(int i, info_facts *f)
{
    const DkrtScan *e = store_row(i);
    DkrtModuleHeader hdr;
    static uint8_t only[MAX_ENT];
    f->has_version = dkrt_module_header(e->first, &hdr) == DKRT_OK;
    f->version = f->has_version ? hdr.version : 0;
    for (uint32_t k = 0; k < DKRT_SCAN_AUTHOR; k++)
        f->author[k] = (char)e->author[k];
    f->author[DKRT_SCAN_AUTHOR] = 0;
    for (char *c = f->author; *c; c++)
        *c = upper(*c);
    t_init(&f->size);
    if (e->flags & DKRT_SCAN_NEEDS)
        t_b(&f->size, store_fit()->rows[i].mem, DKRT_FIT_MEM);
    else
        bytes_text(&f->size, e->size);
    /* the module alone: its share of the DSP and the CPU memory, as the fit rule's line `DSP 52% CPU 1%` says */
    for (uint32_t k = 0; k < MAX_ENT; k++)
        only[k] = (int)k == i;
    fit_into(only);
    t_init(&f->dsp);
    t_init(&f->cpu);
    {
        const uint8_t *line = store_fit()->line;
        int cut = 0;
        while (line[cut] && !(line[cut] == ' ' && line[cut + 1] == 'C' && line[cut + 2] == 'P'))
            cut++;
        if (line[0]) {
            t_b(&f->dsp, line + 4, cut > 4 ? cut - 4 : 0);                   /* after `DSP ` */
            t_b(&f->cpu, line + (line[cut] ? cut + 5 : cut), DKRT_FIT_LINE); /* after ` CPU ` */
        }
    }
    /* does it fit next to the checked ones */
    const uint8_t *ticked = dkm_selection_ticked(dkm_selection_get());
    for (uint32_t k = 0; k < MAX_ENT; k++)
        only[k] = ticked[k] || (int)k == i;
    fit_into(only);
    t_init(&f->reason);
    if (NOK[i]) {
        f->fit = 2;
    } else if (wont(i)) {
        f->fit = 1;
        t_b(&f->reason, store_fit()->rows[i].reason, DKRT_FIT_REASON);
    } else {
        f->fit = 0;
    }
    t_init(&f->needs);
    const int k = store_boot_index(i);
    t_init(&f->result);
    if (row_needs(i)) {
        t_needs(&f->needs, row_needs(i));
    } else if (k >= 0 && (uint32_t)k < DKRT_BOOT_ROWS && (uint32_t)k < store_boot()->count) {
        txt said;
        t_init(&said);
        result_text(&said, store_boot()->states[k], store_boot()->results[k],
                    store_boot()->needs[k], store_boot()->detail[k]);
        t_s(&f->result, said.b[0] == '-' && said.b[1] == ' ' ? said.b + 2 : said.b);
    }
    f->traced = (e->flags & DKRT_SCAN_TRACE) != 0;
    refit();
}
