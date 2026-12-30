#include "peer_reconcile.h"
#include "pump.h"
#include "sample_store.h"
#include "voice_host.h"

void peer_reconcile_begin(void)
{
    pump_drop_all();
    sample_store_reconcile_begin(&sample_store_state);
    voice_host_reconcile_begin(&voice_host_state);
}

int32_t peer_reconcile_step(void)
{
    return voice_host_reconcile_step(&voice_host_state);
}
