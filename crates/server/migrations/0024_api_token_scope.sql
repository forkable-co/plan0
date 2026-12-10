-- API-token write scope. Previously every token carried the owner's full
-- authority, and the MCP surface gated writes on a self-asserted `X-MCP-Scope`
-- header — so a read-only agent could grant itself write access just by sending
-- the header. Scope now lives on the token and is enforced server-side.
--
-- New tokens default to 'read' (least privilege; opt up to 'write' at creation).
-- Already-issued tokens are backfilled to 'write' to preserve their prior
-- behaviour — this migration must not silently downgrade live credentials.

alter table api_tokens
    add column scope text not null default 'read'
        check (scope in ('read', 'write'));

update api_tokens set scope = 'write';
