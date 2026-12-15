// Decide a user's DXNKEL access from their membership of the official Discord
// server. This is the whole product rule: a member of the server gets FREE
// access to every feature; a non-member gets nothing to pay for and nothing to
// unlock — they are simply not verified.
//
// The three outcomes are kept apart on purpose:
//   - member:     verified; free access (admin only if they hold the admin role)
//   - not_member: definitively not in the server (Discord said 404)
//   - unknown:    Discord could not be reached or erred transiently
//
// "unknown" is never treated as membership and never recorded, so a Discord
// outage can neither grant access falsely nor revoke a real member. The caller
// keeps the previous state and retries later.

import type { AccessLevel } from './session.ts'

export interface GuildMember {
  /** The member's role ids (snowflakes). */
  roles: string[]
}

/** Raised by a gateway for a transient failure (network, 429, 5xx). */
export class TransientDiscordError extends Error {}

export interface DiscordGateway {
  /**
   * The member record for `userId` in `guildId`, or null when Discord replies
   * that they are not a member (404). Must throw [`TransientDiscordError`] for a
   * network failure, rate limit or 5xx — never return null for those.
   */
  guildMember(guildId: string, userId: string): Promise<GuildMember | null>
}

export type Verdict =
  | { status: 'member'; accessLevel: AccessLevel; admin: boolean }
  | { status: 'not_member' }
  | { status: 'unknown'; reason: string }

/**
 * Verify access for one user. `adminRoleId`, when set, is the Discord role that
 * grants administrator; the flag is derived here, on the trusted backend, and
 * never read from the client.
 */
export async function verifyAccess(
  gateway: DiscordGateway,
  guildId: string,
  userId: string,
  adminRoleId?: string,
): Promise<Verdict> {
  let member: GuildMember | null
  try {
    member = await gateway.guildMember(guildId, userId)
  } catch (error) {
    // Transient: do not decide, do not record. The caller holds prior state.
    const reason = error instanceof Error ? error.message : 'discord unreachable'
    return { status: 'unknown', reason }
  }
  if (member === null) return { status: 'not_member' }
  const admin = adminRoleId !== undefined && adminRoleId !== '' && member.roles.includes(adminRoleId)
  return { status: 'member', accessLevel: 'free', admin }
}
