// the whole way from the person's two files to their NRO, all in their own computer. The page does the same: ../../web/page/engine.js
using System; using System.Collections.Generic; using System.Diagnostics; using System.IO; using System.Linq; using System.Runtime.InteropServices; using System.Text; using System.Text.RegularExpressions; using System.Threading;

/// what went wrong, by a word there's a text for in each language, or as it was told
class Falha : Exception { public string Palavra; public Falha(string palavra, string texto) : base(texto) { Palavra = palavra; } }

static class Arquivo {
    const ulong BASE = 0x0004000000086300, UPDATE = 0x0004000e00086300;
    static byte[] At(FileStream f, long at, int n) { var b = new byte[n]; if (at < 0 || at + n > f.Length) throw new Falha("danificado", "fim do arquivo"); f.Position = at; int k = 0, r; while (k < n && (r = f.Read(b, k, n - k)) > 0) k += r; return b; }
    static ulong Big(byte[] b, int at) { ulong x = 0; for (int i = 0; i < 8; i++) x = x << 8 | b[at + i]; return x; }
    static bool Open(byte[] n) { return BitConverter.ToUInt32(n, 0x100) == 0x4843434e && (n[0x18f] & 4) != 0; }
    /// "base" or "atualizacao"; a Falha when it's neither
    public static string Tipo(string path) {
        using (var f = new FileStream(path, FileMode.Open, FileAccess.Read, FileShare.ReadWrite)) {
            Func<long, long> al = x => (x + 63) / 64 * 64;
            if (f.Length < 0x4200) throw new Falha("naojogo", "");
            var h = At(f, 0, 0x200);
            if (BitConverter.ToUInt32(h, 0x100) == 0x4453434e) { // a cartridge
                var n = At(f, BitConverter.ToUInt32(h, 0x120) * 512L, 0x200);
                if (BitConverter.ToUInt32(n, 0x100) != 0x4843434e) throw new Falha("criptografado", "");
                if (BitConverter.ToUInt64(n, 0x118) != BASE) throw new Falha("outro", "");
                if (!Open(n)) throw new Falha("criptografado", "");
                return "base";
            }
            if (BitConverter.ToUInt32(h, 0) != 0x2020) throw new Falha("naojogo", "");
            long tmd = al(al(al(0x2020) + BitConverter.ToUInt32(h, 8)) + BitConverter.ToUInt32(h, 12)); int size = BitConverter.ToInt32(h, 16);
            if (size < 0x300 || size > 1 << 22) throw new Falha("danificado", "");
            var t = At(f, tmd, size); int kind = t[2] << 8 | t[3], sig = kind == 0 || kind == 3 ? 0x240 : kind == 1 || kind == 4 ? 0x140 : kind == 2 || kind == 5 ? 0x80 : 0;
            if (sig == 0) throw new Falha("danificado", "");
            ulong id = Big(t, sig + 0x4c);
            if (id != UPDATE) throw new Falha(id == BASE ? "basecia" : "outro", "");
            if (!Open(At(f, al(tmd + size), 0x200))) throw new Falha("criptografado", "");
            return "atualizacao";
        }
    }
}

/// every program started from here ends when this one does, however that happens
static class Filhos {
    [StructLayout(LayoutKind.Sequential)] struct Limits { public long a, b; public uint flags; public UIntPtr c, d; public uint e; public UIntPtr f; public uint g, h; public ulong i, j, k, l, m, n; public UIntPtr o, p, q, r; }
    [DllImport("kernel32.dll", CharSet = CharSet.Unicode)] static extern IntPtr CreateJobObject(IntPtr a, string n);
    [DllImport("kernel32.dll")] static extern bool SetInformationJobObject(IntPtr j, int kind, ref Limits l, int size);
    [DllImport("kernel32.dll", SetLastError = true)] static extern bool AssignProcessToJobObject(IntPtr j, IntPtr p);
    static readonly IntPtr job = Make();
    static IntPtr Make() { var j = CreateJobObject(IntPtr.Zero, null); var l = new Limits { flags = 0x2000 }; if (!SetInformationJobObject(j, 9, ref l, Marshal.SizeOf(typeof(Limits)))) throw new Exception("job"); return j; }
    public static void Prende(Process p) { AssignProcessToJobObject(job, p.Handle); }
    [StructLayout(LayoutKind.Sequential)] class Memory { public int size = 64; public uint load; public ulong total, free, a, b, c, d, e; }
    [DllImport("kernel32.dll")] static extern bool GlobalMemoryStatusEx([In, Out] Memory m);
    public static double Livre() { var m = new Memory(); return GlobalMemoryStatusEx(m) ? m.free / 1073741824.0 : 4; }
}

