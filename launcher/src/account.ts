// DXNKEL account view model. DXNKEL is free: access is gated only by a Discord
// login and membership of the official DXNKEL Discord server, never by payment.
// This module turns the backend's account state into what the UI shows; it is
// pure (no DOM, no i18n) so it can be unit-tested. The strings it returns are
// English source keys that the caller passes through `t()`.

/** Mirrors the backend `Account` shape (`auth.rs`). */
export interface Account {
  state: 'not_configured' | 'signed_out' | 'member' | 'not_member' | 'unavailable'
  discordId?: string
  admin?: boolean
  accessLevel?: string
  detail?: string
}

export interface AccountView {
  /** Translation key for the heading. */
  title: string
  /** Translation key (or a backend-supplied detail) for the body line. */
  body: string
  tone: 'ok' | 'warn' | 'neutral'
  showLogin: boolean
  showLogout: boolean
  /** True only for a verified member: every feature is unlocked, for free. */
  featuresUnlocked: boolean
}

/** The `loading` sentinel the UI uses while a request is in flight. */
export type AccountState = Account | { state: 'loading' }

// Static panel chrome. Kept here (not as literals in main.ts) so the launcher's
// localization catalogs stay the single source of required keys; the UI passes
// these through `t()`, which falls back to the English source when a catalog
// has no entry yet.
export const ACCOUNT_TEXT = {
  heading: 'DXNKEL account',
  intro: 'DXNKEL is completely free. Access is verified through your Discord account and membership of the official DXNKEL Discord server.',
  signIn: 'Sign in with Discord',
  signOut: 'Sign out',
  opening: 'Opening Discord…',
  features: 'All DXNKEL features are unlocked — free for every verified member.',
  idLabel: 'Discord ID: {0}',
  topbar: 'Free access with your Discord account.',
} as const

export function accountView(account: AccountState): AccountView {
  switch (account.state) {
    case 'loading':
      return { title: 'Checking your DXNKEL account…', body: '', tone: 'neutral', showLogin: false, showLogout: false, featuresUnlocked: false }
    case 'not_configured':
      return {
        title: 'Discord sign-in is not set up in this build',
        body: 'No DXNKEL server is configured yet, so sign-in is unavailable. This does not limit the game — DXNKEL is free and runs without an account.',
        tone: 'neutral',
        showLogin: false,
        showLogout: false,
        featuresUnlocked: false,
      }
    case 'signed_out':
      return {
        title: 'Sign in with Discord',
        body: 'DXNKEL is free for members of the official DXNKEL Discord server. Sign in to verify your membership.',
        tone: 'neutral',
        showLogin: true,
        showLogout: false,
        featuresUnlocked: false,
      }
    case 'member':
      return {
        title: account.admin ? 'Signed in — free access (admin)' : 'Signed in — free access',
        body: 'Your DXNKEL Discord membership is verified. Every feature is unlocked, for free.',
        tone: 'ok',
        showLogin: false,
        showLogout: true,
        featuresUnlocked: true,
      }
    case 'not_member':
      return {
        title: 'Not a member yet',
        body: 'Join the official DXNKEL Discord server, then sign in again to unlock DXNKEL for free.',
        tone: 'warn',
        showLogin: true,
        showLogout: false,
        featuresUnlocked: false,
      }
    case 'unavailable':
      return {
        title: 'Could not reach Discord',
        body: account.detail && account.detail.length > 0 ? account.detail : 'Discord could not be reached. Your access is unchanged. Try again in a moment.',
        tone: 'warn',
        showLogin: true,
        showLogout: true,
        featuresUnlocked: false,
      }
  }
}
