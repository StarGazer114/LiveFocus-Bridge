# LiveFocus Bridge（小米手环 10 Pro 实况通知 → 原生焦点通知）

[![Verified Firmware](https://img.shields.io/badge/Band%2010%20Pro-3.101.043%20Verified-1677FF)](#已验证设备与系统)
[![Canopus ABI](https://img.shields.io/badge/Canopus%20ABI-2.0-00B578)](#从源码构建与审核复现)
[![License](https://img.shields.io/badge/License-MIT-blue)](LICENSE)

将 **Android 16 原生实况通知（Live Updates / `Notification.ProgressStyle`）** 与 **ColorOS 流体云** 实时桥接并转换为 **小米手环 10 Pro 原厂焦点通知**（含**表盘顶部常驻焦点胶囊**、**通知中心进度条焦点卡片**、原地静默刷新与自动清除），**100% 与小米运动健康（Mi Fitness）官方连接共存**。

> **无需重刷固件**：通过 Canopus 管理器动态加载到内存运行，卸载或重启手环即可恢复原厂状态。  
> **零联网 / 纯本地**：手机端伴侣 App 未申请网络权限（无 `INTERNET` 权限），所有实况解析均在本地完成。

---

## 核心特性

- **原生表盘胶囊 + 焦点进度卡片**：直接注入固件原生 `Focus V1` 结构（Style 3/4），无需替代系统通知页面，完美支持外卖、打车、导航、取餐等进度条样式与官方蓝色/橙色进度条。
- **与小米运动健康无缝共存**：不抢占蓝牙通道，通过轻量 `LF1|` 静音中转通知借道小米运动健康下发；手环端精准拦截 `LF1|` 包并原地转换，手机端 2.5 秒后自动清理中转通知，普通微信/短信通知完全不受影响。
- **精准双订阅者避让**：自动绕过 `3.101.043` 固件中同在 `(7, 0)` 通道的来电回调，精准挂载通知系统 `parsing_protobuf`，管理器内可直接查看挂载地址（`0c5245b1 #2/2`）及实时转换计数。
- **手环端一键自测**：内置「本地测试焦点」和「清除测试焦点」按钮，不连手机也能验证表盘胶囊与进度条步进效果。

---

## 已验证设备与系统

- **手环设备**：小米手环 10 Pro（国行，`xiaomi-band-10-pro-3.101.043`）— 已真机验证通过
- **手机系统**：ColorOS / Android 16（API 36），最低支持 Android 12（API 31）
- **前置条件**：
  1. 手环已通过 AstroBox 安装并激活对应固件（`3.101.043`）的 **Canopus 管理器**；
  2. 手机安装配套伴侣 App **`LiveFocus Bridge`**（可在 [Releases](https://github.com/StarGazer114/LiveFocus-Bridge/releases) 下载正式签名版 APK）。

---

## 安装与使用指南

### 1. 安装手环模块
1. 通过 **AstroBox**（社区源搜索或导入 `.canopus` 包）将 `livefocus_bridge` 安装至小米手环 10 Pro。
2. 打开手环上的 **Canopus 管理器**，启用 **LiveFocus Bridge**，按提示重启手环并重新激活管理器。
3. 在管理器内进入 **LiveFocus Bridge**，确认第一行状态显示 **`0c5245b1 #2/2`**，点击 **本地测试焦点** 即可在表盘顶部和通知中心看到原生焦点卡片。

### 2. 配置手机端伴侣 App
1. 在 [GitHub Releases](https://github.com/StarGazer114/LiveFocus-Bridge/releases) 下载并安装 `LiveFocusBridge-0.1.1-release.apk`。
2. 打开 App，授予 **通知使用权** 与 **通知发送权限**。
3. 打开 **小米运动健康** → **设备** → **消息通知** → 勾选允许 **LiveFocus Bridge** 推送通知。
4. 在手机系统电池管理中允许 **LiveFocus Bridge** 后台运行，点击 App 内「外卖测试」或「打车/导航样式」即可体验。

---

## 仓库结构

- [`livefocus_bridge/`](livefocus_bridge/) — 小米手环 10 Pro (`3.101.043`) Canopus ABI 2.0 Rust 模块源码
- [`android-app/`](android-app/) — Android 12–16 (Kotlin) 伴侣 App (`com.livefocus.bridge`) 源码
- [`PROTOCOL.md`](PROTOCOL.md) — `LF1` 共存透传协议与固件逆向 ABI 说明
- [`BUILD.md`](BUILD.md) — AstroBox 官方审核可复现构建与安全审计说明
- [`ASTROBOX_STORE.md`](ASTROBOX_STORE.md) — AstroBox 社区源上架填写文案模板

---

## 从源码构建与审核复现

完整环境配置、锁定 SDK 修订（`cc4eb43b01703b385cd4be1e2dfe7f34fb1d57f2`）及构建验证命令请参阅 [**BUILD.md**](BUILD.md)。

```bash
export CANOPUS_ROOT=/path/to/Canopus # checkout cc4eb43b01703b385cd4be1e2dfe7f34fb1d57f2
cd livefocus_bridge
cargo test
canopus package --build --output dist/livefocus_bridge-0.1.1.canopus
canopus package verify dist/livefocus_bridge-0.1.1.canopus
```
