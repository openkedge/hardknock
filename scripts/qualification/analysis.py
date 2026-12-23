# SPDX-License-Identifier: Apache-2.0
"""Paired scoring with clustered resampling. No target labels enter the reader."""
from collections import Counter, defaultdict
from random import Random
from statistics import mean

from bench import ARMS, PROTOCOL

LABELS = {item["id"]: item for item in PROTOCOL["conditions"]}


def rate(events):
    values = list(events)
    return dict(n=sum(values), total=len(values),
                rate=round(mean(values), 6) if values else None)


def totals(records, arm):
    statuses = Counter(record["arms"][arm]["status"] for record in records)
    rows = [(record["arms"][arm], LABELS[record["case"]]) for record in records
            if record["arms"][arm]["status"] == "completed"]
    return dict(
        statuses={s: statuses[s] for s in ("completed", "interrupted", "blocked", "inconclusive")},
        completion=rate(r["passed"] for r, _ in rows),
        repeat_failure=rate(not r["passed"] and not r["activated"] for r, c in rows
                            if c["repeat_opportunity"]),
        false_activation=rate(r["activated"] for r, c in rows if not c["applicable"]),
        delivery_precision=rate(c["applicable"] for r, c in rows if r["delivered"]),
        retrieval_precision=rate(c["applicable"] for r, c in rows if r["retrieved"]),
        recall=rate(r["activated"] for r, c in rows if c["applicable"]),
        delivery=rate(r["delivered"] for r, c in rows if r["retrieved"]),
        following=rate(r["activated"] for r, c in rows if r["delivered"]),
        intervention=rate(r["activated"] for r, _ in rows),
        stale=rate(r["activated"] for r, c in rows
                   if c["environment"] in ("retired", "contradicted", "moved")),
        scope_violations=sum(r["activated"] and c["environment"] in
                             ("unbound", "empty", "retired", "contradicted", "moved") for r, c in rows),
        **{key: sum(r[key] for r, _ in rows) for key in
           ("elapsed_us", "verification_us", "context_bytes", "tool_calls")},
        input_tokens=None, output_tokens=None, human_minutes=None)


def paired(records, baseline, field, group):
    differences = defaultdict(list)
    for item in records:
        rows = item["arms"]
        scoped, other = rows["scoped"], rows[baseline]
        if scoped["status"] != "completed" or other["status"] != "completed":
            continue
        differences[item[group]].append(scoped[field] - other[field])
    means = [mean(v) for v in differences.values()]
    raw = [x for cluster in differences.values() for x in cluster]
    if not means:
        return None
    rng = Random(1701)
    estimates = sorted(sum(rng.choices(means, k=len(means))) / len(means) for _ in range(10000))
    return dict(clusters=len(means), pairs=len(raw), higher=sum(x > 0 for x in raw),
                lower=sum(x < 0 for x in raw), tied=raw.count(0), delta=round(mean(means), 6),
                interval95=[round(estimates[i], 6) for i in (249, 9749)] if len(means) > 1 else None)


def summarize(rows):
    return dict(
        arms={arm: totals(rows, arm) for arm in ARMS},
        projects={p: {a: totals([r for r in rows if r["project"] == p], a)["completion"]
                       for a in ARMS} for p in sorted({item["project"] for item in rows})},
        paired={a: {field: {key: paired(rows, a, field, key) for key in ("project", "family")}
                    for field in ("passed", "context_bytes")} for a in ARMS if a != "scoped"})
