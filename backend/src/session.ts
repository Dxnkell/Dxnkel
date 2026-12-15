// Signed, stateless session tokens for the DXNKEL access service.
//
// A session carries only the Discord user id and the derived (free) access
// level — the minimum needed to show "you are verified". It is signed with
// HMAC-SHA256 over a server secret, so it cannot be forged or altered, and it
// carries an expiry. No Discord OAuth token is stored here or anywhere else;
// membership is re-verified from Discord when it matters (see membership.ts).

import { createHmac, timingSafeEqual } from 'node:crypto'

/** The only access level: every verified member gets all features, for free. */
export type AccessLevel = 'free'

export interface Session {
  /** Discord user id (a snowflake). The only user data kept. */
  discordId: string
  accessLevel: AccessLevel
  /** Administrator, decided by the backend from a Discord role — never trusted from the client. */
  admin: boolean
  /** Issued-at and expiry, seconds since the epoch. */
  issuedAt: number
  expiresAt: number
}

function base64url(input: Buffer | string): string {
  return Buffer.from(input).toString('base64url')
}

function sign(payload: string, secret: string): string {
  return createHmac('sha256', secret).update(payload).digest('base64url')
}

/** Serialise and sign a session. `ttlSeconds` sets its lifetime. */
export function issue(
  session: Omit<Session, 'issuedAt' | 'expiresAt'>,
  secret: string,
  ttlSeconds: number,
  now: number = Math.floor(Date.now() / 1000),
): string {
  if (!secret) throw new Error('a session secret is required')
  const full: Session = { ...session, issuedAt: now, expiresAt: now + ttlSeconds }
  const payload = base64url(JSON.stringify(full))
  return `${payload}.${sign(payload, secret)}`
}

/**
 * Verify a token and return its session, or null when the signature is wrong,
 * the shape is invalid or it has expired. A tampered payload never verifies,
 * so `admin` and `discordId` can be trusted once this returns non-null.
 */
export function verify(
  token: string,
  secret: string,
  now: number = Math.floor(Date.now() / 1000),
): Session | null {
  if (!secret || typeof token !== 'string') return null
  const dot = token.indexOf('.')
  if (dot <= 0 || dot !== token.lastIndexOf('.')) return null
  const payload = token.slice(0, dot)
  const provided = token.slice(dot + 1)
  const expected = sign(payload, secret)
  const a = Buffer.from(provided)
  const b = Buffer.from(expected)
  if (a.length !== b.length || !timingSafeEqual(a, b)) return null
  let parsed: unknown
  try {
    parsed = JSON.parse(Buffer.from(payload, 'base64url').toString('utf8'))
  } catch {
    return null
  }
  if (!isSession(parsed)) return null
  if (parsed.expiresAt <= now) return null
  return parsed
}

function isSession(value: unknown): value is Session {
  if (typeof value !== 'object' || value === null) return false
  const s = value as Record<string, unknown>
  return (
    typeof s.discordId === 'string' &&
    s.accessLevel === 'free' &&
    typeof s.admin === 'boolean' &&
    typeof s.issuedAt === 'number' &&
    typeof s.expiresAt === 'number'
  )
}
