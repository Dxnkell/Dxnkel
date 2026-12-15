// The DXNKEL access service: a thin HTTP layer over the membership rule and
// signed sessions. Everything external (Discord REST, the clock, the random
// state) is injected, so the whole flow is testable without a network or a
// real Discord application.
//
// Routes:
//   GET  /auth/login     -> 302 to Discord, with a CSRF state cookie
//   GET  /auth/callback  -> verify membership, set a session cookie
//   GET  /api/me         -> re-verify membership; report free access or suspend
//   POST /auth/logout    -> clear the session cookie
//
// There is no purchase, subscription or licence route: access is free for every
// verified member and there is nothing to sell.

import { createServer as createHttpServer, type IncomingMessage, type Server, type ServerResponse } from 'node:http'
import { randomBytes } from 'node:crypto'
import type { Config } from './config.ts'
import { authorizeUrl, botGateway, currentUserId as realCurrentUserId, exchangeCode as realExchangeCode } from './discord.ts'
import { verifyAccess, type DiscordGateway } from './membership.ts'
import { issue, verify } from './session.ts'

export interface Dependencies {
  config: Config
  gateway?: DiscordGateway
  exchangeCode?: (config: Config, code: string) => Promise<string>
  currentUserId?: (accessToken: string) => Promise<string>
  now?: () => number
  randomState?: () => string
}

const SESSION_COOKIE = 'dxnkel_session'
const STATE_COOKIE = 'dxnkel_state'

function parseCookies(header: string | undefined): Record<string, string> {
  const out: Record<string, string> = {}
  if (!header) return out
  for (const part of header.split(';')) {
    const eq = part.indexOf('=')
    if (eq > 0) out[part.slice(0, eq).trim()] = decodeURIComponent(part.slice(eq + 1).trim())
  }
  return out
}

function setCookie(name: string, value: string, maxAgeSeconds: number): string {
  const attrs = ['Path=/', 'HttpOnly', 'SameSite=Lax', 'Secure', `Max-Age=${maxAgeSeconds}`]
  return `${name}=${encodeURIComponent(value)}; ${attrs.join('; ')}`
}

function json(res: ServerResponse, status: number, body: unknown, cookies: string[] = []): void {
  const headers: Record<string, string | string[]> = { 'content-type': 'application/json' }
  if (cookies.length) headers['set-cookie'] = cookies
  res.writeHead(status, headers)
  res.end(JSON.stringify(body))
}

export function createApp(deps: Dependencies): (req: IncomingMessage, res: ServerResponse) => void {
  const { config } = deps
  const gateway = deps.gateway ?? botGateway(config.botToken)
  const exchangeCode = deps.exchangeCode ?? realExchangeCode
  const currentUserId = deps.currentUserId ?? realCurrentUserId
  const now = deps.now ?? (() => Math.floor(Date.now() / 1000))
  const randomState = deps.randomState ?? (() => randomBytes(16).toString('hex'))

  return (req, res) => {
    const url = new URL(req.url ?? '/', 'http://localhost')
    const cookies = parseCookies(req.headers.cookie)
    const method = req.method ?? 'GET'

    void (async () => {
      try {
        if (method === 'GET' && url.pathname === '/auth/login') {
          const state = randomState()
          res.writeHead(302, {
            location: authorizeUrl(config, state),
            'set-cookie': [setCookie(STATE_COOKIE, state, 600)],
          })
          res.end()
          return
        }

        if (method === 'GET' && url.pathname === '/auth/callback') {
          const code = url.searchParams.get('code')
          const state = url.searchParams.get('state')
          if (!code || !state || state !== cookies[STATE_COOKIE]) {
            json(res, 400, { error: 'invalid_state' })
            return
          }
          const token = await exchangeCode(config, code)
          const userId = await currentUserId(token)
          const verdict = await verifyAccess(gateway, config.guildId, userId, config.adminRoleId)
          if (verdict.status === 'unknown') {
            json(res, 503, { error: 'discord_unavailable', detail: verdict.reason })
            return
          }
          if (verdict.status === 'not_member') {
            json(res, 403, { error: 'not_a_member', joinRequired: true })
            return
          }
          const session = issue(
            { discordId: userId, accessLevel: verdict.accessLevel, admin: verdict.admin },
            config.sessionSecret,
            config.sessionTtlSeconds,
            now(),
          )
          json(res, 200, { discordId: userId, accessLevel: verdict.accessLevel, admin: verdict.admin }, [
            setCookie(SESSION_COOKIE, session, config.sessionTtlSeconds),
          ])
          return
        }

        if (method === 'GET' && url.pathname === '/api/me') {
          const session = verify(cookies[SESSION_COOKIE] ?? '', config.sessionSecret, now())
          if (!session) {
            json(res, 401, { error: 'not_authenticated' })
            return
          }
          // Re-verify membership so a user who left the server loses access.
          const verdict = await verifyAccess(gateway, config.guildId, session.discordId, config.adminRoleId)
          if (verdict.status === 'not_member') {
            // Definitively gone: suspend and clear the session.
            json(res, 403, { error: 'membership_revoked' }, [setCookie(SESSION_COOKIE, '', 0)])
            return
          }
          if (verdict.status === 'unknown') {
            // Transient: do not revoke a real member on a Discord outage.
            json(res, 503, { error: 'discord_unavailable', detail: verdict.reason })
            return
          }
          json(res, 200, { discordId: session.discordId, accessLevel: verdict.accessLevel, admin: verdict.admin })
          return
        }

        if (method === 'POST' && url.pathname === '/auth/logout') {
          json(res, 200, { ok: true }, [setCookie(SESSION_COOKIE, '', 0)])
          return
        }

        json(res, 404, { error: 'not_found' })
      } catch (error) {
        const detail = error instanceof Error ? error.message : 'error'
        json(res, 502, { error: 'upstream_error', detail })
      }
    })()
  }
}

export function createServer(deps: Dependencies): Server {
  return createHttpServer(createApp(deps))
}
