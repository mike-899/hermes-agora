// Reemplazo de confirm()/alert() nativos (el shell los bloquea o los muestra como popup del sistema).
class Dialog {
  msg = $state('')
  ask = $state(false)
  #done: ((ok: boolean) => void) | null = null

  confirm(msg: string) {
    return this.#open(msg, true)
  }
  alert(msg: string) {
    return this.#open(msg, false).then(() => {})
  }
  #open(msg: string, ask: boolean) {
    this.msg = msg
    this.ask = ask
    return new Promise<boolean>((r) => (this.#done = r))
  }
  close(ok: boolean) {
    this.msg = ''
    this.#done?.(ok)
    this.#done = null
  }
}
export const dialog = new Dialog()
