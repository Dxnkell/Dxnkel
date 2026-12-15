// The adapter the game's runtime really uses (Phase 5.1), kept apart from the
// adapters the launcher detects. larp-gpu's host.rs logs one line when it has
// selected its device:
//
//   runtime adapter: vendor=0x10de device=0x2786 luid=00000000:0000d1f3
//   vram_mib=12288 shared_mib=16384 uma=false reason=discrete
//   driver=32.15.6102.6102 name=NVIDIA GeForce RTX 4070
//
// Nothing here guesses: until that line arrives the runtime adapter is
// unknown, and a match to a detected GPU is made by LUID, else by PCI ids only
// when exactly one detected GPU has them, never by name alone.

import type { GpuDevice, Hardware } from './types'

export interface RuntimeAdapter {
  vendorId: number
  deviceId: number
  luid: string
  vramMib: number
  sharedMib: number
  uma: boolean | null
  reason: 'discrete' | 'integrated-fallback' | 'unknown'
  driver: string | null
  name: string
}

const LINE =
  /\bruntime adapter: vendor=0x([0-9a-f]{4}) device=0x([0-9a-f]{4}) luid=([0-9a-f]{8}:[0-9a-f]{8}) vram_mib=(\d+) shared_mib=(\d+) uma=(true|false|unknown) reason=(discrete|integrated-fallback|unknown) driver=(\S+) name=(.*)$/i

/** Parse a runtime log line; null for any other line. */
export function parseRuntimeAdapter(text: string): RuntimeAdapter | null {
  // eslint-disable-next-line no-control-regex
  const m = LINE.exec(text.replace(/\u001b\[[0-9;]*m/g, '').trimEnd())
  if (!m) return null
  return {
    vendorId: parseInt(m[1], 16),
    deviceId: parseInt(m[2], 16),
    luid: m[3].toLowerCase(),
    vramMib: Number(m[4]),
    sharedMib: Number(m[5]),
    uma: m[6] === 'unknown' ? null : m[6] === 'true',
    reason: m[7] as RuntimeAdapter['reason'],
    driver: m[8] === 'unknown' ? null : m[8],
    name: m[9].trim(),
  }
}

export type RuntimeMatch =
  | { kind: 'luid'; index: number }
  | { kind: 'pci'; index: number }
  | { kind: 'ambiguous'; indexes: number[] }
  | { kind: 'stale'; indexes: number[] }
  | { kind: 'none' }

/**
 * Which detected GPU the runtime adapter is.
 *
 * 1. Same LUID: that adapter.
 * 2. Otherwise the detected GPUs with the same PCI vendor and device id:
 *    - without a LUID (Linux sysfs): one is a match, several are ambiguous;
 *    - all with another LUID (Windows): the detected list predates a reboot or
 *      driver reset that gave the adapter a new LUID; refresh before trusting
 *      it ("stale").
 * 3. No PCI match: none. The name is never used to match.
 */
export function matchRuntimeAdapter(gpus: readonly GpuDevice[], runtime: RuntimeAdapter): RuntimeMatch {
  const byLuid = gpus.findIndex(g => g.adapterLuid?.toLowerCase() === runtime.luid)
  if (byLuid >= 0) return { kind: 'luid', index: byLuid }
  const byPci = gpus
    .map((g, index) => ({ g, index }))
    .filter(({ g }) => g.identity.pciVendorId === runtime.vendorId && g.identity.pciDeviceId === runtime.deviceId)
  const withoutLuid = byPci.filter(({ g }) => !g.adapterLuid).map(({ index }) => index)
  if (withoutLuid.length === 1) return { kind: 'pci', index: withoutLuid[0] }
  if (withoutLuid.length > 1) return { kind: 'ambiguous', indexes: withoutLuid }
  if (byPci.length) return { kind: 'stale', indexes: byPci.map(({ index }) => index) }
  return { kind: 'none' }
}

/**
 * Whether the GPU the launcher's Play tab describes (hardware_info) is not
 * the one the runtime used. hardware_info carries a vendor id and a name but
 * no device id or LUID, so both must agree; null when either is unknown.
 */
export function launcherDiffers(hardware: Hardware | undefined, runtime: RuntimeAdapter | undefined): boolean | null {
  if (!hardware?.gpu || hardware.vendorId == null || !runtime) return null
  return hardware.vendorId !== runtime.vendorId || hardware.gpu.trim() !== runtime.name
}
