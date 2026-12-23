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

#[test]
fn action_aware_report_preserves_pairs_and_counts_retrieval_violations() {
    let raw = include_str!("../docs/benchmarks/action-aware-transfer-v1.json");
    let report: serde_json::Value = serde_json::from_str(raw).unwrap();
    assert_eq!(report["status"], "completed");
    let suites = report["offline"].as_array().unwrap();
    assert_eq!(suites.len(), 3);
    let mut ids = std::collections::BTreeSet::new();
    for (suite, input) in suites.iter().zip([
        include_str!("../fixtures/transfer/deterministic.json"),
        include_str!("../fixtures/transfer/held-out.json"),
        include_str!("../fixtures/action-aware/structural.json"),
    ]) {
        assert_eq!(
            suite["corpus_digest"],
            blake3::hash(input.as_bytes()).to_hex().as_str()
        );
        let cases: Vec<serde_json::Value> = serde_json::from_str(input).unwrap();
        let rows = suite["observations"].as_array().unwrap();
        assert_eq!(rows.len(), cases.len());
        for (case, row) in cases.iter().zip(rows) {
            assert!(ids.insert(row["scenario"]["id"].as_str().unwrap()));
            assert_eq!(row["scenario"]["id"], case["id"]);
            assert_eq!(row["observations"].as_array().unwrap().len(), 2);
            assert_eq!(row["erroneous_promotion"], false);
        }
        for (i, mode) in ["task_only", "action_aware"].iter().enumerate() {
            let summary = &suite["summary"]["arms"][i];
            assert_eq!(summary["arm"], *mode);
            let mut violations = 0;
            let mut successes = 0;
            let mut correct = 0;
            let mut bytes = 0;
            for row in rows {
                let o = row["observations"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .find(|o| o["arm"] == *mode)
                    .unwrap();
                let applicable = row["scenario"]["applicable"] == true;
                let violation = !applicable && o["retrieved"] == true;
                assert_eq!(o["hard_scope_violation"], violation);
                assert!(o["diagnostic"]["eligible"].is_boolean());
                assert!(o["diagnostic"]["retrieval_ns"].is_u64());
                if o["followed"] != true {
                    assert!(o["diagnostic"]["reason"].is_string());
                }
                violations += usize::from(violation);
                successes += usize::from(o["verified"] == true);
                correct += usize::from(applicable && o["activated"] == true);
                bytes += o["context_bytes"].as_u64().unwrap();
            }
            assert_eq!(summary["hard_scope_violations"], violations);
            assert_eq!(summary["successes"], successes);
            assert_eq!(summary["correct_activations"], correct);
            assert_eq!(summary["context_bytes"], bytes);
        }
    }
}
