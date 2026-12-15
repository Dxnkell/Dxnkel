// Dashboard (Overview) panel. A read-only summary built entirely from state the
// launcher already holds: the detected GPU, runtime readiness, the configured
// game, the live session status, and the free Discord-gated access state. It
// invents nothing — no benchmark numbers, no FPS, no feature that is not already
// wired. Live frame stats stay on the Play tab, where they are parsed from the
// running game's own output; here the session card only reports whether the game
// is running and links across.
//
// Pure rendering, mirroring technologies.ts: main.ts owns the state and passes a
// display-ready snapshot. This file is not scanned by the localization key
// collector, so every user-facing string is routed through `t()` and mirrored in
// the 12 locale catalogs by hand.

import { t } from './i18n'
import { esc } from './ui'
import { icons } from './controls'
import { accountView, type AccountState } from './account'

/** Display-ready snapshot. main.ts applies its own formatters (compactGpuName,
 *  formatBytes, baseName) before building this, so the panel stays dependency
 *  light and unit-testable. */
export interface DashboardData {
  gpuName: string
  gpuDetecting: boolean
  vram: string | null
  cores: number | null
  os: string | null
  ready: boolean
  runtimesChecked: boolean
  runtimeVerified: number
  runtimeTotal: number
  gameName: string | null
  account: AccountState
  playing: boolean
}

export const DASH_TEXT = {
  heading: 'Overview',
  intro: 'A live summary of your DXNKEL setup. Everything here reflects real launcher state — no numbers are invented.',
  sessionTitle: 'Session',
  systemTitle: 'System',
  readinessTitle: 'Readiness',
  accessTitle: 'Access',
  quickTitle: 'Jump to',
  playingNow: 'Game is running',
  playingHint: 'Live frame stats are on the Play tab.',
  readyToPlay: 'Ready to launch',
  readyHint: 'Everything checks out. Open Play to start.',
  notReady: 'Setup not finished',
  notReadyHint: 'Finish PC setup before launching.',
  openPlay: 'Open Play',
  openSetup: 'Open Setup',
  liveStats: 'Live stats',
  gpuLabel: 'GPU',
  vramLabel: 'Video memory',
  coresLabel: 'Logical cores',
  osLabel: 'System',
  gameLabel: 'Game',
  gameNotSet: 'Not set',
  runtimesLabel: 'Runtimes',
  runtimesChecking: 'Checking…',
  runtimesVerified: '{0}/{1} verified',
  openGpu: 'GPU',
  openSettings: 'Settings',
  openTech: 'Technologies',
  openAccount: 'Account',
  unknown: 'Unknown',
} as const

type Tone = 'ok' | 'warn' | 'neutral'

export interface SessionView {
  tone: Tone
  title: string
  hint: string
  /** Which tab the primary action jumps to. */
  jump: 'Play' | 'Setup'
  jumpLabel: string
}

/** Pure session verdict, so it can be asserted without the DOM. */
export function sessionView(data: DashboardData): SessionView {
  if (data.playing) {
    return { tone: 'ok', title: DASH_TEXT.playingNow, hint: DASH_TEXT.playingHint, jump: 'Play', jumpLabel: DASH_TEXT.liveStats }
  }
  if (data.ready) {
    return { tone: 'ok', title: DASH_TEXT.readyToPlay, hint: DASH_TEXT.readyHint, jump: 'Play', jumpLabel: DASH_TEXT.openPlay }
  }
  return { tone: 'warn', title: DASH_TEXT.notReady, hint: DASH_TEXT.notReadyHint, jump: 'Setup', jumpLabel: DASH_TEXT.openSetup }
}

/** Pure readiness verdict for the runtimes line. */
export function runtimesTone(data: DashboardData): Tone {
  if (!data.runtimesChecked) return 'neutral'
  return data.runtimeTotal > 0 && data.runtimeVerified === data.runtimeTotal ? 'ok' : 'warn'
}

function dot(tone: Tone | 'muted'): string {
  const cls = tone === 'neutral' ? 'hollow' : tone
  return `<span class="dot ${cls}"></span>`
}

function metaRow(label: string, value: string, tone?: Tone | 'muted'): string {
  return `<div class="dash-row">
      <dt>${tone ? dot(tone) : ''}${esc(label)}</dt>
      <dd>${esc(value)}</dd>
    </div>`
}

