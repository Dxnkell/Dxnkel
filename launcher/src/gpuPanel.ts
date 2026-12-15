// GPU panel (Phase 4.6): one card per physical GPU from the `gpu_identity`
// command, the vendor's features with a four-state support badge, memory kept
// apart (dedicated VRAM is never mixed with shared system memory) and live
// performance limited to what the runtime actually measures. Pure rendering:
// main.ts owns the state and the refresh.

import type { GpuDevice, GpuIdentityReport, GpuSupport, Hardware, LiveTelemetry } from './types'
import { launcherDiffers, matchRuntimeAdapter, type RuntimeAdapter, type RuntimeMatch } from './runtimeAdapter'
import { t } from './i18n'
import { esc } from './ui'

export type SupportState = 'supported' | 'unsupported' | 'runtime' | 'unknown'

// Reasons the Rust crate attaches to Unsupported / NeedsRuntimeCheck. Listed
// here so every language translates them; a test keeps this list in step with
// crates/dxnkel-gpu-identity/src/lib.rs. An unlisted reason is shown as sent.
export const SUPPORT_REASONS: readonly { message: string }[] = [
  { message: 'Confirmed at runtime by the Direct3D 12 feature check' },
  { message: 'DLSS Frame Generation requires a GeForce RTX 40-series or newer GPU' },
  { message: 'GPU not recognised' },
  { message: 'GPU not recognised; FSR normally runs on any Direct3D 12 GPU' },
  { message: 'GeForce GTX GPUs have no hardware ray tracing' },
  { message: 'Hardware-eligible (RTX 50); confirmed at runtime by Streamline' },
  { message: 'Hardware-eligible; confirmed at runtime by Streamline' },
  { message: 'Intel integrated (Xe-LP) GPUs have no hardware ray tracing' },
  { message: 'Multi Frame Generation requires a GeForce RTX 50-series GPU' },
  { message: 'NVIDIA GPU; generation unknown, confirmed at runtime' },
  { message: 'Neural Rendering requires a GeForce RTX 50-series GPU' },
  { message: 'RTX 50 plus a signed nvngx_dlssnr.dll required; off by default' },
  { message: 'Requires an NVIDIA GeForce RTX 40-series or newer GPU' },
  { message: 'Requires an NVIDIA GeForce RTX 50-series GPU' },
  { message: 'Requires libxess_fg.dll and libxell.dll; up to 4x on Intel Arc, 2x otherwise' },
]

const KNOWN_REASONS = new Set(SUPPORT_REASONS.map(r => r.message))

export function supportState(support: GpuSupport | undefined): { state: SupportState; reason: string } {
  if (support === 'supported') return { state: 'supported', reason: '' }
  if (support && typeof support === 'object') {
    if ('unsupported' in support) return { state: 'unsupported', reason: reasonText(support.unsupported) }
    if ('needsRuntimeCheck' in support) return { state: 'runtime', reason: reasonText(support.needsRuntimeCheck) }
  }
  return { state: 'unknown', reason: '' }
}

function reasonText(reason: string): string {
  return KNOWN_REASONS.has(reason) ? t(reason) : reason
}

const STATE_LABELS: Record<SupportState, { label: string }> = {
  supported: { label: 'Supported' },
  unsupported: { label: 'Unsupported' },
  runtime: { label: 'Needs runtime check' },
  unknown: { label: 'Unknown' },
}

export function stateLabel(state: SupportState): string {
  return t(STATE_LABELS[state].label)
}

const FEATURES = {
  fsrUpscaling: { label: 'FSR Upscaling' },
  fsrFrameGeneration: { label: 'FSR Frame Generation' },
  dlssFrameGeneration: { label: 'DLSS Frame Generation' },
  dlssMultiFrameGeneration: { label: 'DLSS Multi Frame Generation' },
  dlssNeuralRendering: { label: 'DLSS Neural Rendering' },
  xessUpscaling: { label: 'XeSS Upscaling' },
  xessFrameGeneration: { label: 'XeSS Frame Generation' },
  rayTracing: { label: 'Ray tracing (hardware)' },
} as const

type FeatureKey = keyof typeof FEATURES

// What each vendor's card shows. FSR and XeSS upscaling run on any vendor, but
// the panel lists the vendor's own technology first, as requested per vendor.
const VENDOR_FEATURES: Record<string, FeatureKey[]> = {
  amd: ['fsrUpscaling', 'fsrFrameGeneration', 'rayTracing'],
  nvidia: ['dlssFrameGeneration', 'dlssMultiFrameGeneration', 'dlssNeuralRendering', 'rayTracing'],
  intel: ['xessUpscaling', 'xessFrameGeneration', 'rayTracing'],
}

