package com.guigu.controleytmusic;

import android.app.Activity;
import android.app.AlertDialog;
import android.content.Intent;
import android.content.SharedPreferences;
import android.graphics.Color;
import android.net.Uri;
import android.os.Bundle;
import android.text.InputType;
import android.util.TypedValue;
import android.view.Gravity;
import android.view.View;
import android.webkit.WebChromeClient;
import android.webkit.WebResourceError;
import android.webkit.WebResourceRequest;
import android.webkit.WebSettings;
import android.webkit.WebView;
import android.webkit.WebViewClient;
import android.widget.Button;
import android.widget.EditText;
import android.widget.FrameLayout;
import android.widget.LinearLayout;
import android.widget.TextView;
import android.widget.Toast;

import com.google.mlkit.vision.barcode.common.Barcode;
import com.google.mlkit.vision.codescanner.GmsBarcodeScannerOptions;
import com.google.mlkit.vision.codescanner.GmsBarcodeScanning;

import java.util.regex.Matcher;
import java.util.regex.Pattern;

public class MainActivity extends Activity {

    private static final String PREFS = "config";
    private static final String CHAVE_URL = "url";
    private static final String ENDERECO_PADRAO = "192.168.100.49:5000";
    private static final int PORTA_PADRAO = 5000;
    private static final int COR_FUNDO = 0xFF121212;
    private static final Pattern ENDERECO_QR =
            Pattern.compile("http://(\\d{1,3})\\.(\\d{1,3})\\.(\\d{1,3})\\.(\\d{1,3}):(\\d{1,5})/?");

    private WebView webView;
    private LinearLayout telaErro;
    private TextView textoErro;

