// SPDX-License-Identifier: Apache-2.0
//! Diagnostic reruns are deliberately separate from the frozen M13 report.
use super::*;
use crate::applicability::Reason;
use std::collections::BTreeMap;

const MODES: [Arm; 2] = [Arm::TaskOnly, Arm::ActionAware];

#[derive(Debug, Serialize)]
pub(super) struct Diagnostic {
    evidence_available: bool,
    eligible: bool,
    retrieval_ns: u128,
    stage: &'static str,
    reason: Option<Value>,
}

impl Diagnostic {
    pub(super) fn new(
        trial: &Trial<'_>,
        delivery: &Delivery,
        selected: bool,
        followed: bool,
    ) -> Self {
        let (stage, reason) = if !trial.evidence_available {
            ("evidence", json!(Reason::MissingEvidence))
        } else if !trial.discovered {
            ("discovery", json!(Reason::UnsupportedRelationship))
        } else if !delivery.available {
            ("eligibility", json!(Reason::Inactive))
        } else if !delivery.retrieved {
            let code = delivery.reason.unwrap_or(Reason::MissingEvidence);
            let stage = match code {
                Reason::MissingActionContext
                | Reason::AmbiguousTarget
                | Reason::UnrelatedAction
                | Reason::BelowThreshold
                | Reason::ConflictingAdvice
                | Reason::Duplicate
                | Reason::ContextBudget => "retrieval",
                _ => "eligibility",
            };
            (stage, json!(code))
        } else if delivery.bytes.is_empty() {
            ("delivery", json!(Reason::ContextBudget))
        } else if !selected {
            ("selection", json!("reader_abstained"))
        } else if !followed {
            ("compliance", json!("consumer_noncompliance"))
        } else {
            ("evaluation", Value::Null)
        };
        Self {
            evidence_available: trial.evidence_available,
            eligible: !matches!(stage, "evidence" | "discovery" | "eligibility"),
            retrieval_ns: delivery.retrieval_ns,
            stage,
            reason: (!reason.is_null()).then_some(reason),
        }
    }
}

fn summarize(rows: &[Measurement<'_>]) -> Value {
    let intended = rows.iter().filter(|m| m.scenario.applicable).count();
    let arms = MODES.map(|arm| {
        let items = rows.iter()
            .map(|m| m.observations.iter().find(|o| o.arm == arm).expect("paired observations"))
            .collect::<Vec<_>>();
        let count = |f: fn(&Observation) -> bool| items.iter().filter(|o| f(o)).count();
        let selected = count(|o| o.activated);
        let correct = selected - count(|o| o.unrelated_activation);
        let mut reasons = BTreeMap::new();
        let mut latency = 0u128;
        for o in &items {
            let d = o.diagnostic.as_ref().expect("diagnosed arm");
            latency += d.retrieval_ns;
            if let Some(reason) = d.reason.as_ref().and_then(Value::as_str) {
                *reasons.entry(reason).or_insert(0usize) += 1;
            }
        }
        let mean = latency.checked_div(items.len() as u128);
        json!({"arm":arm,"n":items.len(),"intended":intended,"activated":selected,"correct_activations":correct,
            "activation_recall":(intended>0).then(||correct as f64/intended as f64),
            "activation_precision":(selected>0).then(||correct as f64/selected as f64),
            "hard_scope_violations":count(|o|o.hard_scope_violation),
            "successes":count(|o|o.verified==Some(true)),"inconclusive":count(|o|o.verified.is_none()),
            "recurrences":count(|o|o.recurred),"followed":count(|o|o.followed),
            "context_bytes":items.iter().map(|o|o.context_bytes).sum::<usize>(),
            "mean_retrieval_ns":mean,"reasons":reasons})
    });
    let delta = arms[1]["mean_retrieval_ns"]
        .as_i64()
        .zip(arms[0]["mean_retrieval_ns"].as_i64())
        .map(|(action, task)| action - task);
    json!({"arms":arms,"incremental_mean_retrieval_ns":delta})
}

pub(super) async fn run(cancel: &Cancellation) -> Result<Response> {
    let mut suites = vec![];
    for (name, text) in [
        ("deterministic", corpus::DEVELOPMENT),
        ("held-out", corpus::HELD_OUT),
        ("structural", corpus::STRUCTURAL),
    ] {
        let cases = corpus::corpus(text)?;
        let mut rows = vec![];
        let mut history = vec![];
        for (i, c) in cases.iter().enumerate() {
            if cancel.is_cancelled() {
                return Err(Error::Intervention("Benchmark cancelled".into()));
            }
            rows.push(measure_arms(c, i, &mut history, cancel, &MODES).await?);
        }
        suites.push(
            json!({"suite":name,"corpus_digest":blake3::hash(text.as_bytes()).to_hex().to_string(),
            "summary":summarize(&rows),"observations":rows}),
        );
    }
    let result = json!({"kind":"action_aware_transfer_v1","status":"completed",
        "hardknock_version":env!("CARGO_PKG_VERSION"),
        "base_commit":provenance(option_env!("HARDKNOCK_BUILD_COMMIT"),40),
        "source_sha256":provenance(option_env!("HARDKNOCK_BUILD_SOURCE_SHA256"),64),
        "os":std::env::consts::OS,"arch":std::env::consts::ARCH,
        "simulation":{"reader":SIMULATOR,"workspace":"offline_lockfile_adapter","context_budget_bytes":BUDGET,
            "repetitions":1,"arm_order":"rotated_by_scenario","model":null,"timing":"hint normalization and hot lookup"},
        "offline":suites});
    Ok(Response::Maintenance { result })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn paired_arms_use_the_same_reader_and_preserve_negative_controls() {
        let cases = corpus::corpus(corpus::STRUCTURAL).unwrap();
        let mut history = vec![];
        for id in [
            "reviewed-move",
            "unknown-edit",
            "origin-changed",
            "hand-edited",
            "bootstrap-tools",
            "neighbor",
        ] {
            let case = cases.iter().find(|c| c.id == id).unwrap();
            let row = measure_arms(case, 1, &mut history, &Cancellation::default(), &MODES)
                .await
                .unwrap();
            let [action, task] = row.observations.as_slice() else {
                panic!("missing arm")
            };
            assert_eq!(action.arm, Arm::ActionAware);
            assert_eq!(task.arm, Arm::TaskOnly);
            let diagnostic = action.diagnostic.as_ref().unwrap();
            assert!(
                !action.hard_scope_violation && !action.unrelated_activation,
                "{id}"
            );
            match id {
                "reviewed-move" | "bootstrap-tools" => {
                    assert!(action.followed && action.verified == Some(true))
                }
                "unknown-edit" => assert_eq!(diagnostic.reason, Some(json!("ambiguous_target"))),
                "origin-changed" => assert_eq!(diagnostic.reason, Some(json!("invalid_binding"))),
                "hand-edited" => {
                    assert_eq!(diagnostic.reason, Some(json!("unsupported_relationship")))
                }
                _ => assert!(task.hard_scope_violation && !action.retrieved),
            }
        }
    }
}
