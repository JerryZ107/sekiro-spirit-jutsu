partial class Setup
{
    static readonly Regex Language = new(@"(?im)^([ \t#]*(?:ui language|界面语言)[ \t]*:[ \t]*)[^\r\n]*");
    string Configure()
    {
        string file = Path.Combine(work, "settings.cfg");
        string hash = Observe(Config);
        if (hash == "-" || mode != "startup" && state.lang != null && hash == Digest(Path.Combine(work, state.lang + ".cfg")))
            Copy(Path.Combine(work, lang + ".cfg"), file);
        else if (mode == "startup") Copy(Local(Config), file);
        else
        {
            string text = File.ReadAllText(Local(Config), new UTF8Encoding(false, true));
            var lines = Language.Matches(text);
            Require(lines.Count <= 1, Config + ": 配置文件中存在多个界面语言设置");
            string previous = lines.Count == 0 ? null : lines[0].Value;
            text = previous == null ? "# ui language: " + lang + "\r\n" + text : Language.Replace(text, "$1" + lang);
            string current = Language.Match(text).Value;
            if (previous != current)
            {
                if (state.languageEdit != null && state.languageEdit.current == previous) previous = state.languageEdit.previous;
                state.languageEdit = new(previous, current);
            }
            File.WriteAllText(file, text);
        }
        Install(Config, file);
        return file;
    }
    void UndoLanguage()
    {
        var edit = state.languageEdit;
        if (edit == null) return;
        string text = File.ReadAllText(Local(Config), new UTF8Encoding(false, true));
        var lines = Language.Matches(text);
        if (lines.Count != 1 || lines[0].Value != edit.current) return;
        var line = lines[0];
        int len = line.Length;
        if (string.IsNullOrEmpty(edit.previous))
        {
            if (line.Index != 0) return;
            len += Regex.Match(text[len..], @"^\r?\n").Length;
        }
        Queue(Config, Write("undo.cfg", text.Remove(line.Index, len).Insert(line.Index, edit.previous ?? "")));
    }
    void Tool(string mods, string exe, params string[] args)
    {
        var start = new ProcessStartInfo(Path.Combine(work, exe))
        {
            WorkingDirectory = work,
            UseShellExecute = false,
            CreateNoWindow = true,
            RedirectStandardError = true,
            StandardErrorEncoding = Encoding.UTF8
        };
        foreach (string arg in args) start.ArgumentList.Add(arg);
        using var p = Process.Start(start);
        string error = p.StandardError.ReadToEnd();
        p.WaitForExit();
        Require(p.ExitCode == 0, $"资源合并失败（{mods}） / Merge failed: " + (error.Length > 0 ? error : $"{exe} 异常退出，退出码 {p.ExitCode}"));
    }
    void Merge(string mods)
    {
        Loader(PrepareIni());
        watch.UnionWith(Roots);
        foreach (string n in new[] { Self, "version.dll", Focus })
        {
            string src = n == Self ? setup : Path.Combine(work, n);
            var h = Observe(n);
            if (h != "-" && h != Digest(src) && h != state.files.GetValueOrDefault(n)?.hash)
            {
                if (n == Focus) continue;
                Require(h == Previous.GetValueOrDefault(n), "已有其他组件，无法安全替换 / File conflict: " + n);
            }
            Install(n, src);
        }
        var config = Configure();
        string stage = Path.Combine(work, "stage"), tree = Path.Combine(work, "tree");
        Directory.CreateDirectory(stage);
        List<string> resources = [.. Actions];
        string atlasFlag = mods + "/disable_bi_tab_atlas.enable";
        watch.Add(atlasFlag);
        bool fixTabs = Observe(atlasFlag) == "-";
        List<string> retired = [];
        foreach (string r in Resources)
        {
            var n = mods + "/" + r;
            if (r == TabAtlas[0] && CorrectTabLayout(mods, n, fixTabs, retired)) continue;
            if (TabAtlas.Contains(r) || r == Shop && !fixTabs)
            {
                if (!state.files.TryGetValue(n, out var prior)) continue;
                var current = Observe(n);
                Require(current == "-" || current == prior.hash || current == prior.original,
                    "菜单文件已被其他修改替换，无法安全还原：" + n);
                if (current != "-") Queue(n, Backup(prior));
                state.files.Remove(n);
                retired.Add(n);
                continue;
            }
            watch.Add(n);
            var h = Observe(n);
            var e = state.files.GetValueOrDefault(n);
            var source = e != null && (h == "-" || e.hash == h) ? Backup(e) : h != "-" ? Local(n) : null;
            if (Actions.Contains(r)) continue;
            if (source == null)
            {
                watch.Add(r);
                source = Observe(r) != "-" ? Local(r) : Path.Combine(work, "base", r);
                if (!File.Exists(source)) {
                    Require(r != Shop, "缺少商店菜单：" + r);
                    continue;
                }
            }
            Copy(source, Path.Combine(tree, r));
            resources.Add(r);
        }
        var events = Local(mods + "/event");
        List<string> others = [];
        if (Directory.Exists(events)) foreach (var path in Directory.GetFiles(events, "*.emevd.dcx"))
        {
            var file = Path.GetFileName(path);
            if (CI.Equals(file, "common.emevd.dcx")) continue;
            var n = mods + "/event/" + file;
            watch.Add(n);
            Observe(n);
            others.Add(path);
        }
        Tool(mods, "AshinaStep.exe", "--prepare", game, stage, Local(mods));
        Require(CI.Equals(File.ReadAllText(Path.Combine(stage, "target.txt")), Local(mods)), "Mod directory changed");
        foreach (var r in Actions)
        {
            string pending = Path.Combine(stage, "pending", r);
            Copy(File.Exists(pending) ? pending : Local(mods + "/" + r), Path.Combine(tree, r));
        }
        var noEditor = mods + "/disable_bi_editor.enable";
        watch.Add(noEditor);
        if (Observe(noEditor) == "-") Tool(mods, "bi-stage.exe", tree);
        else Tool(mods, "bi-stage.exe", tree, "--no-editor");
        Environment.SetEnvironmentVariable("PATH", game + ";" + Environment.GetEnvironmentVariable("PATH"));
        var mapping = new Skills(tree, work).Apply(state.maps.GetValueOrDefault(mods), others);
        PatchPaper(Path.Combine(tree, Param), config);
        foreach (var r in resources) Install(mods + "/" + r, Path.Combine(tree, r));
        state.maps[mods] = mapping;
        if (CI.Equals(mods, active) || Observe(Ids) == "-") Install(Ids, Write("ids.txt", string.Join(" ", mapping.display)));
        state.instances.TryAdd(mods, new());
        var item = state.instances[mods];
        item.enabled = true;
        item.build = build;
        if (mode == "install") { item.installs++; state.installCount++; }
        state.lang = lang;
        Record(changes.Keys);
        // A retired resource can be restored to an existing third-party file.
        // Keep its rollback hash, but close ownership in the journal in either case.
        foreach (var n in retired)
        {
            state.batches.TryAdd(batch, new());
            state.batches[batch][n] = new(changes.ContainsKey(n) ? observed[n] : "-", "-");
        }
        Save(mods);
        if (!CI.Equals(mods, active)) return;
        watch.Add(mods + "/" + Marker);
        watch.Add(State);
        var lines = watch.Order(CI).Select(n => (changes.GetValueOrDefault(n)?.hash ?? Observe(n)) + "|" + n);
        Queue(Watch, Write("watch.txt", string.Join("\r\n", lines) + $"\r\nevents={others.Count + 1}|{mods}/event\r\n"));
    }
}
