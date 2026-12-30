/* action_list: see action_list.h. */
#include "action_list.h"

static void read(action_list *l)
{
    l->entry[0].size = sizeof l->entry[0];
    const int32_t n = l->source->list(0, l->entry, DK_MAX_SHORTCUT_ACTIONS);
    /* after the call: the first read of the service gives the revision its first value */
    l->revision = l->source->revision();
    if (n >= 0)
        l->count = (uint32_t)n;
}

void action_list_open(action_list *l, const action_source *source)
{
    l->source = source;
    l->count = 0;
    read(l);
}

int action_list_poll(action_list *l)
{
    if (l->source->revision() == l->revision)
        return 0;
    read(l);
    return 1;
}

const dk_shortcut_entry *action_list_find(const action_list *l, dk_param_id id)
{
    for (uint32_t i = 0; i < l->count; i++)
        if (l->entry[i].module == id.module && l->entry[i].action == id.item)
            return &l->entry[i];
    return 0;
}

const char *action_list_module(const action_list *l, uint32_t module)
{
    for (uint32_t i = 0; i < l->count; i++)
        if (l->entry[i].module == module)
            return l->entry[i].module_name;
    return 0;
}
