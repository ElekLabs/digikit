/* Native OS1.17 table access, separated from asynchronous ownership policy. */
#ifndef SP_DT2_NATIVE_H
#define SP_DT2_NATIVE_H
/* The value of a 4-byte address literal that a generated site names (the site is one byte as far as the compiler knows). */
static u32 lit(const u8 *site)
{
    __asm__("" : "+r"(site));
    return *(const volatile u32 *)site;
}
static const u32 *keys(void)
{
    return (const u32 *)lit(&dk_fw_samples_slot_keys);
}
static const i32 *slot_map(void)
{
    return (const i32 *)lit(&dk_fw_samples_slot_map);
}
static const u8 *stereo_flags(void)
{
    return (const u8 *)lit(&dk_fw_samples_slot_stereo);
}
static const u32 *vector(void)
{
    return (const u32 *)lit(&dk_fw_samples_record_vector);
}

/* DT2 OS1.17 ProjectSettings::data (vtable slot 10), sample keys at
 * data+0x1d2. The same authenticated layout is used by the OS1.17 Sketch
 * adapter. A cached-empty row can still belong to an unloaded project sample. */
static const u32 *durable_keys(void)
{
    u32 project = dk_fw_project_singleton();
    u32 settings = project ? dk_fw_project_settings(project) : 0;
    if (!settings)
        return 0;
    const u32 *vtable = *(const u32 **)settings;
    u32 (*get)(u32) = (void *)(uintptr_t)vtable[10];
    u32 data = get(settings);
    return data ? (const u32 *)(data + 0x1d2u) : 0;
}

#endif
