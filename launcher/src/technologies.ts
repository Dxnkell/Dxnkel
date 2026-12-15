// Technologies panel (Phase 4.8): the NVIDIA / AMD / Intel technology matrix
// from the `gpu_technologies` backend command, which encodes the read-only
// registry in `dxnkel-gpu-identity`. Each row shows the officially verified SDK
// version, DXNKEL's integration status and benchmark status, and — for a
// detected GPU — whether that card is eligible, read straight from the honest
// capability model. An unsupported feature is never shown as a selectable
// toggle: this panel only reports, it does not switch anything on.
//
// Pure rendering. main.ts owns the state and the refresh. This file is not
// scanned by the localization key collector, so every user-facing string is
// routed through `t()` and mirrored in the 12 locale catalogs by hand.

import { t } from './i18n'
import { esc } from './ui'
import { icons } from './controls'

export type IntegrationStatus =
  | 'integratedAndVerified'
  | 'integratedNotBenchmarked'
  | 'partiallyImplemented'
  | 'availableNotIntegrated'
  | 'researchRequired'
  | 'unsupported'
  | 'notPubliclyAvailable'

export type BenchmarkStatus = 'verified' | 'notRun' | 'notApplicable'

export type Eligibility =
  | { kind: 'eligible' }
  | { kind: 'runtimeGated'; reason: string }
  | { kind: 'notEligible'; reason: string }
  | { kind: 'unknown' }
  | { kind: 'informational' }

export type Vendor = 'amd' | 'nvidia' | 'intel' | 'unknown'

export interface TechnologyView {
  id: string
  name: string
  vendor: Vendor
  latestSdk: string
  hardware: string
  integration: IntegrationStatus
  benchmark: BenchmarkStatus
  perCard: boolean
  eligibility: Eligibility
  note: string
}

export interface TechnologiesState {
  loading: boolean
  views?: TechnologyView[]
  /** The detected GPU the rows were joined to, if any. */
  gpuModel?: string
  error?: string
}

// Chrome strings. English source keys; the 12 catalogs carry the translations.
export const TECH_TEXT = {
  heading: 'GPU Technologies',
  intro:
    'Officially verified SDK versions and DXNKEL integration status. A row is marked available only when your detected GPU truly supports it; unsupported features are never offered as a switch.',
  forGpu: 'Matched to {0}',
  noGpu: 'No GPU detected yet. Open the GPU tab to run detection, then reopen this tab.',
  sdkLabel: 'Latest verified SDK',
  hardwareLabel: 'Hardware',
  benchmarkNote: 'No benchmark is run here: real FPS, VRAM and latency need physical hardware, a game and the vendor SDK DLLs.',
  retry: 'Retry',
} as const

const INTEGRATION_LABELS: Record<IntegrationStatus, string> = {
  integratedAndVerified: 'Integrated & verified',
  integratedNotBenchmarked: 'Integrated',
  partiallyImplemented: 'Partially implemented',
  availableNotIntegrated: 'Available, not integrated',
  researchRequired: 'Research required',
  unsupported: 'Unsupported',
  notPubliclyAvailable: 'Not yet released',
}

// A tone class for the integration chip, so "integrated" reads differently from
// "unsupported" without inventing any support claim.
const INTEGRATION_TONE: Record<IntegrationStatus, 'ok' | 'warn' | 'muted'> = {
  integratedAndVerified: 'ok',
  integratedNotBenchmarked: 'ok',
  partiallyImplemented: 'warn',
  availableNotIntegrated: 'muted',
  researchRequired: 'warn',
  unsupported: 'muted',
  notPubliclyAvailable: 'muted',
}

export function integrationLabel(status: IntegrationStatus): string {
  return t(INTEGRATION_LABELS[status])
}

export function integrationTone(status: IntegrationStatus): 'ok' | 'warn' | 'muted' {
  return INTEGRATION_TONE[status]
}

const BENCHMARK_LABELS: Record<BenchmarkStatus, string | null> = {
  verified: 'Benchmarked',
  notRun: 'Not benchmarked',
  notApplicable: null,
}

export function benchmarkLabel(status: BenchmarkStatus): string | null {
  const key = BENCHMARK_LABELS[status]
  return key ? t(key) : null
}