    // Janela do Letras.com que abre por cima do controle (sem sair do app)
    private LinearLayout painelLetras;
    private WebView webLetras;

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);
        getWindow().setStatusBarColor(COR_FUNDO);
        getWindow().setNavigationBarColor(COR_FUNDO);

        FrameLayout raiz = new FrameLayout(this);
        raiz.setBackgroundColor(COR_FUNDO);
        raiz.setFitsSystemWindows(true);

        webView = new WebView(this);
        webView.setBackgroundColor(COR_FUNDO);
        WebSettings ajustes = webView.getSettings();
        ajustes.setJavaScriptEnabled(true);
        ajustes.setDomStorageEnabled(true);
        // Avisa a página que este app sabe abrir o Letras.com numa janela própria
        // (no app antigo a página troca o botão por "Copiar link" pra ninguém ficar preso)
        ajustes.setUserAgentString(ajustes.getUserAgentString() + " ControleYTMusic/2");
        // Necessario para os alert() da pagina aparecerem
        webView.setWebChromeClient(new WebChromeClient());
        webView.setWebViewClient(new WebViewClient() {
            // Links de fora do servidor: Letras.com abre na janela dentro do app;
            // o resto abre no navegador do celular
            @Override
            public boolean shouldOverrideUrlLoading(WebView view, WebResourceRequest req) {
                Uri destino = req.getUrl();
                String salva = urlSalva();
                String hostServidor = salva == null ? null : Uri.parse(salva).getHost();
                String host = destino.getHost();
                if (host == null || host.equals(hostServidor)) {
                    return false;
                }
                if (ehLetras(destino)) {
                    abrirPainelLetras(destino.toString());
                } else {
                    abrirNoNavegador(destino);
                }
                return true;
            }

            @Override
            public void onReceivedError(WebView view, WebResourceRequest req, WebResourceError erro) {
                if (req.isForMainFrame()) {
                    mostrarErro("Não consegui conectar em\n" + urlSalva()
                            + "\n\nConfira se o SolarMusic está aberto no PC"
                            + " e se o celular está no mesmo Wi-Fi.\n\n"
                            + "Se o endereço do PC mudou, é só escanear o QR code de novo.");
                }
            }
        });
        raiz.addView(webView, new FrameLayout.LayoutParams(
                FrameLayout.LayoutParams.MATCH_PARENT, FrameLayout.LayoutParams.MATCH_PARENT));

        telaErro = criarTelaErro();
        telaErro.setVisibility(View.GONE);
        raiz.addView(telaErro, new FrameLayout.LayoutParams(
                FrameLayout.LayoutParams.MATCH_PARENT, FrameLayout.LayoutParams.MATCH_PARENT));

        TextView engrenagem = new TextView(this);
        engrenagem.setText("⚙");
        engrenagem.setTextColor(Color.parseColor("#888888"));
        engrenagem.setTextSize(TypedValue.COMPLEX_UNIT_SP, 22);
        engrenagem.setPadding(dp(14), dp(8), dp(14), dp(8));
        engrenagem.setOnClickListener(v -> pedirEndereco());
        raiz.addView(engrenagem, new FrameLayout.LayoutParams(
                FrameLayout.LayoutParams.WRAP_CONTENT, FrameLayout.LayoutParams.WRAP_CONTENT,
                Gravity.TOP | Gravity.END));

        // A janela do Letras.com fica por cima de tudo (inclusive da engrenagem)
        painelLetras = criarPainelLetras();
        painelLetras.setVisibility(View.GONE);
        raiz.addView(painelLetras, new FrameLayout.LayoutParams(
                FrameLayout.LayoutParams.MATCH_PARENT, FrameLayout.LayoutParams.MATCH_PARENT));

        setContentView(raiz);

        if (urlSalva() == null) {
            pedirEndereco();
        } else {
            carregar();
        }
    }

    // ---------- Janela do Letras.com ----------

    // Letras.com (e a busca do Google que leva até ele) abrem dentro do app
    private static boolean ehLetras(Uri u) {
        String h = u.getHost();
        if (h == null) return false;
        if (h.endsWith("letras.mus.br") || h.endsWith("letras.com")) return true;
        return h.endsWith("google.com") && u.toString().contains("letras.mus.br");
    }

    private LinearLayout criarPainelLetras() {
        LinearLayout painel = new LinearLayout(this);
        painel.setOrientation(LinearLayout.VERTICAL);
        painel.setBackgroundColor(COR_FUNDO);
        painel.setClickable(true); // não deixa o toque passar pro controle embaixo

        // Barra de cima: título + botão Fechar
        LinearLayout barra = new LinearLayout(this);
        barra.setOrientation(LinearLayout.HORIZONTAL);
        barra.setGravity(Gravity.CENTER_VERTICAL);
        barra.setBackgroundColor(0xFF1E1E26);
        barra.setPadding(dp(16), dp(6), dp(6), dp(6));

        TextView titulo = new TextView(this);
        titulo.setText("Letras.com");
        titulo.setTextColor(Color.WHITE);
        titulo.setTextSize(TypedValue.COMPLEX_UNIT_SP, 17);
        barra.addView(titulo, new LinearLayout.LayoutParams(0,
                LinearLayout.LayoutParams.WRAP_CONTENT, 1f));

        TextView fechar = new TextView(this);
        fechar.setText("✕  Fechar");
        fechar.setTextColor(Color.WHITE);
        fechar.setTextSize(TypedValue.COMPLEX_UNIT_SP, 16);
        fechar.setPadding(dp(14), dp(10), dp(14), dp(10));
        fechar.setOnClickListener(v -> fecharPainelLetras());
        barra.addView(fechar);

        painel.addView(barra, new LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT, LinearLayout.LayoutParams.WRAP_CONTENT));

        webLetras = new WebView(this);
        webLetras.setBackgroundColor(Color.WHITE);
        WebSettings aj = webLetras.getSettings();
        aj.setJavaScriptEnabled(true);
        aj.setDomStorageEnabled(true);
        webLetras.setWebChromeClient(new WebChromeClient());
        webLetras.setWebViewClient(new WebViewClient() {
            @Override
            public boolean shouldOverrideUrlLoading(WebView view, WebResourceRequest req) {
                Uri destino = req.getUrl();
                String esquema = destino.getScheme();
                // links normais continuam na janela; "intent:", "mailto:" etc. vão pro sistema
                if ("http".equals(esquema) || "https".equals(esquema)) return false;
                abrirNoNavegador(destino);
                return true;
            }
        });
        painel.addView(webLetras, new LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT, 0, 1f));

        return painel;
    }

    private void abrirPainelLetras(String url) {
        webLetras.loadUrl(url);
        painelLetras.setVisibility(View.VISIBLE);
    }

    private void fecharPainelLetras() {
        painelLetras.setVisibility(View.GONE);
        webLetras.loadUrl("about:blank");
        webLetras.clearHistory();
    }

    private void abrirNoNavegador(Uri destino) {
        try {
            startActivity(new Intent(Intent.ACTION_VIEW, destino));
        } catch (Exception ignored) { }
    }

    // Botão voltar: com a janela do Letras.com aberta, volta a página ou fecha a janela
    @Override
    @SuppressWarnings("deprecation")
    public void onBackPressed() {
        if (painelLetras != null && painelLetras.getVisibility() == View.VISIBLE) {
            if (webLetras.canGoBack()) {
                webLetras.goBack();
            } else {
                fecharPainelLetras();
            }
            return;
        }
        super.onBackPressed();
    }

    // ---------- Tela de erro / endereço ----------

    private LinearLayout criarTelaErro() {
        LinearLayout tela = new LinearLayout(this);
        tela.setOrientation(LinearLayout.VERTICAL);
        tela.setGravity(Gravity.CENTER);
        tela.setBackgroundColor(COR_FUNDO);
        tela.setPadding(dp(30), dp(30), dp(30), dp(30));

        textoErro = new TextView(this);
        textoErro.setTextColor(Color.WHITE);
        textoErro.setTextSize(TypedValue.COMPLEX_UNIT_SP, 16);
        textoErro.setGravity(Gravity.CENTER);
        tela.addView(textoErro);

        Button tentar = new Button(this);
        tentar.setText("Tentar de novo");
        tentar.setOnClickListener(v -> carregar());
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.WRAP_CONTENT, LinearLayout.LayoutParams.WRAP_CONTENT);
        lp.topMargin = dp(24);
        tela.addView(tentar, lp);

        Button escanear = new Button(this);
        escanear.setText("Escanear QR code");
        escanear.setOnClickListener(v -> escanear());
        tela.addView(escanear);

        Button mudar = new Button(this);
        mudar.setText("Mudar endereço do PC");
        mudar.setOnClickListener(v -> pedirEndereco());
        tela.addView(mudar);

        return tela;
    }

    private void carregar() {
        String url = urlSalva();
        if (url == null) return;
        telaErro.setVisibility(View.GONE);
        webView.setVisibility(View.VISIBLE);
        webView.loadUrl(url);
    }

    private void mostrarErro(String mensagem) {
        textoErro.setText(mensagem);
        webView.setVisibility(View.INVISIBLE);
        telaErro.setVisibility(View.VISIBLE);
    }

    private void pedirEndereco() {
        final boolean primeiraVez = urlSalva() == null;

        final EditText campo = new EditText(this);
        campo.setInputType(InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_VARIATION_URI);
        campo.setSingleLine(true);
        String atual = primeiraVez ? ENDERECO_PADRAO : urlSalva().replaceFirst("^https?://", "");
        campo.setText(atual);
        campo.setSelection(atual.length());

        LinearLayout caixa = new LinearLayout(this);
        caixa.setOrientation(LinearLayout.VERTICAL);
        caixa.setPadding(dp(20), dp(8), dp(20), 0);
        Button lerQr = new Button(this);
        lerQr.setText("Escanear QR code");
        caixa.addView(lerQr);
        TextView ou = new TextView(this);
        ou.setText("ou digite o endereço:");
        ou.setPadding(dp(4), dp(14), dp(4), 0);
        caixa.addView(ou);
        caixa.addView(campo);

        AlertDialog.Builder dialogo = new AlertDialog.Builder(this)
                .setTitle("Conectar no PC")
                .setMessage("No SolarMusic do PC, clique em Celular (na barra da direita) e escaneie o código.")
                .setView(caixa)
                .setCancelable(!primeiraVez)
                .setPositiveButton("Conectar", (d, w) -> {
                    String url = normalizar(campo.getText().toString());
                    if (url == null) {
                        pedirEndereco();
                        return;
                    }
                    getSharedPreferences(PREFS, MODE_PRIVATE).edit().putString(CHAVE_URL, url).apply();
                    carregar();
                });
        if (!primeiraVez) {
            dialogo.setNegativeButton("Cancelar", null);
        }
        AlertDialog aberto = dialogo.show();
        lerQr.setOnClickListener(v -> {
            aberto.dismiss();
            escanear();
        });
    }

    // ---------- QR code do SolarMusic ----------

    private void escanear() {
        GmsBarcodeScannerOptions opcoes = new GmsBarcodeScannerOptions.Builder()
                .setBarcodeFormats(Barcode.FORMAT_QR_CODE)
                .enableAutoZoom()
                .build();
        GmsBarcodeScanning.getClient(this, opcoes).startScan()
                .addOnSuccessListener(codigo -> {
                    String url = enderecoDoQr(codigo.getRawValue());
                    if (url == null) {
                        avisar("Esse não é o QR code do SolarMusic.");
                        pedirSeFaltar();
                        return;
                    }
                    getSharedPreferences(PREFS, MODE_PRIVATE).edit().putString(CHAVE_URL, url).apply();
                    carregar();
                })
                .addOnCanceledListener(this::pedirSeFaltar)
                .addOnFailureListener(erro -> {
                    avisar("O leitor ainda não está pronto. Confira a internet e tente de novo, ou digite o endereço.");
                    pedirSeFaltar();
                });
    }

    private void pedirSeFaltar() {
        if (urlSalva() == null) pedirEndereco();
    }

    private void avisar(String texto) {
        Toast.makeText(this, texto, Toast.LENGTH_LONG).show();
    }

    // Só aceita "http://IP-da-rede-de-casa:porta": um QR qualquer não pode abrir outro site dentro do app
    static String enderecoDoQr(String texto) {
        if (texto == null) return null;
        Matcher m = ENDERECO_QR.matcher(texto.trim());
        if (!m.matches()) return null;
        int[] n = new int[4];
        for (int i = 0; i < 4; i++) {
            n[i] = Integer.parseInt(m.group(i + 1));
            if (n[i] > 255) return null;
        }
        int porta = Integer.parseInt(m.group(5));
        boolean deCasa = n[0] == 10 || (n[0] == 192 && n[1] == 168) || (n[0] == 172 && n[1] >= 16 && n[1] <= 31);
        if (!deCasa || porta < 1 || porta > 65535) return null;
        return "http://" + n[0] + "." + n[1] + "." + n[2] + "." + n[3] + ":" + porta + "/";
    }

    // Aceita "192.168.0.10", "192.168.0.10:5000" ou "http://..." e devolve uma URL completa
    private static String normalizar(String texto) {
        String t = texto.trim();
        if (t.isEmpty()) return null;
        if (!t.startsWith("http://") && !t.startsWith("https://")) {
            t = "http://" + t;
        }
        Uri uri = Uri.parse(t);
        if (uri.getHost() == null || uri.getHost().isEmpty()) return null;
        int porta = uri.getPort() == -1 ? PORTA_PADRAO : uri.getPort();
        return uri.getScheme() + "://" + uri.getHost() + ":" + porta + "/";
    }

    private String urlSalva() {
        SharedPreferences prefs = getSharedPreferences(PREFS, MODE_PRIVATE);
        return prefs.getString(CHAVE_URL, null);
    }

    private int dp(int valor) {
        return Math.round(valor * getResources().getDisplayMetrics().density);
    }

    @Override
    protected void onDestroy() {
        webView.destroy();
        if (webLetras != null) webLetras.destroy();
        super.onDestroy();
    }
}
