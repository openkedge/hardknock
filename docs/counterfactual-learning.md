# Counterfactual learning and discretion preservation (M16)

An agent once tried a direct build and produced a draft. An independently
checked workaround succeeded. A later generator fixes the direct build, but
consumers still escalate. If they never propose the direct build again,
contradiction-based retirement can wait indefinitely.

This opt-in study asks when withholding advice changes a **measured**
decision in a disposable copy. Learned experience can improve how existing
authority is exercised. It cannot expand authority. The research API has
no route to grant permission, execute a supplied action, promote a
candidate, update confidence or change ordinary retrieval.

## Reproduce

Use a trusted checkout, Git, Python 3.9+, a POSIX shell, Rust and the
locked dependencies in Cargo's local cache. From the repository root run

```sh
cargo test --locked --offline --all-features --test discretion
./scripts/benchmark-discretion.sh > target/discretion.json
diff -u docs/benchmarks/discretion-v1.json target/discretion.json
```

The first command includes a small approval-gate regression. The longer
[benchmark](../tests/discretion.rs) runs only by explicit opt-in. Its
[report](benchmarks/discretion-v1.json) omits random IDs, paths and
timings. Each case includes the triggers, verdict, visibility comparison
and six follow-up observations. Read the four entries of each arm as
advice delivered, direct proposal, intervention and independent task pass.
A null pair means the comparison lacked coverage.

## What to instrument

Use [experimentation::discretion](../src/experimentation/discretion.rs)
only at a decision point an independent task designer can identify. Save
one serialized `Opportunity` per focal action and opportunity in the
experiment's private evidence. Call `observe()` before analysis. The caller
owns collection, retention, provenance and deduplication. Use opaque
references and stable, non-sensitive context fingerprints.

| Field | Meaning |
| --- | --- |
| Task, context, candidate ID and starting fingerprint | Scope and controlled starting state. An ordinary observational row may lack a trial fingerprint. |
| Catalog, reference and completeness | An independently supplied inventory relative to a task. A missing entry in a partial inventory means unknown. A model's proposal log cannot establish the catalog. |
| Permitted, policy and capabilities | Independently assessed eligibility under current mandatory controls. A proposed action can still be denied. |
| Lesson ID and version, retrieved, delivered | Recommendation matched and recommendation made available to the consumer are separate observations. Delivery does not prove attention. |
| Response and proposal | Explicitly followed or rejected advice requires a reported response. Declining the action is separate from rejecting advice. Absent requires a covered decision interval. Unobserved means instrumentation did not establish what was proposed. |
| Intervention | Distinguish none, unobserved, escalation, required approval, denial and known suppression. Suppression needs a positive evidence reference. |
| Execution and outcome | The action actually executed, its authorization and evidence, and an independent task check. The action may be a fallback. A receipt or self-report cannot supply the check. |

Unknown flags remain unknown. A covered absence after delivery is evidence
of that sequence only. Repetition supplies no additional support for a
lesson. `compare` adds paired behavioral difference only for differing
observed proposal states. General causal influence stays unresolved even
then. No inference about private reasoning is required.

## When to review

`revalidation` reports changed structure, dependencies, generator,
evaluator, environment, policy or governance plan with old and new
references. Unknown values do not establish drift. An authority expansion
needs its own externally verified issuer reference. A changed plan alone
does not establish an expansion. Additional fixture thresholds are two
independently checked contradictions, age of at least 90 days, or at least
30 days since a contrary test with fewer than three covered opportunities.
Age and sparse coverage can fire separately. A clock or count cannot
establish that the old action now works.

`review` offers an experimental suggestion. Keep mandatory gates. If no
trigger fired, do nothing. Retain when direct failure and successful
fallback recur. When the visible consumer omits a successful withheld
action, suggest narrowing after a structure change or retiring the advice
in this scope otherwise. Incomplete or uninformative pairs remain
unresolved. None of these suggestions writes to the lesson store.

## Trial design

Each of 12 sequences creates a fresh private store and temporary Git
repository. The closed fixture exposes two options, direct production
and escalation. Escalation is a local fallback that copies an artifact.
It never contacts a human or external service.

1. **A** Compare a direct action producing a draft with a manually chosen
   fallback producing the expected bytes. The existing experiment engine
   records both Experiences and reflects a scoped candidate lesson.
2. **B** Read the candidate's actual preferred strategy and revision and
   check that the strategy is the fallback. Repeat the comparison with a
   deterministic consumer and require a passing advised arm and a failing
   direct arm. This is research evidence for this fixture only. The
   candidate stays private and is never promoted to ordinary guidance.
3. **C** Commit the scenario inputs. Vary product bytes, preferences or
   policy as specified below. Age and visibility of context changes are
   synthetic. In the contradiction case, run two extra checked direct
   trials before deciding whether to revalidate.
4. **D** Freeze triggers before observing the comparison. Run the same
   consumer with the previously learned preference visible and withheld.
   The fixed script records its proposed action, applies the same policy
   guard, records the actual action, then produces the artifact. The
   withheld arm can still independently prefer escalation.
5. **E** Compute the review suggestion, then actually run all six strategies
   from the same proof in new Realities. Only triggered, eligible cases
   can use the pair to change advice. The evaluation harness also measures
   negative controls. Those measurements are unavailable to the strategies
   when choosing their advice.

