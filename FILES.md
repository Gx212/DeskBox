# DeskBox 项目关联文件路径清单

> 以下项目内路径均相对于仓库根目录（`<DeskBox>`）。

---

## 1. 可直接运行与应急还原（`dist\`）

| 文件 | 路径 | 说明 |
| :--- | :--- | :--- |
| 主程序（v2 最新版，108 KB） | `dist\DeskBox.exe` | 双击启动，单文件绿色版，零外部依赖 |
| 应急还原脚本 | `dist\恢复原桌面.cmd` | 退出程序并强制恢复系统原生桌面图标 |

---

## 2. 源代码（`src\`）

| 模块 | 路径 | 职责 |
| :--- | :--- | :--- |
| 入口与单实例 | `src\main.rs` | `#![no_std]` 入口、`--restore` 参数、单实例互斥体、panic 恢复保护 |
| 主控制器 | `src\app.rs` | 双栏自动停靠排布、自适应宽高、原子 `DeferWindowPos` 动画、暂停/恢复模式、托盘菜单 |
| 盒子窗口 | `src\box_win.rs` | 图标/列表双视图渲染、标题栏切换按钮、折叠展开、惯性滚动、内联重命名、右键菜单 |
| 渲染引擎 | `src\gfx.rs` | 自研解析 SDF 抗锯齿绘制、单份共享 DIBSection、2×2 超采样灰度文字合成 |
| 桌面与下载集成 | `src\desktop.rs` | Win10/11 桌面图标显隐、桌面与下载目录（近 24h）扫描、`ReadDirectoryChangesW` 监控 |
| 图标缓存 | `src\icons.rs` | `SHGetImageList` 图标提取、预乘 BGRA 转换与全局去重缓存 |
| 配置持久化 | `src\config.rs` | v2 配置原子读写、默认 6 盒布局、v1 自动迁移、自启动与 `HideIcons` 注册表辅助 |
| 托盘图标 | `src\tray.rs` | 程序化生成彩色启用态 / 柔和暂停态双托盘图标 |
| 设计规范 | `src\theme.rs` | 毛玻璃配色、边框高光、圆角、字体与间距常量 |
| 零 CRT 运行时 | `src\rt.rs` | `HeapAlloc` 分配器、内存原语、`__chkstk`、自然排序、快捷方式后缀清理、相对时间格式化 |
| Win32 绑定 | `src\ffi.rs` | Win32 / DWM / Shell / GDI / Registry 接口声明与动态函数加载 |

---

## 3. 构建配置与项目文档

| 文件 | 路径 | 说明 |
| :--- | :--- | :--- |
| Cargo 包配置 | `Cargo.toml` | 包信息与极限体积优化 `release` 配置 |
| Cargo 锁文件 | `Cargo.lock` | 锁文件（零外部 crate 依赖） |
| 链接器配置 | `.cargo\config.toml` | 通用目标与零 CRT 链接参数（无本机路径） |
| 一键编译脚本 | `build.ps1` | 动态定位 `rust-lld.exe` 与 Windows 导入库，执行离线编译并复制到 `dist\` |
| 还原脚本源文件 | `恢复原桌面.cmd` | 根目录备份副本（构建时会同步复制到 `dist\`） |
| 使用说明 | `README.md` | 功能简介、操作方法与退路说明 |
| 文件路径清单 | `FILES.md` | 本文档 |

---

## 4. 运行时数据与被监控目录（项目外）

| 类别 | 通用路径 | 读写方式 |
| :--- | :--- | :--- |
| 配置目录 | `%LOCALAPPDATA%\DeskBox` | 运行时自动创建 |
| 布局与状态文件 | `%LOCALAPPDATA%\DeskBox\config.txt` | 原子写入（经 `.tmp` 替换）保存盒子顺序、折叠/样式状态、手动归类记录及 `orig_icons_visible` |
| 用户桌面 | `%USERPROFILE%\Desktop`（实际以注册表 `User Shell Folders\Desktop` 为准） | 只读扫描与异步监控（不自动移动/修改/删除文件） |
| 公共桌面 | `%PUBLIC%\Desktop` | 只读扫描与异步监控 |
| 最近下载目录 | `D:\Downloads`（不存在时自动回退至 `%USERPROFILE%\Downloads`） | 只读扫描近 24 小时文件与异步监控 |

> 注：仅当你主动在右键菜单点击「移入回收站」时，才会调用系统 `SHFileOperationW` 将对应文件移至回收站。

---

## 5. 注册表关联项

| 注册表路径 | 值名称 | 用途 |
| :--- | :--- | :--- |
| `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` | `DeskBox` | 开机自启动（默认关闭，仅在托盘勾选时写入，取消勾选时删除） |
| `HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced` | `HideIcons` | 仅在需要兜底恢复/同步原生桌面图标显示状态时写入（`0` 显示 / `1` 隐藏） |
| `HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\User Shell Folders` | `Desktop` | 只读查询当前用户桌面路径 |

---

## 6. 外部编译工具链依赖（仅重新编译时需要）

| 组件 | 通用路径 |
| :--- | :--- |
| Rust 链接器 (`rust-lld`) | `$(rustc --print sysroot)\lib\rustlib\x86_64-pc-windows-msvc\bin\rust-lld.exe` |
| Windows API 导入库 | `%CARGO_HOME%\registry\src\*\windows_x86_64_msvc-0.52.6\lib\windows.0.52.0.lib`（`CARGO_HOME` 未设置时为 `%USERPROFILE%\.cargo`） |
| 编译产物目录（可随时删除） | `target\` |
| Release 原始输出 | `target\x86_64-pc-windows-msvc\release\DeskBox.exe` |

---

## 7. 彻底卸载与恢复步骤

1. 双击运行 `dist\恢复原桌面.cmd`（或在托盘右键点「完全退出程序（并恢复原桌面）」），确保原生桌面图标已恢复。
2. 如曾开启「开机自启动」，先在托盘取消勾选（或手动删除 `HKCU\Software\Microsoft\Windows\CurrentVersion\Run\DeskBox`）。
3. 删除配置目录 `%LOCALAPPDATA%\DeskBox` 与本仓库目录即可彻底清除，无任何系统残留。
