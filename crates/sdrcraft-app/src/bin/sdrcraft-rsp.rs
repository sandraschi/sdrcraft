//! RSP1B helper. Loads SDRplay's `sdrplay_api.dll` and serves 16-bit I/Q on
//! `127.0.0.1:1235` for the safe Rust window.
//!
//! The rest of SDRCraft forbids unsafe code. The C API is the one place that
//! rule cannot hold, so it lives in this binary. Install SDRconnect first:
//! that install provides the DLL and the API service.

use std::collections::VecDeque;
use std::env;
use std::ffi::{c_void, CStr};
use std::io::{ErrorKind, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::process::ExitCode;
use std::sync::atomic::{AtomicPtr, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

use libloading::Library;
use sdrcraft_core::rsp_tcp::{
    self, CMD_AGC, CMD_BIAS_T, CMD_BW, CMD_DAB_NOTCH, CMD_FREQ, CMD_GR, CMD_RF_NOTCH,
};

const HW_RSP1B: u8 = 6;
const UPDATE_RSP1A_BIAS_T: u32 = 0x0000_0010;
const UPDATE_RSP1A_RF_NOTCH: u32 = 0x0000_0020;
const UPDATE_RSP1A_DAB_NOTCH: u32 = 0x0000_0040;
const UPDATE_TUNER_GR: u32 = 0x0000_8000;
const UPDATE_TUNER_FRF: u32 = 0x0002_0000;
const UPDATE_TUNER_BWTYPE: u32 = 0x0004_0000;
const UPDATE_CTRL_AGC: u32 = 0x0100_0000;
const UPDATE_OVERLOAD_ACK: u32 = 0x0400_0000;
const TUNER_A: i32 = 1;
const RING_CAP: usize = 400_000;

static UPDATE: OnceLock<UpdateFn> = OnceLock::new();
static DEV: AtomicPtr<c_void> = AtomicPtr::new(std::ptr::null_mut());
static RING: Mutex<VecDeque<i16>> = Mutex::new(VecDeque::new());

type OpenFn = unsafe extern "C" fn() -> i32;
type CloseFn = unsafe extern "C" fn() -> i32;
type LockFn = unsafe extern "C" fn() -> i32;
type GetDevicesFn = unsafe extern "C" fn(*mut DeviceT, *mut u32, u32) -> i32;
type SelectFn = unsafe extern "C" fn(*mut DeviceT) -> i32;
type ReleaseFn = unsafe extern "C" fn(*mut DeviceT) -> i32;
type ErrStrFn = unsafe extern "C" fn(i32) -> *const i8;
type GetParamsFn = unsafe extern "C" fn(*mut c_void, *mut *mut DeviceParamsT) -> i32;
type InitFn = unsafe extern "C" fn(*mut c_void, *mut CallbackFns, *mut c_void) -> i32;
type UninitFn = unsafe extern "C" fn(*mut c_void) -> i32;
type UpdateFn = unsafe extern "C" fn(*mut c_void, i32, u32, u32) -> i32;
type StreamFn = unsafe extern "C" fn(*mut i16, *mut i16, *mut c_void, u32, u32, *mut c_void);
type EventFn = unsafe extern "C" fn(i32, i32, *mut c_void, *mut c_void);

#[repr(C)]
#[derive(Clone, Copy)]
struct DeviceT {
    ser_no: [u8; 64],
    hw_ver: u8,
    tuner: i32,
    rsp_duo_mode: i32,
    valid: u8,
    rsp_duo_sample_freq: f64,
    dev: *mut c_void,
}

#[repr(C)]
struct FsFreqT {
    fs_hz: f64,
    sync_update: u8,
    re_cal: u8,
}

#[repr(C)]
struct GainValuesT {
    curr: f32,
    max: f32,
    min: f32,
}

#[repr(C)]
struct GainT {
    g_rdb: i32,
    lna_state: u8,
    sync_update: u8,
    min_gr: i32,
    gain_vals: GainValuesT,
}

#[repr(C)]
struct RfFreqT {
    rf_hz: f64,
    sync_update: u8,
}

#[repr(C)]
struct DcOffsetTunerT {
    dc_cal: u8,
    speed_up: u8,
    track_time: i32,
    refresh_rate_time: i32,
}

#[repr(C)]
struct TunerParamsT {
    bw_type: i32,
    if_type: i32,
    lo_mode: i32,
    gain: GainT,
    rf_freq: RfFreqT,
    dc_offset: DcOffsetTunerT,
}

#[repr(C)]
struct DcOffsetT {
    dc_enable: u8,
    iq_enable: u8,
}

#[repr(C)]
struct DecimationT {
    enable: u8,
    factor: u8,
    wide_band: u8,
}

#[repr(C)]
struct AgcT {
    enable: i32,
    set_point_dbfs: i32,
    attack_ms: u16,
    decay_ms: u16,
    decay_delay_ms: u16,
    decay_threshold_db: u16,
    sync_update: i32,
}

#[repr(C)]
struct ControlParamsT {
    dc_offset: DcOffsetT,
    decimation: DecimationT,
    agc: AgcT,
    adsb_mode: i32,
}

#[repr(C)]
struct Rsp1aTunerParamsT {
    bias_t_enable: u8,
}

#[repr(C)]
struct Rsp2TunerParamsT {
    bias_t_enable: u8,
    am_port_sel: i32,
    antenna_sel: i32,
    rf_notch_enable: u8,
}

#[repr(C)]
struct RspDuoTunerParamsT {
    bias_t_enable: u8,
    tuner1_am_port_sel: i32,
    tuner1_am_notch_enable: u8,
    rf_notch_enable: u8,
    rf_dab_notch_enable: u8,
}

#[repr(C)]
struct RspDxTunerParamsT {
    hdr_bw: i32,
}

#[repr(C)]
struct RxChannelParamsT {
    tuner: TunerParamsT,
    ctrl: ControlParamsT,
    rsp1a_tuner: Rsp1aTunerParamsT,
    rsp2_tuner: Rsp2TunerParamsT,
    rsp_duo_tuner: RspDuoTunerParamsT,
    rsp_dx_tuner: RspDxTunerParamsT,
}

#[repr(C)]
struct SyncUpdateT {
    sample_num: u32,
    period: u32,
}

#[repr(C)]
struct ResetFlagsT {
    reset_gain: u8,
    reset_rf: u8,
    reset_fs: u8,
}

#[repr(C)]
struct Rsp1aParamsT {
    rf_notch_enable: u8,
    rf_dab_notch_enable: u8,
}

#[repr(C)]
struct Rsp2ParamsT {
    ext_ref_output_en: u8,
}

#[repr(C)]
struct RspDuoParamsT {
    ext_ref_output_en: i32,
}

#[repr(C)]
struct RspDxParamsT {
    hdr_enable: u8,
    bias_t_enable: u8,
    antenna_sel: i32,
    rf_notch_enable: u8,
    rf_dab_notch_enable: u8,
}

#[repr(C)]
struct DevParamsT {
    ppm: f64,
    fs_freq: FsFreqT,
    sync_update: SyncUpdateT,
    reset_flags: ResetFlagsT,
    mode: i32,
    samples_per_pkt: u32,
    rsp1a_params: Rsp1aParamsT,
    rsp2_params: Rsp2ParamsT,
    rsp_duo_params: RspDuoParamsT,
    rsp_dx_params: RspDxParamsT,
}

#[repr(C)]
struct DeviceParamsT {
    dev_params: *mut DevParamsT,
    rx_a: *mut RxChannelParamsT,
    rx_b: *mut RxChannelParamsT,
}

#[repr(C)]
struct CallbackFns {
    stream_a: StreamFn,
    stream_b: StreamFn,
    event: EventFn,
}

struct Api {
    _lib: Library,
    open: OpenFn,
    close: CloseFn,
    lock: LockFn,
    unlock: LockFn,
    get_devices: GetDevicesFn,
    select: SelectFn,
    release: ReleaseFn,
    err_str: ErrStrFn,
    get_params: GetParamsFn,
    init: InitFn,
    uninit: UninitFn,
    update: UpdateFn,
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("sdrcraft-rsp: {err}");
            ExitCode::from(2)
        }
    }
}

