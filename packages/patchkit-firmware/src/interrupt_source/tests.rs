use super::*;

fn file(vector: u32, level: u32, devices: &str) -> String {
    format!(
        "[[interrupt]]\nname = \"cf.rtos.interrupt.x\"\nvector = {vector}\ncontroller = 0xfc050000\nsource = 14\nlevel = {level}\nstock = \"s\"\ndevices = [{devices}]\nusers = []\nmark = \"D\"\ndoc = \"d\""
    )
}

#[test]
fn a_source_agrees_with_itself() {
    let text = |t: String| parse(&t).unwrap_err().to_string();
    assert!(text(file(205, 6, "\"dt2\"")).contains("is not source 14"));
    assert!(text(file(206, 7, "\"dt2\"")).contains("level 7"));
    assert!(text(file(206, 6, "")).contains("no devices"));
    let twice = [file(206, 6, "\"dt2\""), file(206, 6, "\"dn2\"")].join("\n");
    assert!(text(twice).contains("twice"));
    parse(FILE).unwrap();
}
