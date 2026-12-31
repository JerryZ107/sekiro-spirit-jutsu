using System;
using System.IO;
using System.IO.Compression;
using System.Linq;
using System.Diagnostics;
using System.Security.Cryptography;
using System.Reflection;
using System.Text;
using System.Text.RegularExpressions;
using System.Windows.Forms;
using Microsoft.Win32;

class Launcher {
    const string ChangesZh =
        "【持有物品】\n默认修正高清菜单中消耗品、贵重物品和素材图标向上错位的问题。\n\n" +
        "【Mod 管理】\n可检测和分别卸载多个目录。只有已启用的目录会自动合并资源，最后一个实例移除时才清理共享组件。\n\n" +
        "【搓招设置】\n流派招式和义手忍具可通过详情页新增的第三格设置搓招键位。\n\n" +
        "【解锁条件】\n" +
        "• 游戏开局解锁纸人替伤、夺魄。\n" +
        "• 击败弦一郎后解锁心流。\n" +
        "• 获得苇名流秘籍后解锁左右侧身。\n" +
        "• 获得苇名无心流秘籍后解锁秘传一心。\n" +
        "• 击败特殊敌人后解锁心中版本。\n\n" +
        "【纸人】\n" +
        "• 提高纸人初始上限。\n" +
        "• 恶业之常时效果可提升更多纸人上限。\n" +
        "• 纸人漂流提供更多临时纸人。\n\n" +
        "【锁定视角朝向】\n可在「设置 → 视角选项」中开关锁定视角朝向：开启后始终以镜头水平前方为正面，移动与出招都走游戏原生锁定逻辑，镜头本身不锁定。冲刺回正和防御回正可单独开启，仅在未锁定且无方向输入时生效。\n\n" +
        "多周目推荐：复兴 Mod + 剑术大师 Mod";

    const string ChangesEn =
        "Inventory\nCorrects the vertical offset of the Quick Items, Key Items and Materials icons in the high-resolution menu. Enabled by default.\n\n" +
        "Mod management\nManage multiple folders independently. Only enabled folders receive automatic merges. Shared components are removed with the last installation.\n\n" +
        "Combo inputs\nUse the new third slot on the details page for a Combat Art or Prosthetic Tool to set its input sequence.\n\n" +
        "Unlocks\n" +
        "• Paper Ward and Soul Reap are available from the start.\n" +
        "• Defeat Genichiro to unlock Flow.\n" +
        "• Obtain the Ashina Esoteric Text to unlock both sidesteps.\n" +
        "• Obtain the Mushin Esoteric Text to unlock One Mind.\n" +
        "• Defeat special enemies to unlock the Inner variants.\n\n" +
        "Spirit Emblems\n" +
        "• The starting Spirit Emblem cap is higher.\n" +
        "• Karma skills now raise the cap by a larger amount.\n" +
        "• The Ceremonial Tanto grants more temporary Spirit Emblems.\n\n" +
        "Camera-facing lock\nUnder Settings → Camera Options, toggle Camera-facing lock: the player always faces straight ahead of the camera's horizontal view, and movement and attacks use the game's native locked-on logic. The camera itself is not locked. Sprint and guard can independently turn you toward the camera direction when unlocked with no directional input.\n\n" +
        "Recommended for NG+: Resurrection + Sword Master";

