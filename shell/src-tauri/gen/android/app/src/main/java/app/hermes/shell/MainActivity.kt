package app.hermes.shell

import android.os.Bundle
import android.webkit.JavascriptInterface
import android.webkit.WebView
import androidx.activity.enableEdgeToEdge
import androidx.core.view.ViewCompat
import androidx.core.view.WindowInsetsCompat
import com.google.mlkit.vision.codescanner.GmsBarcodeScanning
import org.json.JSONObject

class MainActivity : TauriActivity() {
  override fun onCreate(savedInstanceState: Bundle?) {
    enableEdgeToEdge()
    super.onCreate(savedInstanceState)
    // Edge-to-edge (API 35): el WebView no recibe insets en env(); se los damos como padding a la raíz (barras + teclado).
    ViewCompat.setOnApplyWindowInsetsListener(findViewById(android.R.id.content)) { v, w ->
      val i = w.getInsets(WindowInsetsCompat.Type.systemBars() or WindowInsetsCompat.Type.ime() or WindowInsetsCompat.Type.displayCutout())
      v.setPadding(i.left, i.top, i.right, i.bottom)
      WindowInsetsCompat.CONSUMED
    }
  }

  override fun onWebViewCreate(webView: WebView) {
    webView.addJavascriptInterface(Updater(this, webView), "HermesUpdater")
    webView.addJavascriptInterface(Native(webView), "HermesNative")
  }

  // Guardado durable (dirección y token) y escáner de QR. shortcut: expuesto a cualquier página que cargue el WebView, que ya es el Hub elegido por el usuario.
  inner class Native(private val web: WebView) {
    private val prefs = getSharedPreferences("hermes", MODE_PRIVATE)

    @JavascriptInterface fun get(k: String): String = prefs.getString(k, "") ?: ""

    @JavascriptInterface fun set(k: String, v: String) = prefs.edit().putString(k, v).apply()

    // Google Code Scanner: sin permiso de cámara propio; necesita Google Play Services.
    @JavascriptInterface fun scan() = runOnUiThread {
      GmsBarcodeScanning.getClient(this@MainActivity).startScan().addOnSuccessListener { b ->
        web.evaluateJavascript("window.onScan&&window.onScan(${JSONObject.quote(b.rawValue ?: "")})", null)
      }
    }
  }
}
