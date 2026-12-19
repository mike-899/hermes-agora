// Actualización de la app (escritorio y Android): el shell busca en GitHub Releases y la web muestra el aviso arriba del
// perfil, con progreso y «Reiniciar» al terminar. En el navegador no hace nada (siempre se ve la última web del Hub).
type Msg = { version?: string; progress?: number; error?: string }
const tauri = (globalThis as any).__TAURI_INTERNALS__ as { invoke?: (cmd: string, a?: object) => Promise<any> } | undefined
const android = (globalThis as any).HermesUpdater as { check(): void; install(): void; apply(): void } | undefined

class Updater {
  version = $state('')
  progress = $state(-2) // -2 sin empezar, -1 descargando sin tamaño, 0-100
  error = $state('')
  installable = $state(false) // escritorio: corre desde un AppImage sin instalar
  readonly native = !!(tauri?.invoke || android)
  get ready() { return this.progress >= 100 }

  init() {
    if (!this.native) return
    ;(window as any).agoraUpdate = (m: Msg) => {
      if (m.version) this.version = m.version
      if (typeof m.progress === 'number') this.progress = m.progress
      if (m.error) { this.error = m.error; this.progress = -2 }
    }
    this.check()
    if (!android && localStorage.getItem('agora-install-no') !== '1')
      tauri?.invoke?.('install_check').then((v) => (this.installable = !!v)).catch(() => {})
    setInterval(() => this.progress === -2 && this.check(), 60 * 60 * 1000) // no solo al abrir
  }

  check() {
    if (android) android.check()
    else tauri?.invoke?.('update_check').then((v) => v && (this.version = v)).catch(() => {})
  }

  async install() {
    this.error = ''
    this.progress = -1
    if (android) return android.install()
    try {
      await tauri!.invoke!('update_install')
      this.progress = 100
    } catch (e: any) {
      this.error = String(e?.message ?? e)
      this.progress = -2
    }
  }

  // Copia el AppImage a ~/.local/share/agora, lo agrega al menú de aplicaciones y reabre la app desde ahí.
  async installApp() {
    this.error = ''
    try { await tauri!.invoke!('install_app') } catch (e: any) { this.error = String(e?.message ?? e) }
  }

  skipInstall() {
    localStorage.setItem('agora-install-no', '1')
    this.installable = false
  }

  restart() {
    if (android) android.apply()
    else tauri?.invoke?.('update_restart')
  }
}

export const updater = new Updater()
