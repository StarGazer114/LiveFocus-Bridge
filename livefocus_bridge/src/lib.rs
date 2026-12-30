//! livefocus_bridge — Canopus ABI 2.0 target module for Xiaomi Band 10 Pro (3.101.043).
//!
//! Hooks the MiWear Protobuf notification subscriber (`WearPacket.type = 7, id = 0`)
//! via a RAM pointer swap (`CANOPUS_HOOK_POINTER`), intercepting `LF1|` bridge packets
//! forwarded through Mi Fitness and converting them into native Xiaomi Focus V1
//! notifications (including watchface systray focus capsule, progress bar, in-place
//! updates, and clean dismissal).

#![cfg_attr(not(test), no_std)]

mod firmware;
mod protocol;

use canopus_abi::*;
use canopus_runtime::{hook::Hook, i18n, kv};
use core::ffi::{c_char, c_void, CStr};
use core::mem::{offset_of, size_of};
use core::sync::atomic::{AtomicI32, AtomicU32, AtomicUsize, Ordering};

use crate::firmware::{
    cstr_bytes, dispatch_focus_dismiss, dispatch_focus_update, find_notify_add_callback_slot,
    forward_single_normal, MqAppData, NotifyData, PbCallbackFn, WearPacketAdd, WearPacketHeader,
    WearPacketNotifyList, WP_ID_ADD_NOTIFY, WP_PAYLOAD_NOTIFY_LIST, WP_PAYLOAD_SINGLE_NOTIFY,
    WP_TYPE_NOTIFICATION,
};
use crate::protocol::{
    is_lf1_header, parse_lf1, CStringBuf, FocusDismissCmd, FocusUpdateCmd, Lf1Command,
    DEFAULT_BRIDGE_PKG,
};

#[cfg(feature = "device")]
include!(env!("CANOPUS_STRINGS_RS"));

#[cfg(not(feature = "device"))]
#[allow(dead_code)]
mod host_strings {
    pub const STR_HOOK_STATUS: u32 = 0;
    pub const STR_STATUS_ACTIVE: u32 = 1;
    pub const STR_STATUS_ERR: u32 = 2;
    pub const STR_ENABLE_BRIDGE: u32 = 3;
    pub const STR_ENABLE_HINT: u32 = 4;
    pub const STR_STATS_LABEL: u32 = 5;
    pub const STR_TEST_SEND: u32 = 6;
    pub const STR_TEST_SEND_HINT: u32 = 7;
    pub const STR_TEST_CLEAR: u32 = 8;
    pub const STR_TEST_CLEAR_HINT: u32 = 9;
}
#[cfg(not(feature = "device"))]
use host_strings::*;

const EV_TOGGLE_ENABLE: u32 = 1;
const EV_TEST_SEND: u32 = 2;
const EV_TEST_CLEAR: u32 = 3;

const KV_KEY_ENABLED: &str = "enabled";
const TEST_FOCUS_UID: u32 = 0x4C46_0001;

static HOOK_ID: AtomicI32 = AtomicI32::new(-1);
static ORIG_FN: AtomicUsize = AtomicUsize::new(0);
static HOOK_SUB_INFO: AtomicU32 = AtomicU32::new(0);
static ENABLED: AtomicU32 = AtomicU32::new(1);
static SYNC_COUNT: AtomicU32 = AtomicU32::new(0);
static TEST_SEQ: AtomicU32 = AtomicU32::new(0);
static TEST_PROGRESS: AtomicU32 = AtomicU32::new(0);

#[inline]
unsafe fn load_orig_fn() -> Option<PbCallbackFn> {
    let raw = ORIG_FN.load(Ordering::Acquire);
    if raw == 0 {
        None
    } else {
        Some(core::mem::transmute::<usize, PbCallbackFn>(raw))
    }
}

