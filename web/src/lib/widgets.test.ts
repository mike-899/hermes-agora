// @vitest-environment happy-dom
import { describe, expect, it } from 'vitest'
import { fill, parseSpec, renderInto, resolveParams, sanitize } from './widgets'
import { md } from './markdown'

describe('widgets', () => {
  it('rellena parámetros escapando HTML y listas', () => {
    expect(fill('<b>{{t}}</b>', { t: '<i>x</i>' })).toBe('<b>&lt;i&gt;x&lt;/i&gt;</b>')
    expect(fill('{{#each xs}}<li>{{@index}}:{{n}}</li>{{/each}}', { xs: [{ n: 'a' }, { n: 'b' }] })).toBe('<li>0:a</li><li>1:b</li>')
    expect(fill('{{a.b}}', { a: { b: 2 } })).toBe('2')
  })

  it('defaults y chequeo de schema', () => {
    const def = { id: 'k', template: '', defaults: { v: 1 }, schema: { required: ['label'], properties: { v: { type: 'number' } } } }
    expect(resolveParams(def, { label: 'x' }).errors).toEqual([])
    expect(resolveParams(def, { v: 'no' }).errors.length).toBe(2)
  })

  it('sanitiza scripts, on* y javascript:', () => {
    const t = document.createElement('template')
    t.innerHTML = '<img src=x onerror="alert(1)"><script>alert(2)</script><a href="javascript:alert(3)">l</a><iframe src="/"></iframe><b data-prompt="hola">ok</b>'
    sanitize(t.content)
    const out = t.innerHTML
    expect(out).not.toMatch(/onerror|<script|javascript:|<iframe/)
    expect(out).toContain('data-prompt="hola"')
  })

  it('renderiza en shadow DOM y manda prompts', () => {
    const host = document.createElement('div')
    document.body.append(host)
    let sent = ''
    renderInto(host, { id: 'b', template: '<button data-prompt="más de {{x}}">{{x}}</button>' }, { id: 'b', params: { x: 'gatos' } }, (t) => (sent = t))
    const btn = host.shadowRoot!.querySelector('button')!
    expect(btn.textContent).toBe('gatos')
    btn.click()
    expect(sent).toBe('más de gatos')
  })

  it('el bloque ```widget se convierte en un placeholder', () => {
    const html = md.render('hola\n\n```widget\n{"id": "kpi", "params": {"v": 3}}\n```\n')
    expect(html).toContain('class="hw-widget"')
    expect(parseSpec('{"id": "kpi"}')).toEqual({ id: 'kpi' })
    expect(parseSpec('nope')).toBeNull()
  })
})

import { it as it2, expect as ex2 } from 'vitest'
it2('::preview se vuelve placeholder', () => {
  ex2(md.render('hola\n\n::preview{file="/x/a.html"}\n')).toContain('<div class="hw-preview" data-file="/x/a.html">')
  ex2(md.render('texto ::preview{file="/x"} medio')).not.toContain('hw-preview')
})

it2('los <script> corren en un iframe sandbox y el host aplica permisos', async () => {
  ;(window as any).happyDOM.settings.disableJavaScriptEvaluation = true // happy-dom no aísla el srcdoc
  const host = document.createElement('div')
  document.body.append(host)
  const sent: string[] = []
  const def = { id: 'w', version: 1, permissions: ['store'], template: '<b>{{n}}</b><script>hermes.send("hola")</script>', defaults: { n: 3 } } as any
  renderInto(host, def, { id: 'w' }, (t) => sent.push(t))
  const f = host.shadowRoot!.querySelector('iframe')!
  ex2(f.sandbox.contains('allow-scripts') && !f.sandbox.contains('allow-same-origin')).toBe(true)
  ex2(f.srcdoc).toContain("default-src 'none'")
  ex2(f.srcdoc).toContain('<b>3</b>')
  ex2(host.shadowRoot!.textContent).toContain('Permitir') // permiso 'store' sin aprobar
  // sin aprobación, 'store' se rechaza y 'send' pasa
  const reply: any[] = []
  Object.defineProperty(f, 'contentWindow', { value: { postMessage: (m: any) => reply.push(m) } })
  const msg = (d: any) => window.dispatchEvent(Object.assign(new Event('message'), { source: f.contentWindow, data: d }))
  msg({ hw: 1, id: 1, m: 'send', a: 'hola' })
  msg({ hw: 1, id: 2, m: 'storeGet' })
  await new Promise((r) => setTimeout(r, 0))
  ex2(sent).toEqual(['hola'])
  ex2(reply.find((r) => r.id === 2).ok).toBe(false)
})

it2('los widgets _builtin corren nativos en el shadow DOM', () => {
  const host = document.createElement('div')
  document.body.append(host)
  const def = { id: 'w', scope: '_builtin', template: '<b id="n">0</b><script>root.getElementById("n").textContent = hermes.params.n * 2</script>', defaults: { n: 3 } } as any
  renderInto(host, def, { id: 'w' }, () => {})
  ex2(host.shadowRoot!.querySelector('iframe')).toBeNull()
  ex2(host.shadowRoot!.getElementById('n')!.textContent).toBe('6')
})

it2('la aprobación viene del Hub (tools.approved), no de localStorage', () => {
  const def = { id: 'w', version: 1, permissions: ['mcp'], mcp_tools: ['chats_list'], template: '<b>x</b><script>1</script>' } as any
  const mk = () => document.createElement('div')
  localStorage.setItem('hw-ok:anything', '1')
  const a = mk()
  renderInto(a, def, { id: 'w' }, () => {}, undefined, { approved: false } as any)
  ex2(a.shadowRoot!.textContent).toContain('mcp:chats_list')
  const b = mk()
  renderInto(b, def, { id: 'w' }, () => {}, undefined, { approved: true } as any)
  ex2(b.shadowRoot!.textContent).not.toContain('Permitir')
})