class Obra {
    const long MADE = 787321838; const int PICTURES = 419;
    static readonly string[] FLAGS = "clang -target aarch64-none-elf -mcpu=cortex-a57 -O2 -ffreestanding -ffp-contract=off -fno-math-errno -fPIC -fvisibility=hidden -fno-stack-protector -ffunction-sections -fno-unwind-tables -fno-asynchronous-unwind-tables -g0 -w".Split(' ');
    static readonly string[] LINK = "ld.lld -m aarch64elf -pie --no-dynamic-linker --gc-sections --allow-multiple-definition -z text -z now --pack-dyn-relocs=relr --strip-debug --defsym=nir_shader_clone=abort -o jogo.elf".Split(' ');
    readonly string pecas, pasta, cci, cia, saida; readonly Action<string, double, int[]> diz;
    readonly List<Process> vivos = new List<Process>(); readonly object tranca = new object(); volatile bool parar; Exception falha;
    public readonly List<string> Registro = new List<string>(); readonly Stopwatch relogio = Stopwatch.StartNew();
    /// diz(stage, part 0..1, what's done of the compiling)
    public Obra(string pecas, string pasta, string cci, string cia, string saida, Action<string, double, int[]> diz) { this.pecas = Path.GetFullPath(pecas); this.pasta = pasta; this.cci = Path.GetFullPath(cci); this.cia = Path.GetFullPath(cia); this.saida = Path.GetFullPath(saida); this.diz = diz; }
    void Marca(string s) { lock (Registro) Registro.Add((int)relogio.Elapsed.TotalSeconds + " s: " + s); }
    string Em(string n) { return Path.Combine(pasta, n); }
    string Peca(string n) { return Path.Combine(pecas, n); }

    public void Para() { parar = true; lock (vivos) foreach (var p in vivos) try { p.Kill(); } catch (Exception) { } }

    /// Windows' own way to put words into one line
    static string Junta(IEnumerable<string> words) {
        return string.Join(" ", words.Select(w => w.Length > 0 && w.IndexOfAny(" \t\"".ToCharArray()) < 0 ? w : "\"" + Regex.Replace(Regex.Replace(w, "(\\\\*)\"", "$1$1\\\""), "(\\\\+)$", "$1$1") + "\""));
    }
    string Roda(string exe, IEnumerable<string> words, Action<string> linha = null, string em = null, IDictionary<string, string> env = null) {
        if (parar) throw new OperationCanceledException();
        var i = new ProcessStartInfo(Peca(exe), Junta(words)) { UseShellExecute = false, CreateNoWindow = true, RedirectStandardError = true, RedirectStandardOutput = true, StandardErrorEncoding = Encoding.UTF8, WorkingDirectory = em ?? pasta };
        if (env != null) foreach (var e in env) i.EnvironmentVariables[e.Key] = e.Value;
        var said = new StringBuilder();
        using (var p = new Process { StartInfo = i }) {
            DataReceivedEventHandler hear = (_, d) => { if (d.Data == null) return; lock (said) { if (said.Length < 1 << 16) said.AppendLine(d.Data); } if (linha != null) linha(d.Data); };
            p.ErrorDataReceived += hear; p.OutputDataReceived += hear;
            lock (vivos) { if (parar) throw new OperationCanceledException(); p.Start(); vivos.Add(p); }
            Filhos.Prende(p); try { p.PriorityClass = ProcessPriorityClass.BelowNormal; } catch (Exception) { }
            p.BeginErrorReadLine(); p.BeginOutputReadLine(); p.WaitForExit();
            lock (vivos) vivos.Remove(p);
            if (parar) throw new OperationCanceledException();
            if (p.ExitCode != 0) throw new Exception(exe + " (" + p.ExitCode.ToString("X") + "): " + said.ToString(0, Math.Min(said.Length, 1500)));
        }
        return said.ToString();
    }