/// Processes a single incoming `NotifyData`. Returns `true` if consumed as an `LF1|` command.
unsafe fn try_consume_lf1_item(
    orig_fn: PbCallbackFn,
    user_data: *mut c_void,
    item: &NotifyData,
) -> bool {
    let title = cstr_bytes(item.title, 192);
    if !is_lf1_header(title) {
        return false;
    }
    let body = cstr_bytes(item.text, 512);
    match parse_lf1(title, body) {
        Some(Lf1Command::Update(cmd)) => {
            dispatch_focus_update(orig_fn, user_data, &cmd, item.date, item.app_name);
            SYNC_COUNT.fetch_add(1, Ordering::Relaxed);
            true
        }
        Some(Lf1Command::Dismiss(cmd)) => {
            dispatch_focus_dismiss(orig_fn, user_data, &cmd);
            true
        }
        None => {
            // Swallow malformed LF1| bridge packets so raw protocol strings never flash on band.
            true
        }
    }
}

/// RAM-hooked replacement for `parsing_protobuf` on `(WearPacket.type = 7, id = 0)`.
unsafe extern "C" fn hook_parsing_protobuf(mq_data: *const MqAppData, user_data: *mut c_void) {
    let Some(orig_fn) = load_orig_fn() else {
        return;
    };

    if ENABLED.load(Ordering::Relaxed) == 0 || mq_data.is_null() {
        orig_fn(mq_data, user_data);
        return;
    }

    let mq = &*mq_data;
    if mq.data.is_null() || mq.len == 0 {
        orig_fn(mq_data, user_data);
        return;
    }

    let hdr = &*(mq.data as *const WearPacketHeader);
    if hdr.wp_type != WP_TYPE_NOTIFICATION || hdr.wp_id != WP_ID_ADD_NOTIFY {
        orig_fn(mq_data, user_data);
        return;
    }

    match hdr.which_payload {
        WP_PAYLOAD_SINGLE_NOTIFY => {
            let pkt = &*(mq.data as *const WearPacketAdd);
            if !try_consume_lf1_item(orig_fn, user_data, &pkt.notify) {
                orig_fn(mq_data, user_data);
            }
        }
        WP_PAYLOAD_NOTIFY_LIST => {
            let list = &*(mq.data as *const WearPacketNotifyList);
            let count = (list.count as usize).min(32);
            if count == 0 || list.items.is_null() {
                orig_fn(mq_data, user_data);
                return;
            }
            let mut has_lf1 = false;
            for i in 0..count {
                let item = &*list.items.add(i);
                if is_lf1_header(cstr_bytes(item.title, 192)) {
                    has_lf1 = true;
                    break;
                }
            }
            if !has_lf1 {
                orig_fn(mq_data, user_data);
                return;
            }
            for i in 0..count {
                let item = &*list.items.add(i);
                if !try_consume_lf1_item(orig_fn, user_data, item) {
                    forward_single_normal(orig_fn, user_data, item);
                }
            }
        }
        _ => {
            orig_fn(mq_data, user_data);
        }
    }
}

/// Sends a local on-device Focus V1 test notification (style 4, blue bar, watchface capsule).
unsafe fn send_local_test_focus() {
    let Some(orig_fn) = load_orig_fn() else {
        return;
    };
    let seq = TEST_SEQ.fetch_add(1, Ordering::Relaxed).wrapping_add(1);
    let prev = TEST_PROGRESS.load(Ordering::Relaxed);
    let next = if prev == 0 || prev >= 100 { 20 } else { prev + 20 };
    TEST_PROGRESS.store(next, Ordering::Relaxed);

    let mut title_raw = [0u8; 48];
    let prefix = "实况测试 ".as_bytes();
    title_raw[..prefix.len()].copy_from_slice(prefix);
    let mut pos = prefix.len();
    let mut digits = [0u8; 12];
    let dlen = format_u32(&mut digits, next) as usize;
    title_raw[pos..pos + dlen].copy_from_slice(&digits[..dlen]);
    pos += dlen;
    title_raw[pos] = b'%';
    pos += 1;

    let cmd = FocusUpdateCmd {
        uid: TEST_FOCUS_UID,
        sequence: seq,
        style: 4,
        progress: Some(next as u8),
        progress_color: Some([0xFF, 0x16, 0x77, 0xFF]),
        src_pkg: CStringBuf::from_bytes_utf8(DEFAULT_BRIDGE_PKG),
        title: CStringBuf::from_bytes_utf8(&title_raw[..pos]),
        content: CStringBuf::from_bytes_utf8("LiveFocus 实况桥接".as_bytes()),
        desc: CStringBuf::from_bytes_utf8("原生焦点卡片与表盘胶囊正常".as_bytes()),
    };

    dispatch_focus_update(
        orig_fn,
        core::ptr::null_mut(),
        &cmd,
        core::ptr::null(),
        c"LiveFocus".as_ptr(),
    );
    SYNC_COUNT.fetch_add(1, Ordering::Relaxed);
}

