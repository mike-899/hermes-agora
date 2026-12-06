// Subida y descarga de archivos contra el Hub (POST /upload, GET /download). Auth por cabecera, nunca en la URL.
import { hub } from './hub.svelte'

export type Attachment = { n: number; kind: 'img' | 'file'; name: string; path: string; thumb?: string }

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

/** Numera el próximo adjunto de su clase dentro del borrador. */
export const nextN = (atts: Attachment[], kind: Attachment['kind']) => atts.filter((a) => a.kind === kind).reduce((m, a) => Math.max(m, a.n), 0) + 1

/** Texto final: el borrador + una línea `img1: /ruta` por cada adjunto ya subido (el texto no lleva marcas). */
export function compose(text: string, atts: Attachment[]): string {
  const ok = atts.filter((a) => a.path)
  return ok.length ? `${text.trimEnd()}\n\n${ok.map((a) => `${a.kind}${a.n}: ${a.path}`).join('\n')}`.trim() : text
}

/** Inversa de compose para mostrar un mensaje enviado: separa las líneas `imgN:`/`fileN:` finales del texto. */
export function splitAtts(text: string): { text: string; atts: { kind: 'img' | 'file'; path: string }[] } {
  const lines = text.split('\n')
  const atts: { kind: 'img' | 'file'; path: string }[] = []
  while (lines.length) {
    const m = lines[lines.length - 1].match(/^(img|file)\d+: (\/.+)$/)
    if (!m) break
    atts.unshift({ kind: m[1] as 'img' | 'file', path: m[2] })
    lines.pop()
  }
  return atts.length ? { text: lines.join('\n').trimEnd(), atts } : { text, atts }
}

const blobs = new Map<string, Promise<string>>()
/** URL local (blob) de un archivo del servidor, con auth por cabecera; cacheada por ruta. */
export function blobUrl(path: string): Promise<string> {
  let p = blobs.get(path)
  if (!p) {
    p = fetch(`/download?${new URLSearchParams({ path })}`, { headers: auth() }).then(check).then((r) => r.blob()).then((b) => URL.createObjectURL(b))
    p.catch(() => blobs.delete(path))
    blobs.set(path, p)
  }
  return p
}
