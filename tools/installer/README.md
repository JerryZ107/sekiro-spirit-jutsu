# 魄术安装器

在仓库根目录用 PowerShell 7 构建。开发机需要 Rust 的 x64 MSVC 工具链、.NET 10 SDK、现有 Smithbox 和 SoulsFormats 依赖，以及构建脚本校验的游戏基础文件。

```powershell
./tools/installer/build.ps1
python tools/installer/audit_size.py --standalone
```

产物为 `dist/SpiritJutsu-Setup.exe`。审计选项需要开发机安装 Python 的 pefile 包。玩家只需在正常运行只狼的 Windows x64 环境运行安装器。

- `Launcher.cs` 使用 Windows 自带的 .NET Framework 显示界面、管理互斥锁、检查启动清单并调用内嵌程序。
- `core/Setup.cs` 是安装逻辑入口。构建时用 `InstallerCore=true` 将它与侧身合并工具编入同一个自包含程序。`--setup` 负责安装事务，`--prepare` 负责准备动作文件。
- `prepare-core.ps1` 在构建时复用技能文案和纸人参数编解码代码。修改原脚本相关区块后需完整构建。旧的 `setup.ps1`、`loader.ps1` 和 `instances.ps1` 不参与新安装包运行。
- Rust 组件使用静态 CRT。安装包只保留切窗用的 `auto_alt_tab.ps1`，由游戏运行时通过系统 Windows PowerShell 调用。

## 回归验证

测试使用临时游戏目录。请串行执行，避免争用安装器互斥锁。做升级对照时，先在构建前把旧版 V3 安装器另存到测试路径。

```powershell
pwsh -NoProfile -File tools/installer/test.ps1
pwsh -NoProfile -File tools/installer/test-instances.ps1
pwsh -NoProfile -File tools/installer/test-upgrade.ps1 -Previous target/SpiritJutsu-legacy-d9ea8b92.exe
```

`test-instances.ps1` 默认模拟 V2 记录，也可通过 `-Previous` 指定真实 V2 安装器。`test-upgrade.ps1` 则要求真实 V3 安装器，比较资源哈希、实例身份、安装次数和纸人配置往返结果。
