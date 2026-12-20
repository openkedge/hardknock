// SPDX-License-Identifier: Apache-2.0
mod support;
use support::Fixture;

#[test]
fn live_inventory_never_starts_a_model_or_opens_a_home() {
    let f = Fixture::new();
    let output = f.cli(&["benchmark", "transfer", "--suite", "live"], 0);
    let result = &output["result"];
    assert_eq!(result["status"], "inventory_only");
    assert!(result["offline"].as_array().unwrap().is_empty());
    let cells = result["live"]["cells"].as_array().unwrap();
    assert_eq!(cells.len(), 4);
    for c in cells {
        assert!(matches!(c["status"].as_str(), Some("BLOCKED" | "NOT RUN")));
        assert_eq!(c["trials"], 0);
        assert!(c["outcomes"].is_null());
    }
    let data = f.temp.path().join("data.json");
    std::fs::write(&data, r#"[{"trace":"private-output"}]"#).unwrap();
    let error = f
        .command()
        .args([
            "benchmark",
            "transfer",
            "--suite",
            "live",
            "--live-evidence",
        ])
        .arg(data)
        .output()
        .unwrap();
    assert!(!error.status.success());
    assert!(!String::from_utf8_lossy(&error.stderr).contains("private-output"));
    assert!(!f.home.exists());
    f.assert_source_unchanged();
}

#[test]
fn published_sample_retains_every_pair_and_matches_the_corpus() {
    let raw = include_str!("../docs/benchmarks/experience-transfer-v1.json");
    let report: serde_json::Value = serde_json::from_str(raw).unwrap();
    assert_eq!(report["status"], "completed");
    let suites = report["offline"].as_array().unwrap();
    assert_eq!(suites.len(), 2);
    for suite in suites {
        let input = match suite["suite"].as_str().unwrap() {
            "deterministic" => include_str!("../fixtures/transfer/deterministic.json"),
            "held-out" => include_str!("../fixtures/transfer/held-out.json"),
            name => panic!("unexpected partition {name}"),
        };
        assert_eq!(
            suite["corpus_digest"],
            blake3::hash(input.as_bytes()).to_hex().as_str()
        );
        let cases: Vec<serde_json::Value> = serde_json::from_str(input).unwrap();
        let rows = suite["observations"].as_array().unwrap();
        assert_eq!(rows.len(), cases.len());
        assert_eq!(suite["errors"], serde_json::json!([]));
        for (row, case) in rows.iter().zip(cases) {
            assert_eq!(row["scenario"]["id"], case["id"]);
            assert_eq!(row["observations"].as_array().unwrap().len(), 4);
            assert_eq!(row["evidence_digest"].as_str().unwrap().len(), 64);
        }
        for arm in ["stateless", "static", "notes", "hardknock"] {
            let summary = suite["summary"]["arms"]
                .as_array()
                .unwrap()
                .iter()
                .find(|o| o["arm"] == arm)
                .unwrap();
            let values = rows
                .iter()
                .map(|r| {
                    r["observations"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .find(|o| o["arm"] == arm)
                        .unwrap()
                })
                .collect::<Vec<_>>();
            for (key, field) in [
                ("successes", "verified"),
                ("recurrences", "recurred"),
                ("hard_scope_violations", "hard_scope_violation"),
                ("delivered", "delivered"),
                ("followed", "followed"),
            ] {
                assert_eq!(
                    summary[key],
                    values.iter().filter(|v| v[field] == true).count()
                );
            }
        }
    }
}
