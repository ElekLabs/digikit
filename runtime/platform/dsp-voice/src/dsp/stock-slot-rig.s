// Not built into the device object (module.toml lists the sources): the rig's stand-in of the stock-slot track table (docs/plans/stock-slot-tracks.md). On the device it is the end of core/dsp-link's area and core/dyndsp
// names its addresses; the rig has no area, so it places the two tables as data of their own.
.SECTION/PM seg_pmco;
_dv_strk_rig:
    RTS;
.SECTION/DM seg_dmda;
.PKDATA _dv_strk_rec, 512;
.PKDATA _dv_strk_ctl, 256;