function jumpButton(tab: string, label: string, icon: string, primary = false): string {
  return `<button type="button" class="btn sm${primary ? ' primary' : ' ghost'}" data-tab="${esc(tab)}">${icon}<span>${esc(label)}</span></button>`
}

export function renderDashboard(data: DashboardData): string {
  const head = `
    <div class="dash-head">
      <h2 id="dash-heading">${esc(t(DASH_TEXT.heading))}</h2>
      <p class="muted">${esc(t(DASH_TEXT.intro))}</p>
    </div>`

  const s = sessionView(data)
  const sessionCard = `
    <section class="card dash-session" aria-label="${esc(t(DASH_TEXT.sessionTitle))}">
      <div class="dash-session-main">
        ${dot(s.tone)}
        <div>
          <h3 class="dash-card-title">${esc(t(s.title))}</h3>
          <p class="muted dash-hint">${esc(t(s.hint))}</p>
        </div>
      </div>
      ${jumpButton(s.jump, t(s.jumpLabel), s.jump === 'Play' ? icons.play : icons.setup, true)}
    </section>`

  const systemCard = `
    <section class="card dash-card" aria-label="${esc(t(DASH_TEXT.systemTitle))}">
      <h3 class="dash-card-title">${icons.gpu}<span>${esc(t(DASH_TEXT.systemTitle))}</span></h3>
      <dl class="dash-list">
        ${metaRow(t(DASH_TEXT.gpuLabel), data.gpuDetecting ? t(DASH_TEXT.runtimesChecking) : data.gpuName)}
        ${metaRow(t(DASH_TEXT.vramLabel), data.vram ?? t(DASH_TEXT.unknown))}
        ${metaRow(t(DASH_TEXT.coresLabel), data.cores != null ? String(data.cores) : t(DASH_TEXT.unknown))}
        ${metaRow(t(DASH_TEXT.osLabel), data.os ?? t(DASH_TEXT.unknown))}
      </dl>
      <div class="dash-actions">${jumpButton('GPU', t(DASH_TEXT.openGpu), icons.gpu)}${jumpButton('Technologies', t(DASH_TEXT.openTech), icons.spark)}</div>
    </section>`

  const rtTone = runtimesTone(data)
  const rtValue = !data.runtimesChecked
    ? t(DASH_TEXT.runtimesChecking)
    : t(DASH_TEXT.runtimesVerified, data.runtimeVerified, data.runtimeTotal)
  const readinessCard = `
    <section class="card dash-card" aria-label="${esc(t(DASH_TEXT.readinessTitle))}">
      <h3 class="dash-card-title">${icons.shieldCheck}<span>${esc(t(DASH_TEXT.readinessTitle))}</span></h3>
      <dl class="dash-list">
        ${metaRow(t(DASH_TEXT.gameLabel), data.gameName ?? t(DASH_TEXT.gameNotSet), data.gameName ? 'ok' : 'warn')}
        ${metaRow(t(DASH_TEXT.runtimesLabel), rtValue, rtTone)}
      </dl>
      <div class="dash-actions">${jumpButton('Runtimes', t(DASH_TEXT.runtimesLabel), icons.runtimes)}${jumpButton('Settings', t(DASH_TEXT.openSettings), icons.settings)}</div>
    </section>`

  const av = accountView(data.account)
  const accessCard = `
    <section class="card dash-card" aria-label="${esc(t(DASH_TEXT.accessTitle))}">
      <h3 class="dash-card-title">${icons.chat}<span>${esc(t(DASH_TEXT.accessTitle))}</span></h3>
      <div class="dash-access">
        ${dot(av.tone === 'ok' ? 'ok' : av.tone === 'warn' ? 'warn' : 'neutral')}
        <div>
          <p class="dash-access-title">${esc(t(av.title))}</p>
          ${av.body ? `<p class="muted dash-hint">${esc(t(av.body))}</p>` : ''}
        </div>
      </div>
      <div class="dash-actions">${jumpButton('Account', t(DASH_TEXT.openAccount), icons.chat)}</div>
    </section>`

  return `
    <div class="dash-panel" aria-labelledby="dash-heading">
      ${head}
      ${sessionCard}
      <div class="dash-grid">
        ${systemCard}
        ${readinessCard}
        ${accessCard}
      </div>
    </div>`
}