unsafe fn clear_local_test_focus() {
    let Some(orig_fn) = load_orig_fn() else {
        return;
    };
    TEST_PROGRESS.store(0, Ordering::Relaxed);
    let cmd = FocusDismissCmd {
        uid: TEST_FOCUS_UID,
        src_pkg: CStringBuf::from_bytes_utf8(DEFAULT_BRIDGE_PKG),
    };
    dispatch_focus_dismiss(orig_fn, core::ptr::null_mut(), &cmd);
}

unsafe fn ui_api(ctx: *const ContextV1) -> *const CanopusUiObj {
    let ctx = ctx.cast::<CanopusContext>();
    let required = offset_of!(CanopusContext, ui) + size_of::<*const CanopusUiObj>();
    if ctx.is_null() || ((*ctx).struct_size as usize) < required {
        return core::ptr::null();
    }
    (*ctx).ui
}

fn text(s: &CStr) -> (*const c_char, u32) {
    (s.as_ptr(), s.to_bytes().len() as u32)
}

fn format_u32(out: &mut [u8; 12], mut value: u32) -> u32 {
    let mut digits = [0u8; 10];
    let mut n = 0;
    loop {
        digits[n] = b'0' + (value % 10) as u8;
        n += 1;
        value /= 10;
        if value == 0 {
            break;
        }
    }
    for i in 0..n {
        out[i] = digits[n - 1 - i];
    }
    out[n] = 0;
    n as u32
}

fn format_hook_diag(out: &mut [u8; 32], orig_fn: usize, sub_info: u32) -> u32 {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let v = orig_fn as u32;
    let mut pos = 0usize;
    for shift in (0..8).rev() {
        out[pos] = HEX[((v >> (shift * 4)) & 0xF) as usize];
        pos += 1;
    }
    let idx = (sub_info >> 8) & 0xFF;
    let total = sub_info & 0xFF;
    if total > 0 && idx <= 9 && total <= 9 {
        out[pos] = b' ';
        out[pos + 1] = b'#';
        out[pos + 2] = b'0' + idx as u8;
        out[pos + 3] = b'/';
        out[pos + 4] = b'0' + total as u8;
        pos += 5;
    }
    out[pos] = 0;
    pos as u32
}

fn props<T>(p: &T) -> *const c_void {
    p as *const T as *const c_void
}

