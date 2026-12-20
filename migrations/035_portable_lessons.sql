-- Local review decisions never travel with a repository.
CREATE TABLE portable_lessons (
    root TEXT NOT NULL,
    logical_id TEXT NOT NULL,
    data TEXT NOT NULL CHECK(json_valid(data)),
    PRIMARY KEY(root, logical_id)
);
CREATE TABLE portable_feedback (
    root TEXT NOT NULL,
    logical_id TEXT NOT NULL,
    digest TEXT NOT NULL,
    observation TEXT NOT NULL,
    provenance TEXT NOT NULL,
    data TEXT NOT NULL CHECK(json_valid(data)),
    PRIMARY KEY(root, logical_id, digest, observation, provenance),
    FOREIGN KEY(root, logical_id) REFERENCES portable_lessons(root, logical_id)
);
