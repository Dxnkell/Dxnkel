// Small in-memory, single-process stores for the two short-lived secrets in the
// loopback flow: the pending authorisation (keyed by OAuth state) and the
// one-time handoff code the launcher redeems. Both expire, and the handoff code
// is single-use. A horizontally-scaled deployment would back these with a
// shared store (Redis); the interface is kept narrow so that swap is local.

export interface Pending {
  /** The launcher's loopback redirect, validated before storing. */
  loopbackRedirect: string
  /** The launcher's PKCE S256 challenge. */
  codeChallenge: string
  expiresAt: number
}

export interface Handoff {
  discordId: string
  admin: boolean
  codeChallenge: string
  expiresAt: number
}

export class TtlStore<V extends { expiresAt: number }> {
  private readonly map = new Map<string, V>()
  private readonly now: () => number

  constructor(now: () => number = () => Date.now()) {
    this.now = now
  }

  set(key: string, value: V): void {
    this.map.set(key, value)
  }

  /** Read a live entry, or undefined when absent or expired (and purge it). */
  get(key: string): V | undefined {
    const value = this.map.get(key)
    if (!value) return undefined
    if (value.expiresAt <= this.now()) {
      this.map.delete(key)
      return undefined
    }
    return value
  }

  /** Read and remove in one step, for single-use codes. */
  take(key: string): V | undefined {
    const value = this.get(key)
    if (value) this.map.delete(key)
    return value
  }

  delete(key: string): void {
    this.map.delete(key)
  }

  /** Drop every expired entry (callers may run this on a timer). */
  sweep(): void {
    const t = this.now()
    for (const [key, value] of this.map) if (value.expiresAt <= t) this.map.delete(key)
  }
}

/** Accept only an `http://127.0.0.1:<port>/<path>` loopback redirect. */
export function isLoopbackRedirect(raw: string): boolean {
  let url: URL
  try {
    url = new URL(raw)
  } catch {
    return false
  }
  // 127.0.0.1 only: not "localhost" (DNS rebinding) and not a routable host.
  return url.protocol === 'http:' && url.hostname === '127.0.0.1' && url.port !== '' && url.username === '' && url.password === ''
}
