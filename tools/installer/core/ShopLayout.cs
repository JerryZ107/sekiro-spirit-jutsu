extern alias legacy;
using legacy::SoulsFormats;

partial class Setup
{
    // This layout compensates for the old shop height. Its BC7 artwork is
    // still at the stock coordinates. Leave other layouts and textures alone.
    const string ShiftedLayout = "1246BD7C0835A3185CF4FAB5440C111890FF2787A38D0F0E8673DE4C6EA6FEE7";
    const string MatchingTexture = "B40BF358DCE0FB3DE9D1C3B9C1151C33334D24149C85492C100DDA42DEF7D266";

    bool CorrectTabLayout(string mods, string name, bool enabled, List<string> retired)
    {
        watch.Add(name);
        var current = Observe(name);
        var prior = state.files.GetValueOrDefault(name);
        bool ours = prior?.original == ShiftedLayout;
        if (ours && current != prior.hash && current != prior.original)
        {
            // An external replacement or removal supersedes our old backup.
            state.files.Remove(name);
            retired.Add(name);
            return true;
        }
        if (!enabled || current != ShiftedLayout && !ours) return false;
        var texture = mods + "/" + TabAtlas[1];
        watch.Add(texture);
        if (Observe(texture) != MatchingTexture) return false;
        string source = ours ? Backup(prior) : Local(name);
        var binder = BND4.Read(source);
        var layout = binder.Files.Single(f => Path.GetFileName(f.Name) == "SB_In_Game.layout");
        var xml = Encoding.UTF8.GetString(layout.Bytes);
        foreach (var (icon, x, oldY, y) in new[] {
            ("Item", 2498, 2758, 2796), ("valuable", 2354, 2782, 2822), ("Material", 2914, 3050, 3088)
        })
        {
            string prefix = $"name=\"MENU_TB_{icon}.png\" x=\"{x}\" y=\"";
            string old = prefix + oldY + "\"";
            Require(xml.Split(old).Length == 2, "图标布局冲突：" + icon);
            xml = xml.Replace(old, prefix + y + "\"");
        }
        layout.Bytes = Encoding.UTF8.GetBytes(xml);
        var output = Path.Combine(work, "shop-layout.dcx");
        binder.Write(output, DCX.Type.DCX_DFLT_11000_44_9);
        var check = BND4.Read(output);
        Require(check.Files.Count == binder.Files.Count && check.Files.Zip(binder.Files)
            .All(p => p.First.Name == p.Second.Name && p.First.Bytes.SequenceEqual(p.Second.Bytes)),
            "商店图标布局回读失败");
        Install(name, output);
        return true;
    }
}
