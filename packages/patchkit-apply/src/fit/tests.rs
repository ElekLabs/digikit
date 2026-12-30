use super::*;
use dkheader::name_hash;

const CORE: u32 = name_hash("core");

fn core_pool(i: usize, limit: u32, used: u32, largest: u32) -> Value {
    let titles = [
        "module records",
        "selection paths",
        "CPU memory",
        "file",
        "DSP memory",
        "DSP load",
    ];
    let title = titles[i.min(5)];
    json!({"owner": CORE, "name": CORE_POOLS[i].0, "limit": limit, "used": used, "largest": largest, "title": title})
}

fn pool(owner: &str, name: &str, limit: u32, used: u32, label: &str) -> Value {
    json!({"owner": name_hash(owner), "name": name_hash(name), "limit": limit, "used": used, "largest": limit - used, "label": label})
}

fn claim(owner: &str, pool: &str, units: u32) -> Value {
    json!({"owner": name_hash(owner), "pool": name_hash(pool), "units": units})
}

fn ask(req: Value) -> Value {
    fit_json(req.to_string().as_bytes()).unwrap()
}

#[test]
fn a_need_that_does_not_fit_names_its_core_pool_with_the_device_texts() {
    let got = ask(json!({
        "pools": [core_pool(CORE_POOL_DSP_AREA, 524288, 4, 524284)],
        "needs": [{"DSP_AREA": 524288}],
    }));
    let s = &got["each"][0];
    assert_eq!(
        (s["need"].clone(), s["free"].clone()),
        (json!(524288), json!(524284))
    );
    assert_eq!(s["owner"], CORE);
    assert_eq!(s["pool"], CORE_POOLS[CORE_POOL_DSP_AREA].0);
    assert_eq!(s["text"], "DSP 512K > 511K FREE");
    assert_eq!(s["describe"], "DSP memory 512 KiB needed, 511 KiB free");
    assert_eq!(s["describe_by"], "DSP memory 4 bytes short");
    assert_eq!(got["set"]["index"], 0);
}

#[test]
fn a_counted_claim_is_judged_against_the_pool_it_names_and_a_service_pool_shows_its_label() {
    let pools = json!([pool("machines", "types", 2, 1, "MACH")]);
    let fits = ask(json!({"pools": pools, "needs": [{"claims": [claim("machines", "types", 1)]}]}));
    assert_eq!(fits["each"][0], Value::Null);
    let got = ask(json!({"pools": pools, "needs": [{"claims": [claim("machines", "types", 2)]}]}));
    let s = &got["each"][0];
    assert_eq!(s["text"], "MACH 2 > 1 FREE");
    assert_eq!(s["describe"], "MACH 2 needed, 1 free");
    assert_eq!(s["describe_by"], "MACH 1 short");
}

#[test]
fn a_per_voice_cost_counts_for_every_voice_against_the_pool_it_draws_from() {
    let mut cost = pool("machines", "voice_cost", u32::MAX, 0, "");
    cost["scale"] = json!(8);
    cost["largest"] = json!(0);
    cost["parentOwner"] = json!(CORE);
    cost["parentName"] = json!(CORE_POOLS[CORE_POOL_DSP_COST].0);
    let pools = json!([cost, core_pool(CORE_POOL_DSP_COST, 1000, 0, 0)]);
    let one = |units| json!({"claims": [claim("machines", "voice_cost", units)]});
    // 100 per voice is 800 of the 1000
    let got = ask(json!({"pools": pools, "needs": [one(100)]}));
    assert_eq!(got["each"][0], Value::Null);
    // 200 per voice is 1600: short of the DSP load, which is the pool that runs out
    let got = ask(json!({"pools": pools, "needs": [one(200)]}));
    let s = &got["each"][0];
    assert_eq!(
        (s["need"].clone(), s["free"].clone()),
        (json!(1600), json!(1000))
    );
    assert_eq!(s["text"], "DSP LOAD 1600 > 1000 FREE");
    // a second module with a cheaper voice adds nothing: the largest counts; a dearer one adds the difference
    let got = ask(json!({"pools": pools, "needs": [one(100), one(60), one(120)]}));
    assert_eq!(got["set"], Value::Null);
    let got = ask(json!({"pools": pools, "needs": [one(100), one(126)]}));
    assert_eq!(got["set"]["index"], 1);
}

