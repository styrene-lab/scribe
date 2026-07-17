CREATE TABLE workspaces (
    id UUID PRIMARY KEY,
    slug TEXT NOT NULL UNIQUE,
    display_name TEXT NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE provider_installations (
    workspace_id UUID NOT NULL,
    id UUID NOT NULL,
    provider_kind TEXT NOT NULL CHECK (provider_kind IN ('forgejo', 'github', 'gitlab')),
    base_url TEXT NOT NULL,
    credential_ref TEXT NOT NULL,
    native_account_id TEXT,
    display_name TEXT NOT NULL,
    enabled BOOLEAN NOT NULL DEFAULT TRUE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (workspace_id, id),
    FOREIGN KEY (workspace_id) REFERENCES workspaces(id) ON DELETE CASCADE,
    UNIQUE (workspace_id, provider_kind, base_url, native_account_id)
);

CREATE TABLE repository_bindings (
    workspace_id UUID NOT NULL,
    id UUID NOT NULL,
    installation_id UUID NOT NULL,
    native_repository_id TEXT NOT NULL,
    owner TEXT NOT NULL,
    name TEXT NOT NULL,
    canonical_url TEXT NOT NULL,
    enabled BOOLEAN NOT NULL DEFAULT TRUE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (workspace_id, id),
    FOREIGN KEY (workspace_id, installation_id)
        REFERENCES provider_installations(workspace_id, id) ON DELETE CASCADE,
    UNIQUE (workspace_id, installation_id, native_repository_id),
    UNIQUE (workspace_id, installation_id, owner, name)
);

CREATE TABLE engagements (
    workspace_id UUID NOT NULL,
    id UUID NOT NULL,
    title TEXT NOT NULL,
    summary TEXT,
    status TEXT NOT NULL CHECK (status IN ('draft', 'active', 'completed', 'cancelled', 'archived')),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (workspace_id, id),
    FOREIGN KEY (workspace_id) REFERENCES workspaces(id) ON DELETE CASCADE
);

CREATE TABLE engagement_repositories (
    workspace_id UUID NOT NULL,
    engagement_id UUID NOT NULL,
    repository_binding_id UUID NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (workspace_id, engagement_id, repository_binding_id),
    FOREIGN KEY (workspace_id, engagement_id)
        REFERENCES engagements(workspace_id, id) ON DELETE CASCADE,
    FOREIGN KEY (workspace_id, repository_binding_id)
        REFERENCES repository_bindings(workspace_id, id) ON DELETE CASCADE
);

CREATE TABLE forge_issue_observations (
    workspace_id UUID NOT NULL,
    id UUID NOT NULL,
    repository_binding_id UUID NOT NULL,
    native_issue_id TEXT NOT NULL,
    native_number BIGINT NOT NULL CHECK (native_number > 0),
    provider_revision TEXT NOT NULL,
    observed_at TIMESTAMPTZ NOT NULL,
    payload JSONB NOT NULL,
    content_hash TEXT NOT NULL,
    tombstone_reason TEXT CHECK (
        tombstone_reason IS NULL OR
        tombstone_reason IN ('deleted', 'access_revoked', 'source_removed', 'unknown')
    ),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (workspace_id, id),
    FOREIGN KEY (workspace_id, repository_binding_id)
        REFERENCES repository_bindings(workspace_id, id) ON DELETE CASCADE,
    UNIQUE (workspace_id, repository_binding_id, native_issue_id, provider_revision)
);

CREATE INDEX forge_issue_observations_native_history_idx
    ON forge_issue_observations (
        workspace_id,
        repository_binding_id,
        native_issue_id,
        observed_at DESC
    );

CREATE TABLE current_work_items (
    workspace_id UUID NOT NULL,
    id UUID NOT NULL,
    authority_kind TEXT NOT NULL,
    installation_id UUID NOT NULL,
    repository_binding_id UUID,
    native_id TEXT NOT NULL,
    projection_version INTEGER NOT NULL CHECK (projection_version > 0),
    title TEXT NOT NULL,
    lifecycle_category TEXT NOT NULL,
    native_state TEXT NOT NULL,
    source_observation_id UUID NOT NULL,
    source_observed_at TIMESTAMPTZ NOT NULL,
    projection JSONB NOT NULL,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (workspace_id, id),
    FOREIGN KEY (workspace_id, installation_id)
        REFERENCES provider_installations(workspace_id, id) ON DELETE CASCADE,
    FOREIGN KEY (workspace_id, repository_binding_id)
        REFERENCES repository_bindings(workspace_id, id) ON DELETE CASCADE,
    FOREIGN KEY (workspace_id, source_observation_id)
        REFERENCES forge_issue_observations(workspace_id, id) ON DELETE RESTRICT,
    UNIQUE (workspace_id, authority_kind, installation_id, native_id)
);

CREATE INDEX current_work_items_engagement_query_idx
    ON current_work_items (workspace_id, repository_binding_id, lifecycle_category, updated_at DESC);

CREATE TABLE source_refresh_runs (
    workspace_id UUID NOT NULL,
    id UUID NOT NULL,
    repository_binding_id UUID NOT NULL,
    status TEXT NOT NULL CHECK (status IN ('running', 'succeeded', 'failed', 'rate_limited')),
    cursor_value TEXT,
    watermark_observed_at TIMESTAMPTZ,
    started_at TIMESTAMPTZ NOT NULL,
    finished_at TIMESTAMPTZ,
    error_code TEXT,
    error_summary TEXT,
    PRIMARY KEY (workspace_id, id),
    FOREIGN KEY (workspace_id, repository_binding_id)
        REFERENCES repository_bindings(workspace_id, id) ON DELETE CASCADE
);

CREATE INDEX source_refresh_runs_repository_idx
    ON source_refresh_runs (workspace_id, repository_binding_id, started_at DESC);
