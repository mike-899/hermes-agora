// Fallback para navegadores sin `field-sizing: content` (Firefox): el textarea crece con su contenido.
export function autogrow(el: HTMLTextAreaElement, _value?: string) {
  if (CSS.supports('field-sizing', 'content')) return
  const fit = () => {
    el.style.height = 'auto'
    el.style.height = el.scrollHeight + 'px'
  }
  el.addEventListener('input', fit)
  fit()
  return { update: fit, destroy: () => el.removeEventListener('input', fit) }
}
