// Backend configuration, read only from the environment. Secrets (the Discord
// client secret, bot token and session secret) never live in the repository;
// they are set as environment variables or CI/host secrets. This module reads
// and validates them, and nothing here is ever logged.

export interface Config {
  clientId: string
  clientSecret: string
  botToken: string
  guildId: string
  redirectUri: string
  sessionSecret: string
  /** Optional Discord role id that grants administrator. */
  adminRoleId?: string
  /** Session lifetime in seconds (default 1 hour). */
  sessionTtlSeconds: number
}

const REQUIRED = [
  'DISCORD_CLIENT_ID',
  'DISCORD_CLIENT_SECRET',
  'DISCORD_BOT_TOKEN',
  'DISCORD_GUILD_ID',
  'DISCORD_REDIRECT_URI',
  'SESSION_SECRET',
] as const

/**
 * Build a [`Config`] from `env` (defaults to `process.env`). Throws, listing
 * every missing variable, when a required secret or setting is absent — so the
 * service fails to start rather than run half-configured.
 */
export function loadConfig(env: NodeJS.ProcessEnv = process.env): Config {
  const missing = REQUIRED.filter((name) => !env[name]?.trim())
  if (missing.length > 0) {
    throw new Error(`missing required environment variables: ${missing.join(', ')}`)
  }
  const ttlRaw = env.SESSION_TTL_SECONDS?.trim()
  const ttl = ttlRaw ? Number(ttlRaw) : 3600
  if (!Number.isFinite(ttl) || ttl <= 0) {
    throw new Error('SESSION_TTL_SECONDS must be a positive number of seconds')
  }
  return {
    clientId: env.DISCORD_CLIENT_ID!.trim(),
    clientSecret: env.DISCORD_CLIENT_SECRET!.trim(),
    botToken: env.DISCORD_BOT_TOKEN!.trim(),
    guildId: env.DISCORD_GUILD_ID!.trim(),
    redirectUri: env.DISCORD_REDIRECT_URI!.trim(),
    sessionSecret: env.SESSION_SECRET!.trim(),
    adminRoleId: env.DISCORD_ADMIN_ROLE_ID?.trim() || undefined,
    sessionTtlSeconds: ttl,
  }
}