    static void ShowChanges(Form owner, bool english) {
        using (var dialog = new Form {
            Text=owner.Text+"  ·  "+(english ? "Changelog" : "改动公告"),
            StartPosition=FormStartPosition.CenterParent, ShowInTaskbar=false,
            ClientSize=new System.Drawing.Size(510,470), MinimizeBox=false, MaximizeBox=false,
            FormBorderStyle=FormBorderStyle.FixedDialog
        }) {
            var body=new Panel {Dock=DockStyle.Fill,AutoScroll=true};
            body.Controls.Add(new Label {
                Left=20,Top=14,AutoSize=true,MaximumSize=new System.Drawing.Size(452,0),
                Font=System.Drawing.SystemFonts.MessageBoxFont,UseMnemonic=false,
                Text=english ? ChangesEn : ChangesZh
            });
            var footer=new Panel {Dock=DockStyle.Bottom,Height=46};
            var close=new Button {Text=english ? "Close" : "关闭",Left=390,Top=7,
                Width=100,Height=28,DialogResult=DialogResult.OK};
            footer.Controls.Add(close);
            dialog.Controls.Add(body);
            dialog.Controls.Add(footer);
            dialog.AcceptButton=dialog.CancelButton=close;
            dialog.ShowDialog(owner);
        }
    }

    static readonly string Self = Assembly.GetExecutingAssembly().Location;
    static bool Current(string root) {
        var watch = Path.Combine(root,"BI-data","watch.txt");
        if (!File.Exists(watch)) return false;
        var lines = File.ReadAllLines(watch);
        if (lines.Length < 10 || !lines.Any(l => l.EndsWith("/.spirit-jutsu.json") && !l.StartsWith("-|"))) return false;
        using (var hash = SHA256.Create())
        foreach (var line in lines) {
            var parts = line.Split('|');
            if (parts.Length != 2) return false;
            var path = Path.GetFullPath(Path.Combine(root,parts[1]));
            if (!path.StartsWith(root + "\\", StringComparison.OrdinalIgnoreCase)) return false;
            if (parts[0].StartsWith("events=")) {
                int count = Directory.Exists(path) ? Directory.GetFiles(path,"*.emevd.dcx").Length : 0;
                if (parts[0] != "events=" + count) return false;
            } else if (!File.Exists(path)) {
                if (parts[0] != "-") return false;
            } else using (var f = File.OpenRead(path)) {
                if (BitConverter.ToString(hash.ComputeHash(f)).Replace("-","") != parts[0]) return false;
            }
        }
        return true;
    }

    static int Run(string mode, string root, string lang, string targets="", Action<string> report=null, string snapshot="") {
        using (var mutex = new System.Threading.Mutex(false, @"Local\BattleInstinctSetup")) {
            try {
                // Recheck the active directory and watch list only after the previous publish.
                mutex.WaitOne();
            } catch (System.Threading.AbandonedMutexException) { }
            try { return Execute(mode,root,lang,targets,report,snapshot); }
            catch (Exception error) {
                string log = Path.Combine(root,"BI-setup.log");
                string message = error.Message;
                try {
                    File.AppendAllText(log, DateTime.Now.ToString("yyyy-MM-dd HH:mm:ss.fff") +
                        " [" + mode + "] " + root + "\r\n" + error + "\r\n\r\n", Encoding.UTF8);
                    message += "\n日志：" + log;
                } catch (Exception writeError) {
                    message += "\n无法写入 " + log + "：" + writeError.Message;
                }
                throw new Exception(message,error);
            }
            finally { mutex.ReleaseMutex(); }
        }
    }

