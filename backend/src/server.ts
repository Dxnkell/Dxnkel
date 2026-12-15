// The DXNKEL access service with the loopback handoff the launcher uses.
//
// Discord never sees the launcher's dynamic loopback port: it always redirects
// to this backend's single registered callback. The loopback is only the final
// hop from this backend to the launcher, and it is protected by OAuth `state`
// and by PKCE — the launcher proves possession of its `code_verifier` when it
// redeems the one-time handoff code.
//
// Routes:
//   GET  /auth/login     ?redirect_uri=<loopback>&state=&code_challenge=  -> 302 Discord
//   GET  /auth/callback  (Discord's fixed redirect) -> 302 back to the loopback
//   POST /auth/exchange  {code, code_verifier}       -> { session, ... } (PKCE checked)
//   GET  /api/me         (Bearer or cookie)          -> free access / suspend
//   POST /auth/logout
//
// Access is free for every verified member; there is no purchase, subscription
// or licence route.

import { createServer as createHttpServer, type IncomingMessage, type Server, type ServerResponse } from 'node:http'
import { randomBytes } from 'node:crypto'
import type { Config } from './config.ts'
import { authorizeUrl, botGateway, currentUserId as realCurrentUserId, exchangeCode as realExchangeCode } from './discord.ts'
import { verifyAccess, type DiscordGateway } from './membership.ts'
import { issue, verify } from './session.ts'
import { verifierMatches, isValidChallenge } from './pkce.ts'
import { TtlStore, isLoopbackRedirect, type Pending, type Handoff } from './stores.ts'

export interface Dependencies {
  config: Config
  gateway?: DiscordGateway
  exchangeCode?: (config: Config, code: string) => Promise<string>
  currentUserId?: (accessToken: string) => Promise<string>
  /** Seconds since the epoch. */
  now?: () => number
  randomToken?: () => string
}

const SESSION_COOKIE = 'dxnkel_session'
const PENDING_TTL = 600 // seconds a login may take
const HANDOFF_TTL = 120 // seconds to redeem the handoff code

function parseCookies(header: string | undefined): Record<string, string> {
  const out: Record<string, string> = {}
  if (!header) return out
  for (const part of header.split(';')) {
    const eq = part.indexOf('=')
    if (eq > 0) out[part.slice(0, eq).trim()] = decodeURIComponent(part.slice(eq + 1).trim())
  }
  return out
}

function bearer(header: string | undefined): string | null {
  if (!header) return null
  const m = /^Bearer (.+)$/.exec(header)
  return m ? m[1]! : null
}

function json(res: ServerResponse, status: number, body: unknown, cookies: string[] = []): void {
  const headers: Record<string, string | string[]> = { 'content-type': 'application/json' }
  if (cookies.length) headers['set-cookie'] = cookies
  res.writeHead(status, headers)
  res.end(JSON.stringify(body))
}

function readJsonBody(req: IncomingMessage, limit = 16 * 1024): Promise<unknown> {
  return new Promise((resolve, reject) => {
    let size = 0
    const chunks: Buffer[] = []
    req.on('data', (chunk: Buffer) => {
      size += chunk.length
      if (size > limit) {
        reject(new Error('body too large'))
        req.destroy()
        return
      }
      chunks.push(chunk)
    })
    req.on('end', () => {
      if (chunks.length === 0) return resolve({})
      try {
        resolve(JSON.parse(Buffer.concat(chunks).toString('utf8')))
      } catch {
        reject(new Error('invalid json'))
      }
    })
    req.on('error', reject)
  })
}

function redirectToLoopback(res: ServerResponse, base: string, params: Record<string, string>): void {
  const url = new URL(base)
  for (const [k, v] of Object.entries(params)) url.searchParams.set(k, v)
  res.writeHead(302, { location: url.toString() })
  res.end()
}

