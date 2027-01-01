package com.livefocus.bridge

import android.Manifest
import android.content.ComponentName
import android.content.Intent
import android.content.pm.PackageManager
import android.os.Build
import android.os.Bundle
import android.provider.Settings
import android.widget.TextView
import androidx.activity.result.contract.ActivityResultContracts
import androidx.appcompat.app.AppCompatActivity
import androidx.core.content.ContextCompat
import com.google.android.material.button.MaterialButton
import com.google.android.material.materialswitch.MaterialSwitch

class MainActivity : AppCompatActivity() {

    private lateinit var tvListenerStatus: TextView
    private lateinit var tvPostPermStatus: TextView
    private lateinit var btnGrantPostPerm: MaterialButton
    private lateinit var tvLogHeader: TextView
    private lateinit var tvLogs: TextView

    private var testProgress = 0
    private var lastTestKey = TEST_DELIVERY_KEY
    private var lastTestPkg = TEST_DELIVERY_PKG

    private val requestNotifPerm =
        registerForActivityResult(ActivityResultContracts.RequestPermission()) {
            refreshStatus()
        }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        setContentView(R.layout.activity_main)

        BridgeDispatcher.ensureChannel(this)

        tvListenerStatus = findViewById(R.id.tvListenerStatus)
        tvPostPermStatus = findViewById(R.id.tvPostPermStatus)
        btnGrantPostPerm = findViewById(R.id.btnGrantPostPerm)
        tvLogHeader = findViewById(R.id.tvLogHeader)
        tvLogs = findViewById(R.id.tvLogs)

        findViewById<MaterialButton>(R.id.btnGrantListener).setOnClickListener {
            startActivity(Intent(Settings.ACTION_NOTIFICATION_LISTENER_SETTINGS))
        }

