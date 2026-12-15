import assert from 'node:assert/strict'
import test from 'node:test'
import { TtlStore, isLoopbackRedirect } from '../src/stores.ts'

test('a TTL entry expires and is purged', () => {
  let t = 100
  const store = new TtlStore(() => t)
  store.set('k', { expiresAt: 150, v: 1 })
  assert.deepEqual(store.get('k'), { expiresAt: 150, v: 1 })
  t = 150 // expiry is exclusive: at expiresAt it is gone
  assert.equal(store.get('k'), undefined)
})

test('take reads once and removes the entry (single use)', () => {
  const store = new TtlStore(() => 0)
  store.set('code', { expiresAt: 10, v: 'x' })
  assert.deepEqual(store.take('code'), { expiresAt: 10, v: 'x' })
  assert.equal(store.take('code'), undefined)
  assert.equal(store.get('code'), undefined)
})

test('sweep drops only expired entries', () => {
  let t = 0
  const store = new TtlStore(() => t)
  store.set('a', { expiresAt: 5 })
  store.set('b', { expiresAt: 20 })
  t = 10
  store.sweep()
  assert.equal(store.get('a'), undefined)
  assert.ok(store.get('b'))
})

test('only 127.0.0.1 loopback redirects with a port are accepted', () => {
  assert.ok(isLoopbackRedirect('http://127.0.0.1:53170/callback'))
  assert.ok(isLoopbackRedirect('http://127.0.0.1:1/'))
  // Rejected: localhost (DNS rebinding), no port, https mismatch, routable hosts, creds.
  assert.equal(isLoopbackRedirect('http://localhost:53170/callback'), false)
  assert.equal(isLoopbackRedirect('http://127.0.0.1/callback'), false)
  assert.equal(isLoopbackRedirect('http://10.0.0.5:53170/callback'), false)
  assert.equal(isLoopbackRedirect('http://evil.example:80/cb'), false)
  assert.equal(isLoopbackRedirect('http://user:pw@127.0.0.1:5/cb'), false)
  assert.equal(isLoopbackRedirect('not a url'), false)
})
