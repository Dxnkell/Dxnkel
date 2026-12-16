import { test } from 'node:test'
import assert from 'node:assert/strict'

const { gateView, GATE_TEXT } = await import('../src/account.ts')

test('gate stays up while the first account check is still in flight', () => {
  const gv = gateView({ state: 'loading' }, false)
  assert.equal(gv.open, true)
  assert.equal(gv.mode, 'checking')
  assert.equal(gv.title, GATE_TEXT.checking)
  assert.equal(gv.showLogin, false)
})

test('loading state keeps the checking gate even once checked', () => {
  const gv = gateView({ state: 'loading' }, true)
  assert.equal(gv.open, true)
  assert.equal(gv.mode, 'checking')
})

test('signed out raises the gate with a Discord login', () => {
  const gv = gateView({ state: 'signed_out', admin: false }, true)
  assert.equal(gv.open, true)
  assert.equal(gv.mode, 'signed_out')
  assert.equal(gv.showLogin, true)
  assert.equal(gv.showRetry, false)
  assert.equal(gv.showLogout, false)
})

test('not a member raises the gate with retry and sign out, no re-login loop', () => {
  const gv = gateView({ state: 'not_member', admin: false }, true)
  assert.equal(gv.open, true)
  assert.equal(gv.mode, 'not_member')
  assert.equal(gv.showRetry, true)
  assert.equal(gv.showLogout, true)
  assert.equal(gv.showLogin, false)
})

test('a verified member gets the full app (gate closed)', () => {
  const gv = gateView({ state: 'member', admin: false, discordId: '123' }, true)
  assert.equal(gv.open, false)
})

test('an admin member also gets the full app', () => {
  const gv = gateView({ state: 'member', admin: true, discordId: '1' }, true)
  assert.equal(gv.open, false)
})

test('fail open: a build with no Discord server configured is never gated', () => {
  const gv = gateView({ state: 'not_configured', admin: false }, true)
  assert.equal(gv.open, false)
})

test('fail open: a transient backend error never locks the free app', () => {
  const gv = gateView({ state: 'unavailable', admin: false, detail: 'network down' }, true)
  assert.equal(gv.open, false)
})

test('gate keeps the free promise and demands no money', () => {
  const blob = JSON.stringify(GATE_TEXT).toLowerCase()
  // Positive: the sign-in copy states access is free.
  assert.ok(GATE_TEXT.signedOutBody.toLowerCase().includes('free'), 'sign-in body must state it is free')
  // Negative: no language that implies a purchase, price or paid tier.
  for (const word of ['price', 'purchase', 'subscription', 'premium', 'paywall', 'checkout', '$', '€', '£']) {
    assert.ok(!blob.includes(word), `gate text must not mention "${word}"`)
  }
})
