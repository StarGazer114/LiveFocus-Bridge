# AstroBox 社区源上架填写清单（直接复制使用）

以下内容已严格按照 AstroBox 官方《资源基本信息规范》《模块资源类型公告 20260819》整理，可在 **CreatorConsole** 或 `https://astrobooox-ng.waijade.cn/` 中逐项粘贴。

---

## 1. 基础信息（Basic Information）

- **资源类型（Resource Type）**：`模块`（Module）
- **付费类型（Payment Type）**：`免费`（Free）
- **资源名称（Name）**：`LiveFocus Bridge`  
  *(规范提示：名称前严禁加任何修饰语；如需中文可写 `实况焦点桥接`，或 `LiveFocus Bridge 实况焦点` ≤6字后缀)*
- **资源 ID（Resource ID）**：`livefocus_bridge`  
  *(必须与 `Canopus.toml` 中的 `module.id` 完全一致，后续升级仅递增 `version_code`)*
- **版本号（Version）**：`0.1.1`（`version_code`: `2`）
- **标签（Tags，英文分号分隔）**：
  `Canopus模块;焦点通知;实况通知;流体云;系统增强;小米手环10Pro`

---

## 2. 资源简介（Resource Description，建议完整粘贴以利推荐流分发）

```text
LiveFocus Bridge 是一款面向小米手环 10 Pro 的 Canopus 系统增强模块，可将 Android 16 原生实况通知（Live Updates）与 ColorOS 流体云等实时进度通知，无感转换为手环原厂焦点通知，支持表盘顶部常驻焦点胶囊、通知中心进度条卡片、原地动态刷新与结束自动清除。

【核心亮点】
• 原生焦点体验：直接驱动固件原生 Focus V1 渲染管线（支持表盘顶部胶囊与蓝/橙双色进度条），外卖、打车、导航、取餐状态抬腕即看。
• 100% 共存小米运动健康：无需断连官方 App，通过轻量 LF1 静音中转协议借道下发；手环端自动拦截并转换为焦点通知，普通消息完全不受影响。
• 纯本地零联网：配套手机 App 不申请网络权限，所有实况解析均在设备本地完成，安全省电。
• 内置手环自测：支持在手环 Canopus 管理器中查看实时挂载状态（0c5245b1 #2/2）、转换统计及一键本地焦点测试。

【使用前置条件】
1. 仅支持小米手环 10 Pro 固件 3.101.043，且需已激活对应固件的 Canopus 管理器。
2. 需在手机端安装开源伴侣 App「LiveFocus Bridge」（见下方外链 GitHub Releases），授予通知使用权与通知发送权限，并在小米运动健康中开启「LiveFocus Bridge」的消息推送。
```

---

## 3. 更新日志（Release Notes — v0.1.1）

```text
v0.1.1：
• 精准定位 3.101.043 固件通知处理回调（0c5245b1），避免与来电通道冲突；
• 修复 Focus V1 描述文本颜色渲染问题，卡片显示更清晰；
• 管理器状态栏新增挂载地址与槽位诊断显示（0c5245b1 #2/2）；
• 依赖切换为锁定 commit 的公开 Git 源码，支持审核可复现编译。
```

---

## 4. 支持设备（Supported Devices）

- **仅勾选**：**小米手环 10 Pro（`xmb10p` / 固件 `3.101.043`）**
- **请勿勾选**未真机测试的固件版本（如 `3.101.036` 或其他型号）。

---

## 5. 作者与外链（Author & External Links）

- **作者名（Author Name）**：填写你在 AstroBox App → 账号设置 → 编辑头像 → 个人资料页中不可编辑的 **唯一 Name ID**，并开启 **「绑定 AstroBox 账号」**。
- **外链 1（源码仓库 / 审核复现）**：`https://github.com/StarGazer114/LiveFocus-Bridge`
- **外链 2（手机伴侣 App 下载）**：`https://github.com/StarGazer114/LiveFocus-Bridge/releases/latest`

---

## 6. 视觉素材对应文件（均已上传至 Google Drive `AstroBox-Assets/`）

- **封面图（Cover，3:2，1200×800）**：`cover_1200x800.png`
- **图标（Icon，1:1，192×192）**：`icon_192x192.png`
- **预览图（Preview Images）**：`preview_1_focus_card.png`、`preview_2_bridge_flow.png`（建议再附 1~2 张你手环亮屏实拍图，过审率最高！）

---

## 7. 给审核员的 PR 备注模板（提交 PR 时粘贴在说明中）

```markdown
### Canopus 模块审核与可复现构建说明

- **源码仓库**：https://github.com/StarGazer114/LiveFocus-Bridge (Tag: `v0.1.1`)
- **已真机验证设备与固件**：小米手环 10 Pro (`xiaomi-band-10-pro-3.101.043`)
- **构建文档**：详见仓库根目录 `BUILD.md`
- **Canopus SDK 修订**：`AstralSightStudios/Canopus` @ `cc4eb43b01703b385cd4be1e2dfe7f34fb1d57f2`（`canopus-cli` 同 commit 编译，版本 `0.2.1`）
- **复现构建命令**：
  ```bash
  export CANOPUS_ROOT=/path/to/Canopus # checkout cc4eb43b01703b385cd4be1e2dfe7f34fb1d57f2
  cd livefocus_bridge
  cargo test
  canopus package --build --output dist/livefocus_bridge-0.1.1.canopus
  canopus package verify dist/livefocus_bridge-0.1.1.canopus
  ```
- **安全与权限说明**：
  - 仅通过 `CANOPUS_HOOK_POINTER` 挂载 SRAM 订阅链表 (`0x20140ae0`) 中的通知回调 `parsing_protobuf`，不修改任何 Flash 代码，停用时自动还原；
  - 仅拦截标题前缀为 `LF1|` 的中转包并构造原生 Focus V1 结构体，普通通知原样放行；
  - 配套 Android App 开源且无 `INTERNET` 权限，纯本地运行。
```
