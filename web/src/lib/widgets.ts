// Widgets paramétricos (PLAN §5): plantilla HTML + JSON Schema + defaults, guardados por el Hub.
// En el chat: ```widget {"id": "...", "params": {...}}```. Se dibujan inline en un Shadow DOM (no iframe),
// heredando los tokens CSS del proyecto (las variables CSS atraviesan el shadow root).
//
// Seguridad: la plantilla la escribe el agente (que puede haber leído contenido hostil). Por eso no corre JS:
// se quitan <script>, atributos on*, URLs javascript: y elementos que cargan documentos. La interactividad es
// declarativa: data-prompt="texto" manda ese texto al chat. Los estilos quedan encerrados en el shadow root.

export type WidgetDef = {
  id: string
  title?: string
  template: string
  schema?: { properties?: Record<string, { type?: string | string[] }>; required?: string[] }
  defaults?: Record<string, unknown>
  version?: number
  scope?: string
  permissions?: string[]
}

export type WidgetSpec = { id: string; params?: Record<string, unknown> }

const esc = (s: string) => s.replace(/[&<>"']/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' })[c]!)

function lookup(ctx: unknown, path: string): unknown {
  if (path === '.' || path === 'this') return ctx
  return path.replace(/^this\./, '').split('.').reduce<any>((o, k) => (o == null ? undefined : o[k]), ctx)
}

function show(v: unknown): string {
  if (v == null) return ''
  return esc(typeof v === 'object' ? JSON.stringify(v) : String(v))
}

/** Rellena {{param}} (escapado) y {{#each lista}}…{{/each}} (con {{.}} o {{campo}} del ítem). Sin anidar each. */
export function fill(template: string, params: Record<string, unknown>): string {
  const withEach = template.replace(/\{\{#each\s+([\w.]+)\s*\}\}([\s\S]*?)\{\{\/each\}\}/g, (_, path, body) => {
    const list = lookup(params, path)
    if (!Array.isArray(list)) return ''
    return list.map((item, i) => body.replace(/\{\{\s*(@index|[\w.]+)\s*\}\}/g, (_m: string, k: string) => (k === '@index' ? String(i) : show(lookup(item, k))))).join('')
  })
  return withEach.replace(/\{\{\s*([\w.]+)\s*\}\}/g, (_, k) => show(lookup(params, k)))
}

/** Defaults + params, con chequeo mínimo del schema (requeridos y tipos primitivos). Devuelve errores legibles. */
export function resolveParams(def: WidgetDef, params: Record<string, unknown> = {}): { params: Record<string, unknown>; errors: string[] } {
  const out = { ...(def.defaults ?? {}), ...params }
  const errors: string[] = []
  for (const k of def.schema?.required ?? []) if (out[k] === undefined) errors.push(`falta el parámetro "${k}"`)
  for (const [k, s] of Object.entries(def.schema?.properties ?? {})) {
    const v = out[k]
    if (v === undefined || !s.type) continue
    const types = Array.isArray(s.type) ? s.type : [s.type]
    const actual = v === null ? 'null' : Array.isArray(v) ? 'array' : Number.isInteger(v) ? 'integer' : typeof v
    const ok = types.some((t) => t === actual || (t === 'number' && actual === 'integer'))
    if (!ok) errors.push(`"${k}" debería ser ${types.join(' o ')}`)
  }
  return { params: out, errors }
}

const BLOCKED = 'script,iframe,frame,object,embed,link,meta,base,form,noscript,template'
const URL_ATTRS = ['href', 'src', 'xlink:href', 'action', 'formaction', 'srcset', 'poster']

/** Quita todo lo que ejecuta código o carga documentos. Trabaja sobre un fragmento ya parseado. */
export function sanitize(root: DocumentFragment | Element) {
  root.querySelectorAll(BLOCKED).forEach((n) => n.remove())
  root.querySelectorAll('*').forEach((el) => {
    for (const a of [...el.attributes]) {
      const name = a.name.toLowerCase()
      const val = a.value.trim().toLowerCase().replace(/\s+/g, '')
      if (name.startsWith('on')) el.removeAttribute(a.name)
      else if (URL_ATTRS.includes(name) && (val.startsWith('javascript:') || (val.startsWith('data:') && !val.startsWith('data:image/'))))
        el.removeAttribute(a.name)
    }
    if (el.tagName === 'A') {
      el.setAttribute('target', '_blank')
      el.setAttribute('rel', 'noopener noreferrer')
    }
  })
}

/** Parsea el bloque ```widget. Devuelve null si no es JSON válido con id. */
export function parseSpec(src: string): WidgetSpec | null {
  try {
    const v = JSON.parse(src)
    return v && typeof v.id === 'string' && (v.params === undefined || typeof v.params === 'object') ? v : null
  } catch {
    return null
  }
}

const BASE_CSS = `:host{display:block;margin:.5rem 0;font:inherit;color:var(--fg)}
.hw-err{font:12px var(--font-mono,monospace);color:var(--danger,#c33);border:1px dashed currentColor;padding:.5rem;border-radius:var(--radius-sm,6px)}
[data-prompt]{cursor:pointer}`

/** Lo que el host le presta a un widget con script. Cada llamada exige el permiso que dice PERM_OF. */
export type WidgetTools = {
  download: (path: string) => Promise<void>
  /** Guarda variables en un archivo temporal del servidor; devuelve su ruta. Los valores no pasan por el chat. */
  secrets: (vars: Record<string, string>) => Promise<{ file: string }>
  viewGet: () => unknown
  viewPatch: (ops: unknown[]) => Promise<unknown>
  mcp: (name: string, args: unknown) => Promise<unknown>
  storeGet: () => Promise<Record<string, unknown>>
  storeSet: (key: string, value: unknown) => Promise<unknown>
  /** Solo en el shell Tauri de escritorio: pide confirmación nativa en cada llamada (shell/src-tauri/src/system.rs). */
  system: (action: string, args: unknown) => Promise<unknown>
}

const no = (what: string) => () => Promise.reject(new Error(`${what} no disponible acá`))
const noTools: WidgetTools = { download: no('descargas'), secrets: no('secretos'), viewGet: () => null, viewPatch: no('vista'), mcp: no('mcp'), storeGet: no('datos'), storeSet: no('datos'), system: no('hermes.system') }

const cleanups = new WeakMap<HTMLElement, (() => void)[]>()

// Los <script> corren en un iframe sandbox (origen opaco, CSP sin red): no ven la página, el token ni el Hub.
// Solo hablan con el host por postMessage, y el host aplica los permisos del widget.
const CALLS: Record<string, [perm: string, run: (t: WidgetTools, a: any, send: (s: string) => void) => unknown]> = {
  send: ['send', (_t, a, send) => send(String(a))],
  download: ['download', (t, a) => t.download(String(a))],
  secrets: ['secrets', (t, a) => t.secrets(a)],
  viewGet: ['view', (t) => t.viewGet()],
  viewPatch: ['view', (t, a) => t.viewPatch(a)],
  mcp: ['mcp', (t, a) => t.mcp(String(a.name), a.args ?? {})],
  storeGet: ['store', (t) => t.storeGet()],
  storeSet: ['store', (t, a) => t.storeSet(String(a.key), a.value)],
  fsRead: ['system.files', (t, a) => t.system('fsRead', { path: String(a) })],
  fsWrite: ['system.files', (t, a) => t.system('fsWrite', { path: String(a.path), text: String(a.text) })],
  sysOpen: ['system.open', (t, a) => t.system('open', { target: String(a) })],
  notify: ['system.notify', (t, a) => t.system('notify', { title: String(a.title), body: String(a.body ?? '') })],
  clipRead: ['system.clipboard', (t) => t.system('clipboardRead', {})],
  clipWrite: ['system.clipboard', (t, a) => t.system('clipboardWrite', { text: String(a) })]
}

const TOKENS = '--bg --surface --surface-2 --fg --muted --line --accent --accent-fg --accent-soft --user-bg --code-bg --danger --ok --warn --font-sans --font-display --font-mono --text-size --radius --radius-sm --radius-lg --shadow --border-w --cut'.split(' ')

const BOOT = `const pend=new Map();let n=0;
const err=(m)=>{const d=document.createElement('div');d.className='hw-err';d.textContent='script del widget: '+m;document.body.append(d)};
addEventListener('error',(e)=>err(e.message));
addEventListener('message',(e)=>{const d=e.data;if(!d||!d.hw||e.source!==parent)return;if(d.theme){for(const k in d.theme.vars)document.documentElement.style.setProperty(k,d.theme.vars[k]);document.documentElement.style.colorScheme=d.theme.scheme;return}const p=pend.get(d.id);if(!p)return;pend.delete(d.id);d.ok?p[0](d.v):p[1](new Error(d.e))});
const call=(m,a)=>new Promise((res,rej)=>{const id=++n;pend.set(id,[res,rej]);parent.postMessage({hw:1,id,m,a},'*')});
const hermes={params:__PARAMS__,send:(t)=>call('send',t),cleanup:()=>{},download:(p)=>call('download',p),secrets:(v)=>call('secrets',v),
view:{get:()=>call('viewGet'),patch:(o)=>call('viewPatch',o)},mcp:(name,args)=>call('mcp',{name,args}),
store:{get:async(k)=>{const s=await call('storeGet');return k==null?s:s[k]},set:(k,v)=>call('storeSet',{key:k,value:v})},
system:{readFile:(p)=>call('fsRead',p),writeFile:(p,t)=>call('fsWrite',{path:p,text:t}),open:(t)=>call('sysOpen',t),notify:(title,body)=>call('notify',{title,body}),clipboard:{read:()=>call('clipRead'),write:(t)=>call('clipWrite',t)}}};
const root={querySelector:(s)=>document.querySelector(s),querySelectorAll:(s)=>document.querySelectorAll(s),getElementById:(i)=>document.getElementById(i),host:document.documentElement,append:(...x)=>document.body.append(...x)};
const fit=()=>parent.postMessage({hw:1,h:Math.ceil(document.documentElement.getBoundingClientRect().height)},'*');
addEventListener('wheel',(e)=>parent.postMessage({hw:1,wheel:[e.deltaX,e.deltaY]},'*'),{passive:true});
new ResizeObserver(fit).observe(document.documentElement);addEventListener('load',fit);document.fonts&&document.fonts.ready.then(fit);
const run=(f)=>{try{f(hermes,root)}catch(e){err(e.message)}};`

const inScript = (s: string) => s.replace(/<\/script/gi, '<\\/script').replace(/<!--/g, '<\\!--')

/** Documento del iframe: tema heredado, CSP sin red, puente `hermes` y los scripts del widget. */
export function sandboxDoc(html: string, scripts: string[], params: unknown, vars: Record<string, string>, scheme = 'normal'): string {
  const css = Object.entries(vars).filter(([, v]) => v && !/[{};<]/.test(v)).map(([k, v]) => `${k}:${v}`).join(';')
  const boot = BOOT.replace('__PARAMS__', JSON.stringify(params ?? {}).replace(/</g, '\\u003c'))
  return `<!doctype html><meta http-equiv="Content-Security-Policy" content="default-src 'none'; script-src 'unsafe-inline'; style-src 'unsafe-inline'; img-src data: blob:; font-src data:; media-src data: blob:">
<style>:root{${css};color-scheme:${scheme}}html{overflow:hidden}html,body{margin:0;background:transparent}body{display:flow-root;font:inherit;font-family:var(--font-sans,system-ui);color:var(--fg)}${BASE_CSS.replace(':host{', 'body{')}</style>
<body>${html}<script>${inScript(boot)}</script>${scripts.map((c) => `<script>run((hermes,root)=>{${inScript(c)}\n})</script>`).join('')}`
}

const LS = 'hw-ok:'
const extra = (def: WidgetDef) => (def.permissions ?? []).filter((p) => p !== 'send')
// La aprobación vale para ese contenido exacto: si el agente cambia la plantilla sin subir la versión, se vuelve a pedir.
const hash = (s: string) => [...s].reduce((h, c) => (Math.imul(h, 31) + c.charCodeAt(0)) | 0, 7).toString(36)
const okKey = (def: WidgetDef) => `${LS}${def.scope ?? ''}:${def.id}:${def.version ?? 0}:${hash(def.template)}:${[...extra(def)].sort().join(',')}`
const approved = (def: WidgetDef) => {
  if (def.scope === '_builtin' || !extra(def).length) return true
  try {
    return localStorage.getItem(okKey(def)) === '1'
  } catch {
    return false
  }
}

const themeVars = (host: HTMLElement) => {
  const cs = getComputedStyle(host)
  return { vars: Object.fromEntries(TOKENS.map((t) => [t, cs.getPropertyValue(t).trim()])), scheme: cs.colorScheme }
}

/** Primer ancestro (cruzando shadow roots) que puede scrollear en vertical. */
function scroller(el: Element | null): Element | null {
  for (let n: Node | null = el; n; n = (n as Element).parentElement ?? (n.getRootNode() as ShadowRoot).host ?? null) {
    if (n instanceof Element && /auto|scroll/.test(getComputedStyle(n).overflowY) && n.scrollHeight > n.clientHeight) return n
  }
  return null
}

// Widgets del binario (código del Hub, no del agente): corren nativos en el Shadow DOM, sin costuras de iframe.
function runNative(root: ShadowRoot, scripts: string[], params: Record<string, unknown>, send: (t: string) => void, t: WidgetTools, cleanup: (f: () => void) => void) {
  const hermes = {
    params, send, cleanup, download: t.download, secrets: t.secrets, mcp: t.mcp,
    view: { get: async () => t.viewGet(), patch: t.viewPatch },
    store: { get: async (k?: string) => { const s = await t.storeGet(); return k == null ? s : s[k] }, set: t.storeSet }
  }
  // Los widgets nativos son del binario y no reciben hermes.system (solo los del sandbox, con permiso aprobado).
  for (const code of scripts) {
    try {
      new Function('hermes', 'root', code)(hermes, root)
    } catch (e) {
      const err = document.createElement('div')
      err.className = 'hw-err'
      err.textContent = `script del widget: ${(e as Error).message}`
      root.append(err)
    }
  }
}

function runSandboxed(host: HTMLElement, shadow: ShadowRoot, html: string, scripts: string[], params: Record<string, unknown>, onPrompt: (t: string) => void, tools: WidgetTools, def: WidgetDef, again: () => void) {
  const ok = approved(def)
  const granted = new Set(['send', ...(ok ? extra(def) : [])])
  const frame = document.createElement('iframe')
  frame.sandbox.add('allow-scripts') // sin allow-same-origin
  frame.title = def.title ?? def.id
  frame.scrolling = 'no'
  frame.style.cssText = 'display:block;width:100%;border:0;height:40px;background:transparent'
  const th = themeVars(host)
  frame.srcdoc = sandboxDoc(html, scripts, params, th.vars, th.scheme)
  // El tema cambia (cambio de estética o claro/oscuro): se reenvía al iframe sin redibujarlo.
  let last = JSON.stringify(th)
  const pushTheme = () => {
    const t = themeVars(host)
    if (JSON.stringify(t) !== last) frame.contentWindow?.postMessage({ hw: 1, theme: t }, '*'), (last = JSON.stringify(t))
  }
  const mo = new MutationObserver(pushTheme)
  mo.observe(document.documentElement, { attributes: true })
  const mq = matchMedia('(prefers-color-scheme: dark)')
  mq.addEventListener('change', pushTheme)
  cleanups.get(host)?.push(() => (mo.disconnect(), mq.removeEventListener('change', pushTheme)))
  const onMsg = async (e: MessageEvent) => {
    const d = e.data
    if (e.source !== frame.contentWindow || !d?.hw) return
    if (d.wheel) return void scroller(host)?.scrollBy(d.wheel[0], d.wheel[1])
    if (typeof d.h === 'number') return void (frame.style.height = `${Math.min(Math.max(d.h, 20), 4000)}px`)
    const reply = (r: object) => frame.contentWindow?.postMessage({ hw: 1, id: d.id, ...r }, '*')
    const c = Object.hasOwn(CALLS, d.m) ? CALLS[d.m] : undefined
    if (!c) return reply({ ok: false, e: `método desconocido: ${d.m}` })
    if (!granted.has(c[0])) return reply({ ok: false, e: `el widget no tiene el permiso "${c[0]}"` })
    try {
      reply({ ok: true, v: await c[1](tools, d.a, onPrompt) })
    } catch (err) {
      reply({ ok: false, e: (err as Error).message })
    }
  }
  window.addEventListener('message', onMsg)
  cleanups.get(host)?.push(() => window.removeEventListener('message', onMsg))
  const nodes: Node[] = []
  if (!ok) {
    const bar = document.createElement('div')
    bar.className = 'hw-err'
    bar.append(`Este widget pide permiso para: ${extra(def).join(', ')}. `)
    const b = document.createElement('button')
    b.textContent = 'Permitir'
    b.onclick = () => {
      try {
        localStorage.setItem(okKey(def), '1')
      } catch {}
      again()
    }
    bar.append(b)
    nodes.push(bar)
  }
  const style = document.createElement('style')
  style.textContent = BASE_CSS
  shadow.replaceChildren(style, ...nodes, frame)
}

export function renderInto(host: HTMLElement, def: WidgetDef | null, spec: WidgetSpec, onPrompt: (text: string) => void, problem?: string, tools: WidgetTools = noTools) {
  cleanups.get(host)?.forEach((f) => f())
  cleanups.set(host, [])
  const shadow = host.shadowRoot ?? host.attachShadow({ mode: 'open' })
  const again = () => renderInto(host, def, spec, onPrompt, problem, tools)
  const box = document.createElement('div')
  let html: string
  let params: Record<string, unknown> = {}
  if (!def) html = `<div class="hw-err">widget "${esc(spec.id)}": ${esc(problem ?? 'no encontrado')}</div>`
  else {
    const r = resolveParams(def, spec.params)
    params = r.params
    const errors = r.errors
    html = errors.length ? `<div class="hw-err">widget "${esc(def.id)}": ${esc(errors.join('; '))}</div>` : fill(def.template, params)
  }
  const tpl = document.createElement('template')
  tpl.innerHTML = html
  const scripts = [...tpl.content.querySelectorAll('script')].map((sc) => sc.textContent ?? '')
  sanitize(tpl.content)
  box.append(tpl.content)
  box.addEventListener('click', (e) => {
    const t = (e.target as Element).closest?.('[data-prompt]')
    if (t) onPrompt(t.getAttribute('data-prompt') ?? '')
  })
  const style = document.createElement('style')
  style.textContent = BASE_CSS
  if (def && scripts.length && def.scope !== '_builtin') return runSandboxed(host, shadow, box.innerHTML, scripts, params, onPrompt, tools, def, again)
  shadow.replaceChildren(style, box)
  if (scripts.length) runNative(shadow, scripts, params, onPrompt, tools, (f) => cleanups.get(host)?.push(f))
}