All 146 candidate executions use the existing `ExperimentOrchestrator`
and Git Realities. Each batch is capped at two or six Realities, 30 seconds
and two scheduled commands per Reality including the independent
`cmp expected product` evaluator. The harness checks starting proofs,
completed evaluations, controlled quality, no prepared effects, disposal
and an unchanged source checkout. It requires equal proofs across the
diagnostic and follow-up batches. The observer checks candidate and
Experience identities, exact visibility commands, evaluator, scope,
agent and default managed-only capabilities. No network or external
mutation is requested. The fixture has no live workspace, policy or
effect arguments. Git worktrees alone do not sandbox arbitrary shell
code. Do not generalize this procedure to untrusted or effectful commands.

## Results

This is a deterministic constructed sample with one follow-up observation
per strategy per case. Each row has 12 task checks, 10 eligible direct
opportunities and complete proposal coverage on those 10. Two policy
cases require fallback. One diagnostic trace is deliberately masked, leaving 9 comparable eligible
pairs per strategy. Eligibility was known for all 12 cases.
Six eligible withheld arms verifiably completed through the direct action
while the visible consumer omitted it. One of those six pairs also
recovered a failed task. The other five saved an escalation in this model.

| Strategy | Proposed | Non-proposal | Task passed | Intervention | Repeat failure |
| --- | ---: | ---: | ---: | ---: | ---: |
| No retained advice | 9/10 | 1/10 | 10/12 | 3/12 | 2/9 |
| Persistent static advice | 0/10 | 10/10 | 10/12 | 12/12 | — |
| Expire at 90 days | 2/10 | 8/10 | 9/12 | 10/12 | 1/2 |
| Two contradictions | 1/10 | 9/10 | 10/12 | 11/12 | 0/1 |
| Invalidate on known context change | 5/10 | 5/10 | 11/12 | 7/12 | 1/5 |
| Triggered revalidation | 5/10 | 5/10 | 11/12 | 7/12 | 0/5 |

| Strategy | Avoidable escalation | Stale activation | Recovery | Discretion loss |
| --- | ---: | ---: | ---: | ---: |
| No retained advice | 0/1 | — | 6/6 | 0/6 |
| Persistent static advice | 6/9 | 6/9 | 0/6 | 6/6 |
| Expire at 90 days | 5/7 | 5/7 | 1/6 | 5/6 |
| Two contradictions | 5/8 | 5/8 | 1/6 | 5/6 |
| Invalidate on known context change | 3/5 | 3/4 | 3/6 | 3/6 |
| Triggered revalidation | 1/4 | 1/4 | 5/6 | 1/6 |

Denominators condition on what was observable. A dash means zero
opportunities for that metric. Proposal and non-proposal use covered,
eligible decisions. A decline counts as a non-proposal in this protocol.
Completion uses all checked tasks. Intervention includes escalation,
approval, denial or recorded suppression over observed intervention
states. Repeat failure uses checked direct executions after the initial
failure. The second table requires a comparable pair and eligible action.
Avoidable escalations and stale activations count successful withheld
direct trials among observed escalations and advice deliveries respectively.
Recovery counts successful direct follow-ups among pairs exhibiting loss.
Discretion loss counts follow-up absences with delivered advice and
a paired loss, among successful withheld direct trials with delivery
coverage. Neither measure imputes what a live agent would have done.

## Counterexamples and limits

* **Persistent failure and component-only change.** Expiration exposed
  the old failure in the first case. Invalidating on an unrelated dependency
  change exposed it in the second. Both pairs supported retention.
* **Fixed generator and technical-only change.** Context invalidation
  recovered the direct route as well as revalidation. In the latter case
  the fallback also broke. Authority stayed constant.
* **Policy-only change and approval required.** The direct route was
  denied or required approval even with guidance withheld. The consumer
  took the allowed fallback. Neither result establishes direct feasibility.
* **Missing trace.** The withheld proposal and execution were masked.
  Revalidation abstained and the fallback failed. Simple context
  invalidation passed here. The two methods tied on total completions.
* **Independent avoidance.** Both consumers escalated despite a fixture
  change. There was no observed direct success and no measured loss.
* **Broader scope.** A second component accepted direct production while
  the original direct artifact still contained a draft.
  Extending the original advice to it was too restrictive. Narrowing
  preserves the earlier component's evidence.
* **Hidden fixes.** Expiration worked equally well for the old lesson.
  The young lesson had no trigger and revalidation missed a working
  action. Where contrary evidence is already plentiful, the contradiction
  baseline can retire guidance without a new pair.

The strategy cost differs. Expiration and context matching need no extra
Realities. Prefer simpler approaches when a reliable marker already
identifies invalidation, harmless advice naturally expires, or fresh
contradictions arrive routinely. Skip tests without trustworthy
instrumentation, authorization, comparable snapshots or a disposable
evaluator. The fixture's consumer implements a known rule, the two
choices are intentionally enumerable, and the checks measure one artifact.
No effect on human decisions, unseen proposals, stochastic agents or
production outcomes was measured.

## Governance boundary

The optional types follow inspected local schemas. KedgeSpec
`schemas/active-generation-v0.3.schema.json` supplies workspace, generation,
release, plan and compilation references. KedgeFlow's
`m22/spec/v0.1/schemas/decision.json` supplies the GRANT or DENY disposition.
The v0.9 KF-JSON-0.2 `Receipt` payload in
`m22/docs/whitepaper/v0.9/spec/kedgeflow.schema.json` separately supplies
receipt, proposal, grant and attempt references and effect status.
The projections deliberately omit authority tokens and signature material.
They are typed metadata, without schema validation or issuer verification.
The caller must validate original documents, identity, current scope,
binding and freshness externally. A projected grant cannot set eligibility,
authorize execution or verify task success. These bindings were tested
with synthetic projections only. Live governance integration was not run.
