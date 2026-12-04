// Subida y descarga de archivos contra el Hub (POST /upload, GET /download). Auth por cabecera, nunca en la URL.
import { hub } from './hub.svelte'

export type Attachment = { n: number; kind: 'img' | 'file'; name: string; path: string }

const auth = () => ({ Authorization: `Bearer ${hub.token}` })

async function check(r: Response) {
  if (r.ok) return r
  const e = await r.json().catch(() => null)
  throw new Error(e?.error ?? `error ${r.status}`)
}

/** Sube `file` a <proyecto>/dump/<dispositivo>/ y devuelve la ruta en el servidor. */
export async function upload(project: string, file: File): Promise<string> {
  const q = new URLSearchParams({ project, name: file.name || 'archivo' })
  const r = await check(await fetch(`/upload?${q}`, { method: 'POST', headers: auth(), body: file }))
  return (await r.json()).path
}

export async function download(path: string) {
  const r = await check(await fetch(`/download?${new URLSearchParams({ path })}`, { headers: auth() }))
  const url = URL.createObjectURL(await r.blob())
  const a = Object.assign(document.createElement('a'), { href: url, download: path.split('/').pop() || 'archivo' })
  document.body.append(a)
  a.click()
  a.remove()
  setTimeout(() => URL.revokeObjectURL(url), 10_000)
}

const tag = (a: Pick<Attachment, 'kind' | 'n'>) => `${a.kind} ${a.n}`

/** Referencia que se inserta en el texto: [img 1]. */
export const token = (a: Pick<Attachment, 'kind' | 'n'>) => `[${tag(a)}]`

/** Numera el próximo adjunto de su clase dentro del borrador. */
export const nextN = (atts: Attachment[], kind: Attachment['kind']) => atts.filter((a) => a.kind === kind).reduce((m, a) => Math.max(m, a.n), 0) + 1

/** Texto final: el borrador + una línea `img1: /ruta` por cada referencia que sigue en el texto. */
export function compose(text: string, atts: Attachment[]): string {
  const used = atts.filter((a) => text.includes(token(a)))
  return used.length ? `${text.trimEnd()}\n\n${used.map((a) => `${a.kind}${a.n}: ${a.path}`).join('\n')}` : text
}
