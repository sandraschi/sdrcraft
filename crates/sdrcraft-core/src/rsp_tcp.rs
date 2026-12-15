//! Local IQ stream from the RSP1B helper (`sdrcraft-rsp`).
//!
//! The helper loads `sdrplay_api.dll` and serves 16-bit I/Q on
//! `127.0.0.1:1235`. This module is pure safe Rust: a TCP client, the same
//! shape as `rtl_tcp`, with the bit depth the RSP1B actually produces.

use crate::creds::with_timeout_secs;
use crate::error::DeviceError;
use crate::sdr::Gain;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

pub const MAGIC: &[u8; 4] = b"RSP1";
pub const HEADER_LEN: usize = 16;
pub const DEFAULT_PORT: u16 = 1235;
pub const SAMPLE_RATE_HZ: u32 = 2_000_000;

pub const CMD_FREQ: u8 = 1;
pub const CMD_GR: u8 = 3;
pub const CMD_BW: u8 = 4;
pub const CMD_RF_NOTCH: u8 = 5;
pub const CMD_DAB_NOTCH: u8 = 6;
pub const CMD_BIAS_T: u8 = 7;
pub const CMD_AGC: u8 = 8;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RspHeader {
    pub hw_ver: u8,
    pub sample_rate_hz: u32,
    pub center_hz: u32,
}

pub fn encode_header(hw_ver: u8, sample_rate_hz: u32, center_hz: u32) -> [u8; HEADER_LEN] {
    let mut buf = [0u8; HEADER_LEN];
    buf[0..4].copy_from_slice(MAGIC);
    buf[4] = 1;
    buf[5] = hw_ver;
    buf[8..12].copy_from_slice(&sample_rate_hz.to_le_bytes());
    buf[12..16].copy_from_slice(&center_hz.to_le_bytes());
    buf
}

pub fn parse_header(buf: &[u8; HEADER_LEN]) -> Result<RspHeader, DeviceError> {
    if &buf[0..4] != MAGIC {
        return Err(DeviceError::Protocol(format!(
            "rsp helper bad magic: expected RSP1, got {:?}",
            &buf[0..4]
        )));
    }
    if buf[4] != 1 {
        return Err(DeviceError::Protocol(format!(
            "rsp helper version {} is not 1",
            buf[4]
        )));
    }
    let sample_rate_hz = u32::from_le_bytes([buf[8], buf[9], buf[10], buf[11]]);
    let center_hz = u32::from_le_bytes([buf[12], buf[13], buf[14], buf[15]]);
    Ok(RspHeader {
        hw_ver: buf[5],
        sample_rate_hz,
        center_hz,
    })
}

pub fn encode_cmd(cmd: u8, param: u32) -> [u8; 8] {
    let bytes = param.to_le_bytes();
    [cmd, 0, 0, 0, bytes[0], bytes[1], bytes[2], bytes[3]]
}

pub fn decode_i16_iq(raw: &[u8]) -> Vec<(f64, f64)> {
    let mut out = Vec::with_capacity(raw.len() / 4);
    for chunk in raw.as_chunks::<4>().0 {
        let i = i16::from_le_bytes([chunk[0], chunk[1]]) as f64 / 32768.0;
        let q = i16::from_le_bytes([chunk[2], chunk[3]]) as f64 / 32768.0;
        out.push((i, q));
    }
    out
}

fn gain_cmds(gain: &Gain) -> Vec<u8> {
    let mut cmds = Vec::with_capacity(16);
    match gain {
        Gain::Auto => {
            cmds.extend_from_slice(&encode_cmd(CMD_AGC, 2));
            cmds.extend_from_slice(&encode_cmd(CMD_GR, 40));
        }
        Gain::Db(db) => {
            cmds.extend_from_slice(&encode_cmd(CMD_AGC, 0));
            let gr = db.round().clamp(20.0, 59.0) as u32;
            cmds.extend_from_slice(&encode_cmd(CMD_GR, gr));
        }
    }
    cmds
}

