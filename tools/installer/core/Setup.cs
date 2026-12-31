global using System;
global using System.IO;
global using System.Text;
global using System.Text.Json;
global using System.Text.RegularExpressions;
global using System.Linq;
global using System.Collections.Generic;
global using System.Security.Cryptography;
global using System.Diagnostics;

sealed class Index<T> : Dictionary<string, T>
{
    public Index() : base(StringComparer.OrdinalIgnoreCase) { }
}
record Entry(string original, string hash, string before = null);
record Mapping(int[] display, int[] skills);
record Edit(string previous, string current);
record IniEdit(bool added, string value, string old = null);
sealed class IniState
{
    public Index<IniEdit> keys = new();
    public bool header, partial;
}
sealed class Instance
{
    public string id = Guid.NewGuid().ToString("N"), build = "旧版";
    public bool enabled = true;
    public int installs;
    public string[] owned = [];
}
sealed class Journal
{
    public int version = 1, installCount;
    public string lang, watchFile;
    public Edit languageEdit;
    public IniState ini;
    public Index<Entry> files = new();
    public Index<Mapping> maps = new();
    public Index<Index<Entry>> batches = new();
    public Index<bool> directories = new();
    public Index<Instance> instances = new();
    public List<string> archive = new();
}
partial class Setup
{
    const string State = "BI-install.json", Legacy = "BI-data/install.json", Watch = "BI-data/watch.txt",
        Ids = "BI-data/ids.txt", Config = "battle_instinct.cfg", Marker = ".spirit-jutsu.json",
        Ini = "modengine.ini", Proxy = "dinput8.dll", Engine = "dinput8_modengine.dll",
        Focus = "auto_alt_tab.ps1", Self = "BI-Setup.exe", Param = "param/gameparam/gameparam.parambnd.dcx",
        Shop = "menu/03_001_shop.gfx";
    static readonly string[] Roots = [Self, "version.dll", Proxy, Engine, Ini, Focus, Config, Ids],
        Actions = ["chr/c0000_a000_hi.anibnd.dcx", "chr/c0000.anibnd.dcx", "chr/c0000.behbnd.dcx", "action/script/c0000_transition.hks"],
        TabAtlas = ["menu/hi/01_common.sblytbnd.dcx", "menu/hi/01_common.tpf.dcx"],
        Data = [Param,"event/common.emevd.dcx","msg/zhocn/item.msgbnd.dcx","msg/engus/item.msgbnd.dcx",
            "msg/zhotw/item.msgbnd.dcx","msg/thath/item.msgbnd.dcx","msg/jpnjp/item.msgbnd.dcx",
            "menu/02_200_mainmenu.gfx","menu/02_202_equipweaponselect.gfx", .. TabAtlas, Shop],
        Resources = [.. Actions, .. Data];
    static readonly StringComparer CI = StringComparer.OrdinalIgnoreCase;
    static readonly JsonSerializerOptions Json = new() { IncludeFields = true, PropertyNameCaseInsensitive = true };
    static readonly Regex Other = new(@"^dinput8_other(?:_\d+)?\.dll$", RegexOptions.IgnoreCase);
    static string Env(string key) => Environment.GetEnvironmentVariable("BI_" + key) ?? "";
    readonly string game = Env("GAME"), mode = Env("MODE"), setup = Env("SELF"), work = Environment.CurrentDirectory;
    string lang = Env("LANG"), active, build;
    string[] targets = Env("TARGETS").Split('|', StringSplitOptions.RemoveEmptyEntries);
    Journal state;
    bool upgrade, migrate;
    readonly Index<string> candidates = new(), observed = new();
    readonly HashSet<string> present = new(CI), watch = new(CI), prune = new(CI);
    static void Require(bool valid, string message)
    {
        if (!valid) throw new InvalidDataException(message);
    }
    static int Main(string[] args)
    {
        Console.OutputEncoding = new UTF8Encoding(false);
        if (args is not ["--setup"]) return AppendSteps.Run(args);
        try
        {
            Encoding.RegisterProvider(CodePagesEncodingProvider.Instance);
            return new Setup().Run();
        }
        catch (Exception ex)
        {
            Console.Error.WriteLine(ex.Message);
            Console.Error.WriteLine(ex.StackTrace);
            return 1;
        }
    }
    void CheckGame()
    {
        if (mode == "startup") return;
        foreach (var p in Process.GetProcessesByName("sekiro")) using (p)
        {
            Require(!CI.Equals(p.MainModule?.FileName, Path.Combine(game, "sekiro.exe")), "请先退出只狼 / Close Sekiro first");
        }
    }
    string DirectoryName(string name)
    {
        Require(!Regex.IsMatch(name, @"(?i)^(BI-data|BI-backups)(/|$)|\\"), "非法 Mod 目录：" + name);
        Local(name);
        return name;
    }
    void Load()
    {
        bool installed = Observe(State) != "-";
        migrate = !installed && Observe(Legacy) != "-";
        if (!installed && !migrate)
        {
            Require(mode is "install" or "scan", "mod安装日志不存在，卸载失败");
            Require(Observe(Ids) == "-" && Observe(Watch) == "-", "安装记录不完整");
            state = new();
        }
        else
        {
            using var doc = JsonDocument.Parse(File.ReadAllBytes(Local(migrate ? Legacy : State)));
            var root = doc.RootElement;
            state = root.Deserialize<Journal>(Json);
            if (state.version == 3)
            {
                foreach (var item in root.GetProperty("instances").EnumerateObject())
                {
                    item.Value.GetProperty("enabled").GetBoolean();
                    item.Value.GetProperty("id").GetString();
                    item.Value.GetProperty("owned").GetArrayLength();
                }
            }
        }
        if (!installed)
        {
            Require(state.version == 1, "mod安装日志不存在，卸载失败 / Unsupported installer state");
            state.version = 2;
            state.batches = new();
            state.directories = new();
            if (!Directory.Exists(Local("BI-backups"))) state.directories["BI-backups"] = true;
        }
        const string bad = "安装日志损坏";
        Require(state.version is 2 or 3 && (!installed || state.watchFile == Watch && state.lang is "zh" or "en"
            && state.files.Count > 0 && state.maps.Count > 0 && state.batches.Count > 0), bad);
        upgrade = state.version == 2;
        HashSet<string> allowed = new(Roots, CI), historical = new(CI);
        foreach (var d in state.maps.Keys)
            foreach (var r in Resources) allowed.Add(DirectoryName(d) + "/" + r);
        if (!upgrade)
        {
            Require(state.instances.Count == state.maps.Count, bad);
            foreach (var d in state.archive)
                foreach (var r in Resources) historical.Add(DirectoryName(d) + "/" + r);
        }
        var parents = allowed.SelectMany(Parents).Append("BI-backups").ToHashSet(CI);
        foreach (var d in state.directories.Keys)
        {
            Require(parents.Contains(d), "Invalid directory: " + d);
            Local(d);
        }
        bool Valid(string h) => h != null && Regex.IsMatch(h, "^[a-fA-F0-9]{64}$");
        Index<string> latest = new();
        foreach (var (id, b) in state.batches)
        {
            Require(Regex.IsMatch(id, "^BI-backups/[a-fA-F0-9]{32}$"), bad);
            foreach (var (n, e) in b)
            {
                Require((Valid(e.original) || e.original == "-") && (Valid(e.hash) || e.hash == "-"), bad);
                Require(n == Legacy || historical.Contains(n) || allowed.Contains(n) || Other.IsMatch(n), "Invalid journal path: " + n);
                latest[n] = e.hash;
            }
        }
        foreach (var (n, h) in latest)
            Require(historical.Contains(n) || h == "-" || state.files.GetValueOrDefault(n)?.hash == h, "安装日志不完整: " + n);
        foreach (var (n, e) in state.files)
        {
            Require(allowed.Contains(n) || Other.IsMatch(n), "Unknown managed path: " + n);
            Require(Valid(e.hash) && (e.original == "-" ? string.IsNullOrEmpty(e.before) : Valid(e.original) && !string.IsNullOrEmpty(e.before)), bad);
            if (string.IsNullOrEmpty(e.before)) continue;
            Require(Regex.IsMatch(e.before, "^BI-backups/[a-fA-F0-9]{32}/"), bad);
            var split = e.before.IndexOf('/', "BI-backups/".Length);
            var id = e.before[..split];
            var input = e.before[(split + 1)..];
            Require(CI.Equals(input, n) || historical.Contains(input) && Resources.Any(r => n.EndsWith("/" + r) && input.EndsWith("/" + r)), bad);
            if (migrate)
            {
                state.batches.TryAdd(id, new());
                state.batches[id][n] = new(e.original, e.hash);
            }
            else Require(state.batches.GetValueOrDefault(id)?.GetValueOrDefault(input)?.original == e.original, "安装日志缺少备份记录: " + n);
        }
        if (mode == "startup")
        {
            Require(installed, "Missing installation record");
            lang = state.lang;
        }
    }
    int Run()
    {
        Require(mode is "install" or "startup" or "uninstall" or "scan" or "disable" or "forget" &&
            lang is "zh" or "en" && File.Exists(Path.Combine(game, "sekiro.exe")), "Invalid installer arguments");
        CheckGame();
        Load();
        build = Digest(setup)[..10];
        active = ActiveDirectory();
        active = state.maps.Keys.FirstOrDefault(d => CI.Equals(d, active)) ?? active;
        FindInstances();
        if (mode == "scan") { Show(); return 0; }
        if (mode == "startup")
        {
            if (!present.Contains(active) || !state.instances[active].enabled) return 13;
            targets = [active];
        }
        if (mode is "install" or "startup")
        {
            if (targets.Length == 0) targets = [active];
            Require(targets.Length == 1 && candidates.ContainsKey(targets[0]), "请选择一个有效的 Mod 文件夹");
            var dest = candidates[targets[0]];
            Require(!state.instances.ContainsKey(dest) || present.Contains(dest), "原实例缺失，请先找回目录或清除失联记录：" + dest);
            Merge(dest);
        }
        else Remove();
        Publish();
        if (mode == "startup")
        {
            if (changes.ContainsKey(Ini) || changes.Keys.Any(n => Regex.IsMatch(n, @"(?i)^dinput8.*\.dll$"))) return 11;
            if (changes.ContainsKey(Ids) || Data.Any(r => changes.ContainsKey(active + "/" + r))) return 10;
            if (Actions.Any(r => changes.ContainsKey(active + "/" + r))) return 12;
        }
        return 0;
    }
}
