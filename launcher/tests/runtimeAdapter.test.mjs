// Runtime GPU identity synchronization (Phase 5.1). Simulated inputs only:
// detected adapters built from real dxnkel-gpu-probe output, runtime lines in
// the exact format larp-gpu's host.rs writes (runtime_adapter_line).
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
const rt = await import('../src/runtimeAdapter.ts')
const panel = await import('../src/gpuPanel.ts')
const base = JSON.parse(readFileSync(new URL('./fixtures/gpu-report-multi.json', import.meta.url), 'utf8')).gpus[1]

function gpu(vendor, device, name, luid = null) {
  const g = structuredClone(base)
  Object.assign(g.identity, { pciVendorId: vendor, pciDeviceId: device, modelName: name })
  g.identity.class.vendor = { 0x1002: 'amd', 0x10de: 'nvidia', 0x8086: 'intel' }[vendor] ?? 'unknown'
  g.adapterLuid = luid
  return g
}

function line(vendor, device, luid, name, { uma = 'false', reason = 'discrete', driver = '32.0.15.6094' } = {}) {
  const hex = n => n.toString(16).padStart(4, '0')
  return `2026-12-15T10:00:00.000Z  INFO larp_gpu::host: runtime adapter: vendor=0x${hex(vendor)} device=0x${hex(device)} ` +
    `luid=${luid} vram_mib=12288 shared_mib=16384 uma=${uma} reason=${reason} driver=${driver} name=${name}`
}

const AMD_IGPU = gpu(0x1002, 0x15bf, 'AMD Radeon 780M Graphics', '00000000:0000a001')
const NV_DGPU = gpu(0x10de, 0x2786, 'NVIDIA GeForce RTX 4070', '00000000:0000a002')
const INTEL_IGPU = gpu(0x8086, 0x7d55, 'Intel(R) Arc(TM) Graphics', '00000000:0000a003')
const AMD_DGPU = gpu(0x1002, 0x73bf, 'AMD Radeon RX 6800 XT', '00000000:0000a004')

test('the runtime line is parsed exactly, with a log prefix and colour codes', () => {
  const r = rt.parseRuntimeAdapter('\u001b[2m' + line(0x10de, 0x2786, '00000000:0000A002', 'NVIDIA GeForce RTX 4070') + '\u001b[0m')
  assert.deepEqual(r, {
    vendorId: 0x10de, deviceId: 0x2786, luid: '00000000:0000a002', vramMib: 12288, sharedMib: 16384,
    uma: false, reason: 'discrete', driver: '32.0.15.6094', name: 'NVIDIA GeForce RTX 4070',
  })
  const fallback = rt.parseRuntimeAdapter(line(0x8086, 0x7d55, '00000000:0000a003', 'Intel(R) Arc(TM) Graphics',
    { uma: 'true', reason: 'integrated-fallback', driver: 'unknown' }))
  assert.equal(fallback.uma, true)
  assert.equal(fallback.reason, 'integrated-fallback')
  assert.equal(fallback.driver, null)
  assert.equal(rt.parseRuntimeAdapter('host device: selected hardware adapter name="x"'), null)
  assert.equal(rt.parseRuntimeAdapter('runtime adapter: vendor=0x10de'), null)
})

test('hybrid and multi-GPU systems match by adapter LUID', () => {
  const cases = [
    ['AMD iGPU + NVIDIA dGPU', [AMD_IGPU, NV_DGPU], NV_DGPU, 1],
    ['Intel iGPU + AMD dGPU', [INTEL_IGPU, AMD_DGPU], AMD_DGPU, 1],
    ['Intel iGPU + NVIDIA dGPU', [INTEL_IGPU, NV_DGPU], NV_DGPU, 1],
    ['AMD + NVIDIA discrete', [AMD_DGPU, NV_DGPU], AMD_DGPU, 0],
    ['single GPU', [NV_DGPU], NV_DGPU, 0],
    ['integrated fallback', [INTEL_IGPU, NV_DGPU], INTEL_IGPU, 0],
  ]
  for (const [label, gpus, used, index] of cases) {
    const runtime = rt.parseRuntimeAdapter(line(used.identity.pciVendorId, used.identity.pciDeviceId, used.adapterLuid, used.identity.modelName))
    assert.deepEqual(rt.matchRuntimeAdapter(gpus, runtime), { kind: 'luid', index }, label)
  }
})

test('two identical cards are told apart by LUID, never by name', () => {
  const a = gpu(0x10de, 0x2786, 'NVIDIA GeForce RTX 4070', '00000000:0000b001')
  const b = gpu(0x10de, 0x2786, 'NVIDIA GeForce RTX 4070', '00000000:0000b002')
  const runtime = rt.parseRuntimeAdapter(line(0x10de, 0x2786, '00000000:0000b002', 'NVIDIA GeForce RTX 4070'))
  assert.deepEqual(rt.matchRuntimeAdapter([a, b], runtime), { kind: 'luid', index: 1 })
  // Same name, different ids: no match.
  const other = rt.parseRuntimeAdapter(line(0x10de, 0x2704, '00000000:0000b009', 'NVIDIA GeForce RTX 4070'))
  assert.deepEqual(rt.matchRuntimeAdapter([a, b], other), { kind: 'none' })
})