pub async fn capture_iq(
    host: &str,
    port: u16,
    center_freq_hz: f64,
    gain: &Gain,
    sample_count: usize,
) -> Result<(RspHeader, Vec<(f64, f64)>), DeviceError> {
    if sample_count == 0 {
        return Err(DeviceError::InvalidInput(
            "sample_count must be positive".to_string(),
        ));
    }
    let addr = format!("{}:{}", host.trim(), port);
    let mut stream = with_timeout_secs("rsp.connect", 5, TcpStream::connect(&addr))
        .await?
        .map_err(|e| {
            DeviceError::Offline(format!(
                "RSP1B helper is not running at {addr} ({e}). Install SDRconnect so sdrplay_api.dll is on the machine, then press Use RSP1B."
            ))
        })?;

    let mut hdr_buf = [0u8; HEADER_LEN];
    with_timeout_secs("rsp.header", 5, stream.read_exact(&mut hdr_buf))
        .await?
        .map_err(|e| DeviceError::Protocol(format!("rsp header read: {e}")))?;
    let header = parse_header(&hdr_buf)?;

    let hz = center_freq_hz.round().clamp(1_000.0, 2_000_000_000.0) as u32;
    let mut cmds = gain_cmds(gain);
    cmds.extend_from_slice(&encode_cmd(CMD_FREQ, hz));
    with_timeout_secs("rsp.commands", 5, stream.write_all(&cmds))
        .await?
        .map_err(|e| DeviceError::Protocol(format!("rsp command write: {e}")))?;

    let mut raw = vec![0u8; sample_count * 4];
    with_timeout_secs("rsp.iq_read", 8, stream.read_exact(&mut raw))
        .await?
        .map_err(|e| DeviceError::Protocol(format!("rsp iq read: {e}")))?;
    Ok((header, decode_i16_iq(&raw)))
}

pub fn open_sync_stream(
    host: &str,
    port: u16,
    center_freq_hz: f64,
    gain: &Gain,
) -> Result<(RspHeader, std::net::TcpStream), DeviceError> {
    use std::io::{Read, Write};
    use std::net::{TcpStream as StdTcpStream, ToSocketAddrs};
    use std::time::Duration;

    let addr = format!("{}:{}", host.trim(), port);
    let sock_addr = addr
        .to_socket_addrs()
        .map_err(|e| DeviceError::InvalidInput(format!("rsp resolve {addr}: {e}")))?
        .next()
        .ok_or_else(|| DeviceError::Offline(format!("rsp no address for {addr}")))?;
    let mut stream = StdTcpStream::connect_timeout(&sock_addr, Duration::from_secs(2)).map_err(
        |e| {
            DeviceError::Offline(format!(
                "RSP1B helper is not running at {addr} ({e}). Install SDRconnect, then press Use RSP1B."
            ))
        },
    )?;
    let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(2)));
    let mut hdr_buf = [0u8; HEADER_LEN];
    stream
        .read_exact(&mut hdr_buf)
        .map_err(|e| DeviceError::Protocol(format!("rsp header read: {e}")))?;
    let header = parse_header(&hdr_buf)?;
    let hz = center_freq_hz.round().clamp(1_000.0, 2_000_000_000.0) as u32;
    let mut cmds = gain_cmds(gain);
    cmds.extend_from_slice(&encode_cmd(CMD_FREQ, hz));
    stream
        .write_all(&cmds)
        .map_err(|e| DeviceError::Protocol(format!("rsp command write: {e}")))?;
    Ok((header, stream))
}

/// Allowed RSP1B hardware IF bandwidths in kHz.
pub const RSP_BANDWIDTHS_KHZ: &[u32] = &[200, 300, 600, 1536, 5000, 6000, 7000, 8000];

/// Front-end hardware control state for SDRplay RSP1B.
/// Bias-T defaults to `false` (off) for antenna safety.
#[derive(Debug, Clone, Copy)]
pub struct RspControls {
    pub rf_notch: bool,
    pub dab_notch: bool,
    pub bias_t: bool,
    pub bandwidth_khz: u32,
}

impl Default for RspControls {
    fn default() -> Self {
        Self {
            rf_notch: false,
            dab_notch: false,
            bias_t: false,
            bandwidth_khz: 1536,
        }
    }
}

static RSP_CONTROLS: std::sync::OnceLock<std::sync::Mutex<RspControls>> =
    std::sync::OnceLock::new();

pub fn current_controls() -> RspControls {
    RSP_CONTROLS
        .get_or_init(|| std::sync::Mutex::new(RspControls::default()))
        .lock()
        .map(|g| *g)
        .unwrap_or_default()
}

