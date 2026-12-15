import assert from 'node:assert/strict'
import test from 'node:test'
import { createServer } from '../src/server.ts'

const config = {
  clientId: 'cid',
  clientSecret: 'cs',
  botToken: 'bot',
  guildId: 'guild',
  redirectUri: 'https://h/auth/callback',
  sessionSecret: 'sek',
  adminRoleId: 'admin-role',
  sessionTtlSeconds: 3600,
}

// Start the app with injected Discord dependencies; returns a request helper
// that carries cookies between calls, like a browser would.
async function withApp(deps, run) {
  const server = createServer({
    config,
    exchangeCode: async () => 'access-token',
    currentUserId: async () => 'user-1',
    randomState: () => 'fixed-state',
    ...deps,
  })
  await new Promise((r) => server.listen(0, '127.0.0.1', r))
  const { port } = server.address()
  const jar = {}
  const call = async (method, path, { cookies = true } = {}) => {
    const headers = {}
    if (cookies && Object.keys(jar).length) {
      headers.cookie = Object.entries(jar).map(([k, v]) => `${k}=${v}`).join('; ')
    }
    const res = await fetch(`http://127.0.0.1:${port}${path}`, { method, headers, redirect: 'manual' })
    for (const sc of res.headers.getSetCookie?.() ?? []) {
      const [pair] = sc.split(';')
      const eq = pair.indexOf('=')
      const name = pair.slice(0, eq)
      const value = pair.slice(eq + 1)
      if (value === '') delete jar[name]
      else jar[name] = value
    }
    return res
  }
  try {
    await run({ call, jar })
  } finally {
    await new Promise((r) => server.close(r))
  }
}

const member = { guildMember: async () => ({ roles: ['admin-role'] }) }
const plainMember = { guildMember: async () => ({ roles: ['member-role'] }) }
const notMember = { guildMember: async () => null }
const transient = {
  guildMember: async () => {
    throw new Error('discord returned 503')
  },
}

test('login redirects to Discord with a state cookie', async () => {
  await withApp({ gateway: member }, async ({ call, jar }) => {
    const res = await call('GET', '/auth/login')
    assert.equal(res.status, 302)
    const loc = res.headers.get('location')
    assert.match(loc, /discord\.com\/oauth2\/authorize/)
    assert.match(loc, /state=fixed-state/)
    assert.match(loc, /client_id=cid/)
    assert.equal(jar.dxnkel_state, 'fixed-state')
  })
})

test('callback with a matching state and a member sets a free session', async () => {
  await withApp({ gateway: member }, async ({ call }) => {
    await call('GET', '/auth/login')
    const res = await call('GET', '/auth/callback?code=abc&state=fixed-state')
    assert.equal(res.status, 200)
    const body = await res.json()
    assert.deepEqual(body, { discordId: 'user-1', accessLevel: 'free', admin: true })
  })
})

test('callback with a mismatched state is rejected (CSRF)', async () => {
  await withApp({ gateway: member }, async ({ call }) => {
    await call('GET', '/auth/login')
    const res = await call('GET', '/auth/callback?code=abc&state=wrong')
    assert.equal(res.status, 400)
  })
})

test('a non-member is refused with a join hint, nothing to buy', async () => {
  await withApp({ gateway: notMember }, async ({ call }) => {
    await call('GET', '/auth/login')
    const res = await call('GET', '/auth/callback?code=abc&state=fixed-state')
    assert.equal(res.status, 403)
    const body = await res.json()
    assert.equal(body.error, 'not_a_member')
    assert.equal(body.joinRequired, true)
  })
})

test('a transient Discord error during callback does not grant access', async () => {
  await withApp({ gateway: transient }, async ({ call }) => {
    await call('GET', '/auth/login')
    const res = await call('GET', '/auth/callback?code=abc&state=fixed-state')
    assert.equal(res.status, 503)
  })
})

test('/api/me returns free access for a still-member, and status for a plain member', async () => {
  await withApp({ gateway: plainMember }, async ({ call }) => {
    await call('GET', '/auth/login')
    await call('GET', '/auth/callback?code=abc&state=fixed-state')
    const res = await call('GET', '/api/me')
    assert.equal(res.status, 200)
    assert.deepEqual(await res.json(), { discordId: 'user-1', accessLevel: 'free', admin: false })
  })
})

test('leaving the server suspends access and clears the session', async () => {
  let present = true
  const gateway = { guildMember: async () => (present ? { roles: [] } : null) }
  await withApp({ gateway }, async ({ call, jar }) => {
    await call('GET', '/auth/login')
    await call('GET', '/auth/callback?code=abc&state=fixed-state')
    assert.ok(jar.dxnkel_session)
    present = false // the user leaves the Discord server
    const res = await call('GET', '/api/me')
    assert.equal(res.status, 403)
    assert.equal((await res.json()).error, 'membership_revoked')
    assert.equal(jar.dxnkel_session, undefined) // cookie cleared
  })
})

test('a Discord outage does not revoke a real member', async () => {
  let fail = false
  const gateway = {
    guildMember: async () => {
      if (fail) throw new Error('discord returned 500')
      return { roles: [] }
    },
  }
  await withApp({ gateway }, async ({ call, jar }) => {
    await call('GET', '/auth/login')
    await call('GET', '/auth/callback?code=abc&state=fixed-state')
    fail = true
    const res = await call('GET', '/api/me')
    assert.equal(res.status, 503) // degraded, not revoked
    assert.ok(jar.dxnkel_session) // session kept
  })
})

test('/api/me without a session is unauthenticated', async () => {
  await withApp({ gateway: member }, async ({ call }) => {
    const res = await call('GET', '/api/me')
    assert.equal(res.status, 401)
  })
})

test('logout clears the session cookie', async () => {
  await withApp({ gateway: member }, async ({ call, jar }) => {
    await call('GET', '/auth/login')
    await call('GET', '/auth/callback?code=abc&state=fixed-state')
    assert.ok(jar.dxnkel_session)
    const res = await call('POST', '/auth/logout')
    assert.equal(res.status, 200)
    assert.equal(jar.dxnkel_session, undefined)
  })
})

test('there is no purchase, subscription or licence route', async () => {
  await withApp({ gateway: member }, async ({ call }) => {
    for (const path of ['/purchase', '/subscribe', '/license', '/billing', '/checkout']) {
      const res = await call('GET', path)
      assert.equal(res.status, 404)
    }
  })
})
