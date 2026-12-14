import assert from 'node:assert/strict'
import { test } from 'node:test'

import { segmentedTitleControls } from '../src/controls.ts'
import { SETTINGS_SCHEMA, SETTING_DEFAULT } from '../src/generated/settings-schema.ts'

// Values the launcher writes for a control: each option's value and the
// file values it stands for (`matches`).
function written(options) {
  return options.flatMap(option => [option.value, ...(option.matches ?? [])])
}

test('every segmented control is a setting of the schema', () => {
  for (const key of Object.keys(segmentedTitleControls)) {
    assert.ok(Object.hasOwn(SETTINGS_SCHEMA, key), key)
  }
})

test('segmented controls write only values the runtime accepts', () => {
  for (const [key, options] of Object.entries(segmentedTitleControls)) {
    const choices = SETTINGS_SCHEMA[key].choices
    for (const value of written(options)) {
      assert.ok(value === SETTING_DEFAULT || choices.includes(value), key + ': ' + value)
    }
  }
})

test('segmented controls offer every value of their setting', () => {
  for (const [key, options] of Object.entries(segmentedTitleControls)) {
    const offered = written(options)
    for (const choice of SETTINGS_SCHEMA[key].choices) {
      assert.ok(offered.includes(choice), key + ' does not offer ' + choice)
    }
    assert.ok(offered.includes(SETTING_DEFAULT), key + ' has no default')
  }
})

test('frame-rate caps follow the schema in order', () => {
  assert.deepEqual(segmentedTitleControls.frame_rate.map(option => option.value),
    [SETTING_DEFAULT, ...SETTINGS_SCHEMA.frame_rate.choices])
  assert.deepEqual(SETTINGS_SCHEMA.frame_rate.choices, ['20', '30', '40', '60', '90', '120'])
  assert.equal(SETTINGS_SCHEMA.frame_rate.env, 'LARP_FRAME_RATE')
})