#[test]
fn an_empty_runtime_forgets_the_claims_of_the_modules_that_are_loaded() {
    let pools = json!([pool("machines", "types", 2, 2, "MACH")]);
    let needs = json!([{"claims": [claim("machines", "types", 2)]}]);
    assert!(ask(json!({"pools": pools, "needs": needs}))["each"][0].is_object());
    let got = ask(json!({"pools": pools, "needs": needs, "empty": true}));
    assert_eq!(got["each"][0], Value::Null);
}

#[test]
fn a_set_that_fits_in_turn_has_a_load_line_and_the_second_module_finds_less() {
    let pools = json!([
        core_pool(CORE_POOL_DSP_AREA, 524288, 0, 524280),
        core_pool(CORE_POOL_ARENA, 1_000_000, 0, 999_984),
    ]);
    let n = json!({"file_size": 2308, "ARENA": 32, "ARENA_XFER": 1392, "DSP_AREA": 265600, "DSP_ALIGN": 64});
    let got = ask(json!({"pools": pools, "needs": [n], "empty": true}));
    assert_eq!(got["each"][0], Value::Null);
    assert_eq!(got["set"], Value::Null);
    assert_eq!(got["line"], "DSP 51% CPU 1%");
    let got = ask(json!({"pools": pools, "needs": [n, n]}));
    assert_eq!(got["each"], json!([null, null]));
    assert_eq!(got["set"]["index"], 1);
    assert_eq!(got["set"]["pool"], CORE_POOLS[CORE_POOL_DSP_AREA].0);
}

#[test]
fn a_claim_on_a_pool_the_request_lacks_is_not_judged_and_bad_requests_are_refused() {
    let got =
        ask(json!({"pools": [], "needs": [{"ARENA": 9, "claims": [claim("fx", "slots", 9)]}]}));
    assert_eq!(got["each"], json!([null]));
    assert!(fit_json(b"{}").is_err());
    assert!(fit_json(b"[").is_err());
}

#[test]
fn a_label_shorter_than_four_characters_gives_the_whole_device_text() {
    // the label of the effect slots is `FX`: the runtime pads labels with spaces, and so does the request, or the popup text would end after the label
    let got = ask(json!({
        "pools": [pool("fx", "slots", 3, 3, "FX")],
        "needs": [{"claims": [claim("fx", "slots", 1)]}],
    }));
    let s = &got["each"][0];
    assert_eq!(s["text"], json!("FX 1 > 0 FREE"));
    assert_eq!(s["brief"], json!("FX 1>0"));
}

#[test]
fn a_claim_on_a_resource_that_is_not_offered_says_that_no_service_offers_it() {
    let mut pool = pool("fx", "widgets", 0, 0, "");
    pool["notOffered"] = json!(true);
    let got = ask(json!({"pools": [pool], "needs": [{"claims": [claim("fx", "widgets", 1)]}]}));
    let s = &got["each"][0];
    assert_eq!(s["notOffered"], true);
    // the device's own text
    assert_eq!(s["text"], "POOL 1 > 0 FREE");
    assert_eq!(s["describe_by"], "no service offers a resource it needs");
}

/// The firmware identities INFO reports (the start of the sha256 of the stock firmware): Digitone II 1.12, Digitakt II 1.17.
const DN2: &str = "7e5b8a733d4ab1fd";
const DT2: &str = "26c22f6652625ac2";