unsafe fn render(ctx: *const ContextV1, ui: *mut c_void) -> i32 {
    let Some(ui_api) = ui_api(ctx).as_ref() else {
        return UI_ERR_STATE;
    };
    let translate = |id, buf: &mut [u8], key: &CStr| {
        let s = i18n::tr(ctx.cast(), id, buf);
        text(if s.is_empty() { key } else { s })
    };

    let mut hook_lbl = [0u8; 32];
    let mut hook_val = [0u8; 32];
    let mut enable_lbl = [0u8; 32];
    let mut enable_hint = [0u8; 64];
    let mut stats_lbl = [0u8; 32];
    let mut test_lbl = [0u8; 32];
    let mut test_hint = [0u8; 64];
    let mut clear_lbl = [0u8; 32];
    let mut clear_hint = [0u8; 64];
    let mut count_buf = [0u8; 12];

    let hooked = HOOK_ID.load(Ordering::Relaxed) >= 0;
    let orig_addr = ORIG_FN.load(Ordering::Relaxed);
    let sub_info = HOOK_SUB_INFO.load(Ordering::Relaxed);
    let count_len = format_u32(&mut count_buf, SYNC_COUNT.load(Ordering::Relaxed));

    let (title, title_len) = text(c"LiveFocus Bridge");
    let page = UiNavigationPagePropsV1 {
        struct_size: size_of::<UiNavigationPagePropsV1>() as u32,
        title,
        title_len,
    };

    let (l, ll) = translate(STR_HOOK_STATUS, &mut hook_lbl, c"Hook Status");
    let (v, vl) = if hooked && orig_addr != 0 {
        let len = format_hook_diag(&mut hook_val, orig_addr, sub_info);
        (hook_val.as_ptr() as *const c_char, len)
    } else if hooked {
        translate(STR_STATUS_ACTIVE, &mut hook_val, c"Active")
    } else {
        translate(STR_STATUS_ERR, &mut hook_val, c"Not Attached")
    };
    let status_hook = UiStatusRowPropsV1 {
        struct_size: size_of::<UiStatusRowPropsV1>() as u32,
        label: l,
        label_len: ll,
        value: v,
        value_len: vl,
    };

    let (l, ll) = translate(STR_ENABLE_BRIDGE, &mut enable_lbl, c"Enable Bridge");
    let (d, dl) = translate(STR_ENABLE_HINT, &mut enable_hint, c"Convert LF1 to Focus");
    let toggle_enable = UiSwitchRowPropsV1 {
        struct_size: size_of::<UiSwitchRowPropsV1>() as u32,
        label: l,
        label_len: ll,
        detail: d,
        detail_len: dl,
        event_id: EV_TOGGLE_ENABLE,
        checked: ENABLED.load(Ordering::Relaxed),
        enabled: if hooked { 1 } else { 0 },
    };

    let (l, ll) = translate(STR_STATS_LABEL, &mut stats_lbl, c"Focus Synced");
    let status_count = UiStatusRowPropsV1 {
        struct_size: size_of::<UiStatusRowPropsV1>() as u32,
        label: l,
        label_len: ll,
        value: count_buf.as_ptr() as *const c_char,
        value_len: count_len,
    };

    let (l, ll) = translate(STR_TEST_SEND, &mut test_lbl, c"Test Focus");
    let (d, dl) = translate(STR_TEST_SEND_HINT, &mut test_hint, c"Send / step +20%");
    let action_test = UiActionRowPropsV1 {
        struct_size: size_of::<UiActionRowPropsV1>() as u32,
        label: l,
        label_len: ll,
        detail: d,
        detail_len: dl,
        event_id: EV_TEST_SEND,
        enabled: if hooked { 1 } else { 0 },
    };

    let (l, ll) = translate(STR_TEST_CLEAR, &mut clear_lbl, c"Clear Test");
    let (d, dl) = translate(STR_TEST_CLEAR_HINT, &mut clear_hint, c"Dismiss test capsule");
    let action_clear = UiActionRowPropsV1 {
        struct_size: size_of::<UiActionRowPropsV1>() as u32,
        label: l,
        label_len: ll,
        detail: d,
        detail_len: dl,
        event_id: EV_TEST_CLEAR,
        enabled: if hooked { 1 } else { 0 },
    };

    let mut tree = core::ptr::null_mut();
    let mut rc = (ui_api.tree_begin)(ui, &mut tree);
    if rc != UI_OK {
        return rc;
    }
    rc = (ui_api.navigation_page)(tree, 1, props(&page));
    if rc == UI_OK {
        rc = (ui_api.status_row)(tree, 2, props(&status_hook));
    }
    if rc == UI_OK {
        rc = (ui_api.switch_row)(tree, 3, props(&toggle_enable));
    }
    if rc == UI_OK {
        rc = (ui_api.status_row)(tree, 4, props(&status_count));
    }
    if rc == UI_OK {
        rc = (ui_api.action_row)(tree, 5, props(&action_test));
    }
    if rc == UI_OK {
        rc = (ui_api.action_row)(tree, 6, props(&action_clear));
    }
    if rc == UI_OK {
        rc = (ui_api.end)(tree);
    }
    if rc == UI_OK {
        return (ui_api.tree_commit)(tree);
    }
    (ui_api.tree_abort)(tree);
    rc
}

