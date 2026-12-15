import assert from 'node:assert/strict'
import test from 'node:test'
import { createServer } from '../src/server.ts'
import { challengeFor } from '../src/pkce.ts'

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

const LOOPBACK = 'http://127.0.0.1:53170/callback'
const VERIFIER = 'a'.repeat(43)
const CHALLENGE = challengeFor(VERIFIER)

// Start the app with injected Discord dependencies and a deterministic handoff
// token, and expose a bare request helper (the loopback flow is tokens, not
// cookies, so there is no browser cookie jar to carry).
async function withApp(deps, run) {
  const server = createServer({
    config,
    exchangeCode: async () => 'access-token',
    currentUserId: async () => 'user-1',
    randomToken: () => 'handoff-code',
    ...deps,
  })
  await new Promise((r) => server.listen(0, '127.0.0.1', r))
  const { port } = server.address()
  const base = `http://127.0.0.1:${port}`
  const call = (method, path, { headers = {}, body } = {}) =>
    fetch(`${base}${path}`, { method, headers, body, redirect: 'manual' })

  // login -> callback, returning the handoff code the backend hands to the loopback.
  const handshake = async (state = 'state-1234') => {
    const login = await call(
      'GET',
      `/auth/login?redirect_uri=${encodeURIComponent(LOOPBACK)}&state=${state}&code_challenge=${CHALLENGE}&code_challenge_method=S256`,
    )
    assert.equal(login.status, 302)
    const cb = await call('GET', `/auth/callback?code=disc-code&state=${state}`)
    assert.equal(cb.status, 302)
    return new URL(cb.headers.get('location'))
  }

  // Full login up to a session token for the member paths.
  const sessionToken = async () => {
    const loc = await handshake()
    const code = loc.searchParams.get('code')
    const res = await call('POST', '/auth/exchange', {
      headers: { 'content-type': 'application/json' },
      body: JSON.stringify({ code, code_verifier: VERIFIER }),
    })
    assert.equal(res.status, 200)
    return (await res.json()).session
  }

  try {
    await run({ call, handshake, sessionToken })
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

test('login validates the loopback redirect and PKCE challenge, then 302s to Discord', async () => {
  await withApp({ gateway: member }, async ({ call }) => {
    const res = await call(
      'GET',
      `/auth/login?redirect_uri=${encodeURIComponent(LOOPBACK)}&state=state-1234&code_challenge=${CHALLENGE}&code_challenge_method=S256`,
    )
    assert.equal(res.status, 302)
    const loc = res.headers.get('location')
    assert.match(loc, /discord\.com\/oauth2\/authorize/)
    assert.match(loc, /state=state-1234/)
    assert.match(loc, /client_id=cid/)
  })
})

test('login refuses a non-loopback redirect', async () => {
  await withApp({ gateway: member }, async ({ call }) => {
    const res = await call(
      'GET',
      `/auth/login?redirect_uri=${encodeURIComponent('https://evil.example/cb')}&state=state-1234&code_challenge=${CHALLENGE}&code_challenge_method=S256`,
    )
    assert.equal(res.status, 400)
    assert.equal((await res.json()).error, 'invalid_redirect_uri')
  })
})

test('login refuses a short state or a malformed PKCE challenge', async () => {
  await withApp({ gateway: member }, async ({ call }) => {
    const short = await call(
      'GET',
      `/auth/login?redirect_uri=${encodeURIComponent(LOOPBACK)}&state=x&code_challenge=${CHALLENGE}&code_challenge_method=S256`,
    )
    assert.equal(short.status, 400)
    const badChallenge = await call(
      'GET',
      `/auth/login?redirect_uri=${encodeURIComponent(LOOPBACK)}&state=state-1234&code_challenge=nope&code_challenge_method=S256`,
    )
    assert.equal(badChallenge.status, 400)
    const plainMethod = await call(
      'GET',
      `/auth/login?redirect_uri=${encodeURIComponent(LOOPBACK)}&state=state-1234&code_challenge=${CHALLENGE}&code_challenge_method=plain`,
    )
    assert.equal(plainMethod.status, 400)
  })
})

test('callback for a member 302s to the loopback with a handoff code', async () => {
  await withApp({ gateway: member }, async ({ handshake }) => {
    const loc = await handshake()
    assert.equal(loc.origin, 'http://127.0.0.1:53170')
    assert.equal(loc.searchParams.get('code'), 'handoff-code')
    assert.equal(loc.searchParams.get('state'), 'state-1234')
    assert.equal(loc.searchParams.get('error'), null)
  })
})

test('callback with an unknown state is rejected (CSRF / expired)', async () => {
  await withApp({ gateway: member }, async ({ call }) => {
    const res = await call('GET', '/auth/callback?code=disc-code&state=never-seen')
    assert.equal(res.status, 400)
    assert.equal((await res.json()).error, 'invalid_state')
  })
})

test('exchange with the right verifier issues a free session', async () => {
  await withApp({ gateway: member }, async ({ handshake, call }) => {
    const loc = await handshake()
    const res = await call('POST', '/auth/exchange', {
      headers: { 'content-type': 'application/json' },
      body: JSON.stringify({ code: loc.searchParams.get('code'), code_verifier: VERIFIER }),
    })
    assert.equal(res.status, 200)
    const body = await res.json()
    assert.equal(body.discordId, 'user-1')
    assert.equal(body.accessLevel, 'free')
    assert.equal(body.admin, true)
    assert.equal(typeof body.session, 'string')
  })
})

test('exchange with a wrong verifier fails PKCE', async () => {
  await withApp({ gateway: member }, async ({ handshake, call }) => {
    const loc = await handshake()
    const res = await call('POST', '/auth/exchange', {
      headers: { 'content-type': 'application/json' },
      body: JSON.stringify({ code: loc.searchParams.get('code'), code_verifier: 'b'.repeat(43) }),
    })
    assert.equal(res.status, 400)
    assert.equal((await res.json()).error, 'pkce_verification_failed')
  })
})

test('a handoff code is single-use', async () => {
  await withApp({ gateway: member }, async ({ handshake, call }) => {
    const loc = await handshake()
    const code = loc.searchParams.get('code')
    const first = await call('POST', '/auth/exchange', {
      headers: { 'content-type': 'application/json' },
      body: JSON.stringify({ code, code_verifier: VERIFIER }),
    })
    assert.equal(first.status, 200)
    const second = await call('POST', '/auth/exchange', {
      headers: { 'content-type': 'application/json' },
      body: JSON.stringify({ code, code_verifier: VERIFIER }),
    })
    assert.equal(second.status, 400)
    assert.equal((await second.json()).error, 'invalid_or_expired_code')
  })
})

test('a non-member is sent back to the loopback with an error, nothing to buy', async () => {
  await withApp({ gateway: notMember }, async ({ handshake }) => {
    const loc = await handshake()
    assert.equal(loc.searchParams.get('error'), 'not_a_member')
    assert.equal(loc.searchParams.get('code'), null)
  })
})

test('a transient Discord error at callback yields an error redirect, not access', async () => {
  await withApp({ gateway: transient }, async ({ handshake }) => {
    const loc = await handshake()
    assert.equal(loc.searchParams.get('error'), 'discord_unavailable')
    assert.equal(loc.searchParams.get('code'), null)
  })
})

test('/api/me returns free access for a still-member via Bearer', async () => {
  await withApp({ gateway: plainMember }, async ({ sessionToken, call }) => {
    const token = await sessionToken()
    const res = await call('GET', '/api/me', { headers: { authorization: `Bearer ${token}` } })
    assert.equal(res.status, 200)
    assert.deepEqual(await res.json(), { discordId: 'user-1', accessLevel: 'free', admin: false })
  })
})

test('leaving the server suspends access (403)', async () => {
  let present = true
  const gateway = { guildMember: async () => (present ? { roles: [] } : null) }
  await withApp({ gateway }, async ({ sessionToken, call }) => {
    const token = await sessionToken()
    present = false // the user leaves the Discord server
    const res = await call('GET', '/api/me', { headers: { authorization: `Bearer ${token}` } })
    assert.equal(res.status, 403)
    assert.equal((await res.json()).error, 'membership_revoked')
  })
})

test('a Discord outage does not revoke a real member (503, degraded)', async () => {
  let fail = false
  const gateway = {
    guildMember: async () => {
      if (fail) throw new Error('discord returned 500')
      return { roles: [] }
    },
  }
  await withApp({ gateway }, async ({ sessionToken, call }) => {
    const token = await sessionToken()
    fail = true
    const res = await call('GET', '/api/me', { headers: { authorization: `Bearer ${token}` } })
    assert.equal(res.status, 503)
  })
})

test('/api/me without a token is unauthenticated', async () => {
  await withApp({ gateway: member }, async ({ call }) => {
    const res = await call('GET', '/api/me')
    assert.equal(res.status, 401)
  })
})

test('logout responds ok', async () => {
  await withApp({ gateway: member }, async ({ call }) => {
    const res = await call('POST', '/auth/logout')
    assert.equal(res.status, 200)
    assert.equal((await res.json()).ok, true)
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
