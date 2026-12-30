/* core/peer-audio: the hook of the sample pump in the block interrupt (cf.link.hook.block_isr.pump, st-1.42 only). ColdFire, gas syntax. The macro saves d0/d1/a0/a1, calls
 * `peer_audio_pump` (pump.c) with the stack as the interrupt left it, restores them and continues in the displaced `move.l (<clock>).l,d0` of the tail. The C function keeps d2-d7/a2-a6. */
    .include "dk_fw_link.inc"

    .text
    .even
    .globl peer_audio_pump_hook
peer_audio_pump_hook:
    dk_fw_link_block_isr_pump_hook peer_audio_pump, peer_audio_pump_next