    // the few functions too big to be optimized in reasonable time go w/o it
    static readonly Regex Inteira = new Regex(@"^void \w+\(Context \*ctx\) \{\n[\s\S]*?^\}", RegexOptions.Multiline);
    string Leve(string c) {
        if (new FileInfo(c).Length <= 1 << 20 || Path.GetFileName(c) == "entries.c") return c;
        bool any = false; var latin = Encoding.GetEncoding(28591);
        var s = Inteira.Replace(File.ReadAllText(c, latin), m => { int n = m.Value.Count(x => x == '\n') + 1; if (n > 50001 || n > 20001 && Regex.Matches(m.Value, "case ").Count > 1000) { any = true; return "__attribute__((optnone,noinline)) " + m.Value; } return m.Value; });
        if (!any) return c;
        var to = Em("obj/" + Path.GetFileName(c)); File.WriteAllText(to, s, latin); return to;
    }
    void Compila(string name) {
        var from = Leve(Em("c/" + name + ".c")); var o = "obj/" + name + ".o";
        Roda("zig.exe", FLAGS.Concat(new[] { "-resource-dir", Peca("inc/res"), "-I" + Peca("inc"), "-Ic", "-c", from, "-o", o + ".tmp" }));
        File.Move(Em(o + ".tmp"), Em(o)); if (from != Em("c/" + name + ".c")) File.Delete(from);
    }

    /// the title itself at work, in a folder of its own w/ what it goes on from; what it makes goes to "jogo"
    void Joga(string[] what, Action<double> far) {
        var em = Em("j" + string.Join("-", what)); if (Directory.Exists(em)) Directory.Delete(em, true); Directory.CreateDirectory(em);
        var needs = what[0] == "inicio" ? new string[0] : what[0] == "vizinhos" ? new[] { "tabela", "nome" } : what[0] == "retratos" ? new[] { "cena" } : Directory.GetFiles(Em("jogo")).Select(Path.GetFileName).Where(n => n != "nome" && n != "cena").ToArray();
        foreach (var n in needs) File.Copy(Em("jogo/" + n), Path.Combine(em, n));
        Roda("portraits.exe", what, l => { var m = Regex.Match(l, @"^feito (\d+) (\d+)$"); if (m.Success) far(double.Parse(m.Groups[1].Value) / double.Parse(m.Groups[2].Value)); }, em, new Dictionary<string, string> { { "JOGO", cci }, { "ATUALIZACAO", cia }, { "PASTA", em } });
        // "cena" last: it says the rest is there
        var made = Directory.GetFiles(em).Select(Path.GetFileName).Where(n => !needs.Contains(n)).OrderBy(n => n == "cena").ToArray();
        if (made.Length == 0) throw new Exception(string.Join(" ", what) + ": nada feito");
        foreach (var n in made) { var to = Em("jogo/" + n); if (File.Exists(to)) File.Delete(to); File.Move(Path.Combine(em, n), to); }
        Directory.Delete(em, true);
    }

    public static int Maos() { return Math.Max(1, Math.Min(Environment.ProcessorCount - 2, (int)((Filhos.Livre() - 1) / .9))); }

