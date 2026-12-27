<p align="center">
    <img src="res/ico.png" alt="SLOP App Overlay" title="即梦生成的水墨风扫帚" width="35%">
</p>
<h1 align="center">Slop App Overlay</h1>
<p align="center">[ 用<b>无障碍覆盖层</b>降低手机软件的复杂度 ]</p>

<p align="center">
    <img alt="微派 π客松 2026 作品" src="https://img.shields.io/badge/%E5%BE%AE%E6%B4%BE%20%CF%80%E5%AE%A2%E6%9D%BE-2026-33aa5d?style=for-the-badge">
    <img alt="主题 我爱你" src="https://img.shields.io/badge/%E4%B8%BB%E9%A2%98-%E6%88%91%E7%88%B1%E4%BD%A0-4dbd9a?style=for-the-badge">
    <img alt="语言 Kotlin + Rust" src="https://img.shields.io/badge/%E8%AF%AD%E8%A8%80-Kotlin%20%2B%20Rust-6f9fd8?style=for-the-badge">
    <img alt="平台 Android" src="https://img.shields.io/badge/%E5%B9%B3%E5%8F%B0-Android-2b6f8c?style=for-the-badge&logo=android&logoColor=white">
</p>

> [!Warning]
>
> 项目已经归档，它作为原型项目，其正式项目将会转移到 [Auntie Auntie](https://github.com/catilgrass/auntie-auntie) 来开发！

> [!Important]
>
> 本次开发由 ~~大肥鱼~~ `DeepSeek V4.1 Flash` 协助完成

<p align="center">"我受够了繁杂的页面，它们本该更简单"</p>

## 介绍

这是一款无障碍辅助软件，安装手机上的 “帮我” App 后，并设置好无障碍等功能后，它会在屏幕上常驻一个悬浮窗。

如果某一款应用有相关适配，那么它就会显示出对应的简单版页面。

> [!Tip]
> 它是模块化的，也就是说你可以自己拓展它，也可以让 LLM 为你拓展。

## 安装 & 运行

使用根目录提供的 `run.sh` 或 `run.ps1` 脚本来运行相关的构建：

```sh
./run.sh install   # 构建并安装宿主和示例 App，并打开宿主 App
./run.sh hot       # 把 modules/ 同步到宿主
./run.sh run       # 构建 slop-ovl 并启动桌面编辑器
```

### 环境要求

| 部分 | 要求 |
| --- | --- |
| Android 侧 | JDK 17、Android SDK 35；设备 Android 8.0 以上 |
| 桌面编辑器 | Rust 工具链；Linux 下还需要 GPUI 的图形依赖 |

### 注意事项

- 首次运行需要先在系统设置里开启本 App 的**无障碍服务**（设置 → 无障碍 → 已下载的服务 → 帮我 / 本应用），否则悬浮窗不会出现。
- 若悬浮窗在“帮我” App 里显示不出对应的简版页面，通常是该 App 还没被适配，或模块版本与 App 版本不匹配。
- 部分系统（如 MIUI、ColorOS）需要额外允许“后台弹出界面”“显示悬浮窗”权限，并关闭对无障碍服务的电池优化。
- 模块改动后请执行 `./run.sh hot` 同步到宿主；若界面没有变化，重启宿主 App 即可。

## 关于

> [!Warning]
>
> 它目前是一个不稳定的 Demo，仅用于参考和学习。

我们想验证的其实只是一个假设：如果每个 App 都有人提供一个可选的简版界面，打开臃肿的软件时能不能直接看到那几个常用功能，而不必在首页、弹窗和活动页之间绕来绕去。

但这个假设需要有人持续写模块、跟着版本做适配，也需要一个能发布、更新、审核模块的地方——**这些现在都还没有**，仓库里只有两个模块和一个用来演示的宿主。

所以最先要照顾的是年长用户。

他们对字号、层级和误触最敏感，也最容易因为找不到入口就放弃。先把他们服务好，再谈所有人。

## 协议

MIT, 阅读 [LICENSE](./LICENSE) 了解
