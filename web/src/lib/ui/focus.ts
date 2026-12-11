// Diálogos: foco inicial, Tab que no sale del nodo y devolución del foco al cerrar.
const SEL = 'a[href],button:not(:disabled),input:not(:disabled),select:not(:disabled),textarea:not(:disabled),[tabindex]:not([tabindex="-1"])'
export function trap(node: HTMLElement) {
  const prev = document.activeElement as HTMLElement | null
  const items = () => [...node.querySelectorAll<HTMLElement>(SEL)]
  node.tabIndex = -1
  ;(node.querySelector<HTMLElement>('input,textarea,select') ?? items()[0] ?? node).focus()
  const onkey = (e: KeyboardEvent) => {
    if (e.key !== 'Tab') return
    const l = items(), a = document.activeElement
    if (!l.length) return e.preventDefault()
    if (e.shiftKey && (a === l[0] || a === node)) (e.preventDefault(), l.at(-1)!.focus())
    else if (!e.shiftKey && a === l.at(-1)) (e.preventDefault(), l[0].focus())
  }
  node.addEventListener('keydown', onkey)
  return { destroy() { node.removeEventListener('keydown', onkey); prev?.focus?.() } }
}
