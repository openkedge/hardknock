-- One immutable extraction per independently recorded Bridge run.
-- Replays revise the linked Lesson, never these source observations.
CREATE TABLE learning_episodes (
    sequence INTEGER PRIMARY KEY AUTOINCREMENT,
    id TEXT NOT NULL UNIQUE,
    session_id TEXT NOT NULL REFERENCES bridge_sessions(id),
    experience_id TEXT NOT NULL UNIQUE REFERENCES experiences(id),
    lesson_id TEXT UNIQUE REFERENCES lessons(id),
    data TEXT NOT NULL CHECK(json_valid(data))
);
CREATE INDEX learning_episode_session ON learning_episodes(session_id,sequence);
CREATE TRIGGER learning_episode_no_update BEFORE UPDATE ON learning_episodes
BEGIN SELECT RAISE(ABORT,'Episode observations are immutable'); END;
CREATE TRIGGER learning_episode_no_delete BEFORE DELETE ON learning_episodes
BEGIN SELECT RAISE(ABORT,'Episode observations are retained'); END;