unsafe extern "C" fn on_open(
    ctx: *const ContextV1,
    ui: *mut c_void,
    _user_data: *mut c_void,
) -> i32 {
    render(ctx, ui)
}

unsafe extern "C" fn on_event(
    ctx: *const ContextV1,
    ui: *mut c_void,
    event: *const UiEventV1,
    _user_data: *mut c_void,
) -> i32 {
    if ctx.is_null() {
        return UI_ERR_ARGUMENT;
    }
    let Some(event) = event.as_ref() else {
        return UI_ERR_ARGUMENT;
    };
    if event.type_ != UI_EVENT_ACTIVATE && event.type_ != UI_EVENT_VALUE_CHANGED {
        return UI_OK;
    }
    match event.event_id {
        EV_TOGGLE_ENABLE => {
            let next = ENABLED.fetch_xor(1, Ordering::Relaxed) ^ 1;
            let _ = kv::set_bool(ctx.cast::<CanopusContext>(), KV_KEY_ENABLED, next != 0);
        }
        EV_TEST_SEND => {
            send_local_test_focus();
        }
        EV_TEST_CLEAR => {
            clear_local_test_focus();
        }
        _ => return UI_ERR_ARGUMENT,
    }
    render(ctx, ui)
}

static ENTRY: UiEntryV1 = UiEntryV1 {
    struct_size: size_of::<UiEntryV1>() as u32,
    label: c"LiveFocus Bridge".as_ptr(),
    on_open: Some(on_open),
    on_event: Some(on_event),
    on_back: None,
    on_close: None,
    user_data: core::ptr::null_mut(),
    page_count: 0,
    on_resume: None,
    on_pause: None,
};

#[no_mangle]
pub extern "C" fn canopus_mod_prepare(ctx: *const ContextV1) -> i32 {
    if ctx.is_null() {
        return -22;
    }
    let c = ctx.cast::<CanopusContext>();
    if unsafe { (*c).hook.is_null() } {
        return -38;
    }
    0
}

extern "C" fn activate(ctx: *const ContextV1) -> i32 {
    let c = ctx.cast::<CanopusContext>();
    let en = kv::get_bool(c, KV_KEY_ENABLED, true);
    ENABLED.store(if en { 1 } else { 0 }, Ordering::Relaxed);

    unsafe {
        if let Some(slot) = find_notify_add_callback_slot() {
            // Pre-populate ORIG_FN before installing the pointer swap so the hook can
            // never observe a zero original pointer.
            ORIG_FN.store(slot.callback, Ordering::Release);
            let sub_info = ((slot.sub_index as u32) << 8) | (slot.total_subs as u32);
            HOOK_SUB_INFO.store(sub_info, Ordering::Release);
            let mut orig_fn: usize = 0;
            match Hook::install(
                c,
                slot.ram_slot,
                hook_parsing_protobuf as *const () as usize,
                &mut orig_fn,
                HookType::Pointer,
            ) {
                Ok(id) => {
                    if orig_fn != 0 {
                        ORIG_FN.store(orig_fn, Ordering::Release);
                    }
                    HOOK_ID.store(id, Ordering::Release);
                }
                Err(_) => {
                    ORIG_FN.store(0, Ordering::Release);
                    HOOK_SUB_INFO.store(0, Ordering::Release);
                    HOOK_ID.store(-1, Ordering::Release);
                }
            }
        }

        if let Some(api) = ui_api(ctx).as_ref() {
            let _ = (api.set_entry)(ctx, &ENTRY);
        }
    }
    0
}

extern "C" fn deactivate(ctx: *const ContextV1) -> i32 {
    let id = HOOK_ID.swap(-1, Ordering::AcqRel);
    if id >= 0 {
        let _ = Hook::uninstall(ctx.cast::<CanopusContext>(), id);
    }
    ORIG_FN.store(0, Ordering::Release);
    HOOK_SUB_INFO.store(0, Ordering::Release);

    unsafe {
        if let Some(api) = ui_api(ctx).as_ref() {
            let _ = (api.set_entry)(ctx, core::ptr::null());
        }
    }
    0
}

#[no_mangle]
pub extern "C" fn canopus_mod_stop(ctx: *const ContextV1) -> i32 {
    deactivate(ctx)
}