test('without LUIDs (Linux) PCI ids match only when unique', () => {
  const linux = [gpu(0x8086, 0x7d55, 'Intel Meteor Lake-P'), gpu(0x10de, 0x2786, 'NVIDIA AD104')]
  const runtime = rt.parseRuntimeAdapter(line(0x10de, 0x2786, '00000000:00000001', 'NVIDIA GeForce RTX 4070'))
  assert.deepEqual(rt.matchRuntimeAdapter(linux, runtime), { kind: 'pci', index: 1 })
  const twins = [gpu(0x1002, 0x73bf, 'AMD Navi 21'), gpu(0x1002, 0x73bf, 'AMD Navi 21')]
  const amd = rt.parseRuntimeAdapter(line(0x1002, 0x73bf, '00000000:00000002', 'AMD Radeon RX 6800 XT'))
  assert.deepEqual(rt.matchRuntimeAdapter(twins, amd), { kind: 'ambiguous', indexes: [0, 1] })
})

test('a changed adapter list (new LUID) is reported as stale, not as a match', () => {
  const runtime = rt.parseRuntimeAdapter(line(0x10de, 0x2786, '00000000:0000c0de', 'NVIDIA GeForce RTX 4070'))
  assert.deepEqual(rt.matchRuntimeAdapter([AMD_IGPU, NV_DGPU], runtime), { kind: 'stale', indexes: [1] })
  // A GPU the detected list does not have at all.
  const gone = rt.parseRuntimeAdapter(line(0x8086, 0x56a0, '00000000:0000c0df', 'Intel(R) Arc(TM) A770 Graphics'))
  assert.deepEqual(rt.matchRuntimeAdapter([AMD_IGPU, NV_DGPU], gone), { kind: 'none' })
})

test('software adapters are never matched: the detected list holds real GPUs only', () => {
  // WARP is excluded from gpu_identity's list, and host.rs never selects it.
  const runtime = rt.parseRuntimeAdapter(line(0x1414, 0x008c, '00000000:0000d001', 'Microsoft Basic Render Driver'))
  assert.deepEqual(rt.matchRuntimeAdapter([NV_DGPU], runtime), { kind: 'none' })
})

test('launcher and runtime GPU disagreement is detected only with both known', () => {
  const runtime = rt.parseRuntimeAdapter(line(0x10de, 0x2786, '00000000:0000a002', 'NVIDIA GeForce RTX 4070'))
  assert.equal(rt.launcherDiffers({ gpu: 'NVIDIA GeForce RTX 4070', vendorId: 0x10de }, runtime), false)
  assert.equal(rt.launcherDiffers({ gpu: 'AMD Radeon 780M Graphics', vendorId: 0x1002 }, runtime), true)
  assert.equal(rt.launcherDiffers(undefined, runtime), null)
  assert.equal(rt.launcherDiffers({ gpu: 'NVIDIA GeForce RTX 4070', vendorId: 0x10de }, undefined), null)
})

test('the panel keeps the runtime GPU apart and says Unknown before the game starts', () => {
  const report = { status: 'available', gpus: [AMD_IGPU, NV_DGPU], reason: null }
  const before = panel.renderGpuPanel({ report, loading: false }, { fps: null }, false)
  assert.ok(before.includes('Runtime selected GPU') && before.includes('Detected GPUs'))
  assert.match(before, /Runtime selected GPU.*?<dd><bdi>Unknown<\/bdi>/s)
  assert.ok(!before.includes('Used by the game'))

  const runtime = rt.parseRuntimeAdapter(line(0x10de, 0x2786, '00000000:0000a002', 'NVIDIA <GeForce> RTX 4070'))
  const launcherGpu = { gpu: 'AMD Radeon 780M Graphics', vendorId: 0x1002 }
  const after = panel.renderGpuPanel({ report, loading: false, runtime, launcherGpu }, { fps: null }, false)
  assert.ok(after.includes('Matched by adapter LUID'))
  assert.ok(after.includes("The first discrete GPU, in Windows' high-performance order, that passed DXNKEL's checks.") ||
    after.includes('The first discrete GPU, in Windows&#39; high-performance order'))
  assert.equal(after.match(/Used by the game/g).length, 1)
  // The card marked is the NVIDIA one (second card).
  assert.ok(after.indexOf('Used by the game') > after.indexOf('AMD Radeon 780M Graphics', after.indexOf('Detected GPUs')))
  assert.match(after, /role="alert">[^<]*frame generation options describe AMD Radeon 780M Graphics/)
  assert.ok(!after.includes('<GeForce>') && after.includes('&lt;GeForce&gt;'))
  // Same GPU on both sides: no warning.
  const same = panel.renderGpuPanel({ report, loading: false, runtime, launcherGpu: { gpu: 'NVIDIA <GeForce> RTX 4070', vendorId: 0x10de } }, { fps: null }, false)
  assert.ok(!same.includes('frame generation options describe'))
})

test('the parser reads the exact line host.rs is tested to write', () => {
  const host = readFileSync(new URL('../../crates/larp-gpu/src/host.rs', import.meta.url), 'utf8')
  const start = host.indexOf('fn runtime_adapter_line_is_machine_readable()')
  const literal = /"(runtime adapter: [^"]*)"/.exec(host.slice(start))[1].replace(/\\\r?\n\s*/g, '')
  assert.deepEqual(rt.parseRuntimeAdapter(literal), {
    vendorId: 0x10de, deviceId: 0x2786, luid: '00000000:0000d1f3', vramMib: 12288, sharedMib: 16384,
    uma: false, reason: 'discrete', driver: '32.15.6102.6102', name: 'NVIDIA GeForce RTX 4070',
  })
})
