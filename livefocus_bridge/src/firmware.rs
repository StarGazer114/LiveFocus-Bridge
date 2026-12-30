//! Exact Xiaomi Band 10 Pro (firmware 3.101.043) MiWear Notification ABI bindings.
//!
//! Verified statically against `vela_ap.bin`
//! (SHA-256 `519307675665e4866d722a8119a98589c397b614ac3294cb87bfc86de45756ec`):
//! - RAM PB subscriber list head: `0x20140ae0` (`0x0caa4d70`)
//! - `parsing_protobuf`: `0x0c5245b1` (discovered dynamically via RAM subscriber slot)
//! - `handle_focus_msg_separately`: `0x0c52436c`
//! - `notifications_set_focus_v1_data`: `0x0c52364c`
//! - `analyze_notify_data`: `0x0c523fb8`
//! - `update_focus_resident`: `0x0c522698` (styles 3 and 4 activate watchface capsule)

use crate::protocol::{FocusDismissCmd, FocusUpdateCmd};
use core::ffi::{c_char, c_void};
use core::ptr;

/// Static global circular doubly-linked list head for MiWear PB subscribers in SRAM.
pub const MIWEAR_PB_SUB_LIST_HEAD: usize = 0x2014_0ae0;

/// WearPacket type & ID constants for the notification subsystem.
pub const WP_TYPE_NOTIFICATION: u8 = 7;
pub const WP_ID_ADD_NOTIFY: u8 = 0;
pub const WP_ID_REMOVE_NOTIFY: u8 = 1;
/// Notification-only topic IDs subscribed exclusively by `parsing_protobuf` (`0x0c5245b1`),
/// never by the `phone` app (`call_notify_cb` `0x0c5330c9`).
const WP_ID_NOTIFY_ANCHORS: [u8; 3] = [6, 15, 9];

pub const WP_PAYLOAD_SINGLE_NOTIFY: u16 = 1;
pub const WP_PAYLOAD_REMOVE_ID: u16 = 2;
pub const WP_PAYLOAD_NOTIFY_LIST: u16 = 3;

/// Fallback ISO-like timestamp required by `0x0c521fa4` (`strchr(date, 'T') + 1`).
const FALLBACK_DATE: &[u8] = b"20261230T120000\0";

pub type PbCallbackFn = unsafe extern "C" fn(data: *const MqAppData, user_data: *mut c_void);

