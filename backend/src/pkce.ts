// PKCE (RFC 7636) for the loopback handoff between the launcher and this
// backend. The launcher (a public client) keeps a secret `code_verifier` and
// sends only its SHA-256 `code_challenge` when it starts the flow; it proves
// possession of the verifier when it exchanges the one-time handoff code. An
// attacker who intercepts the handoff code on the loopback cannot redeem it
// without the verifier.

import { createHash, timingSafeEqual } from 'node:crypto'

/** The S256 challenge for a verifier: base64url(sha256(verifier)). */
export function challengeFor(verifier: string): string {
  return createHash('sha256').update(verifier).digest('base64url')
}

/** A syntactically valid verifier: 43–128 unreserved characters (RFC 7636). */
export function isValidVerifier(verifier: string): boolean {
  return typeof verifier === 'string' && /^[A-Za-z0-9\-._~]{43,128}$/.test(verifier)
}

/** A syntactically valid S256 challenge: base64url of a 32-byte digest. */
export function isValidChallenge(challenge: string): boolean {
  return typeof challenge === 'string' && /^[A-Za-z0-9\-_]{43}$/.test(challenge)
}

/** Constant-time check that `verifier` matches a stored S256 `challenge`. */
export function verifierMatches(verifier: string, challenge: string): boolean {
  if (!isValidVerifier(verifier) || !isValidChallenge(challenge)) return false
  const a = Buffer.from(challengeFor(verifier))
  const b = Buffer.from(challenge)
  return a.length === b.length && timingSafeEqual(a, b)
}
