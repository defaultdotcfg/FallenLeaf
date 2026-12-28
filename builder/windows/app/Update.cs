// a newer program from the project's releases: its one .zip is fetched, checked, then put in place, and it opens again
using System; using System.Collections; using System.Collections.Generic; using System.Diagnostics; using System.IO; using System.IO.Compression; using System.Linq; using System.Net; using System.Security.Cryptography; using System.Text.RegularExpressions; using System.Web.Script.Serialization; using System.Windows.Forms;

/// a release: its number, and its .zip's address, SHA-256 and size
class Lista { public Version Versao; public string Url, Soma; public long Tamanho; }
static class Atualiza {
#if TESTE
    const string API = "http://127.0.0.1:8944/latest", DE = "http://127.0.0.1:8944/";
#else
    const string API = "https://api.github.com/repos/defaultdotcfg/FallenLeaf/releases/latest", DE = "https://github.com/defaultdotcfg/FallenLeaf/releases/download/";
#endif
    const string PROGRAMA = "FallenLeaf.exe", PACOTE = "FallenLeaf.zip", PASTA = "FallenLeaf\\", VERSAO = "files\\version.txt", VELHO = ".old";
    static string Base { get { return AppDomain.CurrentDomain.BaseDirectory; } }
    static string Novas { get { return Path.Combine(Base, "files", "new"); } }
    /// "0.2", "v0.2" and "0.2.0" are the same one
    static Version Numero(string s) { var m = Regex.Match(s.Trim(), @"^v?(\d{1,6})\.(\d{1,6})(?:\.(\d{1,6}))?$"); return m.Success ? new Version(int.Parse(m.Groups[1].Value), int.Parse(m.Groups[2].Value), m.Groups[3].Success ? int.Parse(m.Groups[3].Value) : 0) : null; }
    public static Version Aqui() { try { return Numero(File.ReadAllText(Path.Combine(Base, VERSAO))); } catch (Exception) { return null; } }
    static Stream Abre(string url, out WebResponse r) {
        ServicePointManager.SecurityProtocol = (SecurityProtocolType)3072; // TLS 1.2, which isn't what this .NET begins with
        var q = (HttpWebRequest)WebRequest.Create(url); q.UserAgent = "FallenLeaf"; q.Timeout = q.ReadWriteTimeout = 20000; r = q.GetResponse(); return r.GetResponseStream();
    }
    /// the newer one there is, or null
    public static Lista Procura() {
        var here = Aqui(); if (here == null) return null; WebResponse r; string said;
        using (var s = Abre(API, out r)) using (r) { var b = new char[1 << 20]; using (var t = new StreamReader(s)) said = new string(b, 0, t.ReadBlock(b, 0, b.Length)); }
        var all = (Dictionary<string, object>)new JavaScriptSerializer().DeserializeObject(said); var v = Numero((string)all["tag_name"]); if (v == null || v <= here) return null;
        foreach (Dictionary<string, object> a in (IEnumerable)all["assets"]) if ((string)a["name"] == PACOTE) {
            var l = new Lista { Versao = v, Url = (string)a["browser_download_url"], Tamanho = Convert.ToInt64(a["size"]) }; var m = Regex.Match(a["digest"] as string ?? "", "^sha256:([0-9a-f]{64})$");
            if (!m.Success || !l.Url.StartsWith(DE, StringComparison.Ordinal)) return null; l.Soma = m.Groups[1].Value; return l;
        }
        return null;
    }
    /// what an update left behind goes away the next time it opens
    public static void Varre() {
        try { var p = Path.Combine(Base, "files"); foreach (var f in Directory.GetFiles(p, "*" + VELHO, SearchOption.AllDirectories).Concat(new[] { Application.ExecutablePath + VELHO })) try { File.Delete(f); } catch (Exception) { } if (Directory.Exists(Novas)) Directory.Delete(Novas, true); } catch (Exception) { }
    }
    static string Lugar(string n) { return n == PROGRAMA ? Application.ExecutablePath : Path.Combine(Base, n); }
    public static void Instala(Lista to, Action<double> far) {
        if (Directory.Exists(Novas)) Directory.Delete(Novas, true); var root = Path.GetFullPath(Path.Combine(Novas, "x")) + "\\"; Directory.CreateDirectory(root); var names = new List<string>();
        var zip = Path.Combine(Novas, PACOTE); WebResponse r; string sum;
        using (var s = Abre(to.Url, out r)) using (r) using (var f = File.Create(zip)) using (var h = SHA256.Create()) { var b = new byte[1 << 16]; int k; long got = 0; while ((k = s.Read(b, 0, b.Length)) > 0) { got += k; if (got > to.Tamanho) break; f.Write(b, 0, k); h.TransformBlock(b, 0, k, null, 0); far((double)got / to.Tamanho); } h.TransformFinalBlock(b, 0, 0); sum = BitConverter.ToString(h.Hash).Replace("-", "").ToLowerInvariant(); }
        if (sum != to.Soma) throw new InvalidDataException(PACOTE + ": SHA-256");
        using (var z = ZipFile.OpenRead(zip)) foreach (var e in z.Entries) { // nothing but the program itself and what's in "files"
            var full = e.FullName.Replace('/', '\\'); var name = full.StartsWith(PASTA, StringComparison.Ordinal) ? full.Substring(PASTA.Length) : ""; var at = Path.GetFullPath(root + name);
            if (name != PROGRAMA && !name.StartsWith("files\\", StringComparison.Ordinal) || at != root + name) throw new InvalidDataException(PACOTE + ": " + full);
            Directory.CreateDirectory(Path.GetDirectoryName(at)); e.ExtractToFile(at); names.Add(name); }
        File.Delete(zip); if (!names.Contains(PROGRAMA) || !names.Remove(VERSAO) || !to.Versao.Equals(Numero(File.ReadAllText(root + VERSAO)))) throw new InvalidDataException(PACOTE + ": " + to.Versao); names.Add(VERSAO);
        // all of it is here and right: each goes into place, the old ones aside till it opens again, the number last. If one can't, all go back
        var done = new List<string>(); Action<string, string> swap = (from, at) => { Directory.CreateDirectory(Path.GetDirectoryName(at)); if (File.Exists(at + VELHO)) File.Delete(at + VELHO); if (File.Exists(at)) File.Move(at, at + VELHO); done.Add(at); File.Move(from, at); };
        try { foreach (var n in names) swap(root + n, Lugar(n)); }
        catch (Exception) { foreach (var at in Enumerable.Reverse(done)) { if (File.Exists(at)) File.Delete(at); if (File.Exists(at + VELHO)) File.Move(at + VELHO, at); } throw; }
    }
    public static void Reabre() { Process.Start(new ProcessStartInfo(Application.ExecutablePath, "--reaberto") { UseShellExecute = false }); }
}
