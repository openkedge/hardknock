-- SQLite can return aggregate JSON as TEXT across a subquery boundary.
-- Reassert the array type before embedding it in the observation object.
DROP VIEW development_observations;
CREATE VIEW development_observations AS
SELECT id, created_at, json_object(
    'id', id,
    'created_at', created_at,
    'agent', json_extract(data, '$.agent'),
    'context', json_extract(data, '$.context'),
    'outcome', json_extract(data, '$.outcome'),
    'goal', json_extract(data, '$.goal'),
    'tree_hash', json_extract(data, '$.starting_state.tree_hash'),
    'perturbed', json(CASE WHEN json_array_length(data, '$.perturbations') > 0
        OR json_array_length(data, '$.resilience.perturbation_ids') > 0 THEN 'true' ELSE 'false' END),
    'task', json(CASE WHEN json_extract(data, '$.experiment') IS NULL
        AND json_extract(data, '$.resilience.origin') IS NULL
        AND NOT EXISTS (
            SELECT 1 FROM json_each(data, '$.relations') r
            WHERE json_extract(r.value, '$.kind') IN ('counterfactual_of', 'chaos_variant_of', 'recovery_of')
        ) THEN 'true' ELSE 'false' END),
    'audited', json(CASE WHEN json_array_length(data, '$.observed_actions') > 0 THEN 'true' ELSE 'false' END),
    'repeated_mistake', json(CASE WHEN json_array_length(data, '$.repeated_mistakes') > 0 THEN 'true' ELSE 'false' END),
    'failure_signatures', json((
        SELECT json_group_array(json_extract(f.value, '$.signature'))
        FROM json_each(data, '$.failure_signatures') f
    )),
    'applications', json((
        SELECT json_group_array(json_object(
            'lesson_id', json_extract(a.value, '$.lesson_id'),
            'lesson_version', json_extract(a.value, '$.lesson_version'),
            'influence', json_extract(a.value, '$.influence'),
            'verification', json_extract(a.value, '$.verification'),
            'delivered', json(CASE WHEN json_extract(a.value, '$.delivered') THEN 'true' ELSE 'false' END)
        ))
        FROM json_each(data, '$.lesson_applications') a
    )),
    'recovery', json_extract(data, '$.resilience.recovery_attempt'),
    'reflex_firings', coalesce(json_array_length(data, '$.resilience.reflex_matches'), 0)
) AS data FROM experiences;