    public void Faz() {
        // what's compiled already stays till the NRO is made, so a closed window goes on from there
        var id = File.ReadAllText(Peca("build-id.txt")).Trim() + " " + new FileInfo(cia).Length + " " + new FileInfo(cci).Length;
        if (!File.Exists(Em("id.txt")) || File.ReadAllText(Em("id.txt")) != id) { Limpa(); Directory.CreateDirectory(pasta); File.WriteAllText(Em("id.txt"), id); }
        foreach (var d in new[] { "obj", "jogo" }) Directory.CreateDirectory(Em(d));
        var root = new DriveInfo(Path.GetPathRoot(Path.GetFullPath(pasta))); if (root.AvailableFreeSpace < 4L << 30 && !File.Exists(Em("convertido.txt"))) throw new Falha("espaco", root.Name);
        diz("converter", 0, null);
        if (!File.Exists(Em("convertido.txt"))) {
            if (Directory.Exists(Em("c"))) Directory.Delete(Em("c"), true); Directory.CreateDirectory(Em("c"));
            bool over = false; var see = new Thread(() => { while (!over) { try { diz("converter", Math.Min(1, Directory.GetFiles(Em("c")).Length / 615.0), null); } catch (IOException) { } Thread.Sleep(300); } }) { IsBackground = true }; see.Start();
            string told; try { told = Roda("converter.exe", new[] { cia, Em("c") }); } finally { over = true; see.Join(); }
            if (!Regex.IsMatch(told, "^gerado \\d+ " + MADE + "\\s*$", RegexOptions.Multiline)) throw new Falha("versao", "");
            File.WriteAllText(Em("convertido.txt"), "ok"); Marca("convertido");
        }
        var names = Directory.GetFiles(Em("c"), "*.c").Select(Path.GetFileNameWithoutExtension).OrderBy(n => n, StringComparer.Ordinal).ToArray();
        var size = names.ToDictionary(n => n, n => new FileInfo(Em("c/" + n + ".c")).Length); long all = size.Values.Sum(), gone = 0; int done = 0;
        foreach (var n in names) if (File.Exists(Em("obj/" + n + ".o"))) { gone += size[n]; done++; }
        if (done > 0) Marca("retomado com " + done);
        var queue = new Queue<string>(names.Where(n => !File.Exists(Em("obj/" + n + ".o"))).OrderByDescending(n => size[n]));
        // the title runs beside the compiler: from nothing to a town first, then in parts the villagers and the pictures
        int many = Maos(), games = 0, most = Math.Max(1, Math.Min(4, many / 2)); var parts = new Queue<string[]>(); var ran = new Dictionary<string, double>(); bool begun = File.Exists(Em("jogo/cena"));
        Action cut = () => { foreach (var k in new[] { new { n = "vizinhos", of = 8, all = 60.0 }, new { n = "retratos", of = 42, all = (double)PICTURES } }) for (int i = 0; i < k.of; i++) if (File.Exists(Em("jogo/" + k.n[0] + i))) ran[k.n[0] + "" + i] = k.all / k.of; else parts.Enqueue(new[] { k.n, i + "", k.of + "" }); };
        if (begun) { ran["i"] = 30; cut(); } else parts.Enqueue(new[] { "inicio" });
        Action say = () => { double p; int[] n; lock (tranca) { p = .8 * gone / all + .2 * Math.Min(1, ran.Values.Sum() / (PICTURES + 90)); n = new[] { done, names.Length, Math.Min(PICTURES, (int)Math.Round(ran.Where(r => r.Key[0] == 'r').Sum(r => r.Value))) }; } diz("compilar", p, n); };
        Marca(many + " de cada vez, " + Filhos.Livre().ToString("0.0") + " GB livres"); say();
        ThreadStart work = () => {
            try { while (falha == null) {
                string name = null; string[] what = null; bool wait = false;
                lock (tranca) {
                    if (parts.Count > 0 && games < (queue.Count > 0 ? most : Math.Min(8, many))) { what = parts.Dequeue(); games++; }
                    else if (queue.Count > 0) name = queue.Dequeue();
                    else if (parts.Count > 0 || !begun) wait = true; else return;
                }
                if (wait) { Thread.Sleep(300); continue; }
                if (what != null) {
                    var key = what[0][0] + (what.Length > 1 ? what[1] : ""); double worth = what[0] == "inicio" ? 30 : (what[0] == "retratos" ? PICTURES : 60.0) / int.Parse(what[2]);
                    try { Joga(what, f => { lock (tranca) ran[key] = worth * f; say(); }); } finally { lock (tranca) games--; }
                    lock (tranca) { ran[key] = worth; if (what[0] == "inicio") { begun = true; cut(); Marca("jogo aberto"); } }
                } else { Compila(name); lock (tranca) { gone += size[name]; done++; if (done == names.Length) Marca("compilado"); } }
                say();
            } } catch (Exception e) { bool first; lock (tranca) { first = falha == null; if (first) falha = e; } if (first) Para(); }
        };
        var hands = Enumerable.Range(0, many).Select(_ => new Thread(work) { IsBackground = true }).ToArray(); foreach (var h in hands) h.Start(); foreach (var h in hands) h.Join();
        if (falha != null) { if (falha is OperationCanceledException) throw falha; throw new Exception(falha.Message, falha); }
        Marca("compilado e jogado"); diz("juntar", 0, null);
        Joga(new[] { "fim" }, _ => { }); Marca("retratos e cidade: " + string.Join(" ", new[] { "town", "looks", "wear", "mods" }.Select(n => new FileInfo(Em("jogo/" + n + ".bin")).Length))); diz("juntar", .3, null);
        // the three packs as an object the port finds by name
        var s = new StringBuilder(".section .rodata.given,\"a\"\n"); var packs = new[] { "town", "looks", "wear", "mods" };
        foreach (var n in packs) s.AppendFormat(".balign 16\n.globl given_{0}\n.hidden given_{0}\ngiven_{0}:\n.incbin \"jogo/{0}.bin\"\n", n);
        s.Append(".balign 8\n.globl given_sizes\n.hidden given_sizes\ngiven_sizes:\n.quad " + string.Join(", ", packs.Select(n => new FileInfo(Em("jogo/" + n + ".bin")).Length)) + "\n");
        File.WriteAllText(Em("given.s"), s.ToString()); Roda("zig.exe", new[] { "clang", "-target", "aarch64-none-elf", "-c", "given.s", "-o", "given.o" });
        File.WriteAllText(Em("objs.rsp"), string.Join("\n", names.Select(n => "obj/" + n + ".o"))); diz("juntar", .4, null);
        Roda("zig.exe", LINK.Concat(new[] { "-T", Peca("link.ld"), Peca("port.o"), "given.o", "@objs.rsp" })); Marca("juntado"); diz("juntar", .8, null);
        Nro(Em("jogo.elf"), saida + ".parte"); if (File.Exists(saida)) File.Delete(saida); File.Move(saida + ".parte", saida); Marca("NRO de " + new FileInfo(saida).Length + " bytes");
        Limpa(); diz("pronto", 1, null);
    }
    /// only what this program itself puts there
    void Limpa() {
        if (!Directory.Exists(pasta)) return;
        foreach (var d in Directory.GetDirectories(pasta)) { var n = Path.GetFileName(d); if (n == "c" || n == "obj" || n == "jogo" || Regex.IsMatch(n, "^j(inicio|fim|vizinhos-|retratos-)")) Directory.Delete(d, true); }
        foreach (var n in new[] { "id.txt", "convertido.txt", "given.s", "given.o", "objs.rsp", "jogo.elf" }) File.Delete(Em(n));
        if (!Directory.EnumerateFileSystemEntries(pasta).Any()) Directory.Delete(pasta);
    }

