import assert from 'node:assert/strict'
import test from 'node:test'
import { challengeFor, isValidVerifier, isValidChallenge, verifierMatches } from '../src/pkce.ts'

const VERIFIER = 'a'.repeat(43)

test('a challenge is the base64url sha256 of the verifier and round-trips', () => {
  const challenge = challengeFor(VERIFIER)
  assert.ok(isValidChallenge(challenge))
  assert.ok(verifierMatches(VERIFIER, challenge))
})

test('a wrong verifier never matches', () => {
  const challenge = challengeFor(VERIFIER)
  assert.equal(verifierMatches('b'.repeat(43), challenge), false)
})

test('malformed verifiers and challenges are rejected, not matched', () => {
  assert.equal(isValidVerifier('short'), false)
  assert.equal(isValidVerifier('a'.repeat(129)), false)
  assert.equal(isValidVerifier('bad space ' + 'a'.repeat(40)), false)
  assert.ok(isValidVerifier('a'.repeat(128)))
  assert.equal(isValidChallenge('not-base64url-and-too-short'), false)
  assert.equal(verifierMatches('short', challengeFor(VERIFIER)), false)
  assert.equal(verifierMatches(VERIFIER, 'nope'), false)
})
