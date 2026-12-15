# DXNKEL access backend

Free-access service for DXNKEL. Everything in DXNKEL is free; this service only
decides **who is verified**, by Discord login and membership of the official
DXNKEL Discord server. There is no paid tier, subscription, licence key or
payment path, and this service adds none.

## What it does

The launcher is a public client that runs a throwaway loopback server on
`127.0.0.1:<random port>`. Discord never sees that port: OAuth always returns to
this backend's single registered `DISCORD_REDIRECT_URI`. The loopback is only
the final hop from backend to launcher, and it is protected by OAuth `state` and
by **PKCE** (S256) — the launcher proves possession of its `code_verifier` when
it redeems the one-time handoff code.

1. `GET /auth/login?redirect_uri=<loopback>&state=<>&code_challenge=<>&code_challenge_method=S256`
   — validate that `redirect_uri` is an `http://127.0.0.1:<port>/…` loopback,
   that `state` is long enough, and that the PKCE challenge is a valid S256
   value; remember the pending login (keyed by `state`) and 302 to Discord
   (OAuth2, `identify` scope).
2. `GET /auth/callback` — Discord's fixed redirect. Match the pending `state`,
   exchange the code, learn the user's Discord id, and verify guild membership
   (via the bot token). A member gets a **one-time handoff code** and is 302'd
   back to the loopback with `?code=<handoff>&state=<>`; a non-member is 302'd
   back with `?error=not_a_member`; a transient Discord failure with
   `?error=discord_unavailable`. No session is minted here.
3. `POST /auth/exchange {code, code_verifier}` — redeem the single-use handoff
   code, verify PKCE in constant time, and return a signed, stateless session
   token with **free** access: `{ session, discordId, accessLevel, admin }`. A
   wrong verifier is `400 pkce_verification_failed`; a reused or expired code is
   `400 invalid_or_expired_code`.
4. `GET /api/me` — accept the session token as a `Bearer` header (or the legacy
   cookie), re-verify membership, and report `{ discordId, accessLevel, admin }`.
   A user who has left the server is suspended (403); a Discord outage returns
   503 and does **not** revoke a real member.
5. `POST /auth/logout` — clear the legacy session cookie.

Administrator is decided here, on the backend, from a configured Discord role —
never trusted from the client.

## GPL note

DXNKEL is GPL-3.0-or-later. This gate guards DXNKEL's own online service and
account; it is **not** DRM on the GPL'd runtime binary and does not restrict
running or redistributing it. Anyone may build DXNKEL from source without it.

## Data handling

Minimal: a session stores only the Discord user id and the derived access level,
signed with `SESSION_SECRET`. The Discord OAuth token is used once at callback to
read the user id and is never persisted; membership is re-checked from Discord on
demand. Pending logins and handoff codes are held only in memory, expire quickly
(10 min / 2 min), and the handoff code is single-use.

## Configuration (all from the environment; never commit secrets)

See `.env.example`. Required: `DISCORD_CLIENT_ID`, `DISCORD_CLIENT_SECRET`,
`DISCORD_BOT_TOKEN`, `DISCORD_GUILD_ID`, `DISCORD_REDIRECT_URI`,
`SESSION_SECRET`. Optional: `DISCORD_ADMIN_ROLE_ID`, `SESSION_TTL_SECONDS`.
`DISCORD_REDIRECT_URI` must be the single callback registered in the Discord
Developer Portal (Discord does **not** allow dynamic ports, which is exactly why
the loopback hop lives behind this backend). The bot must be a member of the
guild to read membership. Serve over HTTPS.

## Develop

```bash
cd backend
npm ci
npm run typecheck
npm test   # mocked Discord; no real application or secrets needed
```

The Discord application, its secrets and deployment are provided separately; no
production deploy happens without explicit authorisation.
