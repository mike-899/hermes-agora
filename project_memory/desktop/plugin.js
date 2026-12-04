// Mitad Desktop de project-memory. Archivo cargado sin compilar: sin JSX, solo estos tres imports.
// Muestra el proyecto activo de la sesión enfocada, deja vincularla a un proyecto, buscar en la memoria
// verificada y (perfiles admin) revisar la cola de propuestas. El backend está en ../dashboard/plugin_api.py.
import {
  Badge, Button, EmptyState, Input, PALETTE_AREA, STATUSBAR_AREAS,
  host, queryClient, relativeTime, useMutation, useQuery, useValue
} from '@hermes/plugin-sdk'
import { createElement, useState } from 'react'

const h = createElement
const KEY = ['project-memory']
let CTX = null // el ctx del register vigente; se limpia al desactivar

const muted = { color: 'var(--ui-text-tertiary)' }
const faint = { color: 'var(--ui-text-quaternary)' }
const section = { borderTop: '1px solid var(--ui-stroke-secondary)', paddingTop: 10 }

function useSession() {
  return {
    sessionId: useValue(host.state.focusedStoredSessionId) || '',
    cwd: useValue(host.state.cwd) || '',
    profile: useValue(host.state.profile) || ''
  }
}

function useSnapshot() {
  const { sessionId, cwd, profile } = useSession()
  const q = new URLSearchParams({ session_id: sessionId, cwd }).toString()
  const query = useQuery({
    queryKey: [...KEY, 'state', profile, sessionId, cwd],
    queryFn: () => CTX.rest(`/state?${q}`),
    refetchInterval: 20000 // respaldo: los eventos del backend refrescan antes
  })
  return { ...query, sessionId, cwd }
}

const refresh = () => queryClient.invalidateQueries({ queryKey: KEY })

function post(path, body) {
  return CTX.rest(path, { method: 'POST', body })
}

// --- barra de estado ------------------------------------------------------------------------
function StatusChip() {
  const { data } = useSnapshot()
  if (!data || !data.projects || data.projects.length === 0) return null
  const pending = data.is_admin ? data.pending.length : 0
  return h('button', {
    type: 'button',
    title: data.project ? `Memoria de proyecto: ${data.bank}` : 'Sin proyecto: solo memoria privada',
    className: 'px-1.5 text-[0.6875rem]',
    style: data.project ? { color: 'var(--ui-text-secondary)' } : faint,
    onClick: openPanel
  }, `◆ ${data.project || 'sin proyecto'}${pending ? ` · ${pending} pendiente${pending > 1 ? 's' : ''}` : ''}`)
}

// --- panel ----------------------------------------------------------------------------------
function ProjectSection({ data, sessionId }) {
  const bind = useMutation({
    mutationFn: project => post('/use', { session_id: sessionId, project }),
    onSuccess: r => { host.notify({ kind: 'success', message: r.message }); refresh() },
    onError: e => host.notifyError(e, 'No se pudo vincular el proyecto')
  })
  const origin = data.source === 'session' ? 'vinculado a esta sesión'
    : data.source === 'native' ? 'proyecto de Hermes'
    : data.source === 'marker' ? 'por .hermes/project.yaml' : ''
  return h('div', { className: 'flex flex-col gap-2' },
    h('div', { className: 'flex items-baseline gap-2' },
      h('span', { className: 'text-sm font-medium' }, data.project || 'Sin proyecto'),
      h('span', { className: 'text-xs', style: muted }, data.project ? `${data.bank} · ${origin}` : 'solo memoria privada')),
    data.blocked && h('div', { className: 'text-xs', style: muted },
      `Esta conversación está en el proyecto "${data.blocked}", pero el perfil ${data.profile} no lo tiene habilitado (settings.projects).`),
    !sessionId
      ? h('div', { className: 'text-xs', style: faint }, 'Abrí una conversación para vincularla a un proyecto.')
      : h('div', { className: 'flex flex-wrap gap-1' },
        ...data.projects.filter(p => p !== '*').map(p => h(Button, {
          key: p, size: 'xs', variant: p === data.project ? 'secondary' : 'outline',
          disabled: bind.isPending || (p === data.project && data.source === 'session'),
          onClick: () => bind.mutate(p)
        }, p)),
        data.source === 'session' && h(Button, {
          key: '__clear', size: 'xs', variant: 'ghost', disabled: bind.isPending, onClick: () => bind.mutate(null)
        }, 'Quitar'))
  )
}

