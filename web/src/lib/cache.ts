// Caché local de conversaciones en IndexedDB: abrir un chat pinta al instante y luego se reconcilia con el Hub.
const DB = 'hermes-cache'
const STORE = 'chats'
const MAX = 200 // mensajes por chat

let dbp: Promise<IDBDatabase> | undefined
const open = () =>
  (dbp ??= new Promise((res, rej) => {
    const r = indexedDB.open(DB, 1)
    r.onupgradeneeded = () => r.result.createObjectStore(STORE)
    r.onsuccess = () => res(r.result)
    r.onerror = () => rej(r.error)
  }))

async function tx<T>(mode: IDBTransactionMode, f: (s: IDBObjectStore) => IDBRequest<T>): Promise<T> {
  const db = await open()
  return new Promise((res, rej) => {
    const r = f(db.transaction(STORE, mode).objectStore(STORE))
    r.onsuccess = () => res(r.result)
    r.onerror = () => rej(r.error)
  })
}

export const trim = <T>(items: T[]) => items.slice(-MAX)

export async function cacheGet<T>(sid: string): Promise<T[]> {
  try { return ((await tx('readonly', (s) => s.get(sid))) as T[] | undefined) ?? [] } catch { return [] }
}

export async function cachePut<T>(sid: string, items: T[]) {
  try { await tx('readwrite', (s) => s.put(JSON.parse(JSON.stringify(trim(items))), sid)) } catch {}
}

export async function cacheDel(sid: string) {
  try { await tx('readwrite', (s) => s.delete(sid)) } catch {}
}
