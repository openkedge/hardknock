-- Explicit, revocable user decisions. Never read bindings from a checkout.
CREATE TABLE lesson_bindings (
    lesson_id TEXT NOT NULL REFERENCES lessons(id),
    root TEXT NOT NULL,
    data TEXT NOT NULL CHECK(json_valid(data)),
    PRIMARY KEY(lesson_id, root)
);
