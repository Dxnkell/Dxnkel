import type { Hardware, Package } from './types'

export function vendor(gpu?: Hardware): 'nvidia' | 'amd' | 'intel' | 'unknown' {
  switch (gpu?.vendorId) {
    case 0x10de: return 'nvidia'
    case 0x1002: return 'amd'
    case 0x8086: return 'intel'
  }
  const name = gpu?.gpu ?? ''
  if (/nvidia|geforce|rtx|gtx/i.test(name)) return 'nvidia'
  if (/amd|radeon/i.test(name)) return 'amd'
  if (/intel|\barc\b/i.test(name)) return 'intel'
  return 'unknown'
}

/**
 * What NVIDIA's DLSS Frame Generation supports on this GPU, from its name:
 * 'multi' up to 4× (GeForce RTX 50, Blackwell), 'single' 2× (GeForce RTX 40,
 * Ada), 'none' (earlier GPUs), 'unknown' when the name does not say.
 * The runtime still asks Streamline (numFramesToGenerateMax) and never
 * generates more than it allows; this only keeps the launcher from offering
 * modes the GPU cannot run.
 */
export function dlssFrameGeneration(gpu?: Hardware): 'multi' | 'single' | 'none' | 'unknown' {
  if (vendor(gpu) !== 'nvidia') return 'none'
  const name = gpu?.gpu ?? ''
  if (/GeForce RTX 50\d\d|Blackwell/i.test(name)) return 'multi'
  if (/GeForce RTX 40\d\d|Ada Generation/i.test(name)) return 'single'
  if (/GeForce (RTX [23]0\d\d|GTX|MX)|Quadro|RTX A\d/i.test(name)) return 'none'
  return 'unknown'
}

/** Why DLSS cannot generate `multiplier` ('2x', '3x', '4x') here; undefined when it can or when unknown. */
export function dlssFrameGenerationLimit(gpu: Hardware | undefined, multiplier: string, unlocker: boolean): string | undefined {
  // MFG-Unlocker (opt-in, unofficial) is the existing route for earlier GPUs; the runtime still applies Streamline's limit.
  if (unlocker) return undefined
  const support = dlssFrameGeneration(gpu)
  if (support === 'none') return 'DLSS Frame Generation requires a GeForce RTX 40 or 50 GPU.'
  if (support === 'single' && multiplier !== '2x') return 'DLSS Multi Frame Generation (3×/4×) requires a GeForce RTX 50 GPU.'
  return undefined
}

interface Selection {
  upscaler: string
  generator: string
  generation: string
  rr: string
  int8: boolean
  unlocker: boolean
}

export function runtimePlan(packages: Package[], gpu: Hardware | undefined, selected: Selection) {
  const target = vendor(gpu)
  const rtx = target === 'nvidia'
  const automatic = rtx ? 'dlss' : 'fsr'
  const provider = (value: string) =>
    value === 'default' || (!rtx && value === 'dlss') ? automatic : value
  const up = provider(selected.upscaler)
  const fg = provider(selected.generator)
  const wanted = new Set(['agility', 'sdl'])
  if (up !== 'off') wanted.add(up)
  if (up === 'dlss') {
    if (selected.rr === 'on') wanted.add('dlss-rr')
    if (selected.int8) wanted.add('dlss-int8')
  }
  if (!['default', 'off'].includes(selected.generation)) {
    wanted.add(fg)
    if (fg === 'dlss') {
      wanted.add('streamline')
      if (selected.unlocker) wanted.add('mfg')
    }
  }
  const recommended = packages.filter(pkg => wanted.has(pkg.id))
  const optional = packages.filter(pkg => !wanted.has(pkg.id))
  const pending = recommended.filter(pkg => pkg.status !== 'Verified')
  return { recommended, optional, pending, verified: recommended.length - pending.length }
}
