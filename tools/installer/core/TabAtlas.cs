extern alias legacy;
using legacy::SoulsFormats;
using System.Xml.Linq;

partial class Setup
{
    // Copy complete BC7 blocks including the two-pixel horizontal gutter.
    // Keep the original texels intact for any other references to SB_In_Game.
    static void RelocateTabs(string tree)
    {
        string layout = Path.Combine(tree, TabAtlas[0]), textures = Path.Combine(tree, TabAtlas[1]);
        Require(File.Exists(layout) && File.Exists(textures), "图标修正需要完整的高清菜单图集及布局");
        var binder = BND4.Read(layout);
        var tpf = TPF.Read(textures);
        BinderFile Layout(string name) => binder.Files.Single(f => Path.GetFileName(f.Name) == name + ".layout");
        byte[] Atlas(string name, int w, int h)
        {
            var d = tpf.Textures.Single(t => t.Name == name).Bytes;
            int At(int i) => BitConverter.ToInt32(d, i);
            Require(d.Length == 148 + w*h && At(0) == 0x20534444 && At(12) == h && At(16) == w &&
                At(28) == 1 && At(84) == 0x30315844 && At(128) == 98, name + " 不是预期的单层 BC7 图集");
            return d;
        }
        var src = Atlas("SB_In_Game", 4096, 4096);
        var dst = Atlas("SB_Boss_02", 1024, 512);
        var from = Layout("SB_In_Game");
        var to = Layout("SB_Boss_02");
        string oldText = Encoding.UTF8.GetString(from.Bytes), newText = Encoding.UTF8.GetString(to.Bytes);
        var a = XElement.Parse(oldText);
        var b = XElement.Parse(newText);
        Require((string)a.Attribute("imagePath") == "SB_In_Game.png" &&
                (string)b.Attribute("imagePath") == "SB_Boss_02.png", "菜单图集引用异常");
        (string name, int x, int y, int left)[] tabs =
            [("Item",2498,2796,552), ("valuable",2354,2822,708), ("Material",2914,3088,864)];
        static int N(XElement e, string key) => (int)e.Attribute(key);
        static Span<byte> Block(byte[] data, int width, int x, int y) =>
            data.AsSpan(148 + y*width + x*4, 16);
        var blank = Convert.FromHexString("800000000000000000000000ACAAAAAA");
        bool changed = false;
        foreach (var (name, x, y, left) in tabs)
        {
            string key = "MENU_TB_" + name + ".png";
            var item = a.Elements().Concat(b.Elements()).Single(e => (string)e.Attribute("name") == key);
            bool installed = item.Parent == b;
            int top = 4 + y%4;
            Require(N(item,"width")==140 && N(item,"height")==142 && N(item,"half")==0 &&
                N(item,"x")== (installed ? left+2 : x) && N(item,"y")== (installed ? top : y),
                key + " 图标布局冲突");
            Require(!b.Elements().Any(e => e != item && N(e,"x") < left+144 &&
                N(e,"x")+N(e,"width") > left && N(e,"y") < 152), key + " 目标区域已占用");
            for (int row=0; row<144; row+=4)
            for (int col=0; col<144; col+=4)
            {
                var source = Block(src,4096,x-2+col,y-y%4+row);
                var target = Block(dst,1024,left+col,4+row);
                if (target.SequenceEqual(source)) continue;
                Require(!installed && target.SequenceEqual(blank), key + " 目标纹理冲突");
                source.CopyTo(target);
            }
            if (installed) continue;
            var tag = Regex.Match(oldText, "<SubTexture[^<>]*name=\"" + Regex.Escape(key) + "\"[^<>]*/>");
            Require(tag.Success, key + " 无法安全迁移");
            oldText = oldText.Remove(tag.Index, tag.Length);
            item.SetAttributeValue("x",left+2);
            item.SetAttributeValue("y",top);
            newText = newText.Insert(newText.LastIndexOf("</TextureAtlas>", StringComparison.Ordinal),
                "\t" + item.ToString(SaveOptions.DisableFormatting).Replace(" />","/>") + "\n");
            changed = true;
        }
        if (!changed) return;
        from.Bytes = Encoding.UTF8.GetBytes(oldText);
        to.Bytes = Encoding.UTF8.GetBytes(newText);
        const DCX.Type fmt = DCX.Type.DCX_DFLT_11000_44_9;
        var lb = binder.Write(fmt);
        var tb = tpf.Write(fmt);
        Require(BND4.Read(lb).Files.Select(f => f.Bytes).Zip(binder.Files).All(p => p.First.SequenceEqual(p.Second.Bytes))
            && TPF.Read(tb).Textures.Zip(tpf.Textures).All(p => p.First.Name == p.Second.Name &&
                p.First.Bytes.SequenceEqual(p.Second.Bytes)), "图集回读不一致");
        File.WriteAllBytes(layout,lb);
        File.WriteAllBytes(textures,tb);
    }
}