extern "C" fn query(_w: *mut StatusWriterV1) -> i32 {
    0
}

const fn pack<const N: usize>(s: &[u8]) -> [u8; N] {
    let mut out = [0u8; N];
    let mut i = 0;
    while i < s.len() && i < N {
        out[i] = s[i];
        i += 1;
    }
    out
}

#[cfg(feature = "device")]
#[no_mangle]
pub static canopus_module_descriptor: ModuleDescriptorV1 = ModuleDescriptorV1 {
    struct_size: size_of::<ModuleDescriptorV1>() as u32,
    abi_major: ABI_MAJOR,
    abi_minor: ABI_MINOR,
    flags: 0,
    module_id: pack(b"livefocus_bridge"),
    module_version: pack(b"0.1.1"),
    build_id: pack(b"livefocus_bridge-0.1.1"),
    target_id: pack(env!("CANOPUS_TARGET_ID").as_bytes()),
    prepare: Some(canopus_mod_prepare),
    activate: Some(activate),
    deactivate: Some(deactivate),
    stop: Some(canopus_mod_stop),
    query: Some(query),
    publish_native_app: None,
    publish_native_app_stage: None,
};

#[cfg(not(test))]
#[panic_handler]
fn panic(_info: &core::panic::PanicInfo) -> ! {
    loop {}
}

#[cfg(test)]
mod hook_tests {
    use super::*;
    use crate::firmware::{
        WearPacketRemove, WP_ID_REMOVE_NOTIFY, WP_PAYLOAD_REMOVE_ID,
    };
    use std::sync::Mutex;

    #[derive(Debug, PartialEq)]
    enum Captured {
        Normal { app_id: String, title: String },
        FocusV1 {
            app_id: String,
            uid: u32,
            style: u8,
            seq: u32,
            has_progress: u8,
            progress: u8,
            title: String,
            content: String,
            desc: String,
            date_has_t: bool,
        },
        Remove { app_id: String, uid: u32, key_is_null: bool },
    }

    static CAPTURED: Mutex<Vec<Captured>> = Mutex::new(Vec::new());

    unsafe extern "C" fn mock_orig_pb(mq_data: *const MqAppData, _user_data: *mut c_void) {
        let mq = &*mq_data;
        let hdr = &*(mq.data as *const WearPacketHeader);
        let mut log = CAPTURED.lock().unwrap();
        if hdr.wp_type == WP_TYPE_NOTIFICATION && hdr.wp_id == WP_ID_ADD_NOTIFY && hdr.which_payload == WP_PAYLOAD_SINGLE_NOTIFY {
            let pkt = &*(mq.data as *const WearPacketAdd);
            let nd = &pkt.notify;
            let app_id = String::from_utf8_lossy(cstr_bytes(nd.app_id, 64)).into_owned();
            if nd.has_focus != 0 {
                let fv1 = &nd.focus_v1;
                let date_bytes = cstr_bytes(nd.date, 32);
                log.push(Captured::FocusV1 {
                    app_id,
                    uid: nd.uid,
                    style: fv1.style,
                    seq: fv1.sequence,
                    has_progress: fv1.has_progress,
                    progress: fv1.progress,
                    title: String::from_utf8_lossy(cstr_bytes((*fv1.title).chars, 96)).into_owned(),
                    content: String::from_utf8_lossy(cstr_bytes((*fv1.content).chars, 160)).into_owned(),
                    desc: String::from_utf8_lossy(cstr_bytes((*fv1.desc).chars, 128)).into_owned(),
                    date_has_t: date_bytes.len() >= 15 && date_bytes[8] == b'T',
                });
            } else {
                log.push(Captured::Normal {
                    app_id,
                    title: String::from_utf8_lossy(cstr_bytes(nd.title, 96)).into_owned(),
                });
            }
        } else if hdr.wp_type == WP_TYPE_NOTIFICATION && hdr.wp_id == WP_ID_REMOVE_NOTIFY && hdr.which_payload == WP_PAYLOAD_REMOVE_ID {
            let pkt = &*(mq.data as *const WearPacketRemove);
            log.push(Captured::Remove {
                app_id: String::from_utf8_lossy(cstr_bytes(pkt.app_id, 64)).into_owned(),
                uid: pkt.uid,
                key_is_null: pkt.key.is_null(),
            });
        }
    }

