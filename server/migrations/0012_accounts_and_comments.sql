CREATE TABLE accounts (
    account_id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    username text NOT NULL,
    username_key text NOT NULL UNIQUE,
    password_salt bytea NOT NULL CHECK (octet_length(password_salt) = 16),
    password_hash bytea NOT NULL CHECK (octet_length(password_hash) = 32),
    nickname text NOT NULL,
    bio text NOT NULL DEFAULT '' CHECK (char_length(bio) <= 300),
    is_admin boolean NOT NULL DEFAULT false,
    is_bootstrap boolean NOT NULL DEFAULT false CHECK (NOT is_bootstrap OR is_admin),
    player_id uuid UNIQUE REFERENCES players ON DELETE SET NULL
);

CREATE UNIQUE INDEX accounts_one_bootstrap ON accounts (is_bootstrap) WHERE is_bootstrap;

CREATE TABLE account_sessions (
    token_hash bytea PRIMARY KEY CHECK (octet_length(token_hash) = 32),
    account_id uuid NOT NULL REFERENCES accounts ON DELETE CASCADE,
    expires_at timestamptz NOT NULL
);

CREATE INDEX account_sessions_by_expiry ON account_sessions (expires_at);
CREATE INDEX account_sessions_by_account ON account_sessions (account_id);

CREATE TABLE comments (
    comment_id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    author_id uuid NOT NULL REFERENCES accounts ON DELETE CASCADE,
    series_id uuid REFERENCES event_series ON DELETE CASCADE,
    match_id uuid REFERENCES matches ON DELETE CASCADE,
    player_id uuid REFERENCES players ON DELETE CASCADE,
    team_id uuid REFERENCES event_teams ON DELETE CASCADE,
    body text NOT NULL CHECK (char_length(body) BETWEEN 1 AND 1000),
    created_at timestamptz NOT NULL DEFAULT now(),
    CHECK (num_nonnulls(series_id, match_id, player_id, team_id) = 1)
);

CREATE INDEX comments_by_author ON comments (author_id);
CREATE INDEX comments_by_series ON comments (series_id, created_at DESC, comment_id DESC) WHERE series_id IS NOT NULL;
CREATE INDEX comments_by_match ON comments (match_id, created_at DESC, comment_id DESC) WHERE match_id IS NOT NULL;
CREATE INDEX comments_by_player ON comments (player_id, created_at DESC, comment_id DESC) WHERE player_id IS NOT NULL;
CREATE INDEX comments_by_team ON comments (team_id, created_at DESC, comment_id DESC) WHERE team_id IS NOT NULL;