fn run() -> Result<(), String> {
    let port = port_arg()?;
    let api = load_api()?;
    let err_open = unsafe { (api.open)() };
    if err_open != 0 {
        return Err(open_failure(&api, err_open));
    }
    let opened = unsafe { (api.lock)() };
    if opened != 0 {
        unsafe { (api.close)() };
        return Err(format!(
            "sdrplay_api_LockDeviceApi: {}",
            api_err(&api, opened)
        ));
    }
    let mut devices = [DeviceT::zero(); 8];
    let mut count = 0u32;
    let listed = unsafe { (api.get_devices)(devices.as_mut_ptr(), &mut count, 8) };
    if listed != 0 {
        unsafe {
            (api.unlock)();
            (api.close)();
        }
        return Err(format!("sdrplay_api_GetDevices: {}", api_err(&api, listed)));
    }
    let Some(index) =
        (0..count as usize).find(|i| devices.get(*i).is_some_and(|d| d.hw_ver == HW_RSP1B))
    else {
        let seen = describe_devices(&devices, count);
        unsafe {
            (api.unlock)();
            (api.close)();
        }
        return Err(format!(
            "No RSP1B (hardware id 6) is connected. The API reported: {seen}. Close SDRconnect if it already owns the radio."
        ));
    };
    let Some(device) = devices.get_mut(index) else {
        unsafe {
            (api.unlock)();
            (api.close)();
        }
        return Err("device index disappeared".to_string());
    };
    device.tuner = TUNER_A;
    let selected = unsafe { (api.select)(device) };
    if selected != 0 {
        unsafe {
            (api.unlock)();
            (api.close)();
        }
        return Err(format!(
            "sdrplay_api_SelectDevice: {}. Close SDRconnect if it already owns the RSP1B.",
            api_err(&api, selected)
        ));
    }
    let mut owned = *device;
    let handle = owned.dev;
    unsafe { (api.unlock)() };
    if handle.is_null() {
        unsafe { (api.close)() };
        return Err("SelectDevice returned a null handle".to_string());
    }
    let mut params: *mut DeviceParamsT = std::ptr::null_mut();
    let got = unsafe { (api.get_params)(handle, &mut params) };
    if got != 0 || params.is_null() {
        unsafe { (api.close)() };
        return Err(format!(
            "sdrplay_api_GetDeviceParams: {}",
            api_err(&api, got)
        ));
    }
    let (dev_params, channel) = unsafe {
        let params_ref = &*params;
        (params_ref.dev_params, params_ref.rx_a)
    };
    if dev_params.is_null() || channel.is_null() {
        unsafe { (api.close)() };
        return Err("SDRplay returned null tuner parameters".to_string());
    }
    let (fs_hz, rf_hz) = unsafe { ((*dev_params).fs_freq.fs_hz, (*channel).tuner.rf_freq.rf_hz) };
    if (fs_hz - 2_000_000.0).abs() > 1.0 || (rf_hz - 200_000_000.0).abs() > 1.0 {
        unsafe { (api.close)() };
        return Err(format!(
            "SDRplay API layout check failed (sample rate {fs_hz}, frequency {rf_hz}). This helper expects the API 3.15 defaults of 2000000 Hz and 200000000 Hz, and it will not guess."
        ));
    }
    unsafe {
        (*dev_params).fs_freq.fs_hz = rsp_tcp::SAMPLE_RATE_HZ as f64;
        (*channel).tuner.bw_type = 1536;
        (*channel).tuner.if_type = 0;
        (*channel).tuner.gain.g_rdb = 40;
        (*channel).tuner.gain.lna_state = 4;
        (*channel).ctrl.agc.enable = 2;
        (*channel).tuner.rf_freq.rf_hz = 198_000.0;
    }
    let _ = UPDATE.set(api.update);
    DEV.store(handle, Ordering::SeqCst);
    let mut callbacks = CallbackFns {
        stream_a,
        stream_b,
        event: event_cb,
    };
    let started = unsafe { (api.init)(handle, &mut callbacks, std::ptr::null_mut()) };
    if started != 0 {
        unsafe { (api.close)() };
        return Err(format!("sdrplay_api_Init: {}", api_err(&api, started)));
    }
    let listener = TcpListener::bind(("127.0.0.1", port)).map_err(|e| {
        format!("port {port} is not available ({e}). The helper is already running, or another program has that port.")
    })?;
    eprintln!(
        "sdrcraft-rsp: RSP1B streaming {} Hz on 127.0.0.1:{port}",
        rsp_tcp::SAMPLE_RATE_HZ
    );
    for conn in listener.incoming() {
        match conn {
            Ok(stream) => serve_client(stream, &api, handle, dev_params, channel),
            Err(err) => eprintln!("sdrcraft-rsp: accept failed: {err}"),
        }
    }
    unsafe {
        let _ = (api.uninit)(handle);
        let _ = (api.release)(&mut owned);
        let _ = (api.close)();
    }
    Ok(())
}

