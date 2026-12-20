package com.bmigette.citizendeck;

import android.app.Activity;
import android.app.AlertDialog;
import android.content.Intent;
import android.content.SharedPreferences;
import android.graphics.Color;
import android.graphics.Typeface;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.os.Handler;
import android.os.Looper;
import android.text.InputType;
import android.util.TypedValue;
import android.view.Gravity;
import android.view.View;
import android.view.ViewGroup;
import android.view.WindowInsets;
import android.view.WindowInsetsController;
import android.view.WindowManager;
import android.view.inputmethod.EditorInfo;
import android.webkit.WebResourceError;
import android.webkit.WebResourceRequest;
import android.webkit.WebSettings;
import android.webkit.WebView;
import android.webkit.WebViewClient;
import android.widget.Button;
import android.widget.EditText;
import android.widget.FrameLayout;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.TextView;

import java.io.InputStream;
import java.net.HttpURLConnection;
import java.net.Inet4Address;
import java.net.InetAddress;
import java.net.InterfaceAddress;
import java.net.NetworkInterface;
import java.net.URL;
import java.util.ArrayList;
import java.util.Collections;
import java.util.List;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.atomic.AtomicReference;

/**
 * Full-screen window on the Citizen Deck page served by the PC on the local network.
 * The page itself handles pairing (6-digit code) and keeps its device token.
 */
public class MainActivity extends Activity {
    private static final int PORT = 47801;
    private static final String PREFS = "citizendeck";
    private static final String KEY_SERVER = "server";

    private static final int BG = Color.parseColor("#03080e");
    private static final int ACCENT = Color.parseColor("#5fd7ff");
    private static final int TEXT = Color.parseColor("#cfe8f5");
    private static final int DIM = Color.parseColor("#8fb2c6");
    private static final int AMBER = Color.parseColor("#f5a524");

    private final Handler main = new Handler(Looper.getMainLooper());
    private FrameLayout root;
    private WebView web;
    private String server;
    private boolean pageFailed;

    @Override
    protected void onCreate(Bundle state) {
        super.onCreate(state);
        getWindow().addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
        getWindow().setStatusBarColor(BG);
        getWindow().setNavigationBarColor(BG);
        root = new FrameLayout(this);
        root.setBackgroundColor(BG);
        setContentView(root);

        server = prefs().getString(KEY_SERVER, null);
        if (server == null) showSetup(null);
        else showWeb(server);
    }

    private SharedPreferences prefs() {
        return getSharedPreferences(PREFS, MODE_PRIVATE);
    }

    // ------------------------------------------------------------------ web view