pub fn update_controls(
    rf_notch: Option<bool>,
    dab_notch: Option<bool>,
    bias_t: Option<bool>,
    bandwidth_khz: Option<u32>,
) -> Result<RspControls, DeviceError> {
    if let Some(bw) = bandwidth_khz {
        if !RSP_BANDWIDTHS_KHZ.contains(&bw) {
            return Err(DeviceError::InvalidInput(format!(
                "Unsupported RSP1B bandwidth {bw} kHz. Supported: {RSP_BANDWIDTHS_KHZ:?}"
            )));
        }
    }
    let mut guard = RSP_CONTROLS
        .get_or_init(|| std::sync::Mutex::new(RspControls::default()))
        .lock()
        .map_err(|_| DeviceError::Protocol("rsp controls lock poisoned".to_string()))?;
    if let Some(v) = rf_notch {
        guard.rf_notch = v;
    }
    if let Some(v) = dab_notch {
        guard.dab_notch = v;
    }
    if let Some(v) = bias_t {
        guard.bias_t = v;
    }
    if let Some(bw) = bandwidth_khz {
        guard.bandwidth_khz = bw;
    }
    Ok(*guard)
}

/// Encode the current RSP1B front-end controls as 8-byte `rsp_tcp` command frames.
pub fn encode_controls_cmds(c: RspControls) -> Vec<u8> {
    let mut out = Vec::with_capacity(32);
    out.extend_from_slice(&encode_cmd(CMD_BW, c.bandwidth_khz));
    out.extend_from_slice(&encode_cmd(CMD_RF_NOTCH, u32::from(c.rf_notch)));
    out.extend_from_slice(&encode_cmd(CMD_DAB_NOTCH, u32::from(c.dab_notch)));
    out.extend_from_slice(&encode_cmd(CMD_BIAS_T, u32::from(c.bias_t)));
    out
}

/// Push current RSP1B front-end controls to a running `sdrcraft-rsp` helper on `host:port`.
/// Returns `Ok(true)` if delivered, `Ok(false)` if no helper is listening (controls remain saved).
pub async fn push_controls_if_running(host: &str, port: u16, c: RspControls) -> bool {
    let Ok(Ok(mut stream)) =
        with_timeout_secs("rsp_tcp controls", 2, TcpStream::connect((host, port))).await
    else {
        return false;
    };
    let mut hdr = [0u8; HEADER_LEN];
    if with_timeout_secs("rsp_tcp hdr", 2, stream.read_exact(&mut hdr))
        .await
        .is_err()
    {
        return false;
    }
    let cmds = encode_controls_cmds(c);
    matches!(
        with_timeout_secs("rsp_tcp write controls", 2, stream.write_all(&cmds)).await,
        Ok(Ok(()))
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    #[test]
    fn header_roundtrip_names_the_rsp1b() {
        let bytes = encode_header(6, SAMPLE_RATE_HZ, 198_000);
        let parsed = parse_header(&bytes);
        assert!(parsed.is_ok());
        if let Ok(header) = parsed {
            assert_eq!(header.hw_ver, 6);
            assert_eq!(header.sample_rate_hz, 2_000_000);
            assert_eq!(header.center_hz, 198_000);
        }
    }

    #[test]
    fn i16_iq_is_full_scale_at_one() {
        let raw = 32767i16.to_le_bytes();
        let mut buf = [0u8; 4];
        buf[0..2].copy_from_slice(&raw);
        buf[2..4].copy_from_slice(&raw);
        let iq = decode_i16_iq(&buf);
        assert!(iq.first().is_some_and(|(i, q)| *i > 0.99 && *q > 0.99));
    }

    #[tokio::test]
    async fn capture_reads_a_local_helper() {
        let listener = TcpListener::bind("127.0.0.1:0").await;
        assert!(listener.is_ok());
        let Ok(listener) = listener else {
            return;
        };
        let addr = listener.local_addr();
        assert!(addr.is_ok());
        let Ok(addr) = addr else {
            return;
        };
        let port = addr.port();
        let server = tokio::spawn(async move {
            let accepted = listener.accept().await;
            let Ok((mut sock, _)) = accepted else {
                return;
            };
            if sock
                .write_all(&encode_header(6, SAMPLE_RATE_HZ, 198_000))
                .await
                .is_err()
            {
                return;
            }
            let mut cmd = [0u8; 24];
            if sock.read_exact(&mut cmd).await.is_err() {
                return;
            }
            let sample = 1000i16.to_le_bytes();
            let mut frame = [0u8; 8];
            frame[0..2].copy_from_slice(&sample);
            frame[2..4].copy_from_slice(&sample);
            frame[4..6].copy_from_slice(&sample);
            frame[6..8].copy_from_slice(&sample);
            let _ = sock.write_all(&frame).await;
        });
        let captured = capture_iq("127.0.0.1", port, 0.198e6, &Gain::Auto, 2).await;
        assert!(captured.is_ok());
        if let Ok((header, iq)) = captured {
            assert_eq!(header.hw_ver, 6);
            assert_eq!(iq.len(), 2);
        }
        assert!(server.await.is_ok());
    }
}