export function vendorFeatures(gpu: GpuDevice): { key: FeatureKey; label: string; state: SupportState; reason: string }[] {
  const keys = VENDOR_FEATURES[gpu.identity.class.vendor] ?? (Object.keys(FEATURES) as FeatureKey[])
  return keys.map(key => ({ key, label: t(FEATURES[key].label), ...supportState(gpu.identity.capabilities[key]) }))
}

// Architecture names are product names and stay untranslated.
const ARCHITECTURES: Record<string, string> = {
  rdna2: 'RDNA 2',
  rdna3: 'RDNA 3',
  rdna4: 'RDNA 4',
  turing: 'Turing (GTX 16 / RTX 20)',
  ampere: 'Ampere (RTX 30)',
  ada: 'Ada Lovelace (RTX 40)',
  blackwell: 'Blackwell (RTX 50)',
  xeLp: 'Xe-LP (UHD / Iris Xe)',
  xeLpg: 'Xe-LPG (Arc integrated)',
  xeHpg: 'Xe-HPG (Arc Alchemist)',
  xe2: 'Xe2 (Arc Battlemage / Lunar Lake)',
}

export function architectureLabel(arch: string): string {
  return ARCHITECTURES[arch] ?? t('Unknown')
}

const VENDORS: Record<string, string> = { amd: 'AMD', nvidia: 'NVIDIA', intel: 'Intel' }

export function vendorLabel(vendor: string): string {
  return VENDORS[vendor] ?? t('Unknown')
}

function hex4(n: number): string {
  return n.toString(16).padStart(4, '0')
}

function bytes(n: number | null | undefined): string {
  if (n == null) return t('Unavailable')
  if (n >= 1024 ** 3) return t('{0} GiB', (n / 1024 ** 3).toFixed(1).replace(/\.0$/, ''))
  if (n >= 1024 ** 2) return t('{0} MiB', (n / 1024 ** 2).toFixed(1).replace(/\.0$/, ''))
  return t('{0} B', n)
}

/** Memory, from the Phase 4.5 `memory` view, else the Phase 4.4 fields. */
export function memoryView(gpu: GpuDevice): { dedicated: string; shared: string; budget: string; used: string } {
  const m = gpu.memory
  return {
    dedicated: bytes(m ? m.dedicatedVramBytes : gpu.vramBytes),
    shared: bytes(m ? m.sharedSystemMemoryBytes : gpu.sharedMemoryBytes),
    budget: bytes(m?.budgetBytes),
    used: bytes(m?.usedBytes),
  }
}

export function featureLevelLabel(level: GpuDevice['dx12FeatureLevel']): string {
  if (typeof level === 'object') return '0x' + level.other.toString(16)
  const m = /^level(\d+)_(\d+)$/.exec(level)
  return m ? `${m[1]}_${m[2]}` : t('Unavailable')
}

export function rayTracingRuntimeLabel(gpu: GpuDevice): string {
  switch (gpu.rayTracingRuntime) {
    case 'tier1_1':
      return 'DXR 1.1'
    case 'tier1_0':
      // larp-gpu's rt.rs turns ray tracing on only at tier 1.1 (inline ray queries).
      return t('DXR 1.0 (DXNKEL needs DXR 1.1)')
    case 'notSupported':
      return t('Not supported')
  }
  const vk = gpu.vulkan
  if (vk) {
    return vk.rayTracingPipeline && vk.accelerationStructure
      ? t('Vulkan ray tracing extensions available')
      : t('No Vulkan ray tracing extensions')
  }
  return t('Unavailable')
}

export function vulkanLabel(gpu: GpuDevice): string {
  const vk = gpu.vulkan
  if (!vk) return t('Unavailable')
  return [vk.apiVersion, vk.driverName, vk.driverInfo].filter(Boolean).join(' · ')
}

export function kindLabel(kind: string | undefined): string {
  if (kind === 'integrated') return t('Integrated')
  if (kind === 'discrete') return t('Discrete')
  return ''
}

// Values are isolated so numbers, ids and versions keep their order inside a
// right-to-left sentence (Arabic): "12_2" must not read "2_12".
function row(label: string, value: string, hint = ''): string {
  return `<div class="gpu-fact"><dt>${esc(label)}</dt><dd><bdi>${esc(value)}</bdi>${hint ? ` <span class="gpu-hint">${esc(hint)}</span>` : ''}</dd></div>`
}

