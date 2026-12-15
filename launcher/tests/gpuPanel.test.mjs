import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { registerHooks } from 'node:module'
import test from 'node:test'

registerHooks({
  resolve(specifier, context, next) {
    return next(/^(\.\/locales\/|\.\/(controls|ui|i18n|runtimeAdapter)$)/.test(specifier) ? specifier + '.ts' : specifier, context)
  },
})
globalThis.document = { documentElement: {} }
const { setLanguage, t } = await import('../src/i18n.ts')
const panel = await import('../src/gpuPanel.ts')
const read = file => readFileSync(new URL(file, import.meta.url), 'utf8')

// Produced by `dxnkel-gpu-probe --root` from the crate's Linux fixtures, so the
// panel is tested against the real serialization, not a hand-written copy.
const multi = JSON.parse(read('./fixtures/gpu-report-multi.json'))
const none = JSON.parse(read('./fixtures/gpu-report-none.json'))
const idle = { startedAt: null, fps: null, frameMs: null }

function gpu(over = {}) {
  const base = structuredClone(multi.gpus[1])
  return Object.assign(base, over)
}

test('every reason the Rust crate can send is listed for translation', () => {
  const lib = read('../../crates/dxnkel-gpu-identity/src/lib.rs')
  const sent = new Set([
    ...[...lib.matchAll(/Support::(?:unsupported|needs_runtime)\(\s*"([^"]+)"/g)].map(m => m[1]),
    ...[...lib.matchAll(/let why = "([^"]+)"/g)].map(m => m[1]),
  ])
  assert.ok(sent.size >= 10)
  assert.deepEqual([...sent].sort(), panel.SUPPORT_REASONS.map(r => r.message).sort())
})

test('the four support states map from the serialized form', () => {
  assert.equal(panel.supportState('supported').state, 'supported')
  assert.equal(panel.supportState('unknown').state, 'unknown')
  assert.equal(panel.supportState(undefined).state, 'unknown')
  const no = panel.supportState({ unsupported: 'Requires an NVIDIA GeForce RTX 50-series GPU' })
  assert.deepEqual(no, { state: 'unsupported', reason: 'Requires an NVIDIA GeForce RTX 50-series GPU' })
  assert.equal(panel.supportState({ needsRuntimeCheck: 'x' }).state, 'runtime')
})

test('each vendor shows its own technologies and never claims runtime-gated support', () => {
  const [intel, nvidia] = multi.gpus
  assert.deepEqual(panel.vendorFeatures(intel).map(f => f.key), ['xessUpscaling', 'xessFrameGeneration', 'rayTracing'])
  const nv = panel.vendorFeatures(nvidia)
  assert.deepEqual(nv.map(f => f.key), ['dlssFrameGeneration', 'dlssMultiFrameGeneration', 'dlssNeuralRendering', 'rayTracing'])
  // RTX 4070 (Ada): DLSS FG is a runtime check, MFG is unsupported with a reason.
  assert.equal(nv[0].state, 'runtime')
  assert.equal(nv[1].state, 'unsupported')
  assert.match(nv[1].reason, /RTX 50/)
  for (const f of nv.slice(0, 3)) assert.notEqual(f.state, 'supported')
  const amd = gpu({ identity: { ...nvidia.identity, class: { vendor: 'amd', architecture: 'rdna2', confidence: 'confirmed' } } })
  assert.deepEqual(panel.vendorFeatures(amd).map(f => f.key), ['fsrUpscaling', 'fsrFrameGeneration', 'rayTracing'])
})

test('memory figures stay apart and unknown values are not invented', () => {
  // Fixture GPUs have no memory source at all.
  assert.deepEqual(panel.memoryView(multi.gpus[0]), {
    dedicated: 'Unavailable', shared: 'Unavailable', budget: 'Unavailable', used: 'Unavailable',
  })
  const igpu = gpu({ memory: { dedicatedVramBytes: 0, sharedSystemMemoryBytes: 8 * 1024 ** 3, budgetBytes: null, usedBytes: null, source: 'dxgi' } })
  assert.deepEqual(panel.memoryView(igpu), { dedicated: '0 B', shared: '8 GiB', budget: 'Unavailable', used: 'Unavailable' })
  const html = panel.renderGpuCard(igpu, 0)
  assert.ok(html.includes('Shared system memory') && html.includes('Not physical VRAM'))
  // Values are bidi-isolated so ids and sizes keep their order in Arabic.
  assert.ok(html.includes('<bdi>8 GiB</bdi>'))
  // The "not VRAM" note only accompanies a real figure.
  assert.ok(!panel.renderGpuCard(multi.gpus[0], 0).includes('Not physical VRAM'))
  // A Phase 4.4 report has no `memory`; the legacy byte fields are used.
  const legacy = gpu({ memory: undefined, vramBytes: 12 * 1024 ** 3, sharedMemoryBytes: 16 * 1024 ** 3 })
  assert.equal(panel.memoryView(legacy).dedicated, '12 GiB')
})

test('missing details read as Unavailable, never a guess', () => {
  const [intel] = multi.gpus
  const html = panel.renderGpuCard(intel, 0)
  assert.equal(panel.featureLevelLabel(intel.dx12FeatureLevel), 'Unavailable')
  assert.equal(panel.vulkanLabel(intel), 'Unavailable')
  assert.equal(panel.rayTracingRuntimeLabel(intel), 'Unavailable')
  assert.ok(html.includes('Some details could not be read.'))
  assert.equal(panel.featureLevelLabel('level12_2'), '12_2')
  assert.equal(panel.rayTracingRuntimeLabel(gpu({ rayTracingRuntime: 'tier1_1' })), 'DXR 1.1')
  // The runtime needs tier 1.1 (rt.rs); tier 1.0 must not read as enough.
  assert.match(panel.rayTracingRuntimeLabel(gpu({ rayTracingRuntime: 'tier1_0' })), /needs DXR 1\.1/)
})

test('multi-GPU reports render one card each and escape names', () => {
  const html = panel.renderGpuPanel({ report: multi, loading: false }, idle, false)
  assert.equal(html.match(/class="gpu-card"/g).length, 2)
  assert.ok(html.includes('gpu-cards multi'))
  assert.ok(html.includes('Information only'))
  const evil = { ...multi, gpus: [gpu({ identity: { ...multi.gpus[1].identity, modelName: '<img src=x onerror=1>' } })] }
  const out = panel.renderGpuPanel({ report: evil, loading: false }, idle, false)
  assert.ok(!out.includes('<img src=x') && out.includes('&lt;img src=x'))
})

test('every report state has its own message and errors are never shown as success', () => {
  const status = state => panel.renderGpuStatus(state)
  assert.match(status({ loading: true }), /Detecting graphics cards/)
  assert.match(status({ report: none, loading: false }), /No graphics card was found/)
  assert.match(status({ report: { status: 'detectionError', gpus: [], reason: 'boom' }, loading: false }), /Could not detect graphics cards: boom/)
  assert.match(status({ report: { status: 'detectionUnavailable', gpus: [], reason: 'no sysfs' }, loading: false }), /not available on this system: no sysfs/)
  assert.match(status({ loading: false, error: 'IPC failed' }), /role="alert"/)
  assert.equal(status({ report: multi, loading: false }), '')
  assert.equal(panel.renderGpuPanel({ report: none, loading: false }, idle, false).match(/class="gpu-card"/g), null)
})

test('performance shows only measured values and keeps generated frames apart', () => {
  const stopped = panel.renderPerformance(idle, false)
  assert.ok(stopped.includes('Start the game'))
  assert.ok(!stopped.includes('FPS'))
  for (const k of ['Generated frames', 'GPU usage', 'VRAM in use', 'System RAM in use']) assert.ok(stopped.includes(k))
  const live = panel.renderPerformance({ startedAt: 1, fps: 59.94, frameMs: 16.68, p95Ms: 18.2, p99Ms: 25 }, true)
  assert.ok(live.includes('Rendered frame rate') && live.includes('59.9 FPS'))
  assert.ok(live.includes('25.0 ms') && live.includes('40.0 FPS'))
  // Generated frames are never given a number.
  assert.match(live, /Generated frames<\/dt><dd><bdi>Not measured/)
})

test('the panel is translated, including the reasons sent by the backend', async () => {
  await setLanguage('tr', null)
  const html = panel.renderGpuPanel({ report: multi, loading: false }, idle, false)
  assert.ok(html.includes(t('Information only: DXNKEL chooses its graphics adapter itself. This list does not change that choice.')))
  assert.ok(html.includes('GeForce RTX 50 serisi'))
  assert.ok(!html.includes('Requires an NVIDIA GeForce RTX 50-series GPU'))
  await setLanguage('en', null)
})

test('the GPU panel and the Play tab agree on DLSS frame generation for every golden GPU', async () => {
  const { dlssFrameGeneration } = await import('../src/runtimePlan.ts')
  const golden = JSON.parse(read('../../crates/dxnkel-gpu-identity/tests/golden/classification.json'))
  const fromPanel = caps => {
    const fg = panel.supportState(caps.dlssFrameGeneration)
    const mfg = panel.supportState(caps.dlssMultiFrameGeneration)
    if (fg.state === 'unsupported') return 'none'
    if (mfg.state === 'runtime' && /RTX 50/.test(caps.dlssMultiFrameGeneration.needsRuntimeCheck)) return 'multi'
    if (fg.state === 'runtime' && /Hardware-eligible/.test(caps.dlssFrameGeneration.needsRuntimeCheck)) return 'single'
    return 'unknown'
  }
  const mismatches = []
  for (const c of golden.cases) {
    const play = dlssFrameGeneration({ gpu: c.name, vendorId: c.vendorId || null })
    const gpuPanel = fromPanel(c.capabilities)
    if (play !== gpuPanel) mismatches.push(`${c.name}: Play ${play}, panel ${gpuPanel}`)
  }
  assert.deepEqual(mismatches, [])
})