        btnGrantPostPerm.setOnClickListener {
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
                requestNotifPerm.launch(Manifest.permission.POST_NOTIFICATIONS)
            }
        }

        val switchEnable = findViewById<MaterialSwitch>(R.id.switchEnable)
        val switchFallback = findViewById<MaterialSwitch>(R.id.switchProgressFallback)
        val switchCleanGeneral = findViewById<MaterialSwitch>(R.id.switchCleanGeneralCard)
        val switchAutoCancel = findViewById<MaterialSwitch>(R.id.switchAutoCancel)

        switchEnable.isChecked = BridgePrefs.isEnabled(this)
        switchFallback.isChecked = BridgePrefs.isProgressFallbackEnabled(this)
        switchCleanGeneral.isChecked = BridgePrefs.isCleanGeneralCardEnabled(this)
        switchAutoCancel.isChecked = BridgePrefs.getAutoCancelMs(this) > 0L

        switchEnable.setOnCheckedChangeListener { _, checked ->
            BridgePrefs.setEnabled(this, checked)
        }
        switchFallback.setOnCheckedChangeListener { _, checked ->
            BridgePrefs.setProgressFallbackEnabled(this, checked)
        }
        switchCleanGeneral.setOnCheckedChangeListener { _, checked ->
            BridgePrefs.setCleanGeneralCardEnabled(this, checked)
        }
        switchAutoCancel.setOnCheckedChangeListener { _, checked ->
            BridgePrefs.setAutoCancelMs(this, if (checked) 2500L else 0L)
        }

        findViewById<MaterialButton>(R.id.btnTestDelivery).setOnClickListener {
            testProgress = if (testProgress == 0 || testProgress >= 100) 25 else testProgress + 25
            lastTestKey = TEST_DELIVERY_KEY
            lastTestPkg = TEST_DELIVERY_PKG
            val eta = when (testProgress) {
                25 -> "商家出餐中"
                50 -> "骑手已取餐"
                75 -> "距您 300 米"
                else -> "订单已送达"
            }
            BridgeDispatcher.dispatchUpdate(
                this,
                Lf1Protocol.LiveFocusPayload(
                    key = TEST_DELIVERY_KEY,
                    srcPkg = TEST_DELIVERY_PKG,
                    appName = "外卖实况",
                    title = eta,
                    content = "美团外卖 · 进度 $testProgress%",
                    desc = "预计 5 分钟送达 · 实时桥接测试",
                    style = Lf1Protocol.STYLE_DELIVERY_GENERAL,
                    progress = testProgress,
                    colorRgb = Lf1Protocol.COLOR_DEFAULT_ORANGE,
                    sourceTag = "Test-S4",
                ),
                force = true,
            )
        }

        findViewById<MaterialButton>(R.id.btnTestRide).setOnClickListener {
            testProgress = if (testProgress == 0 || testProgress >= 100) 40 else (testProgress + 30).coerceAtMost(100)
            lastTestKey = TEST_RIDE_KEY
            lastTestPkg = TEST_RIDE_PKG
            BridgeDispatcher.dispatchUpdate(
                this,
                Lf1Protocol.LiveFocusPayload(
                    key = TEST_RIDE_KEY,
                    srcPkg = TEST_RIDE_PKG,
                    appName = "导航打车",
                    title = "距您 1.2 公里",
                    content = "京A·88888 白色新能源",
                    desc = "预计 3 分钟到达上车点",
                    style = Lf1Protocol.STYLE_RIDE_NAV,
                    progress = testProgress,
                    colorRgb = Lf1Protocol.COLOR_BLUE,
                    sourceTag = "Test-S3",
                ),
                force = true,
            )
        }

        findViewById<MaterialButton>(R.id.btnTestPlainText).setOnClickListener {
            lastTestKey = TEST_PLAIN_KEY
            lastTestPkg = TEST_PLAIN_PKG
            BridgeDispatcher.dispatchUpdate(
                this,
                Lf1Protocol.LiveFocusPayload(
                    key = TEST_PLAIN_KEY,
                    srcPkg = TEST_PLAIN_PKG,
                    appName = "纯文字实况",
                    title = "10B 检票口",
                    content = "G102 次 · 04车 08F 座",
                    desc = "14:25 发车 · 距停止检票 12 分钟",
                    style = Lf1Protocol.STYLE_DELIVERY_GENERAL,
                    progress = null,
                    colorRgb = Lf1Protocol.COLOR_BLUE,
                    sourceTag = "Test-Plain",
                ),
                force = true,
            )
        }

        findViewById<MaterialButton>(R.id.btnTestDismiss).setOnClickListener {
            testProgress = 0
            BridgeDispatcher.dispatchExplicitDismiss(this, lastTestKey, lastTestPkg)
        }

        findViewById<MaterialButton>(R.id.btnClearLogs).setOnClickListener {
            BridgeDispatcher.clearLogs()
        }

        BridgeDispatcher.onLogUpdated = { refreshLogs() }
    }

    override fun onResume() {
        super.onResume()
        refreshStatus()
        refreshLogs()
    }

    override fun onDestroy() {
        BridgeDispatcher.onLogUpdated = null
        super.onDestroy()
    }

    private fun refreshStatus() {
        val listenerOk = isNotificationListenerEnabled()
        tvListenerStatus.text = if (listenerOk) {
            "通知使用权：已授权 ✓"
        } else {
            "通知使用权：未授权（请点击下方开启）"
        }

        val postOk = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            ContextCompat.checkSelfPermission(
                this,
                Manifest.permission.POST_NOTIFICATIONS,
            ) == PackageManager.PERMISSION_GRANTED
        } else {
            true
        }
        tvPostPermStatus.text = if (postOk) {
            "通知发送权限：已授权 ✓"
        } else {
            "通知发送权限：未授权（透传给小米运动健康必需）"
        }
        btnGrantPostPerm.isEnabled = !postOk
    }

    private fun refreshLogs() {
        tvLogHeader.text = "实时转发日志（活跃 ${BridgeDispatcher.activeSessionCount()}）"
        val items = BridgeDispatcher.getLogsSnapshot()
        tvLogs.text = if (items.isEmpty()) "暂无转发记录" else items.joinToString("\n")
    }

    private fun isNotificationListenerEnabled(): Boolean {
        val enabled = Settings.Secure.getString(contentResolver, "enabled_notification_listeners")
            ?: return false
        val expected = ComponentName(this, LiveNotificationListenerService::class.java).flattenToString()
        return enabled.split(':').any { it.equals(expected, ignoreCase = true) }
    }

    companion object {
        private const val TEST_DELIVERY_KEY = "livefocus.test.delivery"
        private const val TEST_DELIVERY_PKG = "com.sankuai.meituan"
        private const val TEST_RIDE_KEY = "livefocus.test.ride"
        private const val TEST_RIDE_PKG = "com.sdu.didi.psnger"
        private const val TEST_PLAIN_KEY = "livefocus.test.plain"
        private const val TEST_PLAIN_PKG = "com.MobileTicket"
    }
}
