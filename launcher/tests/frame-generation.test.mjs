import assert from 'node:assert/strict'
import { test } from 'node:test'

import { dlssFrameGeneration, dlssFrameGenerationLimit } from '../src/runtimePlan.ts'

const gpu = (name, vendorId = 0x10de) => ({ gpu: name, vendorId, vramBytes: null, logicalCores: 8, os: 'Windows' })

test('DLSS frame generation support follows the GeForce generation', () => {
  for (const name of ['NVIDIA GeForce RTX 5090', 'NVIDIA GeForce RTX 5070 Ti Laptop GPU',
    'NVIDIA GeForce RTX 5060', 'NVIDIA RTX PRO 6000 Blackwell Workstation Edition']) {
    assert.equal(dlssFrameGeneration(gpu(name)), 'multi', name)
  }
  for (const name of ['NVIDIA GeForce RTX 4090', 'NVIDIA GeForce RTX 4060 Laptop GPU', 'NVIDIA RTX 4000 Ada Generation']) {
    assert.equal(dlssFrameGeneration(gpu(name)), 'single', name)
  }
  // Quadro RTX 5000 is Turing, not an RTX 50 GPU.
  for (const name of ['NVIDIA GeForce RTX 3070', 'NVIDIA GeForce RTX 2080 Ti', 'NVIDIA GeForce GTX 1660 SUPER',
    'Quadro RTX 5000', 'NVIDIA RTX A4000', 'NVIDIA GeForce MX450']) {
    assert.equal(dlssFrameGeneration(gpu(name)), 'none', name)
  }
  assert.equal(dlssFrameGeneration(gpu('NVIDIA Graphics Device')), 'unknown')
  assert.equal(dlssFrameGeneration(gpu('AMD Radeon RX 7900 XTX', 0x1002)), 'none')
  assert.equal(dlssFrameGeneration(undefined), 'none')
})

test('the launcher offers only the DLSS multipliers the GPU supports', () => {
  const offered = (name, unlocker = false) =>
    ['2x', '3x', '4x'].filter(m => dlssFrameGenerationLimit(gpu(name), m, unlocker) === undefined)
  assert.deepEqual(offered('NVIDIA GeForce RTX 5080'), ['2x', '3x', '4x'])
  assert.deepEqual(offered('NVIDIA GeForce RTX 4070'), ['2x'])
  assert.deepEqual(offered('NVIDIA GeForce RTX 3070'), [])
  // An unidentified NVIDIA GPU keeps every mode; the runtime applies Streamline's limit.
  assert.deepEqual(offered('NVIDIA Graphics Device'), ['2x', '3x', '4x'])
  // MFG-Unlocker, opted into, keeps its existing behavior.
  assert.deepEqual(offered('NVIDIA GeForce RTX 3070', true), ['2x', '3x', '4x'])
  assert.match(dlssFrameGenerationLimit(gpu('NVIDIA GeForce RTX 4070'), '4x', false), /RTX 50/)
  assert.match(dlssFrameGenerationLimit(gpu('NVIDIA GeForce RTX 3070'), '2x', false), /RTX 40 or 50/)
})
