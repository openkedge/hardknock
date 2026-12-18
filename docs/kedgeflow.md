# KedgeFlow proposal handoff

`hardknock effect kedgeflow EFFECT_ID --binding /private/path/binding.json`
renders a local, unsigned proposal for a **single prepared effect**. Keep
both input and output private. The output contains exact effect parameters
and external identity and delegation references. Never put bearer tokens,
private keys or preparation tokens in the binding.

The output's `payload` targets the KedgeFlow v0.9 `Proposal` definition in
the proposed KF-JSON-0.2 profile. The surrounding diagnostic object carries
the local classification and `execution_authority: false`. It is unsuitable
for submission as a signed envelope.

| Local source | Receiving side |
| --- | --- |
| Effect ID and scope hash | Proposal identifier and intent, bound to the frozen effect |
| Operation, target and payload | Explicit external action and resource mapping, exact JSON object parameters |
| Prepared effect and before-snapshot | Check scope, version, fingerprint and expiry. Obtain an independent state digest for the bound resource. |
| Classification | Local context for the reviewer. KedgeFlow performs admission independently. |
| Local authorization and receipts | Remain local. The receiving authority must issue its own grant and supply its own receipts. |
| Unknown result | Stop dispatch. Reconcile with the executing authority before deciding what happened. |

## Binding contract

Use `hardknock effect show EFFECT_ID` privately to inspect the prepared
scope hash and before-snapshot fingerprint. The binding is a regular JSON
file, at most 64 KiB. Supply the following fields from an independently
verified mapping. Replace all illustrative values, including timestamps
in UTC milliseconds, before use.

```json
{
  "scope_hash": "<prepared.scope_hash>",
  "snapshot_fingerprint": "<prepared.before.fingerprint>",
  "tenant": "example",
  "subject": {"iss": "https://login.example.org", "sub": "operator"},
  "workload_id": "spiffe://example.org/agent",
  "delegation": {
    "access_token_digest": "<64 lowercase hex digits>",
    "dpop_jkt": "<43 base64url characters>",
    "authorization_server": "https://login.example.org",
    "token_audience": "https://admission.example.org",
    "scopes": ["service.update"],
    "expires_at": 0
  },
  "action": {"id": "example:action:update", "version": "1.0", "digest": "<registered descriptor digest>"},
  "resource": {"id": "example:service-a", "incarnation": "instance-1"},
  "state_digest": "<independent state digest>",
  "expires_at": 0
}
```

Hardknock checks local consistency, shape and expiry. Before signing, the
receiver must recheck identity, delegation, scope, target incarnation,
snapshot freshness, descriptor, action semantics, parameter schema and
evidence. This command never contacts a service, changes local effect state
or resolves unknown outcomes. Keep one execution authority for an operation.
Do not follow an external dispatch with a local commit of the same effect.
See [local effects](effects.md) for the existing reconciliation flow.
