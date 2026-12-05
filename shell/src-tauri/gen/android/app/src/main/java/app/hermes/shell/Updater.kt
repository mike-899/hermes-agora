package app.hermes.shell

import android.app.Activity
import android.app.AlertDialog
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
// firmado con otra clave. shortcut: pregunta al arrancar, sin barra de progreso; la instalación la confirma el usuario (Android no permite silenciosa).
private const val BASE = "https://github.com/mike-899/hermes-agora/releases/latest/download/"

class Updater(private val act: Activity, private val web: WebView) {
  @JavascriptInterface
  fun check() = act.runOnUiThread {
    val u = Uri.parse(web.url ?: return@runOnUiThread)
    if (u.scheme !in listOf("http", "https") || u.host == "tauri.localhost") return@runOnUiThread
    Thread { runCatching { run(BASE) } }.start()
  }

  private fun get(url: String) = (URL(url).openConnection() as HttpURLConnection).apply { connectTimeout = 10000; readTimeout = 30000 }

  private fun run(base: String) {
    val m = JSONObject(get(base + "android.json").inputStream.use { it.readBytes().decodeToString() })
    val apk = m.getString("apk")
    if (apk.contains('/') || apk.contains("..")) return
    val have = act.packageManager.getPackageInfo(act.packageName, 0).longVersionCode
    if (m.getLong("versionCode") <= have) return
    act.runOnUiThread {
      AlertDialog.Builder(act).setTitle("Hermes: actualización").setMessage("Hay una versión nueva (${m.optString("version")}). ¿Descargar e instalar?")
        .setPositiveButton("Actualizar") { _, _ -> Thread { runCatching { install(base + apk, m.getString("sha256")) } }.start() }
        .setNegativeButton("Luego", null).show()
    }
  }

  private fun install(url: String, sha: String) {
    val dir = File(act.cacheDir, "updates").apply { mkdirs() }
    val f = File(dir, "update.apk")
    val md = MessageDigest.getInstance("SHA-256")
    get(url).inputStream.use { i -> f.outputStream().use { o -> val b = ByteArray(65536); while (true) { val n = i.read(b); if (n < 0) break; md.update(b, 0, n); o.write(b, 0, n) } } }
    if (md.digest().joinToString("") { "%02x".format(it) } != sha.lowercase()) { f.delete(); return }
    act.runOnUiThread {
      if (!act.packageManager.canRequestPackageInstalls()) {
        // Primera vez: el usuario concede "instalar apps desconocidas" a Hermes y vuelve a intentarlo al próximo arranque.
        act.startActivity(Intent(Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES, Uri.parse("package:${act.packageName}")))
        return@runOnUiThread
      }
      val uri = FileProvider.getUriForFile(act, "${act.packageName}.fileprovider", f)
      act.startActivity(Intent(Intent.ACTION_VIEW).setDataAndType(uri, "application/vnd.android.package-archive").addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_ACTIVITY_NEW_TASK))
    }
  }
}
