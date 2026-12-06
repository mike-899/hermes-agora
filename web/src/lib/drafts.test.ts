import { describe, expect, it } from 'vitest'
import { loadDraft, saveDraft } from './drafts'

const mem = () => {
  const m = new Map<string, string>()
  return { getItem: (k: string) => m.get(k) ?? null, setItem: (k: string, v: string) => void m.set(k, v), removeItem: (k: string) => void m.delete(k) }
}

describe('borradores por chat', () => {
  it('cada chat conserva el suyo', () => {
    const st = mem()
    saveDraft('c1', 'uno', [], st)
    expect(loadDraft('c2', st)).toEqual({ text: '', atts: [] })
    saveDraft('c2', 'dos', [{ n: 1, kind: 'img', name: 'a.png', path: '/p/a.png', thumb: 'blob:x' }, { n: 2, kind: 'img', name: 'b', path: '' }], st)
    expect(loadDraft('c1', st).text).toBe('uno')
    expect(loadDraft('c2', st)).toEqual({ text: 'dos', atts: [{ n: 1, kind: 'img', name: 'a.png', path: '/p/a.png' }] })
  })
  it('vacío borra y JSON roto no explota', () => {
    const st = mem()
    saveDraft('c1', 'x', [], st)
    saveDraft('c1', '', [], st)
    expect(st.getItem('hermes-draft-c1')).toBeNull()
    st.setItem('hermes-draft-c3', '{roto')
    expect(loadDraft('c3', st).text).toBe('')
  })
})
