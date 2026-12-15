# DXNKEL access backend

Free-access service for DXNKEL. Everything in DXNKEL is free; this service only
decides **who is verified**, by Discord login and membership of the official
DXNKEL Discord server. There is no paid tier, subscription, licence key or
payment path, and this service adds none.

## What it does

1. `GET /auth/login` — redirect the user to Discord (OAuth2, `identify` scope),
   with a CSRF state cookie.
2. `GET /auth/callback` — exchange the code, learn the user's Discord id, and
   verify they are a member of the configured guild (via the bot token). A
   member receives a signed session cookie with **free** access; a non-member is
   refused with a "join the server" hint; a transient Discord failure grants
   nothing.
3. `GET /api/me` — re-verify membership and report `{ discordId, accessLevel,
   admin }`. A user who has left the server is suspended and their session
   cleared. A Discord outage returns 503 and does **not** revoke a real member.
4. `POST /auth/logout` — clear the session.

Administrator is decided here, on the backend, from a configured Discord role —
never trusted from the client.

## GPL note

DXNKEL is GPL-3.0-or-later. This gate guards DXNKEL's own online service and
account; it is **not** DRM on the GPL'd runtime binary and does not restrict
running or redistributing it. Anyone may build DXNKEL from source without it.

## Data handling

Minimal: a session stores only the Discord user id and the derived access level,
signed with `SESSION_SECRET`. No Discord OAuth token is stored; membership is
re-checked from Discord on demand.

## Configuration (all from the environment; never commit secrets)

See `.env.example`. Required: `DISCORD_CLIENT_ID`, `DISCORD_CLIENT_SECRET`,
`DISCORD_BOT_TOKEN`, `DISCORD_GUILD_ID`, `DISCORD_REDIRECT_URI`,
`SESSION_SECRET`. Optional: `DISCORD_ADMIN_ROLE_ID`, `SESSION_TTL_SECONDS`.
The bot must be a member of the guild to read membership. Serve over HTTPS (the
cookies are `Secure`).

## Develop

```bash
cd backend
npm ci
npm run typecheck
npm test   # mocked Discord; no real application or secrets needed
```

The Discord application, its secrets and deployment are provided separately; no
production deploy happens without explicit authorisation.
