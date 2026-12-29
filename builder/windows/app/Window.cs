// the builder's window: the two files, where to save, how far it is
using System; using System.Collections.Generic; using System.Diagnostics; using System.Drawing; using System.Drawing.Drawing2D; using System.Globalization; using System.IO; using System.Linq; using System.Runtime.InteropServices; using System.Threading; using System.Windows.Forms;

class Botao : Button {
    public Botao() { FlatStyle = FlatStyle.Flat; FlatAppearance.BorderSize = 0; BackColor = Janela.Marca; ForeColor = Color.White; AutoSize = true; Padding = new Padding(14, 7, 14, 7); Margin = new Padding(0, 10, 0, 6); Cursor = Cursors.Hand; UseVisualStyleBackColor = false; }
}
class Caixa : Panel {
    public bool Sobre; public Caixa() { DoubleBuffered = true; ResizeRedraw = true; }
    protected override void OnPaint(PaintEventArgs e) { e.Graphics.Clear(Sobre ? Janela.Clara : Janela.Cartao); using (var p = new Pen(Sobre ? Janela.Marca : Janela.Linha, 2) { DashStyle = DashStyle.Dash }) e.Graphics.DrawRectangle(p, 1, 1, Width - 3, Height - 3); }
}
class Janela : Form {
    public static readonly Color Fundo = Color.FromArgb(0xff, 0xf9, 0xe8), Cartao = Color.FromArgb(0xff, 0xfd, 0xf7), Texto = Color.FromArgb(0x43, 0x28, 0x1a), Fraco = Color.FromArgb(0x7d, 0x63, 0x53), Linha = Color.FromArgb(0xe6, 0xd6, 0xbd), Marca = Color.FromArgb(0xad, 0x4f, 0x12), Clara = Color.FromArgb(0xfd, 0xec, 0xcd), Ruim = Color.FromArgb(0xa3, 0x26, 0x2c);
    static readonly string[] Linguas = { "pt", "en", "es" }, Etapas = { "converter", "compilar", "juntar" };
    [DllImport("kernel32.dll")] static extern uint SetThreadExecutionState(uint f);
    Dictionary<string, string> t; readonly Dictionary<string, string> files = new Dictionary<string, string>(); string amiss = "", whose = "", saida; bool going; Obra obra;
    readonly TableLayoutPanel inicio = Folha(), fazendo = Folha(), fim = Folha(); readonly ComboBox lingua = new ComboBox { DropDownStyle = ComboBoxStyle.DropDownList, FlatStyle = FlatStyle.Flat, Width = 120, Anchor = AnchorStyles.Right };
    readonly Dictionary<string, Label> says = new Dictionary<string, Label>(); readonly Label[] etapas = new Label[3], partes = new Label[3];
    readonly Label temBase = Diz(Fraco), temCia = Diz(Fraco), erro = Diz(Ruim), resta = Diz(Fraco), salvo = Diz(Texto); readonly Caixa caixa = new Caixa(); readonly Label qual = Diz(Fraco);
    readonly Botao escolher = new Botao(), comecar = new Botao(), pasta = new Botao(), nova = new Botao { Visible = false, Margin = new Padding(0, 4, 0, 10) }; Lista haNova; bool trocando; readonly ProgressBar barra = new ProgressBar { Maximum = 1000, Height = 16, Dock = DockStyle.Top }; readonly LinkLabel esquece = new LinkLabel { AutoSize = true, LinkColor = Fraco, ActiveLinkColor = Marca, Margin = new Padding(0, 8, 0, 0), Visible = false }, novidades = new LinkLabel { AutoSize = true, LinkColor = Marca, ActiveLinkColor = Texto, Margin = new Padding(0, 4, 0, 8) }, licencas = new LinkLabel { AutoSize = true, LinkColor = Fraco, ActiveLinkColor = Marca, Margin = new Padding(0, 8, 0, 0) };
    int now; double first = -1; DateTime since;
    static TableLayoutPanel Folha() { var p = new TableLayoutPanel { ColumnCount = 1, AutoSize = true, Dock = DockStyle.Top, Margin = Padding.Empty }; p.ColumnStyles.Add(new ColumnStyle(SizeType.Percent, 100)); return p; }
    static Label Diz(Color c, float size = 0, bool bold = false) { var l = new Label { AutoSize = true, ForeColor = c, Margin = new Padding(0, 4, 0, 4), UseMnemonic = false }; if (size > 0) l.Font = new Font("Segoe UI", size, bold ? FontStyle.Bold : FontStyle.Regular); return l; }
    Label Fala(string k, Color c, float size = 0, bool bold = false) { return says[k] = Diz(c, size, bold); }