function SearchSection({ sessionId, cwd }) {
  const [text, setText] = useState('')
  const search = useMutation({
    mutationFn: query => post('/recall', { session_id: sessionId, cwd, query }),
    onError: e => host.notifyError(e, 'La búsqueda falló')
  })
  const results = search.data ? search.data.results : null
  return h('div', { className: 'flex flex-col gap-2', style: section },
    h('div', { className: 'text-xs font-medium', style: muted }, 'Buscar en la memoria verificada'),
    h('form', {
      className: 'flex gap-1',
      onSubmit: e => { e.preventDefault(); if (text.trim()) search.mutate(text.trim()) }
    },
      h(Input, { value: text, placeholder: '¿Qué base de datos usamos?', onChange: e => setText(e.target.value) }),
      h(Button, { type: 'submit', size: 'sm', variant: 'secondary', disabled: search.isPending || !text.trim() }, 'Buscar')),
    results && (results.length === 0
      ? h('div', { className: 'text-xs', style: faint }, 'Sin resultados relevantes.')
      : h('ul', { className: 'flex flex-col gap-1.5' }, ...results.map((r, i) => h('li', { key: i, className: 'text-xs' },
        h('div', null, r.text),
        h('div', { style: faint }, `${r.kind || 'fact'} · autor ${r.author || '?'} · verificado por ${r.verified_by || '?'}`)))))
  )
}

function QueueRow({ row, isAdmin }) {
  const review = useMutation({
    mutationFn: decision => post('/review', { id: row.id, decision }),
    onSuccess: r => { host.notify({ kind: 'success', message: r.message }); refresh() },
    onError: e => { host.notifyError(e, `No se pudo revisar #${row.id}`); refresh() }
  })
  return h('li', { className: 'flex flex-col gap-1 text-xs' },
    h('div', { className: 'flex items-center gap-1.5' },
      h(Badge, { variant: 'outline' }, row.kind),
      h('span', { style: muted }, `#${row.id} · ${row.project} · ${row.author} · ${relativeTime(row.created_at * 1000)}`)),
    h('div', null, row.content),
    isAdmin && h('div', { className: 'flex gap-1' },
      h(Button, { size: 'xs', disabled: review.isPending, onClick: () => review.mutate('verify') }, 'Verificar'),
      h(Button, { size: 'xs', variant: 'outline', disabled: review.isPending, onClick: () => review.mutate('reject') }, 'Rechazar'))
  )
}

function QueueSection({ data }) {
  return h('div', { className: 'flex flex-col gap-2', style: section },
    h('div', { className: 'text-xs font-medium', style: muted },
      `Propuestas pendientes (${data.pending.length})${data.is_admin ? '' : ' · solo lectura'}`),
    data.pending.length === 0
      ? h('div', { className: 'text-xs', style: faint }, 'No hay propuestas esperando.')
      : h('ul', { className: 'flex flex-col gap-3' }, ...data.pending.map(r => h(QueueRow, { key: r.id, row: r, isAdmin: data.is_admin })))
  )
}

function Panel() {
  const { data, error, isLoading, sessionId, cwd } = useSnapshot()
  if (isLoading) return h('div', { className: 'p-3 text-xs', style: muted }, 'Cargando…')
  if (error || !data) {
    return h(EmptyState, {
      title: 'Backend no disponible',
      description: 'Habilitá el plugin project-memory en este perfil (plugins.enabled) y reiniciá el gateway.'
    })
  }
  if (data.projects.length === 0) {
    return h(EmptyState, {
      title: 'Sin proyectos',
      description: `El perfil ${data.profile} no tiene proyectos en plugins.entries.project-memory.settings.projects.`
    })
  }
  return h('div', { className: 'flex h-full flex-col gap-3 overflow-auto p-3 text-sm' },
    h('div', { className: 'flex items-center justify-between' },
      h('span', { className: 'font-medium' }, 'Memoria de proyecto'),
      h(Badge, { variant: 'outline' }, data.is_admin ? `${data.profile} · admin` : data.profile)),
    h(ProjectSection, { data, sessionId }),
    h(SearchSection, { sessionId, cwd }),
    h(QueueSection, { data })
  )
}

let closeWorkspace = null
function openPanel() {
  if (closeWorkspace) closeWorkspace()
  closeWorkspace = host.openWorkspace('project-memory', {
    title: 'Memoria de proyecto', render: () => h(Panel), onClose: () => { closeWorkspace = null }
  })
}

export default {
  id: 'project-memory',
  name: 'Memoria de proyecto',
  register(ctx) {
    CTX = ctx
    ctx.onDispose(() => { CTX = null; if (closeWorkspace) closeWorkspace() })
    ctx.registerMany([
      { id: 'pane', area: 'panes', title: 'proyecto', data: { placement: 'right', width: '320px' }, render: () => h(Panel) },
      { id: 'chip', area: STATUSBAR_AREAS.right, order: 125, render: () => h(StatusChip) },
      {
        id: 'open', area: PALETTE_AREA,
        data: { id: 'project-memory.open', label: 'Memoria de proyecto: abrir panel', keywords: ['proyecto', 'memoria', 'hindsight'], run: openPanel }
      }
    ])
    // El backend avisa cuando cambia la cola o una vinculación; el sondeo cada 20 s es el respaldo.
    ctx.onEvent('plugin.project-memory.queue.changed', ({ payload }) => {
      refresh()
      if (payload && payload.status === 'pending') {
        host.notify({ kind: 'info', message: `Nueva propuesta #${payload.id} en ${payload.project}` })
      }
    })
    ctx.onEvent('plugin.project-memory.binding.changed', refresh)
  }
}
