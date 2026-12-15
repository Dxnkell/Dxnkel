import assert from 'node:assert/strict'
import { registerHooks } from 'node:module'
import test from 'node:test'

// Resolve extensionless relative imports the way Vite does, so the panel module
// (which pulls in i18n, ui, controls and account) loads under node --test.
registerHooks({
  resolve(specifier, context, next) {
    const bare = specifier.startsWith('.') && !/\.[a-z]+$/i.test(specifier)
    return next(bare ? specifier + '.ts' : specifier, context)
  },
})

globalThis.document = { documentElement: {} }

const { setLanguage } = await import('../src/i18n.ts')
const { renderDashboard, sessionView, runtimesTone, DASH_TEXT } = await import('../src/dashboard.ts')

await setLanguage('en', null)

function data(overrides = {}) {
  return {
    gpuName: 'GeForce RTX 5090',
    gpuDetecting: false,
    vram: '24 GiB',
    cores: 32,
    os: 'Windows 11',
    ready: true,
    runtimesChecked: true,
    runtimeVerified: 3,
    runtimeTotal: 3,
    gameName: 'LarpCity',
    account: { state: 'member' },
    playing: false,
    ...overrides,
  }
}

test('sessionView reports running when the game is playing, pointing at live stats', () => {
  const s = sessionView(data({ playing: true }))
  assert.equal(s.tone, 'ok')
  assert.equal(s.title, DASH_TEXT.playingNow)
  assert.equal(s.jump, 'Play')
})

test('sessionView is ready-to-launch when set up but not playing', () => {
  const s = sessionView(data({ playing: false, ready: true }))
  assert.equal(s.tone, 'ok')
  assert.equal(s.title, DASH_TEXT.readyToPlay)
  assert.equal(s.jump, 'Play')
})

test('sessionView warns and points at Setup when not ready', () => {
  const s = sessionView(data({ ready: false, playing: false }))
  assert.equal(s.tone, 'warn')
  assert.equal(s.title, DASH_TEXT.notReady)
  assert.equal(s.jump, 'Setup')
})

test('runtimesTone: neutral while checking, ok when all verified, warn otherwise', () => {
  assert.equal(runtimesTone(data({ runtimesChecked: false })), 'neutral')
  assert.equal(runtimesTone(data({ runtimesChecked: true, runtimeVerified: 3, runtimeTotal: 3 })), 'ok')
  assert.equal(runtimesTone(data({ runtimesChecked: true, runtimeVerified: 1, runtimeTotal: 3 })), 'warn')
  assert.equal(runtimesTone(data({ runtimesChecked: true, runtimeVerified: 0, runtimeTotal: 0 })), 'warn')
})

test('renderDashboard shows real system values and never invents a frame rate', () => {
  const html = renderDashboard(data())
  assert.match(html, /GeForce RTX 5090/)
  assert.match(html, /24 GiB/)
  assert.match(html, /32/)
  assert.match(html, /Windows 11/)
  // No fabricated telemetry: the dashboard must not print an FPS figure.
  assert.doesNotMatch(html, /\bFPS\b/)
  assert.doesNotMatch(html, /\d+(\.\d+)?\s*fps/i)
})

test('renderDashboard renders the not-set game state honestly', () => {
  const html = renderDashboard(data({ gameName: null }))
  assert.match(html, /Not set/)
})

test('renderDashboard surfaces the free Discord access state', () => {
  const html = renderDashboard(data({ account: { state: 'signed_out' } }))
  assert.match(html, /Sign in with Discord/)
})

test('renderDashboard shows a detecting state while hardware is pending', () => {
  const html = renderDashboard(data({ gpuDetecting: true }))
  assert.match(html, /Checking…/)
})
