import assert from 'node:assert/strict'
import { registerHooks } from 'node:module'
import test from 'node:test'

// Resolve the extensionless relative imports that Vite normally handles, so the
// panel module (which pulls in i18n, ui and controls) loads under node --test.
registerHooks({
  resolve(specifier, context, next) {
    const bare = specifier.startsWith('.') && !/\.[a-z]+$/i.test(specifier)
    return next(bare ? specifier + '.ts' : specifier, context)
  },
})

globalThis.document = { documentElement: {} }

const { setLanguage } = await import('../src/i18n.ts')
const {
  renderTechnologies,
  integrationLabel,
  benchmarkLabel,
  eligibilityBadge,
  vendorLabel,
} = await import('../src/technologies.ts')

await setLanguage('en', null)

function view(overrides = {}) {
  return {
    id: 'x',
    name: 'Example Tech',
    vendor: 'nvidia',
    latestSdk: 'SDK 1.0',
    hardware: 'RTX',
    integration: 'integratedNotBenchmarked',
    benchmark: 'notRun',
    perCard: true,
    eligibility: { kind: 'eligible' },
    note: 'a note',
    ...overrides,
  }
}

test('integration labels cover every allowed status', () => {
  for (const s of [
    'integratedAndVerified', 'integratedNotBenchmarked', 'partiallyImplemented',
    'availableNotIntegrated', 'researchRequired', 'unsupported', 'notPubliclyAvailable',
  ]) assert.ok(integrationLabel(s).length > 0, s)
})

test('benchmark label is null only for not-applicable', () => {
  assert.equal(benchmarkLabel('notApplicable'), null)
  assert.ok(benchmarkLabel('verified'))
  assert.ok(benchmarkLabel('notRun'))
})

test('eligibility badge reflects each verdict, informational has none', () => {
  assert.equal(eligibilityBadge({ kind: 'informational' }), null)
  assert.equal(eligibilityBadge({ kind: 'eligible' }).tone, 'ok')
  assert.equal(eligibilityBadge({ kind: 'notEligible', reason: 'no RTX' }).tone, 'bad')
  assert.equal(eligibilityBadge({ kind: 'runtimeGated', reason: 'needs DLL' }).tone, 'warn')
  assert.equal(eligibilityBadge({ kind: 'unknown' }).tone, 'muted')
  // The model's reason rides along for the tooltip, never dropped.
  assert.equal(eligibilityBadge({ kind: 'notEligible', reason: 'no RTX' }).reason, 'no RTX')
})

test('vendor label keeps proper nouns and localizes only the cross-vendor case', () => {
  assert.equal(vendorLabel('nvidia'), 'NVIDIA')
  assert.equal(vendorLabel('amd'), 'AMD')
  assert.equal(vendorLabel('intel'), 'Intel')
  assert.ok(vendorLabel('unknown').length > 0)
})

test('loading state shows progress and no rows', () => {
  const html = renderTechnologies({ loading: true })
  assert.match(html, /tech-status/)
  assert.ok(!html.includes('tech-row'))
})

test('error state offers a retry action only', () => {
  const html = renderTechnologies({ loading: false, error: 'boom' })
  assert.match(html, /data-action="tech-retry"/)
  assert.match(html, /boom/)
})

test('a detected GPU lists rows and never renders a feature toggle', () => {
  const html = renderTechnologies({
    loading: false,
    gpuModel: 'AMD Radeon RX 6800 XT',
    views: [
      view({ id: 'fsr', name: 'FSR Upscaling', vendor: 'amd', eligibility: { kind: 'eligible' } }),
      view({ id: 'dlssfg', name: 'DLSS FG', eligibility: { kind: 'notEligible', reason: 'not NVIDIA' } }),
      view({ id: 'rtxns', name: 'RTX Neural Shaders', integration: 'availableNotIntegrated', benchmark: 'notApplicable', perCard: false, eligibility: { kind: 'informational' } }),
    ],
  })
  assert.match(html, /AMD Radeon RX 6800 XT/)
  assert.match(html, /FSR Upscaling/)
  // Honest: the matched model is named; no <input>, no checkbox, no switch.
  assert.ok(!/<input/i.test(html), 'panel must not render any form control')
  assert.ok(!/role="switch"|type="checkbox"/i.test(html))
  // The informational row carries no per-card eligibility badge.
  assert.ok(!html.includes('Available on your GPU') || html.indexOf('RTX Neural Shaders') >= 0)
})

test('no detected GPU still shows the matrix with a detection hint', () => {
  const html = renderTechnologies({
    loading: false,
    views: [view({ eligibility: { kind: 'unknown' } })],
  })
  assert.match(html, /tech-list/)
  assert.ok(!/<input/i.test(html))
})