export function createApp(deps: Dependencies): (req: IncomingMessage, res: ServerResponse) => void {
  const { config } = deps
  const gateway = deps.gateway ?? botGateway(config.botToken)
  const exchangeCode = deps.exchangeCode ?? realExchangeCode
  const currentUserId = deps.currentUserId ?? realCurrentUserId
  const now = deps.now ?? (() => Math.floor(Date.now() / 1000))
  const randomToken = deps.randomToken ?? (() => randomBytes(32).toString('base64url'))

  const pending = new TtlStore<Pending>(now)
  const handoffs = new TtlStore<Handoff>(now)

  return (req, res) => {
    const url = new URL(req.url ?? '/', 'http://localhost')
    const cookies = parseCookies(req.headers.cookie)
    const method = req.method ?? 'GET'

    void (async () => {
      try {
        if (method === 'GET' && url.pathname === '/auth/login') {
          const redirectUri = url.searchParams.get('redirect_uri') ?? ''
          const state = url.searchParams.get('state') ?? ''
          const challenge = url.searchParams.get('code_challenge') ?? ''
          const challengeMethod = url.searchParams.get('code_challenge_method') ?? 'S256'
          if (!isLoopbackRedirect(redirectUri)) {
            json(res, 400, { error: 'invalid_redirect_uri' })
            return
          }
          if (state.length < 8 || challengeMethod !== 'S256' || !isValidChallenge(challenge)) {
            json(res, 400, { error: 'invalid_request' })
            return
          }
          pending.set(state, { loopbackRedirect: redirectUri, codeChallenge: challenge, expiresAt: now() + PENDING_TTL })
          res.writeHead(302, { location: authorizeUrl(config, state) })
          res.end()
          return
        }

        if (method === 'GET' && url.pathname === '/auth/callback') {
          const code = url.searchParams.get('code')
          const state = url.searchParams.get('state') ?? ''
          const entry = pending.take(state)
          if (!code || !entry) {
            json(res, 400, { error: 'invalid_state' })
            return
          }
          const token = await exchangeCode(config, code)
          const userId = await currentUserId(token)
          const verdict = await verifyAccess(gateway, config.guildId, userId, config.adminRoleId)
          if (verdict.status === 'unknown') {
            redirectToLoopback(res, entry.loopbackRedirect, { error: 'discord_unavailable', state })
            return
          }
          if (verdict.status === 'not_member') {
            redirectToLoopback(res, entry.loopbackRedirect, { error: 'not_a_member', state })
            return
          }
          const handoffCode = randomToken()
          handoffs.set(handoffCode, {
            discordId: userId,
            admin: verdict.admin,
            codeChallenge: entry.codeChallenge,
            expiresAt: now() + HANDOFF_TTL,
          })
          redirectToLoopback(res, entry.loopbackRedirect, { code: handoffCode, state })
          return
        }

        if (method === 'POST' && url.pathname === '/auth/exchange') {
          const body = (await readJsonBody(req)) as { code?: unknown; code_verifier?: unknown }
          const code = typeof body.code === 'string' ? body.code : ''
          const verifier = typeof body.code_verifier === 'string' ? body.code_verifier : ''
          const handoff = handoffs.take(code) // single use
          if (!handoff) {
            json(res, 400, { error: 'invalid_or_expired_code' })
            return
          }
          if (!verifierMatches(verifier, handoff.codeChallenge)) {
            json(res, 400, { error: 'pkce_verification_failed' })
            return
          }
          const session = issue(
            { discordId: handoff.discordId, accessLevel: 'free', admin: handoff.admin },
            config.sessionSecret,
            config.sessionTtlSeconds,
            now(),
          )
          json(res, 200, { session, discordId: handoff.discordId, accessLevel: 'free', admin: handoff.admin })
          return
        }

        if (method === 'GET' && url.pathname === '/api/me') {
          const token = bearer(req.headers.authorization) ?? cookies[SESSION_COOKIE] ?? ''
          const session = verify(token, config.sessionSecret, now())
          if (!session) {
            json(res, 401, { error: 'not_authenticated' })
            return
          }
          const verdict = await verifyAccess(gateway, config.guildId, session.discordId, config.adminRoleId)
          if (verdict.status === 'not_member') {
            json(res, 403, { error: 'membership_revoked' }, [`${SESSION_COOKIE}=; Path=/; HttpOnly; SameSite=Lax; Secure; Max-Age=0`])
            return
          }
          if (verdict.status === 'unknown') {
            json(res, 503, { error: 'discord_unavailable', detail: verdict.reason })
            return
          }
          json(res, 200, { discordId: session.discordId, accessLevel: verdict.accessLevel, admin: verdict.admin })
          return
        }

        if (method === 'POST' && url.pathname === '/auth/logout') {
          json(res, 200, { ok: true }, [`${SESSION_COOKIE}=; Path=/; HttpOnly; SameSite=Lax; Secure; Max-Age=0`])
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
