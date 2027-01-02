// Where a packed PCM16 plane is in byte space, for the short-word loads of the sample readers. One rule for every reader:
// see "Sample reads" in pcm16_stereo.inc.
//
// DK_PLANE_BYTE_ADDRESS(PLANE, HALF_START, TWO, ALIAS, TMP): PLANE holds the normal-word base of the plane and gets the
// byte address of its frame 0. HALF_START = start frame / 2 (the plane's window is that of its first frame), TWO = 2,
// ALIAS = 0x40000000. TMP is scratch. 5 instructions.
#define DK_PLANE_BYTE_ADDRESS(PLANE, HALF_START, TWO, ALIAS, TMP) \
    TMP = PLANE + HALF_START; \
    TMP = LSHIFT TMP BY -27; \
    PLANE = LSHIFT PLANE BY 2; \
    COMP(TMP, TWO); \
    IF EQ PLANE = PLANE + ALIAS