    static int Execute(string mode, string root, string lang, string targets, Action<string> report, string snapshot) {
        root = Path.GetFullPath(root).TrimEnd('\\');
        if (!File.Exists(Path.Combine(root,"sekiro.exe"))) throw new Exception("请选择包含 sekiro.exe 的目录。");
        if ((mode == "uninstall" || mode == "forget") && Self.Equals(Path.Combine(root,"BI-Setup.exe"),StringComparison.OrdinalIgnoreCase))
            throw new Exception("请使用游戏目录外的原安装器卸载。\nRun the original installer outside the game folder to uninstall.");
        // The watch list describes the installed payload. An external setup
        // may carry a newer DLL even when every installed file still matches.
        if (mode == "startup" &&
            String.Equals(Self, Path.GetFullPath(Path.Combine(root, "BI-Setup.exe")), StringComparison.OrdinalIgnoreCase) &&
            Current(root)) return 0;
        string temp = Path.Combine(Path.GetTempPath(),"BI-" + Guid.NewGuid().ToString("N"));
        Directory.CreateDirectory(temp);
        try {
            using (var data = Assembly.GetExecutingAssembly().GetManifestResourceStream("payload"))
            using (var zip = new ZipArchive(data)) zip.ExtractToDirectory(temp);
            var info = new ProcessStartInfo(Path.Combine(temp,"AshinaStep.exe"), "--setup") {
                WorkingDirectory=temp, UseShellExecute=false, CreateNoWindow=true,
                RedirectStandardError=true, RedirectStandardOutput=true,
                StandardOutputEncoding=Encoding.UTF8, StandardErrorEncoding=Encoding.UTF8
            };
            info.EnvironmentVariables["BI_GAME"]=root;
            info.EnvironmentVariables["BI_MODE"]=mode;
            info.EnvironmentVariables["BI_LANG"]=lang;
            info.EnvironmentVariables["BI_SELF"]=Self;
            info.EnvironmentVariables["BI_TARGETS"]=targets;
            info.EnvironmentVariables["BI_SNAPSHOT"]=snapshot;
            using (var p = Process.Start(info)) {
                var output = p.StandardOutput.ReadToEndAsync();
                string err = p.StandardError.ReadToEnd();
                p.WaitForExit();
                if (p.ExitCode != 0 && !(mode == "startup" && (p.ExitCode == 10 || p.ExitCode == 11 || p.ExitCode == 12 || p.ExitCode == 13))) {
                    string reason = err.Split(new[]{"\r\nat ","\nat ","\n   at "},StringSplitOptions.None)[0].Trim();
                    if (reason.Length == 0) reason = "安装程序异常退出，退出码 " + p.ExitCode;
                    throw new Exception(reason,new Exception(output.Result + err));
                }
                if (report != null) report(output.Result);
                return p.ExitCode;
            }
        } finally { Directory.Delete(temp,true); }
    }

    static string Status(string code, bool en) {
        if (en) switch(code) {
            case "on": return "Enabled";
            case "new": return "Not installed";
            case "off": return "Disabled";
            case "missing": return "Missing (retained)";
            case "changed": return "Files changed";
            case "update": return "Update available";
        }
        switch(code) {
            case "on": return "已启用";
            case "new": return "未安装";
            case "off": return "已禁用";
            case "missing": return "失联 · 保留记录";
            case "changed": return "资源有变化";
            case "update": return "可更新";
            default: throw new Exception("无法读取检测结果");
        }
    }