    #[test]
    fn hook_converts_lf1_update_dismiss_and_preserves_normal_in_mixed_list() {
        CAPTURED.lock().unwrap().clear();
        ORIG_FN.store(mock_orig_pb as *const () as usize, Ordering::Release);
        ENABLED.store(1, Ordering::Relaxed);

        let mut items: [NotifyData; 3] = unsafe { core::mem::zeroed() };
        // Item 0: normal WeChat notification
        items[0].app_id = c"com.tencent.mm".as_ptr();
        items[0].title = c"Alice".as_ptr();
        items[0].text = c"Hello!".as_ptr();
        items[0].date = c"20261230T150000".as_ptr();

        // Item 1: LF1 Update (style 4, progress 50%, missing desc line)
        items[1].app_id = c"com.livefocus.bridge".as_ptr();
        items[1].title = c"LF1|U|deadbeef|3|4|50|1677ff|com.sankuai.meituan".as_ptr();
        items[1].text = c"骑手已取餐\n美团外卖".as_ptr();
        items[1].date = core::ptr::null(); // Verify fallback date with 'T'

        // Item 2: LF1 Dismiss
        items[2].app_id = c"com.livefocus.bridge".as_ptr();
        items[2].title = c"LF1|D|deadbeef|com.sankuai.meituan".as_ptr();
        items[2].text = c"dismiss".as_ptr();

        let list = WearPacketNotifyList {
            hdr: WearPacketHeader {
                wp_type: WP_TYPE_NOTIFICATION,
                wp_id: WP_ID_ADD_NOTIFY,
                _pad0: [0; 6],
                which_payload: WP_PAYLOAD_NOTIFY_LIST,
                _pad1: [0; 2],
            },
            count: 3,
            _pad2: [0; 2],
            items: items.as_ptr(),
        };
        let mq = MqAppData {
            kind: 0,
            _pad0: [0; 4],
            wp_type: WP_TYPE_NOTIFICATION,
            wp_id: WP_ID_ADD_NOTIFY,
            _pad1: [0; 17],
            data: (&list as *const WearPacketNotifyList).cast::<c_void>(),
            len: core::mem::size_of::<WearPacketNotifyList>() as u32,
        };

        unsafe { hook_parsing_protobuf(&mq, core::ptr::null_mut()) };

        let log = CAPTURED.lock().unwrap();
        assert_eq!(log.len(), 3);
        assert_eq!(
            log[0],
            Captured::Normal {
                app_id: "com.tencent.mm".into(),
                title: "Alice".into(),
            }
        );
        assert_eq!(
            log[1],
            Captured::FocusV1 {
                app_id: "com.sankuai.meituan".into(),
                uid: 0xDEAD_BEEF,
                style: 4,
                seq: 3,
                has_progress: 1,
                progress: 50,
                title: "骑手已取餐".into(),
                content: "美团外卖".into(),
                desc: "".into(),
                date_has_t: true,
            }
        );
        assert_eq!(
            log[2],
            Captured::Remove {
                app_id: "com.sankuai.meituan".into(),
                uid: 0xDEAD_BEEF,
                key_is_null: true,
            }
        );
    }