/// A device report: the DSP load with the headroom of its device and the voice offset its package says, and the voices' pool with `loaded` as its dearest
/// loaded machine, counted as that package counts it (no loaded machine in these cases takes a voice term).
fn report(fw: &str, offset: i32, headroom: u32, loaded: u32) -> Value {
    let mut cost = core_pool(CORE_POOL_DSP_COST, headroom, 16 * loaded, loaded);
    cost["voiceOffset"] = json!(offset);
    cost["fwId"] = json!(fw);
    let mut voices = pool("machines", "voice_cost", u32::MAX, 0, "");
    voices["used"] = json!(16 * loaded);
    voices["largest"] = json!(loaded);
    voices["parentOwner"] = json!(CORE);
    voices["parentName"] = json!(CORE_POOLS[CORE_POOL_DSP_COST].0);
    let mut fx = pool("fx", "cost", u32::MAX, 0, "");
    fx["largest"] = json!(u32::MAX);
    fx["parentOwner"] = json!(CORE);
    fx["parentName"] = json!(CORE_POOLS[CORE_POOL_DSP_COST].0);
    json!([voices, cost, fx])
}

const MORE_ROOM: &str = "updating digikit gives more room";

#[test]
fn a_machine_is_judged_by_the_rule_of_the_package_on_the_device() {
    // (device, the offset its package says, headroom, voice cost, fits, an update would help)
    let table = [
        (DN2, -7184, 92_796, 12_983, true, false),
        (DN2, -7184, 92_796, 12_984, false, false),
        (DN2, 0, 92_796, 5_799, true, false),
        (DN2, 0, 92_796, 5_800, false, true),
        (DN2, 0, 92_796, 13_000, false, false),
        (DT2, 1139, 194_244, 11_001, true, false),
        (DT2, 1139, 194_244, 11_002, false, false),
        (DT2, 0, 194_244, 12_140, true, false),
    ];
    for (fw, offset, headroom, cost, fits, helps) in table {
        let need = json!({"claims": [claim("machines", "voice_cost", cost)]});
        let got =
            ask(json!({"pools": report(fw, offset, headroom, 0), "needs": [need], "empty": true}));
        let case = format!("{fw} offset {offset} cost {cost}");
        assert_eq!(got["each"][0] == Value::Null, fits, "{case}");
        assert_eq!(got["set"] == Value::Null, fits, "{case}");
        if !fits {
            for said in [&got["each"][0], &got["set"]] {
                let text = said["describe"].as_str().unwrap();
                assert_eq!(text.ends_with(MORE_ROOM), helps, "{case}: {text}");
            }
        }
    }
}

#[test]
fn the_loaded_machines_of_an_older_package_are_restated_for_the_update() {
    // 5,000 a voice loaded takes 80,000 of 92,796; the update counts it as nothing, so an effect of 20,000 would fit then
    let need = json!({"claims": [claim("fx", "cost", 20_000)]});
    let got = ask(json!({"pools": report(DN2, 0, 92_796, 5_000), "needs": [need]}));
    assert!(
        got["each"][0]["describe"]
            .as_str()
            .unwrap()
            .ends_with(MORE_ROOM)
    );
}

#[test]
fn a_machine_on_an_unknown_device_is_never_said_to_fit() {
    for fw in [json!("0123456789abcdef"), Value::Null] {
        let mut pools = report(DN2, -7184, 92_796, 0);
        pools[1]["fwId"] = fw.clone();
        let machine = json!({"claims": [claim("machines", "voice_cost", 1)]});
        let effect = json!({"claims": [claim("fx", "cost", 1)]});
        let got = ask(json!({"pools": pools, "needs": [effect, machine], "empty": true}));
        assert_eq!(got["each"][0], Value::Null, "{fw}: no machine, no question");
        assert_eq!(got["each"][1]["unchecked"], true, "{fw}");
        assert_eq!(got["set"]["index"], 1, "{fw}");
        let text = got["each"][1]["describe"].as_str().unwrap();
        assert!(text.contains("does not know the device"), "{text}");
    }
}
