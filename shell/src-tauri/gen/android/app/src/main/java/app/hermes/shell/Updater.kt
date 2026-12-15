package app.hermes.shell

import android.app.Activity
import android.content.Intent
import android.net.Uri
import android.provider.Settings
import android.webkit.JavascriptInterface
import android.webkit.WebView
import androidx.core.content.FileProvider
import org.json.JSONObject
import java.io.File
import java.net.HttpURLConnection
import java.net.URL
import java.security.MessageDigest

// Autoactualización por APK propio. La página solo puede llamar a check() (sin argumentos): la base es fija (último release público de GitHub) y el APK
// solo puede ser un nombre de archivo de ese release, verificado con sha256; Android rechaza además cualquier APK
// firmado con otra clave. La instalación la confirma el usuario (Android no permite silenciosa).
private const val BASE = "https://github.com/mike-899/hermes-agora/releases/latest/download/"

class Updater(private val act: Activity, private val web: WebView) {
  @JavascriptInterface
  fun check() = act.runOnUiThread {
    val u = Uri.parse(web.url ?: return@runOnUiThread)
    if (u.scheme !in listOf("http", "https") || u.host == "tauri.localhost") return@runOnUiThread
    Thread { runCatching { run(BASE) } }.start()
  }

  private fun get(url: String) = (URL(url).openConnection() as HttpURLConnection).apply { connectTimeout = 10000; readTimeout = 30000 }

  private var pending: JSONObject? = null
  private var apkFile: File? = null
  private fun js(x: String) = act.runOnUiThread { web.evaluateJavascript("window.agoraUpdate&&window.agoraUpdate($x)", null) }

  private fun run(base: String) {
    val m = JSONObject(get(base + "android.json").inputStream.use { it.readBytes().decodeToString() })
    val apk = m.getString("apk")
    if (apk.contains('/') || apk.contains("..")) return
    val have = act.packageManager.getPackageInfo(act.packageName, 0).longVersionCode
    if (m.getLong("versionCode") <= have) return
    pending = m
    js("{version:${JSONObject.quote(m.optString("version"))}}")
  }

  // Descarga con progreso; la UI (aviso arriba del perfil) es de la web.
  @JavascriptInterface
  fun install() {
    val m = pending ?: return
    Thread {
      runCatching { download(BASE + m.getString("apk"), m.getString("sha256")) }.onFailure { js("{error:${JSONObject.quote(it.message ?: "error")}}") }
    }.start()
  }

  private fun download(url: String, sha: String) {
    val dir = File(act.cacheDir, "updates").apply { mkdirs() }
    val f = File(dir, "update.apk")
    val md = MessageDigest.getInstance("SHA-256")
    val c = get(url)
    val total = c.contentLengthLong
    var got = 0L
    var last = -1L
    c.inputStream.use { i -> f.outputStream().use { o -> val b = ByteArray(65536); while (true) { val n = i.read(b); if (n < 0) break; md.update(b, 0, n); o.write(b, 0, n); got += n
      val p = if (total > 0) got * 100 / total else -1; if (p != last) { last = p; js("{progress:$p}") } } } }
    if (md.digest().joinToString("") { "%02x".format(it) } != sha.lowercase()) { f.delete(); throw Exception("el APK no coincide con su sha256") }
    apkFile = f
    js("{progress:100}")
  }

  // «Reiniciar»: abre el instalador de Android (la instalación la confirma el usuario).
  @JavascriptInterface
  fun apply() = act.runOnUiThread {
    val f = apkFile ?: return@runOnUiThread
    if (!act.packageManager.canRequestPackageInstalls()) {
      // Primera vez: el usuario concede "instalar apps desconocidas" a Agora y vuelve a tocar «Reiniciar».
      act.startActivity(Intent(Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES, Uri.parse("package:${act.packageName}")))
      return@runOnUiThread
    }
    val uri = FileProvider.getUriForFile(act, "${act.packageName}.fileprovider", f)
    act.startActivity(Intent(Intent.ACTION_VIEW).setDataAndType(uri, "application/vnd.android.package-archive").addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_ACTIVITY_NEW_TASK))
  }
}
