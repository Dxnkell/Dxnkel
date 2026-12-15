import assert from 'node:assert/strict'
import test from 'node:test'
import { loadConfig } from '../src/config.ts'

const full = {
  DISCORD_CLIENT_ID: 'cid',
  DISCORD_CLIENT_SECRET: 'csecret',
  DISCORD_BOT_TOKEN: 'bot',
  DISCORD_GUILD_ID: 'guild',
  DISCORD_REDIRECT_URI: 'https://h/auth/callback',
  SESSION_SECRET: 'sek',
}

test('a complete environment loads, with defaults', () => {
  const c = loadConfig(full)
  assert.equal(c.clientId, 'cid')
  assert.equal(c.guildId, 'guild')
  assert.equal(c.adminRoleId, undefined)
  assert.equal(c.sessionTtlSeconds, 3600)
})

test('every missing secret is named, and the service refuses to start', () => {
  assert.throws(() => loadConfig({}), /DISCORD_CLIENT_ID.*DISCORD_CLIENT_SECRET.*SESSION_SECRET/s)
  assert.throws(() => loadConfig({ ...full, SESSION_SECRET: '   ' }), /SESSION_SECRET/)
})

test('an invalid session ttl is rejected', () => {
  assert.throws(() => loadConfig({ ...full, SESSION_TTL_SECONDS: '0' }), /positive number/)
  assert.throws(() => loadConfig({ ...full, SESSION_TTL_SECONDS: 'abc' }), /positive number/)
})

test('an optional admin role id is read when present', () => {
  const c = loadConfig({ ...full, DISCORD_ADMIN_ROLE_ID: 'admin-role', SESSION_TTL_SECONDS: '120' })
  assert.equal(c.adminRoleId, 'admin-role')
  assert.equal(c.sessionTtlSeconds, 120)
})
