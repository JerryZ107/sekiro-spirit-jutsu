# 魄术 SpiritJutsu

**简体中文** | [English](README.en.md)

## 1. MOD 改动公告

修复「持有物品」前三个分类图标错位的问题。安装器会将商店菜单中三个图标的高度校正为 142。检测到已知的高清菜单布局与配套纹理时，还会还原这三个图标的取图坐标，保留原纹理。若需跳过图标修复，可在对应 Mod 文件夹内新建空文件 `disable_bi_tab_atlas.enable`，再运行安装器。

在技能或装备菜单选中招式，或在持有物品中选中义手忍具，按 F 翻至详情第三页设置搓招。旧版悬浮窗口和 F6、F7 快捷入口已移除。

![魄术改动公告](announcement_zh.jpg)

![流派招式搓招设置](combat_arts_zh.jpg)

![义手忍具搓招设置](prosthetic_zh.jpg)

![义手忍具双键触发](prosthetic_combo_zh.jpg)

![义手忍具方案管理](prosthetic_profiles_zh.jpg)

## 2. 下载方式

在 [GitHub Releases](https://github.com/JerryZ107/sekiro-spirit-jutsu/releases) 处下载如下安装器，安装至 `sekiro.exe` 所在目录即可。

![安装器](install.jpg)

### 多个 Mod 文件夹共用魄术

使用带有「Mod 检测 / 管理」按钮的安装器，退出游戏后选择 `sekiro.exe`。直接点「安装 / 更新」会处理 ModEngine 当前指向的目录。要处理其他目录，请打开管理窗口，勾选对应文件夹。批量安装按勾选的目录逐个执行，某个目录发生冲突时会停止，已完成的目录保留改动。

- **旧版升级**　保留游戏根目录的 `BI-install.json`、`BI-data` 和 `BI-backups`。安装器会检查旧日志和文件哈希。检测本身不会迁移数据，首次更新或部分卸载时才会保存新记录。旧版没有完整的安装次数，计数从升级后开始。
- **切换目录**　启动游戏只会自动合并已启用实例的资源。首次使用新目录时，请手动安装。移动或复制目录时请保留其中的 `.spirit-jutsu.json`。更名或复制后可点击「重新检测」核对结果。
- **禁用与卸载**　禁用会先还原资源并保留实例，重新安装即可启用。「卸载所选」会还原所选目录中有记录的资源并移除实例，不会在下次启动时重装。仅移除最后一个实例时才清理共享组件并恢复原文件。
- **失联与冲突**　临时移走的实例仍计入总数。请先移回游戏目录并重新检测。仅在确认原目录已永久删除后使用「清除失联记录」。若发现资源已被修改或备份损坏，请保留日志和备份，先核对提示中的文件。

## 3. 致谢

- **[dec32](https://github.com/dec32)**：[Battle Instinct](https://github.com/dec32/sekiro-battle-instinct) 原作者——本 MOD 基于其代码与架构
- **[Katalash](https://github.com/katalash)**：[ModEngine](https://github.com/katalash/ModEngine) 原作者——发行包内附带其 DLL 与配置
- **H4SAKI、zpdmiller** — [Ashina Esoteric Arts Extended](https://www.nexusmods.com/sekiro/mods/1562)

  苇名流·左侧身的动画及相关判定来源于该模组，苇名流·右侧身基于原动作镜像制作。本项目将两招适配至独立搓招系统。

  感谢原作者的创作与贡献，相关素材权利归原权利人所有。

- [Tmsrise](https://github.com/tmsrise)：[Sekiro Weapon Wheel](https://www.nexusmods.com/sekiro/mods/1058)
- [ReaperAnon](https://github.com/ReaperAnon)：[Sekiro Hotkey System](https://www.nexusmods.com/sekiro/mods/1648)
- [Yuzheng Wu](https://github.com/Persona-woo)：原版输入手感测试与改进
- **[kargoshakar](https://github.com/kargoshakar)**：[SekiroImGuiCustom](https://github.com/kargoshakar/SekiroImGuiCustom) —— 早期悬浮界面的 Present/ResizeBuffers 钩子、WndProc + RawInput 输入、软件光标与轻量渲染架构参考
- **[rootBrz](https://github.com/rootBrz)**：[SekiroImGui](https://github.com/rootBrz/SekiroImGui) —— SekiroImGuiCustom 的上游项目与 ImGui overlay 实现思路
- **[复兴（Sekiro: Resurrection）](https://github.com/SekiroResurrection/Sekiro-Resurrection)**：借鉴了包括纸人发放、心中敌人解锁等游戏内机制实现

第三方组件与打包文件说明见 [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md)。

## 声明

请遵守上游仓库的许可与只狼 MOD 使用惯例。本仓库仅为个人搓招理念下的衍生作品，问题请在本仓库反馈，勿打扰原作者。
