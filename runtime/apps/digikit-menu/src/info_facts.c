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

/* `52%`, or nothing for a share the menu does not know. */
static void percent_text(txt *t, uint32_t percent)
{
    t_init(t);
    if (percent != DKM_UNKNOWN) {
        t_num(t, percent);
        t_c(t, '%');
    }
}

/* Why this runtime or device does not load a file: the runtime it was built for, else its DSP code is another device's (the two things the scan refuses by). */
static void why_not(txt *t, uint32_t needs_runtime)
{
    if (!needs_runtime) {
        t_s(t, "OTHER DEVICE");
        return;
    }
    t_s(t, "BUILT FOR ");
    t_num(t, needs_runtime >> 16);
    t_c(t, '.');
    t_num(t, needs_runtime >> 8 & 255);
    t_c(t, '.');
    t_num(t, needs_runtime & 255);
}

/* The package (`dkrt_holder` of core/runtime): the id of the loaded module that holds most of the pool, its units and how many others hold some; 0 when none does. */
const uint8_t *dkrt_holder(uint32_t owner, uint32_t name, uint32_t *units, uint32_t *more);

/* Who has a full resource, after the text that says it is full: `, LFO SHAPES 1 USES 8 +1 MORE`. Nothing for a pool no loaded module holds. */
static void holder_text(txt *t, uint32_t owner, uint32_t name)
{
    uint32_t units, more;
    const uint8_t *file = dkrt_holder(owner, name, &units, &more);
    if (!file)
        return;
    t_s(t, ", ");
    /* the record's name is the module's id, `author/name`: the name alone is said */
    int from = 0;
    for (int i = 0; i < 32 && file[i]; i++)
        if (file[i] == '/')
            from = i + 1;
    for (int i = from; i < from + 16 && i < 32 && file[i]; i++)
        t_c(t, file[i] == '_' || file[i] == '-' ? ' ' : upper((char)file[i]));
    t_s(t, " USES ");
    t_num(t, units);
    if (more) {
        t_s(t, " +");
        t_num(t, more);
        t_s(t, " MORE");
    }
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
    uint32_t load[2];
    dkm_fit_load(load);
    /* a module that does not load is in no plan, so it has no share to say */
    percent_text(&f->dsp, NOK[i] ? DKM_UNKNOWN : load[0]);
    percent_text(&f->cpu, NOK[i] ? DKM_UNKNOWN : load[1]);
    /* does it fit next to the checked ones */
    f->fit_unknown = (uint8_t)dkm_selection_fit_unknown(dkm_selection_get(), (uint32_t)i);
    const uint8_t *ticked = dkm_selection_ticked(dkm_selection_get());
    for (uint32_t k = 0; k < MAX_ENT; k++)
        only[k] = ticked[k] || (int)k == i;
    fit_into(only);
    t_init(&f->reason);
    if (NOK[i]) {
        f->fit = 2;
        if (f->has_version)
            why_not(&f->reason, hdr.needs_runtime);
    } else if (wont(i)) {
        f->fit = 1;
        t_b(&f->reason, store_fit()->rows[i].reason, DKRT_FIT_REASON);
        holder_text(&f->reason, store_fit()->rows[i].short_owner, store_fit()->rows[i].short_name);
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
        if (store_boot()->states[k] == DKRT_STATE_REFUSED)
            holder_text(&f->result, store_boot()->detail[k][0], store_boot()->detail[k][1]);
    }
    f->traced = (e->flags & DKRT_SCAN_TRACE) != 0;
    refit();
}