fn serve_client(
    mut stream: TcpStream,
    api: &Api,
    handle: *mut c_void,
    dev_params: *mut DevParamsT,
    channel: *mut RxChannelParamsT,
) {
    let _ = stream.set_read_timeout(Some(Duration::from_millis(20)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(2)));
    let header = rsp_tcp::encode_header(HW_RSP1B, rsp_tcp::SAMPLE_RATE_HZ, 198_000);
    if stream.write_all(&header).is_err() {
        return;
    }
    loop {
        let mut cmd = [0u8; 8];
        match stream.read_exact(&mut cmd) {
            Ok(()) => apply_cmd(&cmd, api, handle, dev_params, channel),
            Err(err)
                if err.kind() == ErrorKind::TimedOut || err.kind() == ErrorKind::WouldBlock => {}
            Err(_) => break,
        }
        let chunk = take_chunk(4096);
        if chunk.is_empty() {
            continue;
        }
        if stream.write_all(&chunk).is_err() {
            break;
        }
    }
}

fn apply_cmd(
    cmd: &[u8; 8],
    api: &Api,
    handle: *mut c_void,
    dev_params: *mut DevParamsT,
    channel: *mut RxChannelParamsT,
) {
    let param = u32::from_le_bytes([cmd[4], cmd[5], cmd[6], cmd[7]]);
    let reason = match cmd[0] {
        CMD_FREQ => {
            unsafe { (*channel).tuner.rf_freq.rf_hz = param as f64 };
            UPDATE_TUNER_FRF
        }
        CMD_GR => {
            let gr = (param as i32).clamp(20, 59);
            unsafe { (*channel).tuner.gain.g_rdb = gr };
            UPDATE_TUNER_GR
        }
        CMD_BW => {
            if sdrcraft_core::rsp_tcp::RSP_BANDWIDTHS_KHZ.contains(&param) {
                unsafe { (*channel).tuner.bw_type = param as i32 };
                UPDATE_TUNER_BWTYPE
            } else {
                return;
            }
        }
        CMD_RF_NOTCH => {
            if !dev_params.is_null() {
                unsafe { (*dev_params).rsp1a_params.rf_notch_enable = u8::from(param != 0) };
                UPDATE_RSP1A_RF_NOTCH
            } else {
                return;
            }
        }
        CMD_DAB_NOTCH => {
            if !dev_params.is_null() {
                unsafe { (*dev_params).rsp1a_params.rf_dab_notch_enable = u8::from(param != 0) };
                UPDATE_RSP1A_DAB_NOTCH
            } else {
                return;
            }
        }
        CMD_BIAS_T => {
            unsafe { (*channel).rsp1a_tuner.bias_t_enable = u8::from(param != 0) };
            UPDATE_RSP1A_BIAS_T
        }
        CMD_AGC => {
            unsafe { (*channel).ctrl.agc.enable = param as i32 };
            UPDATE_CTRL_AGC
        }
        _ => return,
    };
    let err = unsafe { (api.update)(handle, TUNER_A, reason, 0) };
    if err != 0 {
        eprintln!("sdrcraft-rsp: update failed: {}", api_err(api, err));
    }
}

