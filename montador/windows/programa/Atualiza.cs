// a newer builder from the project's releases: only the parts that changed are fetched, each one checked, then put in place, and it opens again
using System; using System.Collections.Generic; using System.Diagnostics; using System.IO; using System.IO.Compression; using System.Linq; using System.Net; using System.Security.Cryptography; using System.Text.RegularExpressions; using System.Windows.Forms;

/// montador.txt: "versao 0.2.0", then a "parte NAME.zip SHA256 SIZE" for each part. The one in "pecas" says what's here
class Lista {
    public Version Versao = new Version(0, 0); public readonly Dictionary<string, string> Partes = new Dictionary<string, string>(); public readonly Dictionary<string, long> Tamanho = new Dictionary<string, long>(); public string Texto = "";
    public static Lista Le(string s) {
        var l = new Lista { Texto = s };
        foreach (var line in s.Split('\n').Select(x => x.Trim()).Where(x => x.Length > 0)) {
            var v = Regex.Match(line, @"^versao (\d+\.\d+(\.\d+)?)$"); if (v.Success) { l.Versao = new Version(v.Groups[1].Value); continue; }
            var p = Regex.Match(line, @"^parte ([a-z]+\.zip) ([0-9a-f]{64}) (\d{1,10})$"); if (!p.Success) throw new InvalidDataException("montador.txt"); l.Partes[p.Groups[1].Value] = p.Groups[2].Value; l.Tamanho[p.Groups[1].Value] = long.Parse(p.Groups[3].Value);
        }
        if (l.Versao.Major + l.Versao.Minor == 0 || l.Partes.Count == 0) throw new InvalidDataException("montador.txt"); return l;
    }
}
static class Atualiza {
#if TESTE
    const string DE = "http://127.0.0.1:8944/";
#else
    const string DE = "https://github.com/defaultdotcfg/FallenLeaf/releases/latest/download/";
#endif
    const string PROGRAMA = "FallenLeaf-Montador.exe", VELHO = ".velho";
    static string Base { get { return AppDomain.CurrentDomain.BaseDirectory; } }
    static string Novas { get { return Path.Combine(Base, "pecas", "novas"); } }
    public static Lista Aqui() { try { return Lista.Le(File.ReadAllText(Path.Combine(Base, "pecas", "montador.txt"))); } catch (Exception) { return null; } }
    static Stream Abre(string name, out WebResponse r) {
        ServicePointManager.SecurityProtocol = (SecurityProtocolType)3072; // TLS 1.2, which isn't what this .NET begins with
        var q = (HttpWebRequest)WebRequest.Create(DE + name); q.UserAgent = "FallenLeaf-Montador"; q.Timeout = q.ReadWriteTimeout = 20000; r = q.GetResponse(); return r.GetResponseStream();
    }
    /// the newer one there is, or null
    public static Lista Procura() {
        var here = Aqui(); if (here == null) return null; WebResponse r;
        using (var s = Abre("montador.txt", out r)) using (r) { var b = new char[1 << 16]; using (var t = new StreamReader(s)) { var there = Lista.Le(new string(b, 0, t.ReadBlock(b, 0, b.Length))); return there.Versao > here.Versao ? there : null; } }
    }
    /// what an update left behind goes away the next time it opens
    public static void Varre() {
        try { var p = Path.Combine(Base, "pecas"); foreach (var f in Directory.GetFiles(p, "*" + VELHO, SearchOption.AllDirectories).Concat(new[] { Application.ExecutablePath + VELHO })) try { File.Delete(f); } catch (Exception) { } if (Directory.Exists(Novas)) Directory.Delete(Novas, true); } catch (Exception) { }
    }
    static string Lugar(string n) { return n == PROGRAMA ? Application.ExecutablePath : Path.Combine(Base, n); }
    public static void Instala(Lista to, Action<double> far) {
        var here = Aqui(); var need = to.Partes.Where(p => { string h; return !here.Partes.TryGetValue(p.Key, out h) || h != p.Value; }).Select(p => p.Key).ToArray(); long all = Math.Max(1, need.Sum(n => to.Tamanho[n])), got = 0;
        if (Directory.Exists(Novas)) Directory.Delete(Novas, true); var root = Path.GetFullPath(Path.Combine(Novas, "x")) + "\\"; Directory.CreateDirectory(root); var names = new List<string>();
        foreach (var n in need) {
            var zip = Path.Combine(Novas, n); WebResponse r; string sum;
            using (var s = Abre(n, out r)) using (r) using (var f = File.Create(zip)) using (var h = SHA256.Create()) { var b = new byte[1 << 16]; int k; long own = 0; while ((k = s.Read(b, 0, b.Length)) > 0) { own += k; if (own > to.Tamanho[n]) break; f.Write(b, 0, k); h.TransformBlock(b, 0, k, null, 0); got += k; far((double)got / all); } h.TransformFinalBlock(b, 0, 0); sum = BitConverter.ToString(h.Hash).Replace("-", "").ToLowerInvariant(); }
            if (sum != to.Partes[n]) throw new InvalidDataException(n + ": SHA-256");
            using (var z = ZipFile.OpenRead(zip)) foreach (var e in z.Entries) { // nothing but the program itself and what's in "pecas"
                var name = e.FullName.Replace('/', '\\'); var at = Path.GetFullPath(root + name); if (name != PROGRAMA && !name.StartsWith("pecas\\") || at != root + name) throw new InvalidDataException(n + ": " + name);
                Directory.CreateDirectory(Path.GetDirectoryName(at)); e.ExtractToFile(at); names.Add(name); }
            File.Delete(zip);
        }
        File.WriteAllText(Path.Combine(Novas, "montador.txt"), to.Texto);
        // all of it is here and right: each goes into place, the old ones aside till it opens again. If one can't, all go back
        var done = new List<string>(); Action<string, string> swap = (from, at) => { Directory.CreateDirectory(Path.GetDirectoryName(at)); if (File.Exists(at + VELHO)) File.Delete(at + VELHO); if (File.Exists(at)) File.Move(at, at + VELHO); done.Add(at); File.Move(from, at); };
        try { foreach (var n in names) swap(root + n, Lugar(n)); swap(Path.Combine(Novas, "montador.txt"), Path.Combine(Base, "pecas", "montador.txt")); }
        catch (Exception) { foreach (var at in Enumerable.Reverse(done)) { if (File.Exists(at)) File.Delete(at); if (File.Exists(at + VELHO)) File.Move(at + VELHO, at); } throw; }
    }
    public static void Reabre() { Process.Start(new ProcessStartInfo(Application.ExecutablePath, "--reaberto") { UseShellExecute = false }); }
}