    /// an ELF of three segments into an NRO w/ its icon and its name card
    void Nro(string from, string to) {
        var elf = File.ReadAllBytes(from); Func<long, long> al = x => (x + 0xFFF) & ~0xFFFL; Func<long, long> q = at => BitConverter.ToInt64(elf, (int)at);
        long po = q(32), so = q(40); int pn = BitConverter.ToUInt16(elf, 56), sn = BitConverter.ToUInt16(elf, 60);
        var segs = Enumerable.Range(0, pn).Select(i => po + 56 * i).Where(p => BitConverter.ToInt32(elf, (int)p) == 1).Select(p => new { off = q(p + 8), va = q(p + 16), fs = q(p + 32), ms = q(p + 40) }).ToArray(); if (segs.Length != 3) throw new Exception("ELF com " + segs.Length + " partes");
        var d = segs[2]; long end = al(d.va + d.fs); var o = new byte[end]; foreach (var s in segs) Buffer.BlockCopy(elf, (int)s.off, o, (int)s.va, (int)s.fs);
        Action<int, long> put = (at, v) => Buffer.BlockCopy(BitConverter.GetBytes((uint)v), 0, o, at, 4); Array.Clear(o, 0x40, 0x40);
        put(0x10, 0x304f524e); put(0x14, 0); put(0x18, end); put(0x1c, 0); for (int i = 0; i < 3; i++) { put(0x20 + 8 * i, segs[i].va); put(0x24 + 8 * i, al(segs[i].fs)); } put(0x38, Math.Max(0, al(d.va + d.ms) - end)); put(0x3c, 0);
        for (int i = 0; i < sn; i++) { long h = so + 64L * i; if (BitConverter.ToInt32(elf, (int)h + 4) != 7) continue; int at = (int)q(h + 24); long z = q(h + 32); if (Encoding.ASCII.GetString(elf, at + 12, 4) == "GNU\0" && BitConverter.ToInt32(elf, at + 8) == 3) Buffer.BlockCopy(elf, at + 16, o, 0x40, (int)Math.Min(32, z - 16)); }
        byte[] icon = File.ReadAllBytes(Peca("icon.jpg")), nacp = File.ReadAllBytes(Peca("acnl.nacp"));
        using (var w = new BinaryWriter(File.Create(to))) { w.Write(o); w.Write(0x54455341); w.Write(0); w.Write(0x38L); w.Write((long)icon.Length); w.Write(0x38L + icon.Length); w.Write((long)nacp.Length); w.Write(0L); w.Write(0L); w.Write(icon); w.Write(nacp); }
    }
}
