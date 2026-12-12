use serde_json::Value;
use std::{fs, path::Path};
use yabs_core::bench_model::ReportV1;

fn assert_fields_preserved(original: &Value, roundtrip: &Value, path: &str) {
    match original {
        Value::Object(fields) => {
            for (key, value) in fields {
                let next = format!("{path}.{key}");
                // Optional nulls can be omitted by typed serialization.
                if !value.is_null() || roundtrip.get(key).is_some() {
                    assert_fields_preserved(value, &roundtrip[key], &next);
                }
            }
        }
        Value::Array(values) => {
            assert_eq!(
                roundtrip.as_array().map(Vec::len),
                Some(values.len()),
                "{path}"
            );
            for (index, value) in values.iter().enumerate() {
                assert_fields_preserved(value, &roundtrip[index], &format!("{path}[{index}]"));
            }
        }
        _ => assert_eq!(original, roundtrip, "{path}"),
    }
}

#[test]
fn historical_reports_preserve_every_observed_field() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/compat_fixtures");
    let mut paths: Vec<_> = fs::read_dir(dir).unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "json"))
        .collect();
    paths.sort();
    assert!(paths.len() >= 14);
    for path in paths {
        let name = path.file_name().unwrap().to_str().unwrap();
        let data = fs::read(&path).unwrap_or_else(|err| panic!("{name}: {err}"));
        let original: Value = serde_json::from_slice(&data).unwrap();
        let report: ReportV1 = serde_json::from_slice(&data).unwrap();
        assert!(
            ReportV1::supports_schema_version(&report.schema_version),
            "{name}"
        );
        let encoded = serde_json::to_value(report).unwrap();
        assert_fields_preserved(&original, &encoded, name);
        let replayed: ReportV1 = serde_json::from_value(encoded.clone()).unwrap();
        assert_eq!(serde_json::to_value(replayed).unwrap(), encoded, "{name}");
    }
}