// The per-card eligibility badge. Informational rows (no capability gate) have
// no badge: they are shown for transparency, never as a card-specific verdict.
export function eligibilityBadge(
  eligibility: Eligibility,
): { label: string; tone: 'ok' | 'warn' | 'bad' | 'muted'; reason: string } | null {
  switch (eligibility.kind) {
    case 'eligible':
      return { label: t('Available on your GPU'), tone: 'ok', reason: '' }
    case 'runtimeGated':
      return { label: t('Needs runtime check'), tone: 'warn', reason: eligibility.reason }
    case 'notEligible':
      return { label: t('Not on your GPU'), tone: 'bad', reason: eligibility.reason }
    case 'unknown':
      return { label: t('Detection needed'), tone: 'muted', reason: '' }
    case 'informational':
      return null
  }
}

const VENDOR_LABELS: Record<Vendor, string> = {
  amd: 'AMD',
  nvidia: 'NVIDIA',
  intel: 'Intel',
  unknown: 'Cross-vendor',
}

export function vendorLabel(vendor: Vendor): string {
  // Vendor names are proper nouns; only the cross-vendor fallback is localized.
  return vendor === 'unknown' ? t(VENDOR_LABELS.unknown) : VENDOR_LABELS[vendor]
}

function chip(label: string, tone: string, title = ''): string {
  const attr = title ? ` title="${esc(title)}"` : ''
  return `<span class="tech-chip tech-${esc(tone)}"${attr}>${esc(label)}</span>`
}

function renderRow(view: TechnologyView): string {
  const badge = eligibilityBadge(view.eligibility)
  const bench = benchmarkLabel(view.benchmark)
  const badges = [
    chip(integrationLabel(view.integration), integrationTone(view.integration)),
    bench ? chip(bench, view.benchmark === 'verified' ? 'ok' : 'muted') : '',
    badge ? chip(badge.label, badge.tone, badge.reason) : '',
  ].join('')
  return `
    <li class="tech-row">
      <div class="tech-row-head">
        <span class="tech-name">${esc(view.name)}</span>
        <span class="tech-vendor">${esc(vendorLabel(view.vendor))}</span>
      </div>
      <div class="tech-badges">${badges}</div>
      <dl class="tech-meta">
        <div><dt>${esc(t(TECH_TEXT.sdkLabel))}</dt><dd>${esc(view.latestSdk)}</dd></div>
        <div><dt>${esc(t(TECH_TEXT.hardwareLabel))}</dt><dd>${esc(view.hardware)}</dd></div>
      </dl>
      <p class="tech-note muted">${esc(view.note)}</p>
    </li>`
}

export function renderTechnologies(state: TechnologiesState): string {
  const head = `
    <div class="tech-head">
      <h2 id="tech-heading">${esc(t(TECH_TEXT.heading))}</h2>
      <p class="muted">${esc(t(TECH_TEXT.intro))}</p>
    </div>`

  if (state.loading && !state.views) {
    return `<div class="tech-panel" aria-labelledby="tech-heading">${head}
      <p class="tech-status muted">${icons.refresh}<span>${esc(t('Loading…'))}</span></p></div>`
  }
  if (state.error) {
    return `<div class="tech-panel" aria-labelledby="tech-heading">${head}
      <div class="tech-card tech-warn">
        <p>${esc(state.error)}</p>
        <div class="tech-actions"><button type="button" class="btn sm" data-action="tech-retry">${icons.refresh}<span>${esc(t(TECH_TEXT.retry))}</span></button></div>
      </div></div>`
  }
  const views = state.views ?? []
  const context = state.gpuModel
    ? `<p class="tech-context">${esc(t(TECH_TEXT.forGpu, state.gpuModel))}</p>`
    : `<p class="tech-context muted">${esc(t(TECH_TEXT.noGpu))}</p>`
  return `
    <div class="tech-panel" aria-labelledby="tech-heading">
      ${head}
      ${context}
      <ul class="tech-list">${views.map(renderRow).join('')}</ul>
      <p class="tech-footnote muted">${icons.info}<span>${esc(t(TECH_TEXT.benchmarkNote))}</span></p>
    </div>`
}
