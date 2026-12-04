// Bindings del layout de una vista: "$state.a.b" y "$item.x" se reemplazan por valores (FASE8.md).
export type Node = { type?: string; [k: string]: unknown }

function get(root: unknown, path: string): unknown {
  let cur: any = root
  for (const s of path.split('.').filter(Boolean)) {
    if (cur == null) return undefined
    cur = cur[s]
  }
  return cur
}

/** Resuelve un valor: un string "$state.x"/"$item.x" completo devuelve el valor tal cual (puede ser lista u objeto). */
export function resolve(v: unknown, state: unknown, item?: unknown): unknown {
  if (typeof v === 'string') {
    if (v === '$item') return item
    if (v.startsWith('$state.')) return get(state, v.slice(7))
    if (v.startsWith('$item.')) return get(item, v.slice(6))
    return v
  }
  if (Array.isArray(v)) return v.map((x) => resolve(x, state, item))
  if (v && typeof v === 'object') {
    // Los hijos se resuelven al dibujarse (un `each` necesita su propio $item).
    const out: Record<string, unknown> = {}
    for (const [k, x] of Object.entries(v)) out[k] = k === 'children' || k === 'node' || k === 'tabs' ? x : resolve(x, state, item)
    return out
  }
  return v
}

export const text = (v: unknown): string => (v == null ? '' : typeof v === 'object' ? JSON.stringify(v) : String(v))

export const nodes = (v: unknown): Node[] => (Array.isArray(v) ? v : v && typeof v === 'object' ? [v as Node] : [])
