// Reemplazo de confirm()/alert()/prompt() nativos (el shell los bloquea o los muestra como popup del sistema).
class Dialog {
  msg = $state('')
  ask = $state(false)
  /** null: sin campo de texto; string: prompt con ese valor. */
  input = $state<string | null>(null)
  #done: ((ok: boolean) => void) | null = null

  confirm(msg: string) {
    return this.#open(msg, true)
  }
  alert(msg: string) {
    return this.#open(msg, false).then(() => {})
  }
  /** Como prompt(): el texto escrito, o null si cancela. */
  async prompt(msg: string, value = ''): Promise<string | null> {
    this.input = value
    const ok = await this.#open(msg, true)
    const v = this.input
    this.input = null
    return ok ? v : null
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