    public Janela() {
        AutoScaleDimensions = new SizeF(96, 96); AutoScaleMode = AutoScaleMode.Dpi; Font = new Font("Segoe UI", 10.5f); BackColor = Fundo; ForeColor = Texto; ClientSize = new Size(620, 620); MinimumSize = new Size(520, 480); StartPosition = FormStartPosition.CenterScreen; AutoScroll = true; Padding = new Padding(26, 16, 26, 16); AllowDrop = true;
        try { Icon = Icon.ExtractAssociatedIcon(Application.ExecutablePath); } catch (Exception) { }
        var topo = new TableLayoutPanel { ColumnCount = 3, AutoSize = true, Dock = DockStyle.Top }; topo.ColumnStyles.Add(new ColumnStyle(SizeType.AutoSize)); topo.ColumnStyles.Add(new ColumnStyle(SizeType.Percent, 100)); topo.ColumnStyles.Add(new ColumnStyle(SizeType.AutoSize));
        var folha = new PictureBox { Size = new Size(40, 40), SizeMode = PictureBoxSizeMode.Zoom, Margin = Padding.Empty }; folha.Image = Image.FromStream(typeof(Janela).Assembly.GetManifestResourceStream("leaf.png"));
        var nome = Diz(Texto, 14, true); nome.Text = "FallenLeaf"; nome.Anchor = AnchorStyles.Left; topo.Controls.Add(folha, 0, 0); topo.Controls.Add(nome, 1, 0); topo.Controls.Add(lingua, 2, 0);
        inicio.Controls.Add(nova); inicio.Controls.Add(Fala("titulo", Texto, 17, true)); inicio.Controls.Add(Fala("oque", Texto)); inicio.Controls.Add(novidades); novidades.Click += (_, x) => Novidades().ShowDialog(this);
        var dentro = Folha(); dentro.Dock = DockStyle.Fill; dentro.BackColor = Color.Transparent; dentro.Padding = new Padding(16, 10, 16, 10); var e = Fala("escolha", Texto, 12, true); foreach (var c in new Control[] { e, qual, escolher }) { c.Anchor = AnchorStyles.None; dentro.Controls.Add(c); } qual.TextAlign = e.TextAlign = ContentAlignment.MiddleCenter;
        caixa.AutoSize = true; caixa.Dock = DockStyle.Top; caixa.Margin = new Padding(0, 12, 0, 8); dentro.Dock = DockStyle.Top; caixa.Controls.Add(dentro); inicio.Controls.Add(caixa);
        foreach (var c in new Control[] { temBase, temCia, erro, comecar, Fala("privado", Fraco), Fala("tempo", Fraco) }) inicio.Controls.Add(c);
        fazendo.Controls.Add(Fala("fazendo", Texto, 17, true)); fazendo.Controls.Add(Fala("deixe", Fraco));
        var lista = new TableLayoutPanel { ColumnCount = 2, AutoSize = true, Dock = DockStyle.Top, Margin = new Padding(0, 14, 0, 14) }; lista.ColumnStyles.Add(new ColumnStyle(SizeType.Percent, 100)); lista.ColumnStyles.Add(new ColumnStyle(SizeType.AutoSize));
        for (int i = 0; i < 3; i++) { lista.Controls.Add(etapas[i] = Diz(Fraco), 0, i); lista.Controls.Add(partes[i] = Diz(Fraco), 1, i); partes[i].Anchor = AnchorStyles.Right; }
        fazendo.Controls.Add(lista); fazendo.Controls.Add(barra); fazendo.Controls.Add(resta);
        foreach (var c in new Control[] { Fala("pronto", Texto, 17, true), salvo, pasta, Fala("copiar", Texto), Fala("seu", Fraco) }) fim.Controls.Add(c);
        var pe = Folha(); pe.Controls.Add(licencas); pe.Controls.Add(esquece);
        esquece.Click += (_, x) => { if (going || MessageBox.Show(this, t["esquecer"], "FallenLeaf", MessageBoxButtons.YesNo, MessageBoxIcon.Question) != DialogResult.Yes) return; try { Obra.Esquece(Trabalho); } catch (Exception e2) { Erra(e2.Message); } Guardado(); };
        foreach (var c in new Control[] { pe, fim, fazendo, inicio, topo }) Controls.Add(c); // the last one is on top
        lingua.Items.AddRange(new object[] { "Português", "English", "Español" }); lingua.SelectedIndexChanged += (_, x) => Lingua(Linguas[lingua.SelectedIndex]);
        lingua.SelectedIndex = Math.Max(0, Array.IndexOf(Linguas, CultureInfo.CurrentUICulture.TwoLetterISOLanguageName)); if (Array.IndexOf(Linguas, CultureInfo.CurrentUICulture.TwoLetterISOLanguageName) < 0) lingua.SelectedIndex = 1;
        escolher.Click += (_, x) => { using (var d = new OpenFileDialog { Multiselect = true, Filter = "3DS (*.cci, *.3ds, *.cia)|*.cci;*.3ds;*.cia", Title = t["escolha"] }) if (d.ShowDialog(this) == DialogResult.OK) Pega(d.FileNames); };
        comecar.Click += (_, x) => { using (var d = new SaveFileDialog { FileName = "FallenLeaf.nro", Filter = "NRO (*.nro)|*.nro", Title = t["onde"], InitialDirectory = Environment.GetFolderPath(Environment.SpecialFolder.MyDocuments) }) if (d.ShowDialog(this) == DialogResult.OK) Vai(d.FileName); };
        nova.Click += (_, x) => Troca(); Shown += (_, x) => Procura(); Botoes();
        pasta.Click += (_, x) => { try { Process.Start("explorer.exe", "/select,\"" + saida + "\""); } catch (Exception) { } }; licencas.Click += (_, x) => { try { Process.Start("notepad.exe", "\"" + Path.Combine(Pecas, "LICENSES.txt") + "\""); } catch (Exception) { } };
        DragEnter += (_, x) => { if (going || trocando || !x.Data.GetDataPresent(DataFormats.FileDrop)) return; x.Effect = DragDropEffects.Copy; caixa.Sobre = true; caixa.Invalidate(); }; DragLeave += (_, x) => { caixa.Sobre = false; caixa.Invalidate(); };
        DragDrop += (_, x) => { caixa.Sobre = false; caixa.Invalidate(); if (!going && !trocando) Pega((string[])x.Data.GetData(DataFormats.FileDrop)); };
        FormClosing += (_, x) => { if (trocando) { x.Cancel = x.CloseReason == CloseReason.UserClosing; return; } if (!going) return; if (x.CloseReason == CloseReason.UserClosing && MessageBox.Show(this, t["sair"], "FallenLeaf", MessageBoxButtons.YesNo, MessageBoxIcon.Question) != DialogResult.Yes) { x.Cancel = true; return; } if (obra != null) obra.Para(); };
        Resize += (_, x) => Largura(); Shown += (_, x) => Largura(); Mostra(inicio); Largura();
    }
    public static string Pecas { get { return Path.Combine(AppDomain.CurrentDomain.BaseDirectory, "files"); } }
    // a label in a table breaks its lines at a width it's given
    void Largura() { int w = Math.Max(200, ClientSize.Width - Padding.Horizontal - 8); foreach (var l in says.Values.Concat(new[] { temBase, temCia, erro, resta, salvo })) l.MaximumSize = new Size(w, 0); says["escolha"].MaximumSize = qual.MaximumSize = new Size(w - 50, 0); }
    void Botoes() { escolher.Enabled = comecar.Enabled = nova.Enabled = !trocando; }
    // asked once when it opens; w/o internet there's just no button
    void Procura() { new Thread(() => { Lista l; try { l = Atualiza.Procura(); } catch (Exception) { return; } if (l != null) try { BeginInvoke((Action)(() => { haNova = l; nova.Text = string.Format(t["nova"], l.Versao); nova.Visible = true; })); } catch (InvalidOperationException) { } }) { IsBackground = true }.Start(); }
    void Troca() {
        if (going || trocando || haNova == null) return; trocando = true; Erra(""); Botoes(); int last = -1;
        new Thread(() => { Exception bad = null; try { Atualiza.Instala(haNova, f => { int p = (int)(f * 100); if (p != last) { last = p; BeginInvoke((Action)(() => nova.Text = string.Format(t["baixando"], p))); } }); } catch (Exception x) { bad = x; }
            try { BeginInvoke((Action)(() => { trocando = false; if (bad == null) { try { Atualiza.Reabre(); } catch (Exception x) { bad = x; } if (bad == null) { Close(); return; } } Botoes(); nova.Text = string.Format(t["nova"], haNova.Versao); Erra(t["naoatualizou"] + bad.Message); })); } catch (InvalidOperationException) { } }) { IsBackground = true }.Start();
    }
    // what there was and what there is now, from the page's own words
    public Form Novidades() {
        var f = new Form { Text = t["novidades"], Icon = Icon, BackColor = Fundo, ForeColor = Texto, Font = Font, AutoScaleDimensions = AutoScaleDimensions, AutoScaleMode = AutoScaleMode.Dpi, ClientSize = new Size(720 * DeviceDpi / 96, 620 * DeviceDpi / 96), StartPosition = FormStartPosition.CenterParent, ShowInTaskbar = false, MinimizeBox = false, AutoScroll = true, Padding = new Padding(22, 14, 22, 14) };
        var tudo = Folha(); var g = new TableLayoutPanel { ColumnCount = 3, AutoSize = true, Dock = DockStyle.Top, Margin = new Padding(0, 0, 0, 10) }; foreach (var w in new[] { 22, 33, 45 }) g.ColumnStyles.Add(new ColumnStyle(SizeType.Percent, w)); int n = 0;
        foreach (var r in t["mudancas"].Split('\n')) { var c = r.Split('|'); for (int i = 0; i < 3; i++) { var l = Diz(n == 0 || i == 1 ? Fraco : Texto, n > 0 && i == 0 ? 10.5f : 0, true); l.Text = c[i]; l.Dock = DockStyle.Fill; l.Margin = new Padding(0, 5, 12, 5); g.Controls.Add(l, i, n); } n++; }
        tudo.Controls.Add(g); foreach (var x in t["extras"].Split('\n')) { var l = Diz(Texto); l.Text = x; l.Dock = DockStyle.Fill; l.Margin = new Padding(0, 4, 0, 6); tudo.Controls.Add(l); }
        f.Controls.Add(tudo);
        Action altura = () => { int all = 0; g.RowStyles.Clear(); for (int y = 0; y < n; y++) { int h = 0; for (int x = 0; x < 3; x++) { var l = g.GetControlFromPosition(x, y); int w = g.Width * new[] { 22, 33, 45 }[x] / 100 - l.Margin.Horizontal; h = Math.Max(h, l.GetPreferredSize(new Size(w, 0)).Height + l.Margin.Vertical); } g.RowStyles.Add(new RowStyle(SizeType.Absolute, h)); all += h; } g.Height = all; };
        g.AutoSize = false; f.Shown += (_, x) => altura(); g.SizeChanged += (_, x) => { if (f.Visible) altura(); }; f.KeyPreview = true; f.KeyDown += (_, x) => { if (x.KeyCode == Keys.Escape) f.Close(); }; return f;
    }
    static string Trabalho { get { return Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData), "FallenLeaf"); } }
    // what's kept so that the next version is ready in a moment, and the way to be rid of it
    void Guardado() { long mb = 0; try { mb = Obra.Guardados(Trabalho); } catch (Exception) { } esquece.Text = string.Format(t["guardado"], mb); esquece.Visible = mb > 0 && !going; }
    void Mostra(Control c) { foreach (var p in new[] { inicio, fazendo, fim }) p.Visible = p == c; Guardado(); }
    void Lingua(string l) { t = Textos.T[l]; var aqui = Atualiza.Aqui(); Text = "FallenLeaf" + (aqui != null ? " " + aqui : ""); if (haNova != null && !trocando) nova.Text = string.Format(t["nova"], haNova.Versao); foreach (var s in says) s.Value.Text = t[s.Key]; qual.Text = t["qual"]; escolher.Text = t["escolher"]; comecar.Text = t["comecar"]; pasta.Text = t["pasta"]; licencas.Text = t["licencas"]; novidades.Text = t["novidades"]; Guardado(); if (saida != null) salvo.Text = t["salvo"] + saida; Tem(); Erra(amiss, whose); Passo(""); }
    void Tem() { foreach (var k in new[] { "base", "atualizacao" }) { var l = k == "base" ? temBase : temCia; string f; bool has = files.TryGetValue(k, out f); l.Text = (has ? "✓  " : "•  ") + t[k] + (has ? ": " + Path.GetFileName(f) : ""); l.ForeColor = has ? Marca : Fraco; } comecar.Visible = files.Count == 2; }
    void Erra(string m, string name = "") { amiss = m; whose = name; string s; erro.Text = (name.Length > 0 ? name + ": " : "") + (t.TryGetValue(m, out s) ? s : m); erro.Visible = m.Length > 0; }
    public void Pega(string[] list) { Erra(""); foreach (var f in list) try { files[Arquivo.Tipo(f)] = f; } catch (Falha x) { Erra(x.Palavra, Path.GetFileName(f)); } catch (Exception x) { Erra(x.Message, Path.GetFileName(f)); } Tem(); }
    void Passo(string part) { for (int i = 0; i < 3; i++) { etapas[i].Text = t[Etapas[i]]; etapas[i].ForeColor = partes[i].ForeColor = i < now ? Marca : i == now ? Texto : Fraco; partes[i].Text = i < now ? "✓" : i == now ? part : ""; } }
    void Conta(string s, double p, int[] n) {
        if (s == "pronto") return; now = Array.IndexOf(Etapas, s); Passo(n != null ? string.Format(t["partes"], n[0], n[1], n[2]) : (int)Math.Round(p * 100) + "%"); barra.Value = (int)(1000 * (new[] { 0, .03, .97 }[now] + p * new[] { .03, .94, .03 }[now]));
        if (s != "compilar") { resta.Text = ""; return; } if (first < 0) { first = p; since = DateTime.UtcNow; } var d = p - first; if (d > .03) { int m = (int)Math.Ceiling((DateTime.UtcNow - since).TotalMinutes / d * (1 - p) + .5); resta.Text = m > 1 ? string.Format(t["resta"], m) : t["menos"]; }
    }
    public Action<int> Acabou;
    public void Vai(string to) {
        saida = to; going = true; first = -1; now = 0; Passo(""); barra.Value = 0; resta.Text = ""; lingua.Focus(); Mostra(fazendo); Erra(""); SetThreadExecutionState(0x80000001);
        var o = obra = new Obra(Pecas, Trabalho, files["base"], files["atualizacao"], to, (s, p, n) => { try { BeginInvoke((Action)(() => Conta(s, p, n))); } catch (InvalidOperationException) { } });
        new Thread(() => { Exception bad = null; try { o.Faz(); } catch (Exception x) { bad = x; }
            try { BeginInvoke((Action)(() => { going = false; obra = null; SetThreadExecutionState(0x80000000); try { File.WriteAllText(Path.Combine(Path.GetTempPath(), "FallenLeaf.log"), string.Join("\r\n", o.Registro) + (bad == null ? "" : "\r\n" + bad)); } catch (Exception) { }
                if (bad == null) { salvo.Text = t["salvo"] + to; Mostra(fim); } else { Mostra(inicio); var f = bad as Falha; if (f != null) Erra(f.Palavra == "espaco" ? t["espaco"] + f.Message : f.Palavra); else Erra(t["falhou"] + (bad.Message.Length > 400 ? bad.Message.Substring(0, 400) + "…" : bad.Message)); }
                if (Acabou != null) Acabou(bad == null ? 0 : 1); })); } catch (InvalidOperationException) { } }) { IsBackground = true }.Start();
    }

