-- Every saved version of an agent, so the team screen can show its history and go back to one.
-- A trigger records it, so every way an agent is written (API, presets, office copy/import) is covered.

CREATE TABLE agent_versions (
    agent_id   uuid NOT NULL REFERENCES agents ON DELETE CASCADE,
    version    integer NOT NULL,
    config     jsonb NOT NULL, -- the agent as the API shows it, without the version
    created_at timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (agent_id, version)
);

CREATE FUNCTION agent_config(a agents) RETURNS jsonb LANGUAGE sql IMMUTABLE AS $$
    SELECT to_jsonb(a) - 'id' - 'workspace_id' - 'office_id' - 'version' - 'updated_at'
$$;

CREATE FUNCTION record_agent_version() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    INSERT INTO agent_versions (agent_id, version, config)
    VALUES (NEW.id, NEW.version, agent_config(NEW))
    ON CONFLICT DO NOTHING;
    RETURN NULL;
END
$$;

CREATE TRIGGER agent_versions AFTER INSERT OR UPDATE ON agents
    FOR EACH ROW EXECUTE FUNCTION record_agent_version();

-- what exists now is the first known version
INSERT INTO agent_versions (agent_id, version, config, created_at)
SELECT a.id, a.version, agent_config(a), a.updated_at FROM agents a;
