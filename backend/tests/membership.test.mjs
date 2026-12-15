import assert from 'node:assert/strict'
import test from 'node:test'
import { verifyAccess, TransientDiscordError } from '../src/membership.ts'

const GUILD = 'guild-1'

function gateway(impl) {
  return { guildMember: impl }
}

test('a server member gets free access', async () => {
  const gw = gateway(async () => ({ roles: ['role-a'] }))
  const v = await verifyAccess(gw, GUILD, 'user-1')
  assert.deepEqual(v, { status: 'member', accessLevel: 'free', admin: false })
})

test('a member with the admin role is an administrator', async () => {
  const gw = gateway(async () => ({ roles: ['role-a', 'admin-role'] }))
  const v = await verifyAccess(gw, GUILD, 'user-1', 'admin-role')
  assert.deepEqual(v, { status: 'member', accessLevel: 'free', admin: true })
})

test('a member without the admin role is not an administrator', async () => {
  const gw = gateway(async () => ({ roles: ['role-a'] }))
  const v = await verifyAccess(gw, GUILD, 'user-1', 'admin-role')
  assert.equal(v.status, 'member')
  assert.equal(v.admin, false)
})

test('a non-member (Discord 404 -> null) is denied, not charged anything', async () => {
  const gw = gateway(async () => null)
  const v = await verifyAccess(gw, GUILD, 'user-1', 'admin-role')
  assert.deepEqual(v, { status: 'not_member' })
})

test('a transient Discord error yields unknown, never a false membership', async () => {
  const gw = gateway(async () => {
    throw new TransientDiscordError('discord returned 503')
  })
  const v = await verifyAccess(gw, GUILD, 'user-1')
  assert.equal(v.status, 'unknown')
  assert.match(v.reason, /503/)
  // Crucially, unknown is neither member nor not_member: the caller records nothing.
  assert.notEqual(v.status, 'member')
  assert.notEqual(v.status, 'not_member')
})