#if TESTE
    const string TRAVA = "FallenLeaf-teste";
#else
    const string TRAVA = "FallenLeaf";
#endif
    /// w/o words the window alone; BASE UPDATE OUT goes ahead at once and closes at the end
    [STAThread] static int Main(string[] a) {
        Application.EnableVisualStyles(); Application.SetCompatibleTextRenderingDefault(false); bool mine; int code = 0;
        using (var one = new Mutex(true, TRAVA, out mine)) {
            // after an update the one before is still closing
            if (a.Length > 0 && a[0] == "--reaberto") { a = new string[0]; if (!mine) try { mine = one.WaitOne(15000); } catch (AbandonedMutexException) { mine = true; } }
            if (mine) Atualiza.Varre();
            // the folder it worked in had another name in the first v0.1: what's in it is taken over, and cleared as any older work is
            if (mine) try { var ap = Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData); if (!Directory.Exists(Path.Combine(ap, "FallenLeaf"))) Directory.Move(Path.Combine(ap, "FallenLeaf-Montador"), Path.Combine(ap, "FallenLeaf")); } catch (Exception) { }
            var l = Textos.T[Array.IndexOf(Linguas, CultureInfo.CurrentUICulture.TwoLetterISOLanguageName) < 0 ? "en" : CultureInfo.CurrentUICulture.TwoLetterISOLanguageName];
            if (!mine || !File.Exists(Path.Combine(Pecas, "zig.exe"))) { MessageBox.Show(l[mine ? "pecas" : "aberto"], "FallenLeaf"); return 2; }
            var w = new Janela(); if (a.Length > 0) w.Shown += (_, x) => { w.Pega(a.Take(2).ToArray()); if (a.Length > 2 && w.files.Count == 2) { w.Acabou = c => { code = c; w.Close(); }; w.Vai(Path.GetFullPath(a[2])); } };
            Application.Run(w); return code;
        }
    }
}
