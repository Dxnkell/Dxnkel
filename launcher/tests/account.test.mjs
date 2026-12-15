import assert from 'node:assert/strict'
import test from 'node:test'
import { accountView } from '../src/account.ts'

test('loading shows a neutral progress state with no buttons', () => {
  const v = accountView({ state: 'loading' })
  assert.equal(v.tone, 'neutral')
  assert.equal(v.showLogin, false)
  assert.equal(v.showLogout, false)
  assert.equal(v.featuresUnlocked, false)
})

test('not_configured is honest: no login, no fake production link', () => {
  const v = accountView({ state: 'not_configured' })
  assert.equal(v.showLogin, false)
  assert.equal(v.showLogout, false)
  assert.match(v.body, /free/i)
})

test('signed_out offers login only', () => {
  const v = accountView({ state: 'signed_out' })
  assert.equal(v.showLogin, true)
  assert.equal(v.showLogout, false)
  assert.equal(v.featuresUnlocked, false)
})

test('member unlocks every feature for free and offers logout', () => {
  const v = accountView({ state: 'member', admin: false, accessLevel: 'free' })
  assert.equal(v.tone, 'ok')
  assert.equal(v.featuresUnlocked, true)
  assert.equal(v.showLogout, true)
  assert.equal(v.showLogin, false)
  assert.doesNotMatch(v.title, /pro|premium|paid|subscri/i)
})

test('admin member is labelled as admin but still free', () => {
  const v = accountView({ state: 'member', admin: true, accessLevel: 'free' })
  assert.match(v.title, /admin/i)
  assert.equal(v.featuresUnlocked, true)
})

test('not_member points to the Discord server, nothing to buy', () => {
  const v = accountView({ state: 'not_member', admin: false })
  assert.equal(v.tone, 'warn')
  assert.equal(v.showLogin, true)
  assert.match(v.body, /Discord server/i)
  assert.doesNotMatch(v.body, /buy|purchase|pay|subscri/i)
})

test('unavailable surfaces the backend detail and does not revoke access', () => {
  const v = accountView({ state: 'unavailable', admin: false, detail: 'HTTP 503' })
  assert.equal(v.tone, 'warn')
  assert.equal(v.body, 'HTTP 503')
  const generic = accountView({ state: 'unavailable', admin: false })
  assert.match(generic.body, /could not be reached/i)
})

test('no state ever advertises a paid tier', () => {
  for (const state of ['loading', 'not_configured', 'signed_out', 'member', 'not_member', 'unavailable']) {
    const v = accountView({ state, admin: false })
    assert.doesNotMatch(`${v.title} ${v.body}`, /subscription|paywall|upgrade to pro|premium tier/i)
  }
})