    static async System.Threading.Tasks.Task Manage(Form owner,string folder,string lang,bool removing) {
        bool en=lang=="en";
        for (;;) {
            string report=null;
            await System.Threading.Tasks.Task.Run(()=>Run("scan",folder,lang,"",text=>report=text));
            var lines=report.Split(new[]{'\r','\n'},StringSplitOptions.RemoveEmptyEntries);
            var header=lines.Single(l=>l.StartsWith("header|")).Split('|');
            int count=Int32.Parse(header[3]);
            string mode=null;
            string[] selected=null;
            using (var dialog=new Form {
                Text=en?(removing?"Select installations to remove":"Spirit Jutsu · Manage Mods"):(removing?"选择要卸载的魄术实例":"魄术  ·  Mod 管理"),
                ClientSize=new System.Drawing.Size(700,405),StartPosition=FormStartPosition.CenterParent,
                MaximizeBox=false,MinimizeBox=false,FormBorderStyle=FormBorderStyle.FixedDialog
            }) {
                var list=new ListView {View=View.Details,Left=18,Top=68,Width=664,Height=224,
                    CheckBoxes=true,FullRowSelect=true,HideSelection=false,HeaderStyle=ColumnHeaderStyle.Nonclickable};
                list.Columns.Add(en?"Folder":"文件夹",250);
                list.Columns.Add(en?"Status":"魄术状态",145);
                list.Columns.Add(en?"Build":"资源构建",128);
                list.Columns.Add(en?"Installs":"安装次数",102);
                foreach (string line in lines.Where(l=>l.StartsWith("row|"))) {
                    var row=line.Split('|');
                    var item=list.Items.Add(row[1]);
                    item.Tag=row[2];
                    item.SubItems.Add(Status(row[2],en));
                    item.SubItems.Add(row[3]);
                    item.SubItems.Add(row[4]);
                    if (String.Equals(row[1],header[1],StringComparison.OrdinalIgnoreCase))
                        item.ForeColor=System.Drawing.Color.Teal;
                    if (removing && count==1 && row[2]!="new" && row[2]!="missing") item.Checked=true;
                }
                dialog.Controls.Add(list);
                var all=new CheckBox {Text=en?"All installed":"全选已安装",Left=550,Top=302,Width=132,Height=25};
                all.CheckedChanged+=delegate {
                    foreach (ListViewItem row in list.Items)
                        row.Checked=all.Checked && (string)row.Tag!="new" && (string)row.Tag!="missing";
                };
                dialog.Controls.Add(all);
                dialog.Controls.Add(new Label {Left=18,Top=13,Width=662,Height=48,UseMnemonic=false,
                    Text=en?"Active folder  "+header[1]+"   ·   Installations  "+count+"   ·   Installs and updates  "+header[2]+"\nOnly enabled folders merge automatically. Reinstall to enable a disabled folder.":
                    "当前目录  "+header[1]+"     ·     已记录 "+count+" 个实例（含禁用、失联）     ·     升级后累计安装 / 更新 "+header[2]+" 次\n\n仅已启用的目录会自动合并。禁用会还原资源并保留身份，重新安装可启用。"});
                dialog.Controls.Add(new Label {Left=18,Top=303,Width=518,Height=36,
                    Text=en?"Select folders first. Forget missing folders only if permanently deleted.":"勾选后操作。失联时请先找回原目录，确认已永久删除后才可清除失联记录。"});
                Action<string,string,int,int> button=(label,action,left,width)=>{
                    var b=new Button {Text=label,Left=left,Top=348,Width=width,Height=36};
                    b.Click+=delegate {
                        var rows=list.CheckedItems.Cast<ListViewItem>().ToArray();
                        if (action=="scan") { mode=action; dialog.Close(); return; }
                        if (rows.Length==0) { MessageBox.Show(dialog,en?"Select a folder first.":"请先勾选文件夹。"); return; }
                        if (action=="install" && rows.Any(x=>(string)x.Tag=="missing") ||
                            action=="forget" && rows.Any(x=>(string)x.Tag!="missing") ||
                            (action=="disable" || action=="uninstall") && rows.Any(x=>(string)x.Tag=="missing" || (string)x.Tag=="new")) {
                            MessageBox.Show(dialog,en?"This action is unavailable for the selected folders.":"所选目录状态不适用，请检查选择。"); return;
                        }
                        selected=rows.Select(x=>x.Text).ToArray();
                        string hint=action=="install"?"逐个安装或修复并启用所选目录，更新共享组件。":
                            action=="disable"?"还原所选目录的资源，保留实例和共享组件。":
                            (action=="forget"?"失联目录中的资源无法还原。仅在原目录已永久删除时继续。\n":"仅移除所选目录中的魄术改动，之后不会自动重装。\n")+
                            (count==rows.Length?"这是最后一批实例，将清理共享组件并恢复原文件。":
                            "保留共享组件，剩余 "+(count-rows.Length)+" 个实例。旧版首次迁移将更新启动组件。");
                        if (en) hint=action=="install"?"Install or repair and enable these folders. Shared components will be updated.":
                            action=="disable"?"Restore files and keep installation records and shared components.":
                            (action=="forget"?"Missing files cannot be restored. Continue only if permanently deleted.\n":"Remove Spirit Jutsu from the selected folders. They will stay uninstalled.\n")+
                            (count==rows.Length?"This also removes shared components and restores original files.":"Shared components will be kept.");
                        if (MessageBox.Show(dialog,String.Join("\n",selected)+"\n\n"+hint,label,
                            MessageBoxButtons.YesNo,MessageBoxIcon.Question,MessageBoxDefaultButton.Button2)!=DialogResult.Yes) return;
                        mode=action;
                        dialog.Close();
                    };
                    dialog.Controls.Add(b);
                };
                button(en?"Rescan":"重新检测","scan",18,90);
                button(en?"Install / Repair":"安装 / 更新 / 修复","install",116,153);
                button(en?"Disable":"禁用","disable",277,85);
                button(en?"Forget missing":"清除失联记录","forget",370,136);
                button(en?"Uninstall selected":"卸载所选","uninstall",514,168);
                dialog.ShowDialog(owner);
            }
            if (mode==null) return;
            if (mode=="scan") continue;
            await System.Threading.Tasks.Task.Run(()=>{
                if (mode=="install") {
                    int completed=0;
                    foreach (var d in selected) {
                        try { Run(mode,folder,lang,d); completed++; }
                        catch (Exception err) { throw new Exception("已完成 "+completed+" 个目录，停止于 "+d+"\n"+err.Message); }
                    }
                } else Run(mode,folder,lang,String.Join("|",selected),null,header[5]);
            });
            MessageBox.Show((en?"Done\n":"操作完成\n")+String.Join("\n",selected));
            return;
        }
    }