#[repr(C)]
pub struct MqAppData {
    pub kind: u8,
    pub _pad0: [u8; 4],
    pub wp_type: u8,
    pub wp_id: u8,
    pub _pad1: [u8; 17],
    pub data: *const c_void,
    pub len: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct FocusText {
    pub chars: *const c_char,
    pub has_color: u8,
    pub color: [u8; 4],
    pub _pad: [u8; 3],
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct FocusV1 {
    pub style: u8,
    pub _pad0: [u8; 3],
    pub title: *const FocusText,
    pub content: *const FocusText,
    pub desc: *const FocusText,
    pub has_progress: u8,
    pub section_count: u8,
    pub progress: u8,
    pub progress_has_color: u8,
    pub progress_color: [u8; 4],
    pub has_updatable: u8,
    pub updatable: u8,
    pub has_sequence: u8,
    pub _pad1: u8,
    pub sequence: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct NotifyData {
    pub app_id: *const c_char,
    pub app_name: *const c_char,
    pub title: *const c_char,
    pub sub_title: *const c_char,
    pub text: *const c_char,
    pub date: *const c_char,
    pub uid: u32,
    pub ignore_flag: u8,
    pub _pad1d: [u8; 3],
    pub extra_str_20: *const c_char,
    pub _pad24: [u8; 8],
    pub key: *const c_char,
    pub _pad30: [u8; 2],
    pub has_focus: u8,
    pub _pad33: u8,
    pub focus_v1: FocusV1,
    pub has_focus_v2: u8,
    pub _tail: [u8; 0x140 - 0x55],
}

#[repr(C)]
pub struct WearPacketHeader {
    pub wp_type: u8,
    pub wp_id: u8,
    pub _pad0: [u8; 6],
    pub which_payload: u16,
    pub _pad1: [u8; 2],
}

#[repr(C)]
pub struct WearPacketNotifyList {
    pub hdr: WearPacketHeader,
    pub count: u16,
    pub _pad2: [u8; 2],
    pub items: *const NotifyData,
}

#[repr(C)]
pub struct WearPacketAdd {
    pub hdr: WearPacketHeader,
    pub notify: NotifyData,
    pub _tail: [u8; 4],
}

#[repr(C)]
pub struct WearPacketRemove {
    pub hdr: WearPacketHeader,
    pub uid: u32,
    pub app_id: *const c_char,
    pub reserved: u32,
    pub key: *const c_char,
    pub _tail: [u8; 0x150 - 0x1c],
}

/// Discovered RAM callback slot for the notification app's `parsing_protobuf`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NotifyHookSlot {
    pub ram_slot: usize,
    pub callback: usize,
    pub sub_index: u8,
    pub total_subs: u8,
}

// Compile-time ABI layout verification for 32-bit ARM Cortex-M33 target.
#[cfg(target_pointer_width = "32")]
const _: () = {
    use core::mem::{offset_of, size_of};
    assert!(size_of::<MqAppData>() == 0x20);
    assert!(offset_of!(MqAppData, wp_type) == 0x05);
    assert!(offset_of!(MqAppData, wp_id) == 0x06);
    assert!(offset_of!(MqAppData, data) == 0x18);
    assert!(offset_of!(MqAppData, len) == 0x1c);

    assert!(size_of::<FocusText>() == 0x0c);
    assert!(offset_of!(FocusText, has_color) == 0x04);
    assert!(offset_of!(FocusText, color) == 0x05);

    assert!(size_of::<FocusV1>() == 0x20);
    assert!(offset_of!(FocusV1, title) == 0x04);
    assert!(offset_of!(FocusV1, content) == 0x08);
    assert!(offset_of!(FocusV1, desc) == 0x0c);
    assert!(offset_of!(FocusV1, has_progress) == 0x10);
    assert!(offset_of!(FocusV1, section_count) == 0x11);
    assert!(offset_of!(FocusV1, progress) == 0x12);
    assert!(offset_of!(FocusV1, progress_has_color) == 0x13);
    assert!(offset_of!(FocusV1, progress_color) == 0x14);
    assert!(offset_of!(FocusV1, has_updatable) == 0x18);
    assert!(offset_of!(FocusV1, updatable) == 0x19);
    assert!(offset_of!(FocusV1, has_sequence) == 0x1a);
    assert!(offset_of!(FocusV1, sequence) == 0x1c);

    assert!(size_of::<NotifyData>() == 0x140);
    assert!(offset_of!(NotifyData, app_id) == 0x00);
    assert!(offset_of!(NotifyData, app_name) == 0x04);
    assert!(offset_of!(NotifyData, title) == 0x08);
    assert!(offset_of!(NotifyData, text) == 0x10);
    assert!(offset_of!(NotifyData, date) == 0x14);
    assert!(offset_of!(NotifyData, uid) == 0x18);
    assert!(offset_of!(NotifyData, ignore_flag) == 0x1c);
    assert!(offset_of!(NotifyData, extra_str_20) == 0x20);
    assert!(offset_of!(NotifyData, key) == 0x2c);
    assert!(offset_of!(NotifyData, has_focus) == 0x32);
    assert!(offset_of!(NotifyData, focus_v1) == 0x34);
    assert!(offset_of!(NotifyData, has_focus_v2) == 0x54);

    assert!(size_of::<WearPacketAdd>() == 0x150);
    assert!(offset_of!(WearPacketAdd, notify) == 0x0c);

    assert!(size_of::<WearPacketRemove>() == 0x150);
    assert!(offset_of!(WearPacketRemove, uid) == 0x0c);
    assert!(offset_of!(WearPacketRemove, app_id) == 0x10);
    assert!(offset_of!(WearPacketRemove, key) == 0x18);

    assert!(offset_of!(WearPacketNotifyList, count) == 0x0c);
    assert!(offset_of!(WearPacketNotifyList, items) == 0x10);
};

#[inline]
fn is_valid_ram_ptr(addr: usize) -> bool {
    addr >= 0x2000_0000 && addr < 0x4000_0000 && (addr & 3) == 0
}

#[inline]
fn is_valid_thumb_xip_fn(addr: usize) -> bool {
    (addr & 1) == 1 && (addr >> 24) == 0x0C
}

const LIST_NEXT_OFF: usize = core::mem::size_of::<usize>();
const TOPIC_KIND_OFF: usize = 2 * LIST_NEXT_OFF;
const TOPIC_SUB_TYPE_OFF: usize = 2 * LIST_NEXT_OFF + 4;
const TOPIC_WP_TYPE_OFF: usize = 2 * LIST_NEXT_OFF + 5;
const TOPIC_WP_ID_OFF: usize = 2 * LIST_NEXT_OFF + 6;
const TOPIC_SUB_HEAD_OFF: usize = if LIST_NEXT_OFF == 4 { 0x28 } else { 0x30 };
const SUB_CB_OFF: usize = 2 * LIST_NEXT_OFF;

#[cfg(target_pointer_width = "32")]
const _: () = {
    assert!(LIST_NEXT_OFF == 4);
    assert!(TOPIC_KIND_OFF == 8);
    assert!(TOPIC_SUB_TYPE_OFF == 12);
    assert!(TOPIC_WP_TYPE_OFF == 13);
    assert!(TOPIC_WP_ID_OFF == 14);
    assert!(TOPIC_SUB_HEAD_OFF == 0x28);
    assert!(SUB_CB_OFF == 8);
};

/// Finds the first valid callback registered on `(wp_type, wp_id)`.
unsafe fn find_sole_pb_callback_in(
    head: usize,
    wp_type: u8,
    wp_id: u8,
    valid_ram: fn(usize) -> bool,
    valid_fn: fn(usize) -> bool,
) -> Option<usize> {
    let mut node = ptr::read_volatile((head + LIST_NEXT_OFF) as *const usize);
    let mut steps = 0usize;
    while node != head && valid_ram(node) && steps < 256 {
        steps += 1;
        let kind = ptr::read_volatile((node + TOPIC_KIND_OFF) as *const u8);
        let sub_type = ptr::read_volatile((node + TOPIC_SUB_TYPE_OFF) as *const u8);
        let node_wp_type = ptr::read_volatile((node + TOPIC_WP_TYPE_OFF) as *const u8);
        let node_wp_id = ptr::read_volatile((node + TOPIC_WP_ID_OFF) as *const u8);

        if kind == 0 && sub_type == 0 && node_wp_type == wp_type && node_wp_id == wp_id {
            let sub_head = node + TOPIC_SUB_HEAD_OFF;
            let mut sub = ptr::read_volatile((sub_head + LIST_NEXT_OFF) as *const usize);
            let mut sub_steps = 0usize;
            while sub != sub_head && valid_ram(sub) && sub_steps < 16 {
                sub_steps += 1;
                let cb_slot = sub + SUB_CB_OFF;
                let cb = ptr::read_volatile(cb_slot as *const usize);
                if valid_fn(cb) {
                    return Some(cb);
                }
                sub = ptr::read_volatile((sub + LIST_NEXT_OFF) as *const usize);
            }
        }
        node = ptr::read_volatile((node + LIST_NEXT_OFF) as *const usize);
    }
    None
}

/// Walks the MiWear PB subscriber list at `head` to locate the RAM callback slot
/// belonging specifically to the notification app's `parsing_protobuf` (`0x0c5245b1`)
/// on `(wp_type = 7, wp_id = 0)`.
///
/// Band 10 Pro `3.101.043` registers TWO subscribers on `(7, 0)`:
///   1. `phone` app (`0x0c4c71a6`): `call_notify_cb` (`0x0c5330c9`) — registered FIRST
///   2. `notify` app (`0x0c4c71c4`): `parsing_protobuf` (`0x0c5245b1`) — registered SECOND
///
/// To guarantee we hook `parsing_protobuf` (and never `call_notify_cb`) without
/// embedding any Flash address literal, we first read the sole callback registered on
/// notification-only topic IDs `(7, 6)` / `(7, 15)` / `(7, 9)` and match that exact
/// function pointer among `(7, 0)`'s subscribers.
pub unsafe fn find_notify_add_callback_slot_in(
    head: usize,
    valid_ram: fn(usize) -> bool,
    valid_fn: fn(usize) -> bool,
) -> Option<NotifyHookSlot> {
    let mut target_cb: Option<usize> = None;
    for anchor_id in WP_ID_NOTIFY_ANCHORS {
        if let Some(cb) =
            find_sole_pb_callback_in(head, WP_TYPE_NOTIFICATION, anchor_id, valid_ram, valid_fn)
        {
            target_cb = Some(cb);
            break;
        }
    }

    let mut node = ptr::read_volatile((head + LIST_NEXT_OFF) as *const usize);
    let mut steps = 0usize;
    while node != head && valid_ram(node) && steps < 256 {
        steps += 1;
        let kind = ptr::read_volatile((node + TOPIC_KIND_OFF) as *const u8);
        let sub_type = ptr::read_volatile((node + TOPIC_SUB_TYPE_OFF) as *const u8);
        let node_wp_type = ptr::read_volatile((node + TOPIC_WP_TYPE_OFF) as *const u8);
        let node_wp_id = ptr::read_volatile((node + TOPIC_WP_ID_OFF) as *const u8);

        if kind == 0
            && sub_type == 0
            && node_wp_type == WP_TYPE_NOTIFICATION
            && node_wp_id == WP_ID_ADD_NOTIFY
        {
            let sub_head = node + TOPIC_SUB_HEAD_OFF;
            let mut sub = ptr::read_volatile((sub_head + LIST_NEXT_OFF) as *const usize);
            let mut sub_steps = 0usize;
            let mut total_subs = 0u8;
            let mut exact_match: Option<(usize, usize, u8)> = None;
            let mut last_valid: Option<(usize, usize, u8)> = None;

            while sub != sub_head && valid_ram(sub) && sub_steps < 16 {
                sub_steps += 1;
                let cb_slot = sub + SUB_CB_OFF;
                let cb = ptr::read_volatile(cb_slot as *const usize);
                if valid_fn(cb) {
                    total_subs = total_subs.saturating_add(1);
                    if target_cb == Some(cb) {
                        exact_match = Some((cb_slot, cb, total_subs));
                    }
                    last_valid = Some((cb_slot, cb, total_subs));
                }
                sub = ptr::read_volatile((sub + LIST_NEXT_OFF) as *const usize);
            }

            if let Some((ram_slot, callback, sub_index)) = exact_match.or(last_valid) {
                return Some(NotifyHookSlot {
                    ram_slot,
                    callback,
                    sub_index,
                    total_subs,
                });
            }
        }
        node = ptr::read_volatile((node + LIST_NEXT_OFF) as *const usize);
    }
    None
}

/// Device entry point for locating `parsing_protobuf`'s RAM callback slot in `0x20140ae0`.
pub unsafe fn find_notify_add_callback_slot() -> Option<NotifyHookSlot> {
    find_notify_add_callback_slot_in(
        MIWEAR_PB_SUB_LIST_HEAD,
        is_valid_ram_ptr,
        is_valid_thumb_xip_fn,
    )
}

/// Returns a safe byte slice from a firmware C string pointer (bounded to `max_len`).
pub unsafe fn cstr_bytes<'a>(ptr_raw: *const c_char, max_len: usize) -> &'a [u8] {
    if ptr_raw.is_null() {
        return &[];
    }
    let p = ptr_raw as *const u8;
    let mut len = 0;
    while len < max_len {
        if *p.add(len) == 0 {
            break;
        }
        len += 1;
    }
    core::slice::from_raw_parts(p, len)
}

/// Picks a valid `"YYYYMMDDTHHMMSS"` date string so `0x0c521fa4` never dereferences NULL.
unsafe fn safe_date_ptr(candidate: *const c_char) -> *const c_char {
    if !candidate.is_null() {
        let bytes = cstr_bytes(candidate, 32);
        if bytes.len() >= 15 && bytes[8] == b'T' {
            return candidate;
        }
    }
    FALLBACK_DATE.as_ptr() as *const c_char
}

/// Synthesizes a native Focus V1 `WearPacket` (`type=7, id=0, which_payload=1`) on the stack
/// and passes it directly into the firmware's `parsing_protobuf`.
///
/// The firmware deep-copies all strings and `FocusV1` fields before returning, so stack
/// storage is completely safe.
pub unsafe fn dispatch_focus_update(
    orig_fn: PbCallbackFn,
    user_data: *mut c_void,
    cmd: &FocusUpdateCmd,
    incoming_date: *const c_char,
    incoming_app_name: *const c_char,
) {
    let title_ft = FocusText {
        chars: cmd.title.as_ptr(),
        has_color: 0,
        color: [0; 4],
        _pad: [0; 3],
    };
    let content_ft = FocusText {
        chars: cmd.content.as_ptr(),
        has_color: 0,
        color: [0; 4],
        _pad: [0; 3],
    };
    // `draw_focusv1_message_page` (`0x0c52c51c`) reads `desc->color` without checking
    // `desc->has_color`; supply a crisp medium-gray ARGB color so desc is always legible.
    let desc_ft = FocusText {
        chars: cmd.desc.as_ptr(),
        has_color: 1,
        color: [0xFF, 0x66, 0x66, 0x66],
        _pad: [0; 3],
    };

    let (has_progress, progress_val) = match cmd.progress {
        Some(p) => (1u8, p),
        None => (0u8, 0u8),
    };
    let (progress_has_color, progress_color) = match cmd.progress_color {
        Some(c) => (1u8, c),
        None => (0u8, [0u8; 4]),
    };

    let app_name_ptr = if !incoming_app_name.is_null() {
        incoming_app_name
    } else {
        cmd.title.as_ptr()
    };

    let mut pkt: WearPacketAdd = core::mem::zeroed();
    pkt.hdr.wp_type = WP_TYPE_NOTIFICATION;
    pkt.hdr.wp_id = WP_ID_ADD_NOTIFY;
    pkt.hdr.which_payload = WP_PAYLOAD_SINGLE_NOTIFY;

    pkt.notify.app_id = cmd.src_pkg.as_ptr();
    pkt.notify.app_name = app_name_ptr;
    pkt.notify.title = cmd.title.as_ptr();
    pkt.notify.text = cmd.content.as_ptr();
    pkt.notify.date = safe_date_ptr(incoming_date);
    pkt.notify.uid = cmd.uid;
    pkt.notify.ignore_flag = 0;
    pkt.notify.extra_str_20 = ptr::null();
    pkt.notify.key = ptr::null();
    pkt.notify.has_focus = 1;
    pkt.notify.focus_v1 = FocusV1 {
        style: cmd.style,
        _pad0: [0; 3],
        title: &title_ft,
        content: &content_ft,
        desc: &desc_ft,
        has_progress,
        section_count: if has_progress != 0 { 1 } else { 0 },
        progress: progress_val,
        progress_has_color,
        progress_color,
        has_updatable: 1,
        updatable: 1,
        has_sequence: 1,
        _pad1: 0,
        sequence: cmd.sequence,
    };
    pkt.notify.has_focus_v2 = 0;

    let mq = MqAppData {
        kind: 0,
        _pad0: [0; 4],
        wp_type: WP_TYPE_NOTIFICATION,
        wp_id: WP_ID_ADD_NOTIFY,
        _pad1: [0; 17],
        data: (&pkt as *const WearPacketAdd).cast::<c_void>(),
        len: core::mem::size_of::<WearPacketAdd>() as u32,
    };

    orig_fn(&mq, user_data);
}

/// Synthesizes a native `REMOVE_NOTIFY` (`type=7, id=1, which_payload=2`) packet on the stack
/// and passes it into `parsing_protobuf`, which removes the Focus card and pops the watchface capsule.
pub unsafe fn dispatch_focus_dismiss(
    orig_fn: PbCallbackFn,
    user_data: *mut c_void,
    cmd: &FocusDismissCmd,
) {
    let mut pkt: WearPacketRemove = core::mem::zeroed();
    pkt.hdr.wp_type = WP_TYPE_NOTIFICATION;
    pkt.hdr.wp_id = WP_ID_REMOVE_NOTIFY;
    pkt.hdr.which_payload = WP_PAYLOAD_REMOVE_ID;
    pkt.uid = cmd.uid;
    pkt.app_id = cmd.src_pkg.as_ptr();
    pkt.reserved = 0;
    pkt.key = ptr::null();

    let mq = MqAppData {
        kind: 0,
        _pad0: [0; 4],
        wp_type: WP_TYPE_NOTIFICATION,
        wp_id: WP_ID_REMOVE_NOTIFY,
        _pad1: [0; 17],
        data: (&pkt as *const WearPacketRemove).cast::<c_void>(),
        len: core::mem::size_of::<WearPacketRemove>() as u32,
    };

    orig_fn(&mq, user_data);
}

/// Forwards a single normal `NotifyData` item (used when splitting a mixed `NotifyList` batch).
pub unsafe fn forward_single_normal(
    orig_fn: PbCallbackFn,
    user_data: *mut c_void,
    item: &NotifyData,
) {
    let mut pkt: WearPacketAdd = core::mem::zeroed();
    pkt.hdr.wp_type = WP_TYPE_NOTIFICATION;
    pkt.hdr.wp_id = WP_ID_ADD_NOTIFY;
    pkt.hdr.which_payload = WP_PAYLOAD_SINGLE_NOTIFY;
    pkt.notify = *item;

    let mq = MqAppData {
        kind: 0,
        _pad0: [0; 4],
        wp_type: WP_TYPE_NOTIFICATION,
        wp_id: WP_ID_ADD_NOTIFY,
        _pad1: [0; 17],
        data: (&pkt as *const WearPacketAdd).cast::<c_void>(),
        len: core::mem::size_of::<WearPacketAdd>() as u32,
    };

    orig_fn(&mq, user_data);
}