fn take_chunk(max_complex: usize) -> Vec<u8> {
    let mut guard = match RING.lock() {
        Ok(guard) => guard,
        Err(_) => return Vec::new(),
    };
    let n = (guard.len() / 2).min(max_complex);
    let mut out = Vec::with_capacity(n * 4);
    for _ in 0..n {
        let Some(i) = guard.pop_front() else {
            break;
        };
        let Some(q) = guard.pop_front() else {
            break;
        };
        out.extend_from_slice(&i.to_le_bytes());
        out.extend_from_slice(&q.to_le_bytes());
    }
    out
}

unsafe extern "C" fn stream_a(
    xi: *mut i16,
    xq: *mut i16,
    _params: *mut c_void,
    num_samples: u32,
    _reset: u32,
    _ctx: *mut c_void,
) {
    if xi.is_null() || xq.is_null() || num_samples == 0 {
        return;
    }
    let n = num_samples as usize;
    let Ok(mut guard) = RING.lock() else {
        return;
    };
    for i in 0..n {
        guard.push_back(*xi.add(i));
        guard.push_back(*xq.add(i));
    }
    while guard.len() > RING_CAP {
        guard.pop_front();
    }
}

unsafe extern "C" fn stream_b(
    _xi: *mut i16,
    _xq: *mut i16,
    _params: *mut c_void,
    _num_samples: u32,
    _reset: u32,
    _ctx: *mut c_void,
) {
}

unsafe extern "C" fn event_cb(event_id: i32, tuner: i32, _params: *mut c_void, _ctx: *mut c_void) {
    if event_id != 1 {
        return;
    }
    let Some(update) = UPDATE.get() else {
        return;
    };
    let dev = DEV.load(Ordering::SeqCst);
    if dev.is_null() {
        return;
    }
    update(dev, tuner, UPDATE_OVERLOAD_ACK, 0);
}

