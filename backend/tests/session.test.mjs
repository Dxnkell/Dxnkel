import assert from 'node:assert/strict'
import test from 'node:test'
import { issue, verify } from '../src/session.ts'

const SECRET = 'test-session-secret'

test('a session round-trips and carries only minimal data', () => {
  const token = issue({ discordId: '123', accessLevel: 'free', admin: false }, SECRET, 3600, 1000)
  const session = verify(token, SECRET, 1000)
  assert.ok(session)
  assert.equal(session.discordId, '123')
  assert.equal(session.accessLevel, 'free')
  assert.equal(session.admin, false)
  assert.equal(session.issuedAt, 1000)
  assert.equal(session.expiresAt, 4600)
})

test('a tampered payload never verifies, so admin cannot be forged', () => {
  const token = issue({ discordId: '1', accessLevel: 'free', admin: false }, SECRET, 3600, 0)
  const [payload, sig] = token.split('.')
  const forged = Buffer.from(JSON.stringify({ discordId: '1', accessLevel: 'free', admin: true, issuedAt: 0, expiresAt: 4600 })).toString('base64url')
  assert.equal(verify(`${forged}.${sig}`, SECRET, 1), null)
  // A wrong secret is rejected too.
  assert.equal(verify(token, 'other-secret', 1), null)
  // And a malformed token.
  assert.equal(verify('not-a-token', SECRET, 1), null)
  assert.equal(verify(payload, SECRET, 1), null)
})

test('an expired session is rejected', () => {
  const token = issue({ discordId: '1', accessLevel: 'free', admin: false }, SECRET, 60, 1000)
  assert.ok(verify(token, SECRET, 1059))
  assert.equal(verify(token, SECRET, 1060), null)
  assert.equal(verify(token, SECRET, 2000), null)
})

test('issuing without a secret throws', () => {
  assert.throws(() => issue({ discordId: '1', accessLevel: 'free', admin: false }, '', 60))
})