export function renderGpuCard(gpu: GpuDevice, index: number, usedByGame = false): string {
  const id = gpu.identity
  const mem = memoryView(gpu)
  const kind = kindLabel(gpu.gpuKind)
  const confidence =
    id.class.confidence === 'confirmed'
      ? t('Confirmed by device ID')
      : id.class.confidence === 'tentative'
        ? t('Estimated from the name')
        : ''
  const features = vendorFeatures(gpu)
    .map(
      f => `<li class="gpu-feature" data-state="${f.state}">
        <span class="gpu-feature-name">${esc(f.label)}</span>
        <span class="gpu-badge" data-state="${f.state}">${esc(stateLabel(f.state))}</span>
        ${f.reason ? `<span class="gpu-reason">${esc(f.reason)}</span>` : ''}
      </li>`,
    )
    .join('')
  return `
    <article class="gpu-card" aria-labelledby="gpu-name-${index}">
      <header class="gpu-card-head">
        <span class="gpu-vendor" data-vendor="${esc(id.class.vendor)}">${esc(vendorLabel(id.class.vendor))}</span>
        <h2 class="gpu-name" id="gpu-name-${index}">${esc(id.modelName)}</h2>
        ${kind ? `<span class="runtime-tag">${esc(kind)}</span>` : ''}
        ${usedByGame ? `<span class="gpu-badge" data-state="supported">${esc(t('Used by the game'))}</span>` : ''}
      </header>
      <dl class="gpu-facts">
        ${row(t('Architecture'), architectureLabel(id.class.architecture), confidence)}
        ${row(t('PCI ID'), `${hex4(id.pciVendorId)}:${hex4(id.pciDeviceId)}${gpu.pciBusId ? ' · ' + gpu.pciBusId : ''}`)}
        ${row(t('Dedicated VRAM'), mem.dedicated)}
        ${row(t('Shared system memory'), mem.shared, mem.shared === t('Unavailable') ? '' : t('Not physical VRAM'))}
        ${row(t('Memory budget'), mem.budget)}
        ${row(t('Memory in use'), mem.used)}
        ${row(t('Driver'), [gpu.driverName, gpu.driverVersion].filter(Boolean).join(' · ') || t('Unavailable'))}
        ${row(t('DirectX 12 feature level'), featureLevelLabel(gpu.dx12FeatureLevel))}
        ${row(t('Vulkan'), vulkanLabel(gpu))}
        ${row(t('Ray tracing (runtime)'), rayTracingRuntimeLabel(gpu))}
      </dl>
      ${gpu.detectionStatus === 'detectedWithGaps' ? `<p class="gpu-gaps">${esc(t('Some details could not be read.'))}</p>` : ''}
      <ul class="gpu-features">${features}</ul>
    </article>`
}

export interface GpuPanelState {
  report?: GpuIdentityReport
  loading: boolean
  error?: string
  /** The adapter the game's runtime logged; undefined until it has started. */
  runtime?: RuntimeAdapter
  /** The GPU the Play tab's options describe (hardware_info). */
  launcherGpu?: Hardware
}

const VENDOR_IDS: Record<number, string> = { 0x1002: 'amd', 0x10de: 'nvidia', 0x8086: 'intel' }

const REASONS: Record<RuntimeAdapter['reason'], { detail: string }> = {
  discrete: { detail: "The first discrete GPU, in Windows' high-performance order, that passed DXNKEL's checks." },
  'integrated-fallback': { detail: "No discrete GPU passed DXNKEL's checks, so the integrated GPU is used." },
  unknown: { detail: 'Unknown' },
}

function matchText(match: RuntimeMatch, gpus: readonly GpuDevice[]): string {
  switch (match.kind) {
    case 'luid':
      return t('Matched by adapter LUID: {0}', gpus[match.index].identity.modelName)
    case 'pci':
      return t('Matched by PCI ID: {0}', gpus[match.index].identity.modelName)
    case 'ambiguous':
      return t('Several detected GPUs share these PCI IDs; which one the game used cannot be told.')
    case 'stale':
      return t('The detected list is out of date: the adapter LUID changed. Refresh the list.')
    case 'none':
      return t('Not among the detected GPUs. Refresh the list.')
  }
}

/** The section for the adapter the game really uses, apart from the detected list. */
export function renderRuntimeSection(state: GpuPanelState): string {
  const rt = state.runtime
  const gpus = state.report?.gpus ?? []
  const head = `<h3 class="adv-section-title" id="gpu-runtime-title">${esc(t('Runtime selected GPU'))}</h3>`
  if (!rt) {
    return `<section class="gpu-runtime" aria-labelledby="gpu-runtime-title">${head}
      ${row(t('GPU'), t('Unknown'))}
      <p class="gpu-hint">${esc(t('Start the game: DXNKEL reports the GPU it uses when it starts.'))}</p></section>`
  }
  const match = matchRuntimeAdapter(gpus, rt)
  const matched = match.kind === 'luid' || match.kind === 'pci' ? gpus[match.index] : undefined
  const differs = launcherDiffers(state.launcherGpu, rt)
  const warn = differs
    ? `<p class="gpu-status warn" role="alert">${esc(t("The Play tab's frame generation options describe {0}, but the game used {1}.", state.launcherGpu?.gpu ?? '', rt.name))}</p>`
    : ''
  return `<section class="gpu-runtime" aria-labelledby="gpu-runtime-title">${head}${warn}
    <dl class="gpu-facts">
      ${row(t('GPU'), rt.name)}
      ${row(t('Vendor'), vendorLabel(VENDOR_IDS[rt.vendorId] ?? 'unknown'))}
      ${row(t('PCI ID'), `${hex4(rt.vendorId)}:${hex4(rt.deviceId)}`)}
      ${row(t('Adapter LUID'), rt.luid)}
      ${row(t('Architecture'), matched ? architectureLabel(matched.identity.class.architecture) : t('Unknown'))}
      ${row(t('Dedicated VRAM'), bytes(rt.vramMib * 1024 * 1024))}
      ${row(t('Shared system memory'), bytes(rt.sharedMib * 1024 * 1024), t('Not physical VRAM'))}
      ${row(t('Driver'), rt.driver ?? t('Unavailable'))}
      ${row(t('Why this GPU'), t(REASONS[rt.reason].detail))}
    </dl>
    <p class="gpu-hint">${esc(matchText(match, gpus))}</p></section>`
}

