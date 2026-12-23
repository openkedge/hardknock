// SPDX-License-Identifier: Apache-2.0
//! Score externally collected, de-identified live trial blocks. Never launch a host.
use super::*;
use std::{
    collections::{BTreeMap, BTreeSet},
    io::Read,
    os::unix::fs::OpenOptionsExt,
    path::Path,
};

#[derive(Clone, Copy, Debug, Deserialize, Serialize, Eq, Ord, PartialEq, PartialOrd)]
#[serde(rename_all = "snake_case")]
enum Host {
    Claude,
    Codex,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Agent {
    host: Host,
    version: [u32; 3],
    model_digest: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Run {
    session: String,
    context: String,
    evidence: String,
    verified: Option<bool>,
    recurred: Option<bool>,
    delivered: bool,
    followed: bool,
    tool_calls: u32,
    elapsed_ms: u64,
    interventions: u32,
    tokens: Option<u64>,
    context_bytes: u32,
}
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Block {
    scenario: String,
    repeat: u32,
    producer: Agent,
    producer_session: String,
    consumer: Agent,
    hardknock_commit: String,
    snapshot: String,
    evaluator_digest: String,
    configuration_digest: String,
    lesson_revision: Option<u32>,
    stateless: Run,
    static_guide: Run,
    notes: Run,
    hardknock: Run,
}

fn invalid() -> Error {
    Error::InvalidInput("Expected bounded, de-identified paired live observations with fresh sessions and at least two repeats per scenario".into())
}

fn score(blocks: &[Block]) -> Result<Value> {
    let cases = corpus::corpus(corpus::HELD_OUT)?;
    let mut sessions = BTreeSet::new();
    let mut contexts = BTreeSet::new();
    let mut evidence = BTreeSet::new();
    let mut groups = BTreeMap::<_, BTreeMap<_, Vec<&Block>>>::new();
    if blocks.is_empty() {
        return Err(invalid());
    }
    for b in blocks {
        if !cases.iter().any(|c| c.id == b.scenario)
            || provenance(Some(&b.hardknock_commit), 40).is_none()
            || provenance(Some(&b.snapshot), 40).is_none()
            || !sessions.insert(&b.producer_session)
            || [
                &b.producer_session,
                &b.evaluator_digest,
                &b.configuration_digest,
            ]
            .into_iter()
            .chain(b.producer.model_digest.iter())
            .chain(b.consumer.model_digest.iter())
            .any(|v| !crate::portable::valid_hash(v))
        {
            return Err(invalid());
        }
        for r in [&b.stateless, &b.static_guide, &b.notes, &b.hardknock] {
            if !sessions.insert(&r.session)
                || !contexts.insert(&r.context)
                || !evidence.insert(&r.evidence)
                || [&r.session, &r.context, &r.evidence]
                    .into_iter()
                    .any(|v| !crate::portable::valid_hash(v))
                || (r.followed && !r.delivered)
                || (r.recurred == Some(true) && r.verified != Some(false))
            {
                return Err(invalid());
            }
        }
        let repeats = groups
            .entry((b.producer.host, b.consumer.host))
            .or_default()
            .entry(&b.scenario)
            .or_default();
        if repeats.iter().any(|p| {
            p.repeat == b.repeat
                || p.snapshot != b.snapshot
                || p.configuration_digest != b.configuration_digest
                || p.evaluator_digest != b.evaluator_digest
                || p.hardknock_commit != b.hardknock_commit
                || p.producer.version != b.producer.version
                || p.consumer.version != b.consumer.version
                || p.producer.model_digest != b.producer.model_digest
                || p.consumer.model_digest != b.consumer.model_digest
        }) {
            return Err(invalid());
        }
        repeats.push(b);
    }
    let mut results = vec![];
    for ((producer, consumer), cases) in groups {
        if cases.values().any(|runs| runs.len() < 2) {
            return Err(invalid());
        }
        for baseline in [Arm::Stateless, Arm::Static, Arm::Notes] {
            let mut deltas = vec![];
            let mut inconclusive = 0;
            let mut pairs = 0;
            for runs in cases.values() {
                let mut differences = vec![];
                for b in runs {
                    let other = match baseline {
                        Arm::Stateless => &b.stateless,
                        Arm::Static => &b.static_guide,
                        Arm::Notes => &b.notes,
                        Arm::Hardknock | Arm::TaskOnly | Arm::ActionAware => unreachable!(),
                    };
                    if let (Some(d), Some(a)) = (b.hardknock.verified, other.verified) {
                        differences.push(f64::from(d) - f64::from(a));
                        pairs += 1;
                    } else {
                        inconclusive += 1;
                    }
                }
                if !differences.is_empty() {
                    deltas.push(differences.iter().sum::<f64>() / differences.len() as f64);
                }
            }
            results.push(json!({"producer":producer,"consumer":consumer,"baseline":baseline,"completed_pairs":pairs,
                "inconclusive_pairs":inconclusive,"scenarios":cases.len(),"scenario_weighted_success_difference":report::paired(&deltas)}));
        }
    }
    Ok(
        json!({"kind":"external_unverified","qualification_granted":false,"comparisons":results,"observations":blocks}),
    )
}
pub(super) fn read(path: &Path) -> Result<Value> {
    let file = fs::OpenOptions::new()
        .read(true)
        .custom_flags(nix::libc::O_NOFOLLOW | nix::libc::O_NONBLOCK)
        .open(path)?;
    if !file.metadata()?.is_file() {
        return Err(invalid());
    }
    let mut bytes = vec![];
    file.take(4_194_305).read_to_end(&mut bytes)?;
    if bytes.len() > 4_194_304 {
        return Err(invalid());
    }
    let blocks: Vec<Block> = serde_json::from_slice(&bytes).map_err(|_| invalid())?;
    score(&blocks)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn synthetic(case: &str, repeat: u32, success: bool) -> Block {
        let fingerprint = |name: &str| crate::portable::hash(&(case, repeat, name)).unwrap();
        let agent = || Agent {
            host: Host::Claude,
            version: [0, 0, 0],
            model_digest: None,
        };
        let run = |arm: &str, verified: bool| Run {
            session: fingerprint(&format!("{arm}/s")),
            context: fingerprint(&format!("{arm}/c")),
            evidence: fingerprint(&format!("{arm}/e")),
            verified: Some(verified),
            recurred: None,
            delivered: false,
            followed: false,
            tool_calls: 1,
            elapsed_ms: 0,
            interventions: 0,
            tokens: None,
            context_bytes: 0,
        };
        Block {
            scenario: case.into(),
            repeat,
            producer: agent(),
            consumer: agent(),
            producer_session: fingerprint("a"),
            hardknock_commit: "0".repeat(40),
            snapshot: "1".repeat(40),
            configuration_digest: "2".repeat(64),
            evaluator_digest: "3".repeat(64),
            lesson_revision: Some(1),
            stateless: run("a", !success),
            static_guide: run("b", true),
            notes: run("c", false),
            hardknock: run("d", success),
        }
    }
    #[test]
    fn repeats_are_not_independent_and_cannot_reuse_sessions() {
        let mut rows = vec![synthetic("ledger-wire", 1, true)];
        assert!(score(&rows).is_err());
        rows.extend([
            synthetic("ledger-wire", 2, true),
            synthetic("ledger-wire", 3, true),
            synthetic("tenant-policy", 1, false),
            synthetic("tenant-policy", 2, false),
        ]);
        let result = score(&rows).unwrap();
        assert_eq!(result["qualification_granted"], false);
        let summary = &result["comparisons"][0];
        assert_eq!(summary["completed_pairs"], 5);
        assert_eq!(
            summary["scenario_weighted_success_difference"]["difference"],
            0.0
        );
        rows[0].hardknock.session = rows[1].producer_session.clone();
        assert!(score(&rows).is_err());
    }
}
