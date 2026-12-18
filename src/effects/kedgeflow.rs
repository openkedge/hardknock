// SPDX-License-Identifier: Apache-2.0
//! Offline mapping to the KedgeFlow v0.9 Proposal payload. Never signs,
//! admits, dispatches, or synthesizes remote evidence from local observations.
use super::{Effect, EffectLifecycle, PreparedEffect};
use crate::{Error, Result};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

const MAX_INTEGER: i64 = 9_007_199_254_740_991;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProposalBinding {
    scope_hash: String,
    snapshot_fingerprint: String,
    tenant: String,
    subject: Subject,
    workload_id: String,
    delegation: Delegation,
    action: Action,
    resource: Resource,
    state_digest: String,
    expires_at: i64,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Subject {
    iss: String,
    sub: String,
}
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Delegation {
    access_token_digest: String,
    dpop_jkt: String,
    authorization_server: String,
    token_audience: String,
    scopes: Vec<String>,
    expires_at: i64,
}
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Action {
    id: String,
    version: String,
    digest: String,
}
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Resource {
    id: String,
    incarnation: String,
}

fn valid_parameters(value: &Value) -> bool {
    match value {
        Value::Number(n) => n
            .as_i64()
            .is_some_and(|i| (-MAX_INTEGER..=MAX_INTEGER).contains(&i)),
        Value::Array(a) => a.iter().all(valid_parameters),
        Value::Object(m) => m.values().all(valid_parameters),
        _ => true,
    }
}

pub fn proposal(
    effect: &Effect,
    prepared: &PreparedEffect,
    binding: ProposalBinding,
) -> Result<Value> {
    let now = Utc::now();
    let snapshot = &prepared.before;
    let Some(version) = snapshot.version.as_ref().filter(|s| !s.is_empty()) else {
        return Err(Error::Intervention(
            "KedgeFlow handoff requires a versioned baseline".into(),
        ));
    };
    if effect.lifecycle != EffectLifecycle::Prepared
        || prepared.expired(now)
        || prepared.effect_id != effect.id
        || prepared.adapter != effect.adapter
        || snapshot.effect_id != effect.id
        || snapshot.adapter != effect.adapter
        || snapshot.target != effect.target
        || prepared.scope_hash != effect.scope_hash()?
        || binding.scope_hash != prepared.scope_hash
        || binding.snapshot_fingerprint != snapshot.fingerprint
        || !effect.payload.is_object()
        || !valid_parameters(&effect.payload)
    {
        return Err(Error::Intervention("Expected an unexpired prepared effect with the pinned scope, snapshot and object parameters".into()));
    }
    let id = |s: &str| {
        s.len() <= 512
            && s.as_bytes().first().is_some_and(u8::is_ascii_alphanumeric)
            && s.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b":._/@-".contains(&b))
    };
    let digest = |s: &str| {
        s.len() == 64
            && s.bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    };
    let https = |s: &str| {
        s.strip_prefix("https://").is_some_and(|rest| {
            !rest.is_empty()
                && !rest.starts_with(['/', '?'])
                && !rest.contains('#')
                && !rest.chars().any(|c| c.is_control() || c.is_whitespace())
        })
    };
    let d = &binding.delegation;
    let scopes = d.scopes.iter().collect::<std::collections::BTreeSet<_>>();
    let valid_until = |t: i64| t > now.timestamp_millis() && t <= MAX_INTEGER;
    let qid = format!("{}:q:{}", binding.tenant, effect.id);
    if !id(&qid)
        || !id(&binding.tenant)
        || !id(&binding.resource.id)
        || binding.resource.incarnation.is_empty()
        || !id(&binding.action.id)
        || !digest(&binding.action.digest)
        || !regex::Regex::new(r"^[0-9]+\.[0-9]+(\.[0-9]+)?$")
            .expect("version")
            .is_match(&binding.action.version)
        || !digest(&binding.state_digest)
        || snapshot.captured_at > now
        || snapshot.captured_at.timestamp_millis() < 0
        || !valid_until(binding.expires_at)
        || !https(&binding.subject.iss)
        || binding.subject.sub.is_empty()
        || !regex::Regex::new(r"^spiffe://[a-z0-9.-]+(/[A-Za-z0-9._~-]+)*$")
            .expect("workload")
            .is_match(&binding.workload_id)
        || !https(&d.authorization_server)
        || !https(&d.token_audience)
        || !digest(&d.access_token_digest)
        || !valid_until(d.expires_at)
        || d.dpop_jkt.len() != 43
        || !d
            .dpop_jkt
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b))
        || scopes.is_empty()
        || scopes.len() != d.scopes.len()
        || scopes.iter().any(|s| s.is_empty())
    {
        return Err(Error::InvalidInput(
            "Invalid or stale KedgeFlow binding".into(),
        ));
    }
    // The independent provider supplies the resource identity, descriptor,
    // delegation reference and protocol digest. The local hash only pins input.
    let observed = snapshot.captured_at.timestamp_millis();
    Ok(json!({
        "profile":"KF-JSON-0.2","kind":"unsigned_proposal","execution_authority":false,
        "scope_hash":prepared.scope_hash,"classification":effect.classification,
        "payload":{
            "qid":qid,"tenant":binding.tenant,
            "subject":binding.subject,"workload_id":binding.workload_id,"delegation":binding.delegation,
            "intent":format!("Hardknock prepared effect {} scope {}",effect.id,prepared.scope_hash),
            "action":binding.action,"resources":[binding.resource],"parameters":effect.payload,
            "dependencies":[],"baseline_state":[{"resource":binding.resource,"version":version,
                "state_digest":binding.state_digest,"observed_at":observed,"expires_at":binding.expires_at}],
            "requested_completion":"commit_bound","created_at":observed,"workflow":null
        }
    }))
}