fn load_api() -> Result<Api, String> {
    let lib = open_library()?;
    unsafe {
        Ok(Api {
            open: load_sym(&lib, b"sdrplay_api_Open")?,
            close: load_sym(&lib, b"sdrplay_api_Close")?,
            lock: load_sym(&lib, b"sdrplay_api_LockDeviceApi")?,
            unlock: load_sym(&lib, b"sdrplay_api_UnlockDeviceApi")?,
            get_devices: load_sym(&lib, b"sdrplay_api_GetDevices")?,
            select: load_sym(&lib, b"sdrplay_api_SelectDevice")?,
            release: load_sym(&lib, b"sdrplay_api_ReleaseDevice")?,
            err_str: load_sym(&lib, b"sdrplay_api_GetErrorString")?,
            get_params: load_sym(&lib, b"sdrplay_api_GetDeviceParams")?,
            init: load_sym(&lib, b"sdrplay_api_Init")?,
            uninit: load_sym(&lib, b"sdrplay_api_Uninit")?,
            update: load_sym(&lib, b"sdrplay_api_Update")?,
            _lib: lib,
        })
    }
}

fn open_library() -> Result<Library, String> {
    let mut tried = Vec::new();
    if let Ok(path) = env::var("SDRPLAY_API_DLL") {
        tried.push(path);
    }
    tried.push(r"C:\Program Files\SDRplay\API\x64\sdrplay_api.dll".to_string());
    tried.push(r"C:\Program Files\SDRplay\API\sdrplay_api.dll".to_string());
    tried.push("sdrplay_api.dll".to_string());
    let mut last = String::new();
    for path in &tried {
        match unsafe { Library::new(path) } {
            Ok(lib) => return Ok(lib),
            Err(err) => last = format!("{path}: {err}"),
        }
    }
    Err(format!(
        "sdrplay_api.dll was not found ({last}). Install SDRconnect from sdrplay.com. That install provides the DLL and the API service."
    ))
}

unsafe fn load_sym<T: Copy>(lib: &Library, name: &[u8]) -> Result<T, String> {
    let sym = lib
        .get(name)
        .map_err(|err| format!("missing export {}: {err}", String::from_utf8_lossy(name)))?;
    Ok(*sym)
}

fn api_err(api: &Api, code: i32) -> String {
    unsafe {
        let ptr = (api.err_str)(code);
        if ptr.is_null() {
            return format!("error {code}");
        }
        format!("{} ({code})", CStr::from_ptr(ptr).to_string_lossy())
    }
}

fn open_failure(api: &Api, code: i32) -> String {
    if code == 14 {
        "SDRplay API service is not running. Install SDRconnect and start the SDRplay API service, then press Use RSP1B again.".to_string()
    } else {
        format!("sdrplay_api_Open: {}", api_err(api, code))
    }
}

fn describe_devices(devices: &[DeviceT], count: u32) -> String {
    if count == 0 {
        return "no devices".to_string();
    }
    let mut parts = Vec::new();
    for device in devices.iter().take(count as usize) {
        let serial = serial_of(&device.ser_no);
        parts.push(format!("{serial} hw={}", device.hw_ver));
    }
    parts.join(", ")
}

fn serial_of(bytes: &[u8]) -> String {
    let end = bytes.iter().position(|b| *b == 0).unwrap_or(bytes.len());
    let Some(text) = bytes.get(..end) else {
        return String::new();
    };
    String::from_utf8_lossy(text).trim().to_string()
}

fn port_arg() -> Result<u16, String> {
    let mut args = env::args().skip(1);
    let mut port = rsp_tcp::DEFAULT_PORT;
    while let Some(arg) = args.next() {
        if arg == "--port" {
            let Some(value) = args.next() else {
                return Err("--port needs a number".to_string());
            };
            port = value
                .parse()
                .map_err(|_| format!("--port {value} is not a number"))?;
        }
    }
    Ok(port)
}

impl DeviceT {
    fn zero() -> Self {
        Self {
            ser_no: [0; 64],
            hw_ver: 0,
            tuner: 0,
            rsp_duo_mode: 0,
            valid: 0,
            rsp_duo_sample_freq: 0.0,
            dev: std::ptr::null_mut(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn device_record_matches_api_3_15_size() {
        assert_eq!(std::mem::size_of::<DeviceT>(), 96);
        assert_eq!(std::mem::offset_of!(DeviceT, rsp_duo_sample_freq), 80);
        assert_eq!(std::mem::offset_of!(DeviceT, dev), 88);
        assert_eq!(std::mem::offset_of!(TunerParamsT, rf_freq), 40);
        assert_eq!(std::mem::offset_of!(DevParamsT, fs_freq), 8);
    }
}
