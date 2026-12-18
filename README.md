<h1 align="center">File Princess · 文件搬运姬</h1>

<p align="center">
  <strong>你按下 Delete，她从桌面的小窗跳出来，抱着图标跑向回收站。</strong><br>
  Press Delete and watch her hop out of a tiny window, gather the icons, and dash to the Recycle Bin.
</p>

<p align="center">
  <a href="https://github.com/youdijiangchen-0721/File-Princess/releases/latest">下载 / Download</a> ·
  <a href="#zh">简体中文</a> · <a href="#en">English</a> ·
  <a href="#build-zh">编译</a> · <a href="#build-en">Build</a>
</p>

<p align="center">
  <img src="docs/media/stack.gif" width="736" alt="文件搬运姬抱着七个摇晃的图标跑向回收站，逐个扔进去。The princess carries a swaying stack of seven icons and tosses them into the Recycle Bin.">
</p>

<p align="center"><strong>Windows 11 x64</strong> · Rust · Win32 · <kbd>Ctrl</kbd> + <kbd>Alt</kbd> + <kbd>T</kbd> 试播 / Try a demo</p>

<details>
<summary>开窗、回家与杂技彩蛋 · More animations</summary>

| 从快捷方式跳出来 · Jumping out | 撞上玻璃，回到窗口 · Back home |
| :---: | :---: |
| ![推开窗户，跳到桌面上 / Jumping onto the desktop](docs/media/intro.gif) | ![撞上玻璃后重新站稳 / Bouncing off the glass](docs/media/return.gif) |

**MP4** · [开场 / Intro](intro.mp4) · [七文件搬运 / Seven icons](stack.mp4) · [回窗 / Return](return.mp4) · [斧头杂技 / Axe juggling](circus.mp4)

星空仅用于演示。实际运行时，角色直接出现在你的桌面上。
The starry background is for the previews. The app uses a transparent overlay on your desktop.

</details>

<a id="zh"></a>
## 简体中文

File Princess 是一款用 Rust 编写的 Windows 桌宠，面向 **Windows 11 x64 单显示器**。她平时待在桌面快捷方式里。删除多个桌面文件时，她会把图标摞起来，抱得越多，跑得越慢。急停时，最上面的图标还会晃几下。

**文件操作由 Windows 完成。** 动画使用内存中的图标副本。桌宠不会替你删除、移动或恢复桌面文件，也不会清空回收站。想看效果，直接按快捷键即可。

### 安装与第一次试播