export function renderGpuStatus(state: GpuPanelState): string {
  if (state.loading && !state.report) return `<p class="gpu-status" role="status">${esc(t('Detecting graphics cards…'))}</p>`
  if (state.error) return `<p class="gpu-status warn" role="alert">${esc(t('Could not detect graphics cards: {0}', state.error))}</p>`
  const report = state.report
  if (!report) return ''
  switch (report.status) {
    case 'available':
      return ''
    case 'noHardwareFound':
      return `<p class="gpu-status warn">${esc(t('No graphics card was found. Software renderers are not listed.'))}</p>`
    case 'detectionError':
      return `<p class="gpu-status warn" role="alert">${esc(t('Could not detect graphics cards: {0}', report.reason ?? ''))}</p>`
    case 'detectionUnavailable':
      return `<p class="gpu-status">${esc(t('GPU detection is not available on this system: {0}', report.reason ?? ''))}</p>`
  }
}

/** Live numbers only from what the runtime logs; everything else is said to be unmeasured. */
export function renderPerformance(telemetry: LiveTelemetry, running: boolean): string {
  const rows: [string, string][] = []
  if (running && telemetry.fps != null) {
    rows.push([t('Rendered frame rate'), t('{0} FPS', telemetry.fps.toFixed(1))])
    if (telemetry.frameMs != null) rows.push([t('Frame time'), t('{0} ms', telemetry.frameMs.toFixed(2))])
    if (telemetry.p99Ms != null && telemetry.p99Ms > 0) {
      rows.push([t('99th percentile frame time'), t('{0} ms', telemetry.p99Ms.toFixed(1))])
      rows.push([t('1% low (from the 99th percentile)'), t('{0} FPS', (1000 / telemetry.p99Ms).toFixed(1))])
    }
  }
  const unmeasured = [t('Generated frames'), t('GPU usage'), t('VRAM in use'), t('System RAM in use')]
  return `
    <section class="gpu-perf" aria-labelledby="gpu-perf-title">
      <h3 class="adv-section-title" id="gpu-perf-title">${esc(t('Performance'))}</h3>
      ${running && telemetry.fps != null ? '' : `<p class="gpu-hint">${esc(t('Start the game to see live measurements.'))}</p>`}
      <dl class="gpu-facts">
        ${rows.map(([k, v]) => row(k, v)).join('')}
        ${unmeasured.map(k => row(k, t('Not measured'))).join('')}
      </dl>
      <p class="gpu-hint">${esc(t('Frame rates count only the frames the game renders. Frame generation output is not measured here.'))}</p>
    </section>`
}

export function renderGpuPanel(state: GpuPanelState, telemetry: LiveTelemetry, running: boolean): string {
  const gpus = state.report?.gpus ?? []
  const multi = gpus.length > 1
  const match = state.runtime ? matchRuntimeAdapter(gpus, state.runtime) : undefined
  const used = match && (match.kind === 'luid' || match.kind === 'pci') ? match.index : -1
  return `
    <div class="gpu-panel">
      <div class="gpu-toolbar">
        <p class="gpu-hint">${esc(t('Information only: DXNKEL chooses its graphics adapter itself. This list does not change that choice.'))}</p>
        <button type="button" class="btn sm" data-gpu-refresh ${state.loading ? 'disabled' : ''}>${esc(t('Refresh'))}</button>
      </div>
      ${renderRuntimeSection(state)}
      <h3 class="adv-section-title">${esc(t('Detected GPUs'))}</h3>
      ${renderGpuStatus(state)}
      <div class="gpu-cards${multi ? ' multi' : ''}">${gpus.map((g, i) => renderGpuCard(g, i, i === used)).join('')}</div>
      ${renderPerformance(telemetry, running)}
    </div>`
}
