// node --import ./register.mjs run.mjs  — monta cada contribución y comprueba el texto.
import assert from 'node:assert/strict'
import { createRequire } from 'node:module'
const require = createRequire(`${process.env.REACT_DIR}/`)
const { renderToStaticMarkup } = require('react-dom/server.node')
const React = require('react')
const { calls } = await import('@hermes/plugin-sdk')
const plugin = (await import(new URL('../../desktop/plugin.js', import.meta.url).href)).default

const contribs = [], events = {}, disposers = []
plugin.register({
  registerMany: cs => contribs.push(...cs), register: c => contribs.push(c),
  onEvent: (t, fn) => { events[t] = fn }, onDispose: fn => disposers.push(fn),
  rest: async () => ({})
})
assert.equal(plugin.id, 'project-memory')
const byId = Object.fromEntries(contribs.map(c => [c.id, c]))
assert.deepEqual(Object.keys(byId).sort(), ['chip', 'open', 'pane'])
const render = c => renderToStaticMarkup(c.render())

const snap = {
  profile: 'gael', is_admin: true, projects: ['inari', 'secundaria'], project: 'inari',
  bank: 'project-inari', source: 'marker',
  pending: [{ id: 7, project: 'inari', kind: 'decision', author: 'amigo', content: 'Inari usa Postgres 17.', created_at: 1 }]
}
globalThis.__query = { data: snap, isLoading: false, error: null }
let html = render(byId.pane)
for (const s of ['Memoria de proyecto', 'gael · admin', 'project-inari', 'por .hermes/project.yaml',
  'Propuestas pendientes (1)', 'Inari usa Postgres 17.', 'Verificar', 'Rechazar', 'secundaria']) assert.ok(html.includes(s), s)
assert.deepEqual(globalThis.__lastKey.slice(0, 2), ['project-memory', 'state'])
assert.ok(render(byId.chip).includes('◆ inari · 1 pendiente'))

globalThis.__query = { data: { ...snap, is_admin: false, profile: 'amigo' }, isLoading: false, error: null }
html = render(byId.pane)
assert.ok(html.includes('solo lectura') && !html.includes('Verificar'), 'no admin sin botones')
assert.ok(!render(byId.chip).includes('pendiente'))

globalThis.__query = { data: { ...snap, project: null, bank: null, source: null }, isLoading: false, error: null }
assert.ok(render(byId.pane).includes('solo memoria privada'))
assert.ok(render(byId.chip).includes('sin proyecto'))

globalThis.__query = { data: { ...snap, source: 'native' }, isLoading: false, error: null }
assert.ok(render(byId.pane).includes('proyecto de Hermes'))
globalThis.__query = { data: { ...snap, project: null, bank: null, source: null, blocked: 'asd', projects: ['*'] }, isLoading: false, error: null }
html = render(byId.pane)
assert.ok(html.includes('proyecto &quot;asd&quot;') && html.includes('no lo tiene habilitado'), 'aviso de no habilitado')
assert.ok(!html.includes('>*<'), 'el comodín no es un botón')

globalThis.__query = { data: { ...snap, projects: [] }, isLoading: false, error: null }
assert.ok(render(byId.pane).includes('Sin proyectos'))
assert.equal(render(byId.chip), '')
globalThis.__query = { data: undefined, isLoading: false, error: new Error('501') }
assert.ok(render(byId.pane).includes('Backend no disponible'))

byId.open.data.run()
assert.deepEqual(calls.workspace, ['project-memory'])
events['plugin.project-memory.queue.changed']({ payload: { id: 9, project: 'inari', status: 'pending' } })
assert.equal(calls.invalidated, 1)
assert.match(calls.notify.at(-1).message, /#9 en inari/)
events['plugin.project-memory.binding.changed']({})
assert.equal(calls.invalidated, 2)
disposers.forEach(fn => fn())
console.log('desktop plugin OK')
