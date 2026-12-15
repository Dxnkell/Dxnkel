// The real Discord gateway and OAuth2 helpers, over Discord's REST API.
//
// Membership is read with the bot token (the bot must be in the guild), which
// also returns the member's roles for the admin decision. The user's OAuth
// token is used once, to learn who they are, and is never stored.

import { TransientDiscordError, type DiscordGateway, type GuildMember } from './membership.ts'
import type { Config } from './config.ts'

const API = 'https://discord.com/api/v10'

/** Build the Discord authorize URL to send the user to. `state` is CSRF state. */
export function authorizeUrl(config: Config, state: string): string {
  const params = new URLSearchParams({
    client_id: config.clientId,
    redirect_uri: config.redirectUri,
    response_type: 'code',
    scope: 'identify',
    state,
    prompt: 'consent',
  })
  return `${API.replace('/api/v10', '')}/oauth2/authorize?${params.toString()}`
}

/** Exchange an authorization code for an access token. */
export async function exchangeCode(config: Config, code: string): Promise<string> {
  const body = new URLSearchParams({
    client_id: config.clientId,
    client_secret: config.clientSecret,
    grant_type: 'authorization_code',
    code,
    redirect_uri: config.redirectUri,
  })
  const res = await fetch(`${API}/oauth2/token`, {
    method: 'POST',
    headers: { 'content-type': 'application/x-www-form-urlencoded' },
    body,
  })
  if (!res.ok) throw new Error(`token exchange failed: ${res.status}`)
  const json = (await res.json()) as { access_token?: string }
  if (!json.access_token) throw new Error('token exchange returned no access_token')
  return json.access_token
}

/** The id of the user who authorized, via their OAuth access token. */
export async function currentUserId(accessToken: string): Promise<string> {
  const res = await fetch(`${API}/users/@me`, {
    headers: { authorization: `Bearer ${accessToken}` },
  })
  if (!res.ok) throw new Error(`fetching the user failed: ${res.status}`)
  const json = (await res.json()) as { id?: string }
  if (!json.id) throw new Error('user response had no id')
  return json.id
}

/** A [`DiscordGateway`] backed by the bot token. */
export function botGateway(botToken: string, fetchImpl: typeof fetch = fetch): DiscordGateway {
  return {
    async guildMember(guildId: string, userId: string): Promise<GuildMember | null> {
      let res: Response
      try {
        res = await fetchImpl(`${API}/guilds/${guildId}/members/${userId}`, {
          headers: { authorization: `Bot ${botToken}` },
        })
      } catch (cause) {
        // Network failure: transient, decide nothing.
        throw new TransientDiscordError('discord request failed', { cause })
      }
      if (res.status === 404) return null // definitively not a member
      if (res.status === 429 || res.status >= 500) {
        throw new TransientDiscordError(`discord returned ${res.status}`)
      }
      if (!res.ok) throw new TransientDiscordError(`discord returned ${res.status}`)
      const json = (await res.json()) as { roles?: unknown }
      const roles = Array.isArray(json.roles) ? json.roles.filter((r): r is string => typeof r === 'string') : []
      return { roles }
    },
  }
}
