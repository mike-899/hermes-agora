// SDK falso para probar plugin.js fuera de Desktop: mismos nombres que exporta @hermes/plugin-sdk.
import React from 'react'
const h = React.createElement
const atom = v => ({ get: () => v })
const comp = tag => ({ children, ...p }) => h(tag, { 'data-c': tag }, children)
export const Badge = comp('badge'), Button = comp('button'), Input = () => h('input')
export const EmptyState = ({ title, description }) => h('div', null, `${title}: ${description}`)
export const PALETTE_AREA = 'palette', STATUSBAR_AREAS = { left: 'statusBar.left', right: 'statusBar.right' }
export const calls = { notify: [], workspace: [], invalidated: 0 }
export const host = {
  state: { focusedStoredSessionId: atom('s1'), cwd: atom('/repo/inari'), profile: atom('alice') },
  notify: m => calls.notify.push(m), notifyError: () => {},
  openWorkspace: (id, o) => { calls.workspace.push(id); o.render(); return () => {} }
}
export const queryClient = { invalidateQueries: () => { calls.invalidated++ } }
export const relativeTime = ms => `t${typeof ms}`
export const useValue = a => a.get()
export const useQuery = ({ queryKey }) => { globalThis.__lastKey = queryKey; return globalThis.__query }
export const useMutation = () => ({ mutate: () => {}, isPending: false, data: null })