    #[test]
    fn dual_subscriber_disambiguation_picks_parsing_protobuf() {
        use crate::firmware::find_notify_add_callback_slot_in;

        #[repr(C)]
        struct MockHead {
            prev: usize,
            next: usize,
        }
        #[repr(C)]
        struct MockSub {
            prev: usize,
            next: usize,
            cb: usize,
            user_data: usize,
        }
        #[repr(C)]
        struct MockTopic {
            prev: usize,
            next: usize,
            kind: u8,
            _p0: [u8; 3],
            sub_type: u8,
            wp_type: u8,
            wp_id: u8,
            _p1: [u8; 25], // pads to 0x30 on 64-bit host (matching TOPIC_SUB_HEAD_OFF)
            sub_prev: usize,
            sub_next: usize,
        }

        const FAKE_CALL_CB: usize = 0x0C53_30C9;
        const FAKE_NOTIFY_CB: usize = 0x0C52_45B1;

        let mut head = Box::new(MockHead { prev: 0, next: 0 });
        let mut topic_add = Box::new(MockTopic {
            prev: 0,
            next: 0,
            kind: 0,
            _p0: [0; 3],
            sub_type: 0,
            wp_type: 7,
            wp_id: 0,
            _p1: [0; 25],
            sub_prev: 0,
            sub_next: 0,
        });
        let mut topic_anchor = Box::new(MockTopic {
            prev: 0,
            next: 0,
            kind: 0,
            _p0: [0; 3],
            sub_type: 0,
            wp_type: 7,
            wp_id: 6,
            _p1: [0; 25],
            sub_prev: 0,
            sub_next: 0,
        });

        let mut sub_phone = Box::new(MockSub {
            prev: 0,
            next: 0,
            cb: FAKE_CALL_CB,
            user_data: 0,
        });
        let mut sub_notify_0 = Box::new(MockSub {
            prev: 0,
            next: 0,
            cb: FAKE_NOTIFY_CB,
            user_data: 0,
        });
        let mut sub_notify_6 = Box::new(MockSub {
            prev: 0,
            next: 0,
            cb: FAKE_NOTIFY_CB,
            user_data: 0,
        });

        let head_addr = (&mut *head as *mut MockHead) as usize;
        let t0_addr = (&mut *topic_add as *mut MockTopic) as usize;
        let t6_addr = (&mut *topic_anchor as *mut MockTopic) as usize;
        let t0_sub_head = t0_addr + core::mem::offset_of!(MockTopic, sub_prev);
        let t6_sub_head = t6_addr + core::mem::offset_of!(MockTopic, sub_prev);
        let s_phone_addr = (&mut *sub_phone as *mut MockSub) as usize;
        let s_n0_addr = (&mut *sub_notify_0 as *mut MockSub) as usize;
        let s_n6_addr = (&mut *sub_notify_6 as *mut MockSub) as usize;

        // Wire topic list: head -> topic(7,0) -> topic(7,6) -> head
        head.next = t0_addr;
        head.prev = t6_addr;
        topic_add.prev = head_addr;
        topic_add.next = t6_addr;
        topic_anchor.prev = t0_addr;
        topic_anchor.next = head_addr;

        // Wire topic(7,0) subscribers: phone FIRST, notify SECOND (exact Band 10 Pro order!)
        topic_add.sub_next = s_phone_addr;
        topic_add.sub_prev = s_n0_addr;
        sub_phone.prev = t0_sub_head;
        sub_phone.next = s_n0_addr;
        sub_notify_0.prev = s_phone_addr;
        sub_notify_0.next = t0_sub_head;

        // Wire topic(7,6) sole subscriber: notify
        topic_anchor.sub_next = s_n6_addr;
        topic_anchor.sub_prev = s_n6_addr;
        sub_notify_6.prev = t6_sub_head;
        sub_notify_6.next = t6_sub_head;

        fn valid_host_ptr(a: usize) -> bool {
            a != 0 && (a & 7) == 0
        }
        fn valid_fake_fn(a: usize) -> bool {
            (a & 1) == 1 && (a >> 24) == 0x0C
        }

        let slot = unsafe {
            find_notify_add_callback_slot_in(head_addr, valid_host_ptr, valid_fake_fn)
        }
        .expect("should resolve parsing_protobuf slot");

        assert_eq!(slot.callback, FAKE_NOTIFY_CB);
        assert_eq!(slot.ram_slot, s_n0_addr + core::mem::offset_of!(MockSub, cb));
        assert_eq!(slot.sub_index, 2);
        assert_eq!(slot.total_subs, 2);

        let mut diag = [0u8; 32];
        let sub_info = ((slot.sub_index as u32) << 8) | (slot.total_subs as u32);
        let len = format_hook_diag(&mut diag, slot.callback, sub_info) as usize;
        assert_eq!(&diag[..len], b"0c5245b1 #2/2");
    }
}
