# DXNKEL release readiness

> **Status: NOT READY for a public release.** This document is the release gate.
> It records what is verified, what is only implemented, and what is blocked. No
> release tag or GitHub Release is created without explicit maintainer
> authorisation, and none has been created (0 tags, 0 releases).

Audit date: 2026-12-15. Audit base: `main` @ PR #22 merge, plus open PRs #18 and
#23.

## Status legend

- **READY** — implemented, tested, and verified in this environment.
- **IMPLEMENTED** — code exists and type-checks/unit-tests pass, but the
  end-to-end path is not yet exercised.
- **NOT READY** — a required piece is missing or unintegrated.
- **BLOCKED** — cannot be verified here (needs Windows, a physical GPU, a real
  game, or real Discord credentials).

## Pull request status

| PR | Branch | Scope | State | CI |
|----|--------|-------|-------|----|
| #18 | `claude/gta6-feasibility` | GTA 6 compatibility feasibility (docs) | **open** | docs-only, no CI triggers |
| #19 | `claude/gpu-identity-tests` | LUID / multi-GPU / unsupported-GPU tests | merged | was green |
| #20 | `claude/runtime-telemetry` | Structured runtime telemetry | merged | was green |
| #22 | `claude/discord-access` | Discord free-access backend | merged | was green |
| #23 | `claude/discord-loopback` | Loopback + PKCE handoff | **open** | backend ✅ success; Windows `check` running at audit time |

## Readiness matrix

| Area | Status | Evidence / blocker |
|------|--------|--------------------|
| Discord OAuth2 **loopback** flow (backend) | IMPLEMENTED | `backend/src/{server,pkce,stores}.ts`; 36/36 tests, `tsc` clean. Loopback restricted to `127.0.0.1` + port; OAuth `state` + PKCE S256; single-use, short-TTL handoff code. |
| Discord **server-membership** check | IMPLEMENTED | `backend/src/membership.ts`: member → free; non-member → nothing to buy; transient Discord error → `unknown`, never recorded (no false grant, no false revoke). Unit-tested with a mocked gateway. |
| Launcher Discord **client** (loopback consumer) | **NOT READY** | The launcher has no OAuth client: no loopback listener in `launcher/src-tauri/`, no "Login with Discord" UI, and `DXNKEL_API_BASE_URL` is not yet wired into central config. The backend has no in-product consumer. This is the next PR (task #15). |
| No paid / Pro / subscription / licence code | READY | Repo scan clean. Only hits are our own "no purchase" disclaimers and the upstream Xbox `xstore` HLE module (`purchase_ui_async` is an **offline stub**, not a DXNKEL payment path). |
| Backend production configuration | **NOT READY** (values) | Code reads all config from env and fails closed if a required var is missing. The 6 required vars are **unset** (no real Discord application yet): see below. |
| Windows EXE build (`dxnkel.exe`, launcher) | **BLOCKED** | Cannot build or run a Windows binary here: Linux sandbox, no `pwsh`, no physical GPU, no game files. Must be produced and smoke-tested on Windows CI / real hardware. |
| Installer (`DXNKEL-Setup.exe`) | IMPLEMENTED (unbuilt) | `scripts/dxnkel-setup.nsi` + `scripts/build-release.ps1` exist and are unit-checked by `scripts/tests/build-release.ps1`, but only run on Windows CI. Not built/verified here. |
| Update mechanism | IMPLEMENTED (untested end-to-end) | `launcher/src-tauri/src/updater.rs` polls `https://api.github.com/repos/Dxnkell/dxnkel/releases`. With **0 releases**, it currently resolves to "no update". Untested against a real release. |
| Licence / attribution notices | READY | `LICENSE` (GPL-3.0-or-later) and `NOTICE` present at root; `build-release.ps1` ships both into the ZIP and the Linux tarball, asserted by the packaging tests (PR #21). `docs/release-packaging.md` documents GPL §5/§6 basis. |
| Security — secrets | READY | No secrets in source. `.env.example` holds empty placeholders; `backend/.gitignore` ignores `.env`. Session is HMAC-signed; PKCE match is constant-time; `127.0.0.1`-only loopback (no `localhost`, blocks DNS-rebinding). |
| Code signing | NOT READY (documented) | Documented as optional in `release-packaging.md`; no certificate (a secret) is committed, by design. Unsigned binaries will raise SmartScreen warnings. |
| GTA 6 compatibility | **BLOCKED — NOT PROVEN** | PR #18 is a **feasibility** document only. No GTA 6 title has been built, loaded, or run. Nothing here claims GTA 6 runs. The real blocker is the title's unknown import set, which needs a real build to enumerate. |

## Required production environment variables (all currently unset)

The backend refuses to start until these are provided (never commit real values):

- `DISCORD_CLIENT_ID`
- `DISCORD_CLIENT_SECRET`
- `DISCORD_BOT_TOKEN`
- `DISCORD_GUILD_ID` (the official DXNKEL server)
- `DISCORD_REDIRECT_URI` (the **single** registered backend callback — Discord
  does not allow dynamic ports; this is why the loopback hop lives behind the
  backend)
- `SESSION_SECRET`

Optional: `DISCORD_ADMIN_ROLE_ID`, `SESSION_TTL_SECONDS`.

The Discord bot must be a member of the guild to read membership. The backend
must be served over HTTPS and its real base URL supplied to the launcher as
`DXNKEL_API_BASE_URL` (not yet wired).

## Blockers before a release can be cut

1. **Launcher OAuth client** — build the loopback consumer + "Login with
   Discord" UI and wire `DXNKEL_API_BASE_URL` (NOT READY).
2. **Windows EXE build + smoke test** — produce `dxnkel-win64.zip` /
   `DXNKEL-Setup.exe` on Windows CI and confirm the launcher starts (BLOCKED
   here).
3. **Real Discord application** — create it, set the 6 env vars as host/CI
   secrets, add the bot to the guild, register the callback URI.
4. **End-to-end login test** against the real backend + launcher.
5. **First release tag** — only on explicit maintainer authorisation. Tagging
   `v*` triggers `.github/workflows/release.yml`, which builds and publishes.

## Verdict

**NOT READY.** The free-access model is sound and the backend is implemented and
unit-tested, but there is no launcher client consuming it, no Windows build has
been produced or run, and no real Discord application exists. GTA 6 support is
feasibility-only and must not be presented as working.
