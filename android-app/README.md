# LiveFocus Bridge — Android 伴侣 App (`com.livefocus.bridge`)

本目录为 **LiveFocus Bridge** 的开源 Android 伴侣客户端源码（Kotlin，支持 Android 12–16 / API 31–36，已针对 ColorOS 流体云与 Android 16 原生实况通知深度适配）。

## 隐私与安全承诺

- **零网络权限**：[`AndroidManifest.xml`](app/src/main/AndroidManifest.xml) **未声明 `android.permission.INTERNET`**，应用在系统层面完全无法联网。
- **纯本地中转**：通过 `NotificationListenerService` 读取本机实况/流体云通知，编码为精简 `LF1|` 静音中转通知供小米运动健康转发至手环，并在 2.5 秒后自动清理手机端中转通知。

## 目录说明

- [`LiveNotificationListenerService.kt`](app/src/main/java/com/livefocus/bridge/LiveNotificationListenerService.kt) — 通知监听服务与生命周期清理
- [`LiveUpdateExtractor.kt`](app/src/main/java/com/livefocus/bridge/LiveUpdateExtractor.kt) — Android 16 `ProgressStyle` / `hasPromotableCharacteristics()` 与 ColorOS 流体云字段提取器
- [`Lf1Protocol.kt`](app/src/main/java/com/livefocus/bridge/Lf1Protocol.kt) — `LF1|U|...` / `LF1|D|...` 协议编码与 FNV-1a 会话 UID 映射
- [`BridgeDispatcher.kt`](app/src/main/java/com/livefocus/bridge/BridgeDispatcher.kt) — 限流、去重、静音透传与自动清理调度器
- [`MainActivity.kt`](app/src/main/java/com/livefocus/bridge/MainActivity.kt) — 权限引导、开关设置、外卖/打车内置测试按钮与实时日志页

## 从源码构建

需要 **JDK 17+** 与 **Android SDK 36**（`ANDROID_HOME`）：

```bash
cd android-app

# 构建 Debug APK
./gradlew assembleDebug

# 构建 Release APK（如需正式签名，通过环境变量传入 keystore）
RELEASE_STORE_FILE=/path/to/keystore.jks \
RELEASE_STORE_PASSWORD=*** \
RELEASE_KEY_ALIAS=livefocus \
RELEASE_KEY_PASSWORD=*** \
./gradlew assembleRelease
```

输出路径：
- Debug: `app/build/outputs/apk/debug/app-debug.apk`
- Release: `app/build/outputs/apk/release/app-release.apk`
