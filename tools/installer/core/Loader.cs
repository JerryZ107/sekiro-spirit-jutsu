using System.Reflection.PortableExecutable;

partial class Setup
{
    static readonly Index<string> Required = new()
    {
        ["loadUXMFiles"] = "0",
        ["useModOverrideDirectory"] = "1",
        ["modOverrideDirectory"] = "\"\\mods\""
    };
    static readonly Index<string> Previous = new()
    {
        [Proxy] = "591212295589D1EBEFB2B13F2B6A6D97F1D0DD36FC501CBC1328F50E71355B90",
        ["version.dll"] = "695D8F94FF4458A15202CC7FDFB474DCF1840CAF3099CC877FF9604E4EA04529"
    };
    record Setting(int index, string prefix, string value, string suffix);
    sealed class Document
    {
        public int header = -1, first = -1;
        public string chain = "", nl;
        public Encoding encoding;
        public List<string> lines;
        public Index<Setting> keys = new();
        public Document(string path)
        {
            var bytes = File.ReadAllBytes(path);
            string text;
            try
            {
                using var reader = new StreamReader(path, new UTF8Encoding(false, true), true);
                text = reader.ReadToEnd();
                encoding = reader.CurrentEncoding;
            }
            catch (DecoderFallbackException)
            {
                encoding = Encoding.GetEncoding(System.Globalization.CultureInfo.CurrentCulture.TextInfo.ANSICodePage);
                text = encoding.GetString(bytes);
            }
            Require(!text.Contains('\0') && encoding.GetPreamble().Concat(encoding.GetBytes(text)).SequenceEqual(bytes), "无法无损读取 modengine.ini");
            nl = text.Contains("\r\n") || !text.Contains('\n') ? "\r\n" : "\n";
            lines = Regex.Matches(text, @"[^\n]*\n|[^\n]+$").Select(m => m.Value).ToList();
            string section = "";
            for (int i = 0; i < lines.Count; i++)
            {
                var line = lines[i];
                var m = Regex.Match(line, @"^\s*\[([^\]]+)\]");
                if (m.Success)
                {
                    section = m.Groups[1].Value.Trim().ToLowerInvariant();
                    if (section == "files")
                    {
                        Require(header < 0, "modengine.ini: duplicate [files]");
                        header = i;
                    }
                    continue;
                }
                if (section is not ("" or "files" or "misc")) continue;
                m = Regex.Match(line, @"^([ \t]*(\w+)[ \t]*=[ \t]*)(""[^""\r\n]*""|[^"";#\r\n]*?)([ \t]*(?:[;#][^\r\n]*)?\r?\n?)\z");
                if (!m.Success)
                {
                    Require(!Regex.IsMatch(line, @"(?i)^\s*(useModOverrideDirectory|modOverrideDirectory|loadUXMFiles|chainDInput8DLLPath)\b"),
                        "modengine.ini: invalid setting " + line);
                    continue;
                }
                var key = m.Groups[2].Value;
                var value = m.Groups[3].Value;
                if (CI.Equals(key, "chainDInput8DLLPath") && section != "files")
                {
                    Require(chain == "", "modengine.ini: duplicate chainDInput8DLLPath");
                    chain = Regex.Replace(value.Trim('"').Replace('\\', '/').TrimStart('/'), @"^(\./)+", "");
                }
                if (section == "misc" || !Required.ContainsKey(key)) continue;
                Require(keys.TryAdd(key, new(i, m.Groups[1].Value, value, m.Groups[4].Value)), "modengine.ini: duplicate " + key);
                if (section == "" && first < 0) first = i;
            }
            Require(first < 0 || header < 0, "modengine.ini: ambiguous [files] settings");
        }
        public string Write(string work)
        {
            string path = Path.Combine(work, "merged.ini");
            File.WriteAllText(path, string.Concat(lines), encoding);
            return path;
        }
    }
    string ActiveDirectory()
    {
        if (Observe(Ini) == "-") return "mods";
        var dir = new Document(Local(Ini)).keys.GetValueOrDefault("modOverrideDirectory")?.value;
        if (string.IsNullOrEmpty(dir) || dir == "\"\"") return "mods";
        return DirectoryName(Regex.Replace(dir.Trim('"').Replace('\\', '/').TrimEnd('/'), @"^/?(\./)*", ""));
    }
    string PrepareIni()
    {
        watch.Add(Ini);
        var hash = Observe(Ini);
        if (hash == "-")
        {
            Install(Ini, Path.Combine(work, Ini));
            state.ini = null;
            return "";
        }
        var doc = new Document(Local(Ini));
        var journal = state.ini ??= new();
        if (state.files.TryGetValue(Ini, out var entry) && entry.hash != hash) journal.partial = true;
        List<string> missing = [];
        foreach (var (key, target) in Required)
        {
            if (!doc.keys.TryGetValue(key, out var item))
            {
                missing.Add(key + "=" + target);
                journal.keys[key] = new(true, target);
                continue;
            }
            if (journal.keys.GetValueOrDefault(key)?.value != item.value) journal.keys.Remove(key);
            var value = item.value.Trim('"');
            bool directory = key == "modOverrideDirectory";
            if (directory && value != "" || value == target) continue;
            Require(directory || value is "" or "0" or "1", "modengine.ini: invalid " + key);
            string want = !directory && item.value.StartsWith('"') ? "\"" + target + "\"" : target;
            journal.keys[key] = new(false, want, item.value);
            doc.lines[item.index] = item.prefix + want + item.suffix;
        }
        int at = doc.header;
        if (at < 0)
        {
            at = Math.Max(0, doc.first);
            doc.lines.Insert(at, "[files]" + doc.nl);
            journal.header = true;
        }
        if (missing.Count > 0 && !doc.lines[at].EndsWith('\n')) doc.lines[at] += doc.nl;
        foreach (var line in missing) doc.lines.Insert(++at, line + doc.nl);
        Install(Ini, doc.Write(work));
        return doc.chain;
    }
    void UndoIni()
    {
        if (state.ini == null) return;
        var doc = new Document(Local(Ini));
        foreach (var key in Required.Keys)
        {
            if (!state.ini.keys.TryGetValue(key, out var prior) || !doc.keys.TryGetValue(key, out var item) || item.value != prior.value) continue;
            if (!prior.added) doc.lines[item.index] = item.prefix + prior.old + item.suffix;
            else if (item.prefix == key + "=" && item.suffix.Trim() == "") doc.lines[item.index] = "";
        }
        if (state.ini.header && doc.header >= 0 && doc.lines[doc.header].Trim() == "[files]" &&
            !doc.lines.Skip(doc.header + 1).TakeWhile(l => !l.TrimStart().StartsWith('[')).Any(l => Regex.IsMatch(l, @"^\s*[^;#\s]")))
            doc.lines[doc.header] = "";
        Queue(Ini, doc.Write(work));
    }
    static bool IsEngine(string path)
    {
        using var pe = new PEReader(File.OpenRead(path));
        var h = pe.PEHeaders;
        Require(h.IsDll && h.CoffHeader.Machine == Machine.Amd64 && h.CorHeader == null, "需要原生 64 位 DLL / Unsupported proxy: " + path);
        var bytes = File.ReadAllBytes(path);
        foreach (var enc in new[] { Encoding.Unicode, Encoding.ASCII })
        {
            string text = enc.GetString(bytes);
            bool Has(string s) => text.Contains(s, StringComparison.OrdinalIgnoreCase);
            Require(!(Has("battle_instinct.cfg") && Has(Engine)), "无法识别的魄术版本：" + path);
            if (Has(Ini) && Has("useModOverrideDirectory") && Has("chainDInput8DLLPath")) return true;
        }
        return false;
    }
    void Loader(string chain)
    {
        var proxy = Observe(Proxy);
        var engine = Observe(Engine);
        watch.Add(Proxy);
        watch.Add(Engine);
        Require(!CI.Equals(chain, Proxy) && !CI.Equals(chain, Engine), "modengine.ini: recursive chainDInput8DLLPath=" + chain);
        if (chain != "") watch.Add(chain);
        var chainHash = chain == "" ? null : Observe(chain);
        var src = Local(Proxy);
        bool foreign = proxy != "-" && proxy != Digest(Path.Combine(work, Proxy)) && proxy != Previous[Proxy] && proxy != state.files.GetValueOrDefault(Proxy)?.hash;
        bool isEngine = foreign && IsEngine(src);
        if (engine != "-")
        {
            Require(engine == Digest(Path.Combine(work, Engine)) || IsEngine(Local(Engine)), "ModEngine 文件名被其他组件占用：" + Engine);
            Require(!isEngine || proxy == engine || engine == state.files.GetValueOrDefault(Engine)?.hash, "检测到两份不同的 ModEngine");
        }
        if (isEngine) Install(Engine, src);
        else if (engine == "-") Install(Engine, Path.Combine(work, Engine));
        if (foreign && !isEngine && chainHash != proxy)
        {
            var match = Directory.GetFiles(game, "dinput8_*.dll").Select(Path.GetFileName).FirstOrDefault(n => Observe(n) == proxy);
            if (match == null)
            {
                match = "dinput8_other.dll";
                for (int i = 2; Observe(match) != "-" || CI.Equals(chain, match); i++) match = $"dinput8_other_{i}.dll";
                Install(match, src);
            }
            watch.Add(match);
        }
        foreach (var n in state.files.Keys.Where(name => Other.IsMatch(name)).ToArray())
        {
            var e = state.files[n];
            var h = Observe(n);
            Require(h == "-" || h == e.hash, "链载文件已改变：" + n);
            if (foreign && (isEngine || e.hash != proxy || chainHash == proxy) && !CI.Equals(chain, n))
            {
                Queue(n, null);
                state.files.Remove(n);
                continue;
            }
            watch.Add(n);
            if (h == "-" && !changes.ContainsKey(n))
            {
                var backup = Backup(state.files[Proxy]);
                Require(backup != null && Digest(backup) == e.hash, "Missing proxy backup: " + n);
                Queue(n, backup);
            }
        }
        Install(Proxy, Path.Combine(work, Proxy));
    }
}
