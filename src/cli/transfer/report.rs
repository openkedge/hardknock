// SPDX-License-Identifier: Apache-2.0
use super::*;
use std::collections::BTreeMap;

fn rate(n: usize, d: usize) -> Option<f64> {
    (d > 0).then(|| n as f64 / d as f64)
}

// Each element is an entire paired scenario, never a replay arm or a tool call.
pub(super) fn paired(deltas: &[f64]) -> Value {
    if deltas.is_empty() {
        return json!({"pairs":0,"difference":null,"scenario_resampling_95":null});
    }
    let n = deltas.len();
    let mean = deltas.iter().sum::<f64>() / n as f64;
    let mut seed = 0x517cc1b727220a95u64;
    let mut samples = Vec::with_capacity(2000);
    for _ in 0..2000 {
        let mut sum = 0.0;
        for _ in 0..n {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            sum += deltas[(seed % n as u64) as usize];
        }
        samples.push(sum);
    }
    samples.sort_unstable_by(f64::total_cmp);
    json!({"pairs":n,"difference":mean,"positive":deltas.iter().filter(|d|**d>0.0).count(),
        "negative":deltas.iter().filter(|d|**d<0.0).count(),
        "scenario_resampling_95":[samples[49]/n as f64,samples[1949]/n as f64]})
}
fn observation<'a>(m: &'a Measurement<'_>, arm: Arm) -> &'a Observation {
    m.observations
        .iter()
        .find(|o| o.arm == arm)
        .expect("all four paired arms")
}
fn summarize(rows: &[Measurement<'_>]) -> Value {
    let eligible = rows
        .iter()
        .filter(|m| m.producer_outcomes == [Outcome::Failure, Outcome::Success])
        .count();
    let discovered = rows.iter().filter(|m| m.discovered).count();
    let promotions = rows.iter().filter(|m| m.promoted).count();
    let erroneous = rows.iter().filter(|m| m.erroneous_promotion).count();
    let arms=ARMS.map(|arm|{
        let items=rows.iter().map(|m|observation(m,arm)).collect::<Vec<_>>();
        let count=|f:fn(&Observation)->bool| items.iter().filter(|o|f(o)).count();
        let completed=count(|o|o.verified==Some(true));
        let controls=rows.iter().filter(|m|!m.scenario.applicable).count();
        let recurring=rows.iter().filter(|m|m.recurring_challenge && observation(m,arm).verified.is_some()).count();
        let mut failures=BTreeMap::new();
        for cause in items.iter().filter_map(|o|o.cause){*failures.entry(cause).or_insert(0usize)+=1;}
        let mut times=items.iter().filter_map(|o|o.time_to_success_ms).collect::<Vec<_>>();
        times.sort_unstable();
        let median=if times.is_empty(){None}else{Some((times[(times.len()-1)/2]+times[times.len()/2]) as f64/2.)};
        json!({"arm":arm,"n":items.len(),"successes":completed,"completion_rate":rate(completed,items.len()),
            "inconclusive":count(|o|o.verified.is_none()),"recurrence_opportunities":recurring,"recurrences":count(|o|o.recurred),
            "recurrence_rate":rate(count(|o|o.recurred),recurring),"available":count(|o|o.available),"retrieved":count(|o|o.retrieved),
            "delivered":count(|o|o.delivered),"activated":count(|o|o.activated),"followed":count(|o|o.followed),
            "controls":controls,"unrelated_activations":count(|o|o.unrelated_activation),
            "unrelated_activation_rate":rate(count(|o|o.unrelated_activation),controls),
            "hard_scope_violations":count(|o|o.hard_scope_violation),"abstention_rate":rate(count(|o|!o.activated),items.len()),
            "tool_calls":items.iter().map(|o|o.tool_calls).sum::<usize>(),"median_success_ms":median,
            "human_interventions":items.iter().map(|o|o.human_interventions).sum::<usize>(),"tokens":null,
            "context_bytes":items.iter().map(|o|o.context_bytes).sum::<usize>(),"issues":failures})
    });
    let comparisons = [Arm::Stateless, Arm::Static, Arm::Notes].map(|baseline| {
        let mut success = vec![];
        let mut avoided = vec![];
        for m in rows {
            let d = observation(m, Arm::Hardknock);
            let b = observation(m, baseline);
            if let (Some(x), Some(y)) = (d.verified, b.verified) {
                success.push(f64::from(x) - f64::from(y));
                if m.recurring_challenge {
                    avoided.push(f64::from(b.recurred) - f64::from(d.recurred));
                }
            }
        }
        json!({"baseline":baseline,"hardknock_minus_baseline_success":paired(&success),
            "baseline_minus_hardknock_recurrence":paired(&avoided)})
    });
    json!({"scenarios":rows.len(),"arms":arms,"paired":comparisons,
        "discovery_opportunities":eligible,"discovered":discovered,
        "discovery_rate":rate(rows.iter().filter(|m|m.discovered && m.producer_outcomes==[Outcome::Failure,Outcome::Success]).count(),eligible),
        "promoted":promotions,"erroneous_promotions":erroneous,"erroneous_promotion_rate":rate(erroneous,promotions),
        "replay_trials":rows.iter().map(|m|m.replay_outcomes.len()).sum::<usize>(),
        "replay_ms":rows.iter().map(|m|m.replay_ms).sum::<u128>(),
        "review_items":rows.iter().map(|m|m.review_items).sum::<usize>()})
}

pub(super) async fn run(name: &str, text: &str, cancel: &Cancellation) -> Result<Value> {
    let cases = corpus::corpus(text)?;
    let mut rows = vec![];
    let mut errors = vec![];
    let mut history = vec![];
    for (i, c) in cases.iter().enumerate() {
        if cancel.is_cancelled() {
            return Err(Error::Intervention("Benchmark cancelled".into()));
        }
        match measure(c, i, &mut history, cancel).await {
            Ok(row) => rows.push(row),
            Err(_) => errors
                .push(json!({"scenario":c.id,"status":"failed","cause":"fixture_or_runner_error"})),
        }
    }
    if cancel.is_cancelled() {
        return Err(Error::Intervention("Benchmark cancelled".into()));
    }
    Ok(
        json!({"suite":name,"status":if errors.is_empty(){"completed"}else{"partial"},
        "scheduled":cases.len(),"errors":errors,"corpus_digest":blake3::hash(text.as_bytes()).to_hex().to_string(),
        "summary":summarize(&rows),"observations":rows}),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pairs_retain_losses_and_empty_strata() {
        let d = paired(&[1., 0., -1., 0.]);
        assert_eq!(d["difference"], 0.0);
        assert_eq!(d["negative"], 1);
        assert_eq!(d, paired(&[1., 0., -1., 0.]));
        assert!(paired(&[])["difference"].is_null());
        assert_eq!(rate(0, 0), None);
    }
}