    [STAThread]
    static int Main(string[] args) {
        if (args.Length > 0) {
            try {
                return Run(args[0],args[1],args.Length > 2 ? args[2] : "zh",String.Join("|",args.Skip(3)),value=>{
                    if (args[0] != "scan") return;
                    var data=Encoding.UTF8.GetBytes(value);
                    Console.OpenStandardOutput().Write(data,0,data.Length);
                });
            }
            catch (Exception e) {
                // WinExe may have a redirected stderr without an attached console.
                var bytes = Encoding.UTF8.GetBytes(e.Message + Environment.NewLine);
                Console.OpenStandardError().Write(bytes,0,bytes.Length);
                return 1;
            }
        }
        Application.EnableVisualStyles();
        var form = new Form {Text="魄术  ·  SPIRIT JUTSU", Width=630, Height=255,
            StartPosition=FormStartPosition.CenterScreen, MaximizeBox=false, FormBorderStyle=FormBorderStyle.FixedDialog};
        var paths = new ComboBox {Left=22, Top=48, Width=466, DropDownStyle=ComboBoxStyle.DropDownList, DropDownWidth=720};
        Action<string> add = folder => {
            if (String.IsNullOrEmpty(folder)) return;
            string path=Path.GetFullPath(Path.Combine(folder,"sekiro.exe"));
            if (File.Exists(path) && paths.FindStringExact(path)<0) paths.Items.Add(path);
        };
        add(Path.GetDirectoryName(Self));
        string steam = Registry.GetValue(@"HKEY_CURRENT_USER\Software\Valve\Steam","SteamPath",null) as string;
        if (!String.IsNullOrEmpty(steam)) {
            add(Path.Combine(steam,@"steamapps\common\Sekiro"));
            string vdf = Path.Combine(steam,@"steamapps\libraryfolders.vdf");
            if (File.Exists(vdf)) foreach (Match m in Regex.Matches(File.ReadAllText(vdf),@"""path""\s+""([^""]+)"""))
                add(Path.Combine(m.Groups[1].Value.Replace(@"\\",@"\"),@"steamapps\common\Sekiro"));
        }
        foreach (var d in DriveInfo.GetDrives().Where(x=>x.DriveType==DriveType.Fixed))
            foreach (var dir in new[]{"Steam","SteamLibrary",@"game\steam",@"Program Files (x86)\Steam"})
                add(Path.Combine(d.Name,dir,@"steamapps\common\Sekiro"));
        if (paths.Items.Count>0) paths.SelectedIndex=0;
        var browse=new Button {Text="浏览… Browse",Left=497,Top=46,Width=98,Height=26};
        browse.Click+=delegate {
            using (var dialog=new OpenFileDialog {Filter="Sekiro|sekiro.exe",Title="选择 sekiro.exe"}) {
                if (dialog.ShowDialog()!=DialogResult.OK) return;
                if (!Path.GetFileName(dialog.FileName).Equals("sekiro.exe",StringComparison.OrdinalIgnoreCase)) return;
                add(Path.GetDirectoryName(dialog.FileName));
                paths.SelectedIndex=paths.FindStringExact(dialog.FileName);
            }
        };
        var lang = new ComboBox {Left=22,Top=92,Width=185,DropDownStyle=ComboBoxStyle.DropDownList};
        lang.Items.AddRange(new[]{"简体中文","English"});
        lang.SelectedIndex=0;
        var changes=new Button {Text="改动公告  /  Changelog",Left=417,Top=87,Width=178,Height=30};
        changes.Click+=delegate { ShowChanges(form,lang.SelectedIndex==1); };
        var progress = new ProgressBar {Left=22,Top=188,Width=573,Height=5,Style=ProgressBarStyle.Marquee,Visible=false};
        var install=new Button {Text="安装 / 更新   Install",Left=258,Top=147,Width=160,Height=37};
        var manage=new Button {Text="Mod 检测 / 管理",Left=22,Top=147,Width=170,Height=37};
        lang.SelectedIndexChanged+=delegate { manage.Text=lang.SelectedIndex==1?"Manage Mods":"Mod 检测 / 管理"; };
        var uninstall=new Button {Text="卸载   Uninstall",Left=430,Top=147,Width=165,Height=37};
        var status=new Label {Text="请先退出游戏 / Close Sekiro",Left=22,Top=123,Width=232};
        EventHandler apply=async (sender,e)=>{
            if (paths.SelectedIndex<0) { MessageBox.Show("请选择 sekiro.exe / Select sekiro.exe"); return; }
            string folder=Path.GetDirectoryName(paths.Text), code=lang.SelectedIndex==0?"zh":"en";
            progress.Visible=true;
            form.Enabled=false;
            status.Text="处理中… Working…";
            try {
                if (sender!=install) {
                    await Manage(form,folder,code,sender==uninstall);
                } else {
                    await System.Threading.Tasks.Task.Run(()=>Run("install",folder,code));
                    MessageBox.Show(code=="en"?"Installed in the active folder\n"+folder+"\n\nThe game switches windows once during loading and then returns.":"当前目录安装完成\n"+folder+
                        "\n\n为获得最佳屏幕体验，魄术会在加载时切换一次窗口，随后切回游戏界面。");
                }
            } catch(Exception ex) { MessageBox.Show(ex.Message,"操作停止 / Stopped"); }
            finally {progress.Visible=false; form.Enabled=true; status.Text="请先退出游戏 / Close Sekiro";}
        };
        manage.Click+=apply;
        install.Click+=apply;
        uninstall.Click+=apply;
        form.Controls.AddRange(new Control[]{new Label {Left=22,Top=20,Text="只狼游戏程序  /  Game executable",Width=222},
            new Label {Left=222,Top=95,Text="模组界面语言  /  Mod language",Width=190},
            changes,paths,browse,lang,install,manage,uninstall,status,progress});
        form.FormClosing += (sender,e)=>{ if (!form.Enabled) e.Cancel=true; };
        Application.Run(form);
        return 0;
    }
}
