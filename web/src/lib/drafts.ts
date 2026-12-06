// Borradores por chat (texto + adjuntos ya subidos) en localStorage, por id de chat.
import type { Attachment } from './files'

export type Draft = { text: string; atts: Attachment[] }
const key = (sid: string) => `hermes-draft-${sid}`

export function loadDraft(sid: string, st: Pick<Storage, 'getItem'> = localStorage): Draft {
  try {
    const d = JSON.parse(st.getItem(key(sid)) ?? '')
    return { text: String(d.text ?? ''), atts: Array.isArray(d.atts) ? d.atts : [] }
  } catch {
    return { text: '', atts: [] }
  }
}

/** Guarda el borrador (sin adjuntos en subida ni miniaturas locales); vacío = lo borra. */
export function saveDraft(sid: string, text: string, atts: Attachment[], st: Pick<Storage, 'setItem' | 'removeItem'> = localStorage) {
  try {
    const ok = atts.filter((a) => a.path).map(({ n, kind, name, path }) => ({ n, kind, name, path }))
    if (!text && !ok.length) st.removeItem(key(sid))
    else st.setItem(key(sid), JSON.stringify({ text, atts: ok }))
  } catch {}
}
