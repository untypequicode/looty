package io.github.untypequicode.looty.call

import android.Manifest
import android.annotation.SuppressLint
import android.app.PendingIntent
import android.app.PictureInPictureParams
import android.app.RemoteAction
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.content.res.Configuration
import android.graphics.Color
import android.graphics.drawable.Icon
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.util.Rational
import android.view.View
import android.view.ViewGroup
import android.view.WindowManager
import android.webkit.PermissionRequest
import android.webkit.WebChromeClient
import android.webkit.WebResourceError
import android.webkit.WebResourceRequest
import android.webkit.WebSettings
import android.webkit.WebView
import android.webkit.WebViewClient
import android.widget.FrameLayout
import android.widget.Toast
import androidx.activity.ComponentActivity
import androidx.activity.OnBackPressedCallback
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContracts
import androidx.core.view.ViewCompat
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsCompat
import androidx.webkit.WebViewCompat
import androidx.webkit.WebViewFeature
import io.github.untypequicode.looty.BuildConfig
import io.github.untypequicode.looty.Config
import io.github.untypequicode.looty.MainActivity
import io.github.untypequicode.looty.R
import io.github.untypequicode.looty.WebActivity
import io.github.untypequicode.looty.ui.ResolvedColors
import org.json.JSONObject

/**
 * Écran d'appel (ADR 0019) : ouvert depuis les écrans natifs, il n'affiche que l'appel. Le moteur d'appel est celui du web,
 * dans une page qui ne contient rien d'autre. L'écran a sa propre tâche : « Réduire », le retour et le geste d'accueil le
 * mettent en petite fenêtre flottante (image dans l'image) et l'application reste utilisable. L'appel ne s'arrête que quand
 * on raccroche ; sans fenêtre flottante, la notification y ramène.
 */
