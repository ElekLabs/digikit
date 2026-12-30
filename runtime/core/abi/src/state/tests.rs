use super::*;

#[test]
fn classify_maps_each_load_code_to_one_state() {
    use crate::plan::Reason;
    assert_eq!(classify(OK), STATE_ACTIVE);
    assert_eq!(classify(LOADING), STATE_DSP_LOADING);
    assert_eq!(classify(E_SAFE_MODE), STATE_SKIPPED);
    // every other code of `[load.status]` is a failure of a started load
    for code in [
        E_NOT_FOUND,
        E_FORMAT,
        E_SHA,
        E_IMPORT,
        E_NOMEM,
        E_INIT,
        E_LOADED,
        E_DECL_ID,
        E_DECL_USES,
        E_FX_ID_DUP,
        E_DSP_FORMAT,
        E_DSP_DEVICE,
        E_CONTRACT,
        E_MISSING,
    ] {
        assert_eq!(classify(code), STATE_FAILED, "{code}");
    }
    // the plan's codes are a refusal only through the planner
    for r in [
        Reason::NeedMissing(1),
        Reason::NeedVersion,
        Reason::UnownedKind(1, 1),
        Reason::Short(1, 1),
        Reason::DuplicateKey(1, 2),
    ] {
        assert_eq!(classify(r.code()), STATE_FAILED);
    }
}
