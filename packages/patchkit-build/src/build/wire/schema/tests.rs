use super::*;
use prost_reflect::DescriptorPool;

const SERVICE: &str = r#"
syntax = "proto3";
package t;
import "dk/options.proto";
service S {
  rpc Get(Q) returns (R);
  rpc Set(Q) returns (R) {
    option idempotency_level = IDEMPOTENT;
  }
}
message Q { uint32 value = 1; }
message R { uint32 value = 1; }
"#;

fn texts() -> Vec<(String, String)> {
    let options = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../sdk/proto/dk/options.proto"),
    )
    .unwrap();
    vec![
        ("dk/options.proto".to_string(), options),
        ("t.proto".to_string(), SERVICE.to_string()),
    ]
}

#[test]
fn a_method_may_declare_idempotency_and_its_schema_is_read_as_before() {
    let schema = Schema::read_texts(&texts(), "t.proto").unwrap();
    let service = schema.service.unwrap();
    assert_eq!(
        service
            .methods
            .iter()
            .map(|m| m.name.as_str())
            .collect::<Vec<_>>(),
        ["Get", "Set"]
    );
}

#[test]
fn the_descriptor_set_for_the_typescript_generator_keeps_the_declared_idempotency() {
    let set = Schema::descriptor_set_texts(&texts(), "t.proto").unwrap();
    let pool = DescriptorPool::decode(set.as_slice()).unwrap();
    let service = pool.get_service_by_name("t.S").unwrap();
    let level = |name: &str| {
        let method = service.methods().find(|m| m.name() == name).unwrap();
        method
            .options()
            .get_field_by_name("idempotency_level")
            .map(|v| v.as_enum_number().unwrap())
            .unwrap_or(0)
    };
    assert_eq!(level("Get"), 0);
    assert_eq!(level("Set"), 2, "IDEMPOTENT");
}