class CallActivity : ComponentActivity() {
    companion object {
        private const val EXTRA_WS = "ws"
        private const val EXTRA_KIND = "kind"
        private const val EXTRA_ID = "id"
        private const val EXTRA_TITLE = "title"

        /** Appel affiché par l'écran d'appel vivant, sinon null. */
        @Volatile var current: CallLink? = null
            private set

        /** Rejoint la salle, ou revient à l'appel s'il s'y trouve déjà. */
        fun open(ctx: Context, link: CallLink) {
            if (!link.valid) return
            ctx.startActivity(intent(ctx, link))
        }

        fun intent(ctx: Context, link: CallLink): Intent = Intent(ctx, CallActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
            .putExtra(EXTRA_WS, link.ws).putExtra(EXTRA_KIND, link.kind).putExtra(EXTRA_ID, link.id).putExtra(EXTRA_TITLE, link.title)
    }

    private val main = Handler(Looper.getMainLooper())
    private lateinit var server: String
    private lateinit var root: FrameLayout
    private lateinit var web: WebView
    private var active = false
    private var muted = false
    private var mediaRequest: PermissionRequest? = null
    private var mediaNeed: CallPolicy.Need? = null
    private var customView: View? = null
    private var customViewCallback: WebChromeClient.CustomViewCallback? = null

    private val mediaPermissions = registerForActivityResult(ActivityResultContracts.RequestMultiplePermissions()) {
        val (req, need) = mediaRequest to mediaNeed
        mediaRequest = null
        mediaNeed = null
        if (req != null && need != null) answerMedia(req, need)
    }

    /** Notification d'appel (micro, raccrocher, y revenir) : demandée une fois par appel tant qu'elle manque (le système cesse après deux refus). */
    private val notifications = registerForActivityResult(ActivityResultContracts.RequestPermission()) { ok ->
        if (ok && active) CallService.refresh(this)
    }

    private var asked = false

    private fun askNotifications() {
        if (Build.VERSION.SDK_INT < 33 || granted(Manifest.permission.POST_NOTIFICATIONS)) return
        if (asked) return
        asked = true
        notifications.launch(Manifest.permission.POST_NOTIFICATIONS)
    }

    private fun linkOf(i: Intent?): CallLink? = i?.let {
        CallLink(it.getStringExtra(EXTRA_WS).orEmpty(), it.getStringExtra(EXTRA_KIND).orEmpty(), it.getStringExtra(EXTRA_ID).orEmpty(), it.getStringExtra(EXTRA_TITLE).orEmpty())
    }?.takeIf { it.valid }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val link = linkOf(intent)
        server = Config.server(this).orEmpty()
        if (server.isEmpty() || link == null) { finishAndRemoveTask(); return }
        enableEdgeToEdge()
        if (Build.VERSION.SDK_INT >= 29) window.isNavigationBarContrastEnforced = false
        window.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
        root = FrameLayout(this)
        web = WebView(this)
        root.addView(web, FrameLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT))
        setContentView(root)
        ViewCompat.setOnApplyWindowInsetsListener(root) { v, insets ->
            val bars = insets.getInsets(WindowInsetsCompat.Type.systemBars() or WindowInsetsCompat.Type.displayCutout())
            if (isInPictureInPictureMode) v.setPadding(0, 0, 0, 0) else v.setPadding(bars.left, bars.top, bars.right, bars.bottom)
            WindowInsetsCompat.CONSUMED
        }
        applyTheme()
        setupWebView()
        onBackPressedDispatcher.addCallback(this, object : OnBackPressedCallback(true) {
            override fun handleOnBackPressed() {
                if (customView != null) web.webChromeClient?.onHideCustomView()
                else if (active) minimize() else finishAndRemoveTask()
            }
        })
        load(link)
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        val link = linkOf(intent) ?: return
        // Déjà dans cette salle : on revient juste à l'écran. Une autre salle remplace l'appel (la page quitte la première).
        if (link.sameRoom(current)) return
        setIntent(intent)
        load(link)
    }

    private fun load(link: CallLink) {
        current = link
        web.loadUrl(server + link.pathWithTitle)
    }

    override fun onDestroy() {
        if (isFinishing || !isChangingConfigurations) endCall()
        if (::web.isInitialized) { root.removeView(web); web.destroy() }
        super.onDestroy()
    }

    private fun endCall() {
        active = false
        current = null
        CallService.onHangup = null
        CallService.onMute = null
        CallService.stop(this)
    }

    // ---------------------------------------------------------------------
    // Fenêtre flottante
    // ---------------------------------------------------------------------

    private val canFloat: Boolean get() = packageManager.hasSystemFeature(PackageManager.FEATURE_PICTURE_IN_PICTURE)

    /** 16:9, avec micro et raccrocher ; sur Android 12+ le geste d'accueil y passe tout seul pendant un appel. */
    private fun floatParams(): PictureInPictureParams = PictureInPictureParams.Builder().apply {
        setAspectRatio(Rational(16, 9))
        fun action(icon: Int, label: Int, intent: PendingIntent) = getString(label).let { RemoteAction(Icon.createWithResource(this@CallActivity, icon), it, it, intent) }
        setActions(listOf(
            action(if (muted) R.drawable.ic_call_mic_off else R.drawable.ic_call_mic, if (muted) R.string.call_unmute else R.string.call_mute, CallService.muteIntent(this@CallActivity)),
            action(R.drawable.ic_call_end, R.string.call_hangup, CallService.hangupIntent(this@CallActivity)),
        ))
        if (Build.VERSION.SDK_INT >= 31) { setAutoEnterEnabled(active); setSeamlessResizeEnabled(false) }
    }.build()

    private fun float(): Boolean = canFloat && runCatching { enterPictureInPictureMode(floatParams()) }.getOrDefault(false)

    /** Rend la main à l'application, l'appel dans une petite fenêtre (ou dans la notification si l'appareil n'en a pas). */
    private fun minimize() {
        float()
        startActivity(Intent(this, MainActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_SINGLE_TOP))
    }

    override fun onUserLeaveHint() {
        super.onUserLeaveHint()
        // Android 12+ : setAutoEnterEnabled s'en charge.
        // Une demande de permission passe aussi par ici : l'appel ne doit pas se réduire à ce moment-là.
        if (active && mediaRequest == null && Build.VERSION.SDK_INT < 31 && !isInPictureInPictureMode) float()
    }

    override fun onPictureInPictureModeChanged(inPip: Boolean, newConfig: Configuration) {
        super.onPictureInPictureModeChanged(inPip, newConfig)
        ViewCompat.requestApplyInsets(root)
    }

    // ---------------------------------------------------------------------
    // Page
    // ---------------------------------------------------------------------

    private fun applyTheme() {
        val dark = ResolvedColors.dark(this)
        root.setBackgroundColor(ResolvedColors.palette(this, dark).bg.toInt())
        setBars(dark)
    }

    private fun setBars(dark: Boolean) = WindowCompat.getInsetsController(window, root).run {
        isAppearanceLightStatusBars = !dark
        isAppearanceLightNavigationBars = !dark
    }

    @SuppressLint("SetJavaScriptEnabled")
    private fun setupWebView() {
        WebView.setWebContentsDebuggingEnabled(BuildConfig.DEBUG)
        web.settings.apply {
            javaScriptEnabled = true
            domStorageEnabled = true
            allowFileAccess = false
            allowContentAccess = false
            // L'écran s'ouvre pour appeler : le son et la vidéo des autres partent sans second appui.
            mediaPlaybackRequiresUserGesture = false
            mixedContentMode = WebSettings.MIXED_CONTENT_NEVER_ALLOW
            userAgentString = "$userAgentString LootyAndroid/${BuildConfig.VERSION_NAME}"
        }
        web.setBackgroundColor(Color.TRANSPARENT)
        if (WebViewFeature.isFeatureSupported(WebViewFeature.WEB_MESSAGE_LISTENER)) {
            WebViewCompat.addWebMessageListener(web, "LootyApp", setOf(server)) { _, msg, _, isMainFrame, _ -> if (isMainFrame) onPageMessage(msg.data ?: "") }
        }
        if (WebViewFeature.isFeatureSupported(WebViewFeature.DOCUMENT_START_SCRIPT)) {
            WebViewCompat.addDocumentStartJavaScript(web, PAGE_SCRIPT, setOf(server))
        }
        web.webViewClient = object : WebViewClient() {
            override fun shouldOverrideUrlLoading(view: WebView, request: WebResourceRequest): Boolean {
                if (!request.isForMainFrame) return false
                val here = CallPolicy.sameOrigin(server, request.url.toString()) && CallLink.isCallPath(request.url.path)
                return !here
            }

            override fun doUpdateVisitedHistory(view: WebView, url: String?, isReload: Boolean) {
                // Session expirée : la page part vers la connexion, qui se fait dans l'écran web.
                val u = url?.let(Uri::parse) ?: return
                if (u.path == "/login" && CallPolicy.sameOrigin(server, u.toString())) {
                    WebActivity.open(this@CallActivity, "/login")
                    finishAndRemoveTask()
                }
            }

            override fun onReceivedError(view: WebView, request: WebResourceRequest, error: WebResourceError) {
                if (request.isForMainFrame) failed()
            }
        }
        web.webChromeClient = object : WebChromeClient() {
            override fun onPermissionRequest(request: PermissionRequest) {
                val need = CallPolicy.need(server, request.origin.toString(), request.resources)
                if (need == null) { request.deny(); return }
                mediaRequest?.deny()
                val missing = CallPolicy.missing(need, granted(Manifest.permission.RECORD_AUDIO), granted(Manifest.permission.CAMERA))
                if (missing.isEmpty()) { answerMedia(request, need); return }
                mediaRequest = request
                mediaNeed = need
                mediaPermissions.launch(missing.toTypedArray())
            }

            override fun onPermissionRequestCanceled(request: PermissionRequest) {
                if (mediaRequest == request) { mediaRequest = null; mediaNeed = null }
            }

            override fun onShowCustomView(view: View, callback: CustomViewCallback) {
                if (customView != null) { callback.onCustomViewHidden(); return }
                customView = view
                customViewCallback = callback
                root.addView(view, FrameLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT))
                web.visibility = View.GONE
            }

            override fun onHideCustomView() {
                root.removeView(customView ?: return)
                customView = null
                web.visibility = View.VISIBLE
                customViewCallback?.onCustomViewHidden()
                customViewCallback = null
            }
        }
    }

    private fun failed() {
        Toast.makeText(this, R.string.call_failed, Toast.LENGTH_LONG).show()
        finishAndRemoveTask()
    }

    private fun granted(p: String) = checkSelfPermission(p) == PackageManager.PERMISSION_GRANTED

    private fun answerMedia(request: PermissionRequest, need: CallPolicy.Need) {
        val ok = CallPolicy.grant(need, granted(Manifest.permission.RECORD_AUDIO), granted(Manifest.permission.CAMERA))
        if (ok.isEmpty()) request.deny() else request.grant(ok)
    }

    private fun event(name: String) { main.post { web.evaluateJavascript("window.dispatchEvent(new CustomEvent('$name'))", null) } }

    private fun onPageMessage(raw: String) {
        val m = runCatching { JSONObject(raw) }.getOrNull() ?: return
        when (m.optString("type")) {
            "call" -> onCall(m)
            "callMinimize" -> minimize()
            "callClosed" -> finishAndRemoveTask()
            "theme" -> setBars(m.optBoolean("dark"))
        }
    }

    private fun onCall(m: JSONObject) {
        active = m.optBoolean("active")
        muted = m.optBoolean("muted")
        if (active) {
            CallService.onHangup = { event("looty:call-hangup") }
            CallService.onMute = { event("looty:call-mute") }
            CallService.start(this, m.optString("title"), Uri.parse(server).host.orEmpty(), m.optBoolean("video"), muted)
            if (CallService.running) askNotifications()
        } else {
            CallService.stop(this)
        }
        if (canFloat) runCatching { setPictureInPictureParams(floatParams()) }
    }
}

/** Repères lus par la page : application Android, sans partage d'écran (getDisplayMedia absent de la WebView). */
private const val PAGE_SCRIPT = """
(() => {
  window.__lootyNative = true;
  window.__lootyCaps = { screenShare: false, calls: true };
  if (!window.LootyApp) return;
  const theme = () => LootyApp.postMessage(JSON.stringify({ type: 'theme', dark: document.documentElement.classList.contains('dark') }));
  new MutationObserver(theme).observe(document.documentElement, { attributes: true, attributeFilter: ['class'] });
  document.addEventListener('DOMContentLoaded', theme);
})();
"""