    private void showWeb(String url) {
        hideSystemBars();
        root.removeAllViews();
        if (web == null) {
            web = new WebView(this);
            web.setBackgroundColor(BG);
            WebSettings s = web.getSettings();
            s.setJavaScriptEnabled(true);
            s.setDomStorageEnabled(true);
            s.setDatabaseEnabled(true);
            s.setMediaPlaybackRequiresUserGesture(false);
            s.setTextZoom(100);
            s.setCacheMode(WebSettings.LOAD_DEFAULT);
            s.setUserAgentString(s.getUserAgentString() + " CitizenDeckAndroid/0.2");
            web.setWebViewClient(new WebViewClient() {
                @Override
                public boolean shouldOverrideUrlLoading(WebView view, WebResourceRequest request) {
                    Uri target = request.getUrl();
                    Uri home = Uri.parse(server);
                    if (sameOrigin(target, home)) return false;
                    // Links elsewhere (GitHub, UEX…) open in the browser.
                    try {
                        startActivity(new Intent(Intent.ACTION_VIEW, target));
                    } catch (Exception ignored) {
                    }
                    return true;
                }

                @Override
                public void onReceivedError(WebView view, WebResourceRequest request, WebResourceError error) {
                    if (request.isForMainFrame()) {
                        pageFailed = true;
                        showSetup(getString(R.string.load_error, server));
                    }
                }
            });
        }
        root.addView(web, new FrameLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT));
        pageFailed = false;
        web.loadUrl(url);
    }

    private static boolean sameOrigin(Uri a, Uri b) {
        return a.getHost() != null && a.getHost().equalsIgnoreCase(b.getHost()) && a.getPort() == b.getPort()
                && String.valueOf(a.getScheme()).equalsIgnoreCase(String.valueOf(b.getScheme()));
    }

    private void hideSystemBars() {
        if (Build.VERSION.SDK_INT >= 30) {
            getWindow().setDecorFitsSystemWindows(false);
            WindowInsetsController c = getWindow().getInsetsController();
            if (c != null) {
                c.hide(WindowInsets.Type.systemBars());
                c.setSystemBarsBehavior(WindowInsetsController.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE);
            }
        } else {
            getWindow().getDecorView().setSystemUiVisibility(
                    View.SYSTEM_UI_FLAG_IMMERSIVE_STICKY
                            | View.SYSTEM_UI_FLAG_FULLSCREEN
                            | View.SYSTEM_UI_FLAG_HIDE_NAVIGATION
                            | View.SYSTEM_UI_FLAG_LAYOUT_STABLE
                            | View.SYSTEM_UI_FLAG_LAYOUT_HIDE_NAVIGATION
                            | View.SYSTEM_UI_FLAG_LAYOUT_FULLSCREEN);
        }
    }

    private void showSystemBars() {
        if (Build.VERSION.SDK_INT >= 30) {
            getWindow().setDecorFitsSystemWindows(true);
            WindowInsetsController c = getWindow().getInsetsController();
            if (c != null) c.show(WindowInsets.Type.systemBars());
        } else {
            getWindow().getDecorView().setSystemUiVisibility(View.SYSTEM_UI_FLAG_VISIBLE);
        }
    }

    @Override
    public void onWindowFocusChanged(boolean hasFocus) {
        super.onWindowFocusChanged(hasFocus);
        if (hasFocus && web != null && web.getParent() != null) hideSystemBars();
    }

    @Override
    public void onBackPressed() {
        if (web != null && web.getParent() != null) {
            if (web.canGoBack()) {
                web.goBack();
                return;
            }
            new AlertDialog.Builder(this)
                    .setTitle(R.string.menu_title)
                    .setItems(new CharSequence[] {
                            getString(R.string.reload), getString(R.string.change_server), getString(R.string.quit)
                    }, (d, which) -> {
                        if (which == 0) web.reload();
                        else if (which == 1) showSetup(null);
                        else finish();
                    })
                    .show();
            return;
        }
        if (server != null && !pageFailed) {
            showWeb(server);
            return;
        }
        super.onBackPressed();
    }

    @Override
    protected void onResume() {
        super.onResume();
        if (web != null) web.onResume();
    }

    @Override
    protected void onPause() {
        if (web != null) web.onPause();
        super.onPause();
    }

    // ------------------------------------------------------------------ setup screen

    private void showSetup(String error) {
        showSystemBars();
        root.removeAllViews();
        int pad = dp(24);

        LinearLayout box = new LinearLayout(this);
        box.setOrientation(LinearLayout.VERTICAL);
        box.setPadding(pad, pad, pad, pad);
        box.setGravity(Gravity.CENTER_HORIZONTAL);

        TextView title = new TextView(this);
        title.setText("CITIZEN DECK");
        title.setTextColor(ACCENT);
        title.setTypeface(Typeface.DEFAULT_BOLD);
        title.setLetterSpacing(0.25f);
        title.setTextSize(TypedValue.COMPLEX_UNIT_SP, 26);
        title.setPadding(0, dp(24), 0, dp(16));
        box.addView(title);

        TextView intro = text(getString(R.string.setup_intro), DIM, 15);
        box.addView(intro);

        TextView status = text(error == null ? "" : error, error == null ? DIM : AMBER, 14);
        status.setPadding(0, dp(12), 0, dp(4));

        EditText address = new EditText(this);
        address.setHint(R.string.address_hint);
        address.setHintTextColor(Color.parseColor("#5d8299"));
        address.setTextColor(TEXT);
        address.setSingleLine(true);
        address.setInputType(InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_VARIATION_URI);
        address.setImeOptions(EditorInfo.IME_ACTION_GO);
        address.setText(server != null ? server : suggestedPrefix());
        address.setSelection(address.getText().length());
        LinearLayout.LayoutParams full = new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT);
        full.topMargin = dp(20);
        box.addView(address, full);
        box.addView(status);

        Button connect = button(getString(R.string.connect), true);
        Button find = button(getString(R.string.find), false);
        LinearLayout.LayoutParams btn = new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, dp(52));
        btn.topMargin = dp(12);
        box.addView(connect, btn);
        box.addView(find, new LinearLayout.LayoutParams(btn));

        Runnable go = () -> {
            String url = normalize(address.getText().toString());
            if (url == null) {
                status.setTextColor(AMBER);
                status.setText(R.string.invalid);
                return;
            }
            Uri u = Uri.parse(url);
            server = u.getScheme() + "://" + u.getAuthority() + "/";
            prefs().edit().putString(KEY_SERVER, server).apply();
            // Keep a pairing link (#pair=123456) so the page claims the code by itself.
            showWeb(u.getFragment() != null ? server + "#" + u.getFragment() : server);
        };
        connect.setOnClickListener(v -> go.run());
        address.setOnEditorActionListener((v, actionId, e) -> {
            go.run();
            return true;
        });
        find.setOnClickListener(v -> {
            find.setEnabled(false);
            connect.setEnabled(false);
            status.setTextColor(DIM);
            status.setText(R.string.searching);
            new Thread(() -> {
                String found = scan();
                main.post(() -> {
                    find.setEnabled(true);
                    connect.setEnabled(true);
                    if (found == null) {
                        status.setTextColor(AMBER);
                        status.setText(R.string.not_found);
                    } else {
                        status.setTextColor(ACCENT);
                        status.setText(getString(R.string.found, found));
                        address.setText(found);
                        go.run();
                    }
                });
            }).start();
        });

        ScrollView scroll = new ScrollView(this);
        scroll.setFillViewport(true);
        scroll.addView(box);
        root.addView(scroll);
    }

    private TextView text(String s, int color, int sp) {
        TextView t = new TextView(this);
        t.setText(s);
        t.setTextColor(color);
        t.setTextSize(TypedValue.COMPLEX_UNIT_SP, sp);
        t.setLineSpacing(0, 1.15f);
        return t;
    }

    private Button button(String label, boolean primary) {
        Button b = new Button(this);
        b.setText(label);
        b.setAllCaps(true);
        b.setLetterSpacing(0.12f);
        b.setTextColor(primary ? BG : ACCENT);
        b.setBackgroundColor(primary ? ACCENT : Color.parseColor("#0a1c2a"));
        return b;
    }

    private int dp(int v) {
        return (int) TypedValue.applyDimension(TypedValue.COMPLEX_UNIT_DIP, v, getResources().getDisplayMetrics());
    }

    /** Accepts "192.168.1.10", "192.168.1.10:47801", or a full http(s) URL. */
    static String normalize(String raw) {
        String s = raw.trim();
        if (s.isEmpty()) return null;
        if (!s.matches("(?i)^https?://.*")) s = "http://" + s;
        Uri u = Uri.parse(s);
        if (u.getHost() == null || u.getHost().isEmpty()) return null;
        if (u.getPort() == -1) {
            s = u.getScheme() + "://" + u.getHost() + ":" + PORT + (u.getPath() == null ? "/" : u.getPath())
                    + (u.getFragment() != null ? "#" + u.getFragment() : "");
        }
        return s;
    }

    // ------------------------------------------------------------------ discovery

    /** This device's IPv4 address on the local network, with its prefix length. */
    private static List<InterfaceAddress> localNetworks() {
        List<InterfaceAddress> out = new ArrayList<>();
        try {
            for (NetworkInterface ni : Collections.list(NetworkInterface.getNetworkInterfaces())) {
                if (!ni.isUp() || ni.isLoopback()) continue;
                for (InterfaceAddress ia : ni.getInterfaceAddresses()) {
                    InetAddress a = ia.getAddress();
                    if (a instanceof Inet4Address && a.isSiteLocalAddress()) out.add(ia);
                }
            }
        } catch (Exception ignored) {
        }
        return out;
    }

    private static String suggestedPrefix() {
        for (InterfaceAddress ia : localNetworks()) {
            byte[] b = ia.getAddress().getAddress();
            return "http://" + (b[0] & 255) + "." + (b[1] & 255) + "." + (b[2] & 255) + ".";
        }
        return "http://";
    }

    /** Looks for Citizen Deck's remote port on the phone's /24 network. */
    private static String scan() {
        List<InterfaceAddress> nets = localNetworks();
        if (nets.isEmpty()) return null;
        AtomicReference<String> found = new AtomicReference<>();
        ExecutorService pool = Executors.newFixedThreadPool(48);
        for (InterfaceAddress ia : nets) {
            byte[] b = ia.getAddress().getAddress();
            String prefix = (b[0] & 255) + "." + (b[1] & 255) + "." + (b[2] & 255) + ".";
            for (int i = 1; i < 255; i++) {
                String host = prefix + i;
                pool.submit(() -> {
                    if (found.get() != null) return;
                    String url = "http://" + host + ":" + PORT + "/";
                    if (isCitizenDeck(url)) found.compareAndSet(null, url);
                });
            }
        }
        pool.shutdown();
        try {
            pool.awaitTermination(20, TimeUnit.SECONDS);
        } catch (InterruptedException ignored) {
        }
        pool.shutdownNow();
        return found.get();
    }

    private static boolean isCitizenDeck(String base) {
        HttpURLConnection c = null;
        try {
            c = (HttpURLConnection) new URL(base + "api/whoami").openConnection();
            c.setConnectTimeout(600);
            c.setReadTimeout(800);
            if (c.getResponseCode() != 200) return false;
            byte[] buf = new byte[512];
            int n;
            StringBuilder sb = new StringBuilder();
            try (InputStream in = c.getInputStream()) {
                while ((n = in.read(buf)) > 0 && sb.length() < 2048) sb.append(new String(buf, 0, n, "UTF-8"));
            }
            return sb.indexOf("\"access\"") >= 0;
        } catch (Exception e) {
            return false;
        } finally {
            if (c != null) c.disconnect();
        }
    }
}