1. 在仓库的 [Releases](https://github.com/youdijiangchen-0721/File-Princess/releases/latest) 页面选择 Windows 安装包 `File_Princess_Setup_<版本号>_x64.exe`。如果还没有发布安装包，可以[从源码编译](#build-zh)。
2. 运行中文安装向导，选择安装位置。建议保留默认勾选的「创建桌面角色快捷方式」和「安装完成后立即运行」。开机自启默认关闭。
3. 启动后，在任务栏右侧的系统托盘或隐藏图标区找到戴皇冠的角色。程序没有主窗口。保持桌面图标可见，等约一秒，按 **Ctrl + Alt + T**。
4. 拖动桌面快捷方式，就能改变她出发和回家的位置。没有快捷方式或回收站图标时，程序会使用备用坐标。

> **录屏前请留意**：模拟演出会使用本机真实的桌面图标和文件名。录屏或直播前，请确认这些名称可以公开。

### 托盘菜单

右键点击托盘中的角色图标。若快捷键被占用，可以直接从这里试播。

| 想做什么 | 操作 |
| --- | --- |
| 看一次搬运 | 选择「模拟单文件删除演出」，或按 `Ctrl + Alt + T` |
| 看七个图标叠起来 | 选择「模拟多文件叠叠乐演出（7个文件）」。前五个逐一拾取，最后两个飞到手上 |
| 看斧头杂技 | 选择「斧头杂技彩蛋」，或在程序已运行时双击桌面快捷方式 |
| 找回桌面入口 | 选择「创建/更新桌面伪装快捷方式」 |
| 更换角色素材 | 先「导出角色素材模板」，再「打开素材目录」。备份后编辑 `sprites.json` 和 `sprites/`，重启生效 |
| 停止监听 | 选择「退出」 |

**更新和卸载**：运行新版安装包即可原地升级。向导会识别原安装目录，并尝试关闭正在运行的安装版。卸载可从 Windows「设置 → 应用 → 已安装的应用」、开始菜单或安装目录中的「卸载 File Princess」进入。确认卸载会移除对随附素材和配置的修改，请先备份。

### 为什么有时没有动画？

- 普通删除依靠回收站记录确认。拖动和剪切粘贴通常不触发演出，刚拖动完就删除也可能漏掉。
- 永久删除只能根据按键、菜单和选中状态推断。回收站被禁用、桌面重定向到网络位置或系统通知延迟时，可能漏判或误判。
- 程序读取资源管理器中的图标位置和名称，使用全局键鼠钩子识别操作，并查询剪贴板里的文件列表及移动标记来排除剪切。部分安全软件可能提示这些行为。实现见 [desktop.rs](src/desktop.rs) 和 [watcher.rs](src/watcher.rs)。

<a id="build-zh"></a>
### 从源码编译

安装 Rust stable（含 rustup）、Visual Studio 2022 Build Tools 的「使用 C++ 的桌面开发」工作负载和 Windows SDK。在仓库根目录打开 PowerShell，运行以下命令。项目已在 [.cargo/config.toml](.cargo/config.toml) 指定 64 位 MSVC 目标。

```powershell
rustup target add x86_64-pc-windows-msvc
cargo test --locked --release --bin file-princess
cargo build --locked --release --bin file-princess
```

产物位于 `target\x86_64-pc-windows-msvc\release\file-princess.exe`。测试自己编译的版本前，先从托盘退出已有实例，再运行 `cargo run --locked --release`。程序限制为单实例，重复启动会触发彩蛋。

<details>
<summary>诊断、动画导出与制作安装包</summary>

- `cargo run --locked --release -- --diagnose` 将图标和定位统计写入 `diagnostic.log`，不写入文件名。
- `cargo run --locked --release -- --export` 补齐缺失素材，已有文件保持不变。
- 安装 FFmpeg 后运行 `cargo test --locked --release preview_ -- --ignored`，重新生成并覆盖根目录的四段 MP4。普通编译无需 FFmpeg。
- 使用 Inno Setup 6.7.3 打包。仓库不包含编译器或原始画稿，正常编译应用无需原始画稿。若本地已备有 `installer\tools\InnoSetup\ISCC.exe`，运行 `& .\installer\Build.ps1` 即可。也可以指定编译器路径：

```powershell
& .\installer\Build.ps1 -Compiler 'C:\Program Files (x86)\Inno Setup 6\ISCC.exe'
```

脚本将安装包写入 `安装包输出\`，校验成功后清理同系列旧包和指定测试产物。每次打包使用独立的临时编译目录。若本地 `target` 下保存了手作素材或脚本，请先备份，避免直接清空整个目录。

[素材规格、动作参数与事件检测细节](docs/technical-notes.zh-CN.md)

</details>

---

<a id="en"></a>
## English

File Princess is a Rust desktop pet for **Windows 11 x64 with one monitor**. Her desktop shortcut doubles as a tiny window. When you delete several desktop files, she stacks their icons in her arms. Each pickup slows her down, and the top icons keep wobbling after she stops.

**Windows handles the file operation.** The animation uses in-memory copies of icons. File Princess never deletes, moves, or restores your desktop files or empties the Recycle Bin. You can try the demo without deleting anything.

### Install and try it

1. Look for `File_Princess_Setup_<version>_x64.exe` under [Releases](https://github.com/youdijiangchen-0721/File-Princess/releases/latest). If no installer is available yet, [build from source](#build-en).
2. The installer and tray menu are in Simplified Chinese. Choose an installation folder. The first two options create a desktop shortcut and launch the app immediately. Both are checked by default. The third option starts the app at sign-in and is off by default.
3. Look for the crowned character in the system tray, including the hidden icons area. There is no main window. Keep desktop icons visible, wait a second, then press **Ctrl + Alt + T**.
4. Drag the shortcut to choose where she starts and ends each trip. If the shortcut or Recycle Bin icon is missing, she uses a fallback position.

> **Before recording or streaming**, check your desktop for private filenames. The demos may show real icons and names from your desktop.

### Tray controls

Right-click the tray icon to open the menu. If another app uses the hotkey, the first demo is also available here.

| Action | Chinese menu label or shortcut |
| --- | --- |
| Play the single-file demo | 模拟单文件删除演出 · `Ctrl + Alt + T` |
| Try the seven-icon stack | 模拟多文件叠叠乐演出（7个文件） · She picks up five icons and the last two fly into her arms |
| Watch the juggling routine | 斧头杂技彩蛋 · You can also double-click the desktop shortcut while the app is running |
| Create or refresh the desktop shortcut | 创建/更新桌面伪装快捷方式 |
| Customize the artwork | 导出角色素材模板 exports missing templates. 打开素材目录 opens the folder. Back up `sprites.json` and `sprites/` before editing, then restart |
| Stop monitoring and exit | 退出 |

**Updates and removal.** Run a newer installer to upgrade in place. It detects the previous installation folder and asks the installed app to exit. To uninstall, use **Settings → Apps → Installed apps**, or open **卸载 File Princess** from Start or the installation folder. Back up changes to bundled artwork and configuration before confirming removal.

### When an animation doesn't play

- Normal deletions are matched against Recycle Bin metadata. Dragging and cut-and-paste moves are generally ignored. A deletion immediately after a drag may also be skipped.
- Permanent deletion is inferred from input, menus, and selection state. Detection can be unreliable with a disabled Recycle Bin, network-redirected desktops, or delayed system events.
- The app reads icon names and positions from Explorer, uses global keyboard and mouse hooks, and checks clipboard file lists and move flags to distinguish cuts from deletions. Some security tools may flag this behavior. See [desktop.rs](src/desktop.rs) and [watcher.rs](src/watcher.rs).

<a id="build-en"></a>
### Build from source

Install stable Rust with rustup, Visual Studio 2022 Build Tools with **Desktop development with C++**, and the Windows SDK. Open PowerShell at the repository root. The [Cargo configuration](.cargo/config.toml) selects the x64 MSVC target.

```powershell
rustup target add x86_64-pc-windows-msvc
cargo test --locked --release --bin file-princess
cargo build --locked --release --bin file-princess
```

The executable is `target\x86_64-pc-windows-msvc\release\file-princess.exe`. Exit any running instance from the tray before running `cargo run --locked --release`. Launching a second instance triggers the juggling routine in the first one.

<details>
<summary>Diagnostics, video previews, and installer packaging</summary>

- `cargo run --locked --release -- --diagnose` writes icon counts and positioning diagnostics to `diagnostic.log` without filenames.
- `cargo run --locked --release -- --export` restores missing templates and leaves existing files untouched.
- With FFmpeg on your PATH, `cargo test --locked --release preview_ -- --ignored` regenerates and overwrites the four MP4 previews in the repository root. FFmpeg is optional for normal builds.
- Use Inno Setup 6.7.3 to package the app. The compiler and original art working files are excluded from this repository. Building the app requires neither. Run `& .\installer\Build.ps1` if `installer\tools\InnoSetup\ISCC.exe` is available locally, or supply the compiler path explicitly.

```powershell
& .\installer\Build.ps1 -Compiler 'C:\Program Files (x86)\Inno Setup 6\ISCC.exe'
```

The script writes the installer to `安装包输出\`. After verification it removes older matching installers and selected test outputs. Each build uses a private staging directory. Back up any hand-made tools or artwork you keep under `target` before clearing that directory.

[Sprite specifications and implementation notes (Chinese)](docs/technical-notes.zh-CN.md)

</details>

---

### 角色署名 · Character credits

角色改编自 [ZipZipPipe](https://space.bilibili.com/4168597) 的 Grok 娘。感谢 [shuaizenge/ai-girls](https://github.com/shuaizenge/ai-girls/tree/main/characters/grok) 整理参考素材。角色美术不适用本项目的 MIT 许可证。

The character is adapted from [ZipZipPipe](https://www.pixiv.net/users/18604994)’s fan design of Grok. Reference art was collected by [shuaizenge/ai-girls](https://github.com/shuaizenge/ai-girls). The MIT license excludes the character artwork.

**许可证 · License**　[MIT](LICENSE)（源码与文档 / code and documentation） · [美术与媒体 / Artwork and media](ASSETS.md) · [第三方声明 / Third-party notices](THIRD-PARTY-NOTICES.txt)

**程序开发与发布 · Software developer and publisher**　[youdijiangchen-0721](https://github.com/youdijiangchen-0721)
