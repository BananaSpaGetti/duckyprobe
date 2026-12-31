import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { test } from 'node:test'
import { createContext, runInContext } from 'node:vm'

function page({ inFrame = false, dark = false } = {}) {
  const sent = []
  const on = {}
  let watch
  const classes = new Set(dark ? ['dark'] : [])
  const window = { ipc: { postMessage: (t) => sent.push(JSON.parse(t)) } }
  window.top = inFrame ? {} : window
  const document = { documentElement: { classList: { contains: (c) => classes.has(c) } }, addEventListener: (n, f) => (on[n] = f) }
  class MutationObserver {
    constructor(f) { watch = f }
    observe() {}
  }
  runInContext(readFileSync(join(import.meta.dirname, '../src/bridge.js'), 'utf8').replace('VERSION', '9.9.9'), createContext({ window, document, MutationObserver, Error, Map, Promise, JSON }))
  return { window, sent, classes, ready: () => on.DOMContentLoaded(), changed: () => watch() }
}

test('answers reach the question they belong to', async () => {
  const p = page()
  const app = p.window.duckyprobe
  assert.equal(app.version, '9.9.9')
  const [a, b, c] = [app.call('settings'), app.call('local_ai', 11434), app.call('look')]
  assert.deepEqual(p.sent, [{ id: 1, ask: 'settings', value: null }, { id: 2, ask: 'local_ai', value: 11434 }, { id: 3, ask: 'look', value: null }])
  app.hear(2, false, 'ปิดอยู่')
  app.hear(3, true, null)
  app.hear(1, true, { auto_update: true })
  assert.deepEqual([await a, await c], [{ auto_update: true }, null])
  await assert.rejects(b, /ปิดอยู่/)
  app.hear(1, true, 'again')
  app.hear(99, false, 'nobody asked')
})

test('the colours of the page are told once per change', () => {
  const p = page({ dark: true })
  p.ready()
  p.changed()
  p.classes.delete('dark')
  p.changed()
  p.changed()
  assert.deepEqual(p.sent.map((s) => [s.ask, s.value]), [['theme', true], ['theme', false]])
})

test('a frame inside the page gets no access', () => {
  assert.equal(page({ inFrame: true }).window.duckyprobe, undefined)
})
