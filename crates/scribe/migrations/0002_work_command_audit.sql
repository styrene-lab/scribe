CREATE TABLE work_command_audit_events (
    workspace_id UUID NOT NULL,
    id UUID NOT NULL,
    work_item_id UUID NOT NULL,
    repository_binding_id UUID NOT NULL,
    actor_subject TEXT NOT NULL,
    command_kind TEXT NOT NULL CHECK (command_kind IN ('set_state')),
    requested_value TEXT NOT NULL,
    authority_kind TEXT NOT NULL,
    outcome TEXT NOT NULL CHECK (outcome IN ('succeeded', 'failed')),
    error_summary TEXT,
    occurred_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (workspace_id, id),
    FOREIGN KEY (workspace_id, work_item_id)
        REFERENCES current_work_items(workspace_id, id) ON DELETE RESTRICT,
    FOREIGN KEY (workspace_id, repository_binding_id)
        REFERENCES repository_bindings(workspace_id, id) ON DELETE RESTRICT
);

CREATE INDEX work_command_audit_events_target_idx
    ON work_command_audit_events (workspace_id, work_item_id, occurred_at DESC, id DESC);
