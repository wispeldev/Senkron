//! Native Windows Media Foundation (WMF) Hardware H.264 encoder/decoder + pure-Rust NV12<->RGB color conversion.
//! Zero external FFmpeg / C++ DLL dependencies.

use std::sync::OnceLock;

/// Converts packed 32-bit BGRA pixels (even dimensions) into 4:2:0 semi-planar NV12 (BT.601 studio range).
pub fn bgra_to_nv12(bgra: &[u8], width: usize, height: usize, dst_nv12: &mut Vec<u8>) {
    let w = width & !1;
    let h = height & !1;
    if w == 0 || h == 0 || bgra.len() < width * height * 4 {
        dst_nv12.clear();
        return;
    }
    let y_size = w * h;
    let uv_size = w * (h / 2);
    dst_nv12.resize(y_size + uv_size, 0);

    let (y_plane, uv_plane) = dst_nv12.split_at_mut(y_size);
    let src_stride = width * 4;

    for row in (0..h).step_by(2) {
        let s0 = row * src_stride;
        let s1 = (row + 1) * src_stride;
        let y0_off = row * w;
        let y1_off = (row + 1) * w;
        let uv_off = (row / 2) * w;

        for col in (0..w).step_by(2) {
            let p00 = s0 + col * 4;
            let p01 = p00 + 4;
            let p10 = s1 + col * 4;
            let p11 = p10 + 4;

            let b00 = bgra[p00] as i32;
            let g00 = bgra[p00 + 1] as i32;
            let r00 = bgra[p00 + 2] as i32;

            let b01 = bgra[p01] as i32;
            let g01 = bgra[p01 + 1] as i32;
            let r01 = bgra[p01 + 2] as i32;

            let b10 = bgra[p10] as i32;
            let g10 = bgra[p10 + 1] as i32;
            let r10 = bgra[p10 + 2] as i32;

            let b11 = bgra[p11] as i32;
            let g11 = bgra[p11 + 1] as i32;
            let r11 = bgra[p11 + 2] as i32;

            y_plane[y0_off + col] = (((66 * r00 + 129 * g00 + 25 * b00 + 128) >> 8) + 16).clamp(16, 235) as u8;
            y_plane[y0_off + col + 1] = (((66 * r01 + 129 * g01 + 25 * b01 + 128) >> 8) + 16).clamp(16, 235) as u8;
            y_plane[y1_off + col] = (((66 * r10 + 129 * g10 + 25 * b10 + 128) >> 8) + 16).clamp(16, 235) as u8;
            y_plane[y1_off + col + 1] = (((66 * r11 + 129 * g11 + 25 * b11 + 128) >> 8) + 16).clamp(16, 235) as u8;

            let r_avg = (r00 + r01 + r10 + r11 + 2) >> 2;
            let g_avg = (g00 + g01 + g10 + g11 + 2) >> 2;
            let b_avg = (b00 + b01 + b10 + b11 + 2) >> 2;

            let u = (((-38 * r_avg - 74 * g_avg + 112 * b_avg + 128) >> 8) + 128).clamp(16, 240) as u8;
            let v = (((112 * r_avg - 94 * g_avg - 18 * b_avg + 128) >> 8) + 128).clamp(16, 240) as u8;
            uv_plane[uv_off + col] = u;
            uv_plane[uv_off + col + 1] = v;
        }
    }
}

/// Converts 4:2:0 semi-planar NV12 (BT.601 studio range) into packed 32-bit RGBA.
pub fn nv12_to_rgba(
    nv12: &[u8],
    y_stride: usize,
    uv_offset_override: Option<usize>,
    width: usize,
    height: usize,
    dst_rgba: &mut Vec<u8>,
) {
    let w = width & !1;
    let h = height & !1;
    let stride = y_stride.max(w);
    if w == 0 || h == 0 || nv12.is_empty() {
        dst_rgba.clear();
        return;
    }
    let uv_base = uv_offset_override.unwrap_or(stride * h);
    if nv12.len() < uv_base + stride * (h / 2 - 1) + w {
        dst_rgba.clear();
        return;
    }
    dst_rgba.resize(w * h * 4, 255);

    for row in 0..h {
        let y_row = row * stride;
        let uv_row = uv_base + (row / 2) * stride;
        let out_row = row * w * 4;
        for col in (0..w).step_by(2) {
            let u = nv12[uv_row + col] as i32 - 128;
            let v = nv12[uv_row + col + 1] as i32 - 128;

            let y0 = (nv12[y_row + col] as i32 - 16).max(0);
            let y1 = (nv12[y_row + col + 1] as i32 - 16).max(0);

            let c0 = 298 * y0;
            let c1 = 298 * y1;
            let r_add = 409 * v + 128;
            let g_sub = -100 * u - 208 * v + 128;
            let b_add = 516 * u + 128;

            let o0 = out_row + col * 4;
            dst_rgba[o0] = ((c0 + r_add) >> 8).clamp(0, 255) as u8;
            dst_rgba[o0 + 1] = ((c0 + g_sub) >> 8).clamp(0, 255) as u8;
            dst_rgba[o0 + 2] = ((c0 + b_add) >> 8).clamp(0, 255) as u8;
            dst_rgba[o0 + 3] = 255;

            let o1 = o0 + 4;
            dst_rgba[o1] = ((c1 + r_add) >> 8).clamp(0, 255) as u8;
            dst_rgba[o1 + 1] = ((c1 + g_sub) >> 8).clamp(0, 255) as u8;
            dst_rgba[o1 + 2] = ((c1 + b_add) >> 8).clamp(0, 255) as u8;
            dst_rgba[o1 + 3] = 255;
        }
    }
}

/// Iterates Annex-B NAL units `(nal_slice_without_start_code)` inside an H.264 byte stream.
pub fn iter_annex_b_nals(data: &[u8]) -> Vec<&[u8]> {
    let mut nals = Vec::new();
    let mut i = 0usize;
    let mut cur_start: Option<usize> = None;

    while i < data.len() {
        let sc_len = if i + 3 < data.len()
            && data[i] == 0
            && data[i + 1] == 0
            && data[i + 2] == 0
            && data[i + 3] == 1
        {
            4
        } else if i + 2 < data.len() && data[i] == 0 && data[i + 1] == 0 && data[i + 2] == 1 {
            3
        } else {
            0
        };

        if sc_len > 0 {
            if let Some(st) = cur_start {
                if st < i {
                    nals.push(&data[st..i]);
                }
            }
            i += sc_len;
            cur_start = Some(i);
        } else {
            i += 1;
        }
    }
    if let Some(st) = cur_start {
        if st < data.len() {
            nals.push(&data[st..]);
        }
    }
    nals
}

pub fn extract_annex_b_sps_pps(data: &[u8]) -> Option<Vec<u8>> {
    let mut sps: Option<&[u8]> = None;
    let mut pps: Option<&[u8]> = None;
    for nal in iter_annex_b_nals(data) {
        if nal.is_empty() {
            continue;
        }
        match nal[0] & 0x1F {
            7 => sps = Some(nal),
            8 => pps = Some(nal),
            _ => {}
        }
    }
    if let (Some(s), Some(p)) = (sps, pps) {
        let mut out = Vec::with_capacity(8 + s.len() + p.len());
        out.extend_from_slice(&[0, 0, 0, 1]);
        out.extend_from_slice(s);
        out.extend_from_slice(&[0, 0, 0, 1]);
        out.extend_from_slice(p);
        Some(out)
    } else {
        None
    }
}

/// Ensures every Annex-B IDR frame includes SPS (7) + PPS (8) headers at the front for MediaCodec/WMF sync.
pub fn ensure_annex_b_sps_pps_on_idr(
    au: &[u8],
    cached_sps_pps: &mut Option<Vec<u8>>,
) -> (Vec<u8>, bool) {
    let mut has_sps = false;
    let mut has_pps = false;
    let mut has_idr = false;
    for nal in iter_annex_b_nals(au) {
        if nal.is_empty() {
            continue;
        }
        match nal[0] & 0x1F {
            7 => has_sps = true,
            8 => has_pps = true,
            5 => has_idr = true,
            _ => {}
        }
    }
    if has_sps && has_pps {
        if let Some(hdr) = extract_annex_b_sps_pps(au) {
            *cached_sps_pps = Some(hdr);
        }
    }
    if has_idr && !(has_sps && has_pps) {
        if let Some(ref hdr) = cached_sps_pps {
            let mut out = Vec::with_capacity(hdr.len() + au.len());
            out.extend_from_slice(hdr);
            out.extend_from_slice(au);
            return (out, true);
        }
    }
    (au.to_vec(), has_idr)
}

pub fn has_annex_b_idr_with_sps_pps(au: &[u8]) -> bool {
    let mut has_sps = false;
    let mut has_pps = false;
    let mut has_idr = false;
    for nal in iter_annex_b_nals(au) {
        if nal.is_empty() {
            continue;
        }
        match nal[0] & 0x1F {
            7 => has_sps = true,
            8 => has_pps = true,
            5 => has_idr = true,
            _ => {}
        }
    }
    has_sps && has_pps && has_idr
}

pub fn has_annex_b_idr(au: &[u8]) -> bool {
    iter_annex_b_nals(au)
        .iter()
        .any(|nal| !nal.is_empty() && (nal[0] & 0x1F) == 5)
}

static MF_INIT: OnceLock<Result<(), String>> = OnceLock::new();

#[cfg(windows)]
mod wmf {
    use super::*;
    use std::ffi::c_void;
    use std::mem::ManuallyDrop;
    use std::time::{Duration, Instant};
    use windows::core::{Interface, GUID, VARIANT};
    use windows::Win32::Media::MediaFoundation::{
        eAVEncCommonRateControlMode_CBR, eAVEncH264VProfile_Base, eAVEncH264VProfile_Main,
        ICodecAPI, IMF2DBuffer, IMFActivate, IMFMediaBuffer, IMFMediaEvent,
        IMFMediaEventGenerator, IMFSample, IMFTransform, MFCreateMediaType,
        MFCreateMemoryBuffer, MFCreateSample, MFStartup, MFTEnumEx, MFVideoArea,
        MFVideoFormat_H264, MFVideoFormat_NV12, CODECAPI_AVEncCommonMeanBitRate,
        CODECAPI_AVEncCommonRateControlMode, CODECAPI_AVEncMPVDefaultBPictureCount,
        CODECAPI_AVEncMPVGOPSize, CODECAPI_AVEncVideoForceKeyFrame, CODECAPI_AVLowLatencyMode,
        METransformHaveOutput, METransformNeedInput, MFT_CATEGORY_VIDEO_DECODER,
        MFT_CATEGORY_VIDEO_ENCODER, MFT_ENUM_FLAG, MFT_ENUM_FLAG_ASYNCMFT,
        MFT_ENUM_FLAG_HARDWARE, MFT_ENUM_FLAG_LOCALMFT, MFT_ENUM_FLAG_SORTANDFILTER,
        MFT_ENUM_FLAG_SYNCMFT, MFT_MESSAGE_COMMAND_FLUSH, MFT_MESSAGE_NOTIFY_BEGIN_STREAMING,
        MFT_MESSAGE_NOTIFY_END_OF_STREAM, MFT_MESSAGE_NOTIFY_START_OF_STREAM,
        MFT_OUTPUT_DATA_BUFFER, MFT_OUTPUT_STREAM_PROVIDES_SAMPLES, MFT_REGISTER_TYPE_INFO,
        MFSTARTUP_NOSOCKET, MF_EVENT_FLAG_NO_WAIT, MF_E_NO_EVENTS_AVAILABLE,
        MF_E_TRANSFORM_NEED_MORE_INPUT, MF_E_TRANSFORM_STREAM_CHANGE, MF_LOW_LATENCY,
        MF_MT_AVG_BITRATE, MF_MT_DEFAULT_STRIDE, MF_MT_FRAME_RATE, MF_MT_FRAME_SIZE,
        MF_MT_INTERLACE_MODE, MF_MT_MAJOR_TYPE, MF_MT_MINIMUM_DISPLAY_APERTURE,
        MF_MT_MPEG2_PROFILE, MF_MT_MPEG_SEQUENCE_HEADER, MF_MT_PIXEL_ASPECT_RATIO, MF_MT_SUBTYPE,
        MF_TRANSFORM_ASYNC, MF_TRANSFORM_ASYNC_UNLOCK, MF_VERSION,
    };
    use windows::Win32::System::Com::{
        CoInitializeEx, CoTaskMemFree, COINIT_MULTITHREADED,
    };

    const MF_MEDIA_TYPE_VIDEO: GUID =
        GUID::from_u128(0x73646976_0000_0010_8000_00aa00389b71);
    const MF_VIDEO_INTERLACE_PROGRESSIVE: u32 = 2;
    const ASYNC_MFT_EVENT_TIMEOUT: Duration = Duration::from_millis(250);

    /// Polls an async WMF `IMFMediaEventGenerator` with `MF_EVENT_FLAG_NO_WAIT` up to `timeout`
    /// so a stalled GPU driver / TDR never deadlocks the Tokio blocking pool forever.
    unsafe fn get_event_with_timeout(
        eg: &IMFMediaEventGenerator,
        timeout: Duration,
        stage: &str,
    ) -> Result<IMFMediaEvent, String> {
        let start = Instant::now();
        loop {
            match eg.GetEvent(MF_EVENT_FLAG_NO_WAIT) {
                Ok(ev) => return Ok(ev),
                Err(e) if e.code() == MF_E_NO_EVENTS_AVAILABLE => {
                    if start.elapsed() >= timeout {
                        return Err(format!("{stage} zaman aşımı ({} ms)", timeout.as_millis()));
                    }
                    std::thread::sleep(Duration::from_millis(1));
                }
                Err(e) => return Err(format!("{stage} hatası: {e:?}")),
            }
        }
    }

    fn ensure_mf_started() -> Result<(), String> {
        thread_local! {
            static COM_INIT_DONE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
        }
        // Initialize COM at most once per worker thread (S_OK, S_FALSE, and RPC_E_CHANGED_MODE are all fine)
        COM_INIT_DONE.with(|done| {
            if !done.get() {
                unsafe {
                    let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
                }
                done.set(true);
            }
        });
        let res = MF_INIT.get_or_init(|| unsafe {
            MFStartup(MF_VERSION, MFSTARTUP_NOSOCKET)
                .map_err(|e| format!("MFStartup başarısız: {e:?}"))
        });
        res.clone()
    }

    #[inline]
    fn pack_u64(hi: u32, lo: u32) -> u64 {
        ((hi as u64) << 32) | (lo as u64)
    }

    #[inline]
    fn unpack_u64(v: u64) -> (u32, u32) {
        ((v >> 32) as u32, (v & 0xFFFF_FFFF) as u32)
    }

    unsafe fn enum_mfts(
        category: GUID,
        flags: MFT_ENUM_FLAG,
        in_info: Option<&MFT_REGISTER_TYPE_INFO>,
        out_info: Option<&MFT_REGISTER_TYPE_INFO>,
    ) -> Vec<IMFActivate> {
        let mut ptr: *mut Option<IMFActivate> = std::ptr::null_mut();
        let mut count: u32 = 0;
        let hr = MFTEnumEx(
            category,
            flags,
            in_info.map(|r| r as *const _),
            out_info.map(|r| r as *const _),
            &mut ptr,
            &mut count,
        );
        if hr.is_err() || ptr.is_null() || count == 0 {
            if !ptr.is_null() {
                CoTaskMemFree(Some(ptr as *const c_void));
            }
            return Vec::new();
        }
        let slice = std::slice::from_raw_parts_mut(ptr, count as usize);
        let out: Vec<IMFActivate> = slice.iter_mut().filter_map(|slot| slot.take()).collect();
        CoTaskMemFree(Some(ptr as *const c_void));
        out
    }

    unsafe fn unlock_if_async(transform: &IMFTransform) -> Option<IMFMediaEventGenerator> {
        if let Ok(attrs) = transform.GetAttributes() {
            if attrs.GetUINT32(&MF_TRANSFORM_ASYNC).unwrap_or(0) != 0 {
                let _ = attrs.SetUINT32(&MF_TRANSFORM_ASYNC_UNLOCK, 1);
                return transform.cast::<IMFMediaEventGenerator>().ok();
            }
        }
        None
    }

    unsafe fn read_sample_bytes(sample: &IMFSample) -> Result<Vec<u8>, String> {
        let buf = sample
            .ConvertToContiguousBuffer()
            .map_err(|e| format!("ConvertToContiguousBuffer hatası: {e:?}"))?;
        let mut ptr: *mut u8 = std::ptr::null_mut();
        let mut max_len: u32 = 0;
        let mut cur_len: u32 = 0;
        buf.Lock(&mut ptr, Some(&mut max_len), Some(&mut cur_len))
            .map_err(|e| format!("IMFMediaBuffer::Lock hatası: {e:?}"))?;
        let data = if ptr.is_null() || cur_len == 0 {
            Vec::new()
        } else {
            std::slice::from_raw_parts(ptr, cur_len as usize).to_vec()
        };
        let _ = buf.Unlock();
        Ok(data)
    }

    unsafe fn pull_output_sample(
        transform: &IMFTransform,
        out_provides_samples: bool,
        out_min_size: u32,
    ) -> Result<Option<IMFSample>, windows::core::Error> {
        let sample_for_buf = if out_provides_samples {
            None
        } else {
            let s = MFCreateSample()?;
            let sz = out_min_size.max(256 * 1024);
            let b = MFCreateMemoryBuffer(sz)?;
            s.AddBuffer(&b)?;
            Some(s)
        };
        let mut out_buf = [MFT_OUTPUT_DATA_BUFFER {
            dwStreamID: 0,
            pSample: ManuallyDrop::new(sample_for_buf),
            dwStatus: 0,
            pEvents: ManuallyDrop::new(None),
        }];
        let mut status = 0u32;
        let res = transform.ProcessOutput(0, &mut out_buf, &mut status);
        let sample_taken = ManuallyDrop::take(&mut out_buf[0].pSample);
        let events_taken = ManuallyDrop::take(&mut out_buf[0].pEvents);
        drop(events_taken);
        match res {
            Ok(()) => Ok(sample_taken),
            Err(e) => Err(e),
        }
    }

    unsafe fn make_nv12_sample(
        nv12: &[u8],
        pts_100ns: i64,
        dur_100ns: i64,
    ) -> Result<IMFSample, String> {
        let sample = MFCreateSample().map_err(|e| format!("MFCreateSample hatası: {e:?}"))?;
        let buf: IMFMediaBuffer = MFCreateMemoryBuffer(nv12.len() as u32)
            .map_err(|e| format!("MFCreateMemoryBuffer hatası: {e:?}"))?;
        let mut ptr: *mut u8 = std::ptr::null_mut();
        buf.Lock(&mut ptr, None, None)
            .map_err(|e| format!("Input buffer Lock hatası: {e:?}"))?;
        std::ptr::copy_nonoverlapping(nv12.as_ptr(), ptr, nv12.len());
        let _ = buf.Unlock();
        buf.SetCurrentLength(nv12.len() as u32)
            .map_err(|e| format!("SetCurrentLength hatası: {e:?}"))?;
        sample
            .AddBuffer(&buf)
            .map_err(|e| format!("AddBuffer hatası: {e:?}"))?;
        let _ = sample.SetSampleTime(pts_100ns);
        let _ = sample.SetSampleDuration(dur_100ns);
        Ok(sample)
    }

    pub struct H264HwEncoder {
        pub width: u16,
        pub height: u16,
        pub fps: u8,
        pub bitrate_kbps: u32,
        pub is_hardware: bool,
        transform: IMFTransform,
        codec_api: Option<ICodecAPI>,
        event_gen: Option<IMFMediaEventGenerator>,
        async_input_credits: usize,
        out_provides_samples: bool,
        out_min_size: u32,
        cached_sps_pps: Option<Vec<u8>>,
        nv12_buf: Vec<u8>,
        scaled_bgra_buf: Vec<u8>,
        frame_index: u64,
        pending_keyframe: bool,
    }

    unsafe impl Send for H264HwEncoder {}

    impl H264HwEncoder {
        pub fn new(width: u16, height: u16, fps: u8, bitrate_kbps: u32) -> Result<Self, String> {
            ensure_mf_started()?;
            let w = (width & !1).max(16);
            let h = (height & !1).max(16);
            let fps_clamped = fps.clamp(1, 60);
            let bitrate_kbps = bitrate_kbps.clamp(300, 25_000);
            let out_reg = MFT_REGISTER_TYPE_INFO {
                guidMajorType: MF_MEDIA_TYPE_VIDEO,
                guidSubtype: MFVideoFormat_H264,
            };

            let mut candidates: Vec<(IMFActivate, bool)> = Vec::new();
            unsafe {
                let hw_acts = enum_mfts(
                    MFT_CATEGORY_VIDEO_ENCODER,
                    MFT_ENUM_FLAG_HARDWARE | MFT_ENUM_FLAG_ASYNCMFT | MFT_ENUM_FLAG_SORTANDFILTER,
                    None,
                    Some(&out_reg),
                );
                for a in hw_acts {
                    candidates.push((a, true));
                }
                let sw_acts = enum_mfts(
                    MFT_CATEGORY_VIDEO_ENCODER,
                    MFT_ENUM_FLAG_SYNCMFT | MFT_ENUM_FLAG_LOCALMFT | MFT_ENUM_FLAG_SORTANDFILTER,
                    None,
                    Some(&out_reg),
                );
                for a in sw_acts {
                    candidates.push((a, false));
                }
            }

            if candidates.is_empty() {
                return Err("Windows üzerinde H.264 WMF encoder MFT bulunamadı".to_string());
            }

            let mut last_err = String::from("H.264 encoder başlatılamadı");
            for (activate, is_hw) in candidates {
                match unsafe {
                    Self::try_init_activate(&activate, is_hw, w, h, fps_clamped, bitrate_kbps)
                } {
                    Ok(enc) => return Ok(enc),
                    Err(e) => last_err = e,
                }
            }
            Err(last_err)
        }

        unsafe fn try_init_activate(
            activate: &IMFActivate,
            is_hardware: bool,
            w: u16,
            h: u16,
            fps: u8,
            bitrate_kbps: u32,
        ) -> Result<Self, String> {
            let transform: IMFTransform = activate
                .ActivateObject()
                .map_err(|e| format!("Encoder ActivateObject hatası: {e:?}"))?;
            let event_gen = unlock_if_async(&transform);

            if let Ok(attrs) = transform.GetAttributes() {
                let _ = attrs.SetUINT32(&MF_LOW_LATENCY, 1);
            }

            let codec_api = transform.cast::<ICodecAPI>().ok();
            if let Some(ref capi) = codec_api {
                let _ = capi.SetValue(&CODECAPI_AVLowLatencyMode, &VARIANT::from(true));
                let _ = capi.SetValue(
                    &CODECAPI_AVEncCommonRateControlMode,
                    &VARIANT::from(eAVEncCommonRateControlMode_CBR.0 as u32),
                );
                let _ = capi.SetValue(
                    &CODECAPI_AVEncCommonMeanBitRate,
                    &VARIANT::from(bitrate_kbps.saturating_mul(1000)),
                );
                let _ = capi.SetValue(
                    &CODECAPI_AVEncMPVDefaultBPictureCount,
                    &VARIANT::from(0u32),
                );
                let _ = capi.SetValue(
                    &CODECAPI_AVEncMPVGOPSize,
                    &VARIANT::from((fps as u32).saturating_mul(2)),
                );
            }

            let out_type = MFCreateMediaType().map_err(|e| format!("MediaType hatası: {e:?}"))?;
            out_type.SetGUID(&MF_MT_MAJOR_TYPE, &MF_MEDIA_TYPE_VIDEO).ok();
            out_type.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_H264).ok();
            let _ = out_type.SetUINT32(&MF_MT_AVG_BITRATE, bitrate_kbps.saturating_mul(1000));
            let _ = out_type.SetUINT64(&MF_MT_FRAME_SIZE, pack_u64(w as u32, h as u32));
            let _ = out_type.SetUINT64(&MF_MT_FRAME_RATE, pack_u64(fps as u32, 1));
            let _ = out_type.SetUINT32(&MF_MT_INTERLACE_MODE, MF_VIDEO_INTERLACE_PROGRESSIVE);
            let _ = out_type.SetUINT64(&MF_MT_PIXEL_ASPECT_RATIO, pack_u64(1, 1));
            let _ = out_type.SetUINT32(&MF_MT_MPEG2_PROFILE, eAVEncH264VProfile_Main.0 as u32);

            if let Err(e) = transform.SetOutputType(0, &out_type, 0) {
                let _ = out_type.SetUINT32(&MF_MT_MPEG2_PROFILE, eAVEncH264VProfile_Base.0 as u32);
                transform
                    .SetOutputType(0, &out_type, 0)
                    .map_err(|_| format!("Encoder SetOutputType hatası: {e:?}"))?;
            }

            let in_type = MFCreateMediaType().map_err(|e| format!("Input MediaType hatası: {e:?}"))?;
            in_type.SetGUID(&MF_MT_MAJOR_TYPE, &MF_MEDIA_TYPE_VIDEO).ok();
            in_type.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_NV12).ok();
            let _ = in_type.SetUINT64(&MF_MT_FRAME_SIZE, pack_u64(w as u32, h as u32));
            let _ = in_type.SetUINT64(&MF_MT_FRAME_RATE, pack_u64(fps as u32, 1));
            let _ = in_type.SetUINT32(&MF_MT_INTERLACE_MODE, MF_VIDEO_INTERLACE_PROGRESSIVE);
            let _ = in_type.SetUINT64(&MF_MT_PIXEL_ASPECT_RATIO, pack_u64(1, 1));
            transform
                .SetInputType(0, &in_type, 0)
                .map_err(|e| format!("Encoder SetInputType(NV12) hatası: {e:?}"))?;

            let mut cached_sps_pps = None;
            if let Ok(cur_out) = transform.GetOutputCurrentType(0) {
                let mut seq = vec![0u8; 512];
                let mut seq_len = 0u32;
                if cur_out
                    .GetBlob(&MF_MT_MPEG_SEQUENCE_HEADER, &mut seq, Some(&mut seq_len))
                    .is_ok()
                    && seq_len > 0
                {
                    let len = (seq_len as usize).min(seq.len());
                    if let Some(hdr) = extract_annex_b_sps_pps(&seq[..len]) {
                        cached_sps_pps = Some(hdr);
                    }
                }
            }

            let info = transform
                .GetOutputStreamInfo(0)
                .map_err(|e| format!("GetOutputStreamInfo hatası: {e:?}"))?;
            let out_provides_samples =
                (info.dwFlags & MFT_OUTPUT_STREAM_PROVIDES_SAMPLES.0 as u32) != 0;

            transform
                .ProcessMessage(MFT_MESSAGE_NOTIFY_BEGIN_STREAMING, 0)
                .map_err(|e| format!("BEGIN_STREAMING hatası: {e:?}"))?;
            transform
                .ProcessMessage(MFT_MESSAGE_NOTIFY_START_OF_STREAM, 0)
                .map_err(|e| format!("START_OF_STREAM hatası: {e:?}"))?;

            Ok(Self {
                width: w,
                height: h,
                fps,
                bitrate_kbps,
                is_hardware,
                transform,
                codec_api,
                event_gen,
                async_input_credits: 0,
                out_provides_samples,
                out_min_size: info.cbSize,
                cached_sps_pps,
                nv12_buf: Vec::with_capacity((w as usize) * (h as usize) * 3 / 2),
                scaled_bgra_buf: Vec::new(),
                frame_index: 0,
                pending_keyframe: true,
            })
        }

        pub fn request_keyframe(&mut self) {
            self.pending_keyframe = true;
            if let Some(ref capi) = self.codec_api {
                unsafe {
                    let _ = capi.SetValue(&CODECAPI_AVEncVideoForceKeyFrame, &VARIANT::from(1u32));
                }
            }
        }

        pub fn set_bitrate_kbps(&mut self, bitrate_kbps: u32) {
            let clamped = bitrate_kbps.clamp(300, 25_000);
            if self.bitrate_kbps == clamped {
                return;
            }
            self.bitrate_kbps = clamped;
            if let Some(ref capi) = self.codec_api {
                unsafe {
                    let _ = capi.SetValue(
                        &CODECAPI_AVEncCommonMeanBitRate,
                        &VARIANT::from(clamped.saturating_mul(1000)),
                    );
                }
            }
        }

        pub fn encode_bgra(&mut self, bgra: &[u8], src_width: usize, src_height: usize) -> Result<Vec<u8>, String> {
            let tw = self.width as usize;
            let th = self.height as usize;
            if src_width < tw || src_height < th {
                return Err(format!(
                    "Kaynak tampon beklenenden küçük: {src_width}x{src_height} < {tw}x{th}"
                ));
            }
            if src_width == tw && src_height == th {
                bgra_to_nv12(bgra, tw, th, &mut self.nv12_buf);
            } else {
                // Fast box/nearest RGB/BGRA scale to exact even target dimensions using reusable scratch buffer
                self.scaled_bgra_buf.resize(tw * th * 4, 0);
                let scaled = &mut self.scaled_bgra_buf;
                for dy in 0..th {
                    let sy = (dy * src_height) / th;
                    let srow = sy * src_width * 4;
                    let drow = dy * tw * 4;
                    for dx in 0..tw {
                        let sx = (dx * src_width) / tw;
                        let sp = srow + sx * 4;
                        let dp = drow + dx * 4;
                        scaled[dp..dp + 4].copy_from_slice(&bgra[sp..sp + 4]);
                    }
                }
                bgra_to_nv12(scaled, tw, th, &mut self.nv12_buf);
            }

            let dur_100ns = 10_000_000i64 / (self.fps.max(1) as i64);
            let pts_100ns = (self.frame_index as i64) * dur_100ns;
            self.frame_index = self.frame_index.wrapping_add(1);

            unsafe {
                if self.pending_keyframe {
                    self.pending_keyframe = false;
                    if let Some(ref capi) = self.codec_api {
                        let _ = capi.SetValue(
                            &CODECAPI_AVEncVideoForceKeyFrame,
                            &VARIANT::from(1u32),
                        );
                    }
                }
                let sample = make_nv12_sample(&self.nv12_buf, pts_100ns, dur_100ns)?;
                let mut au = Vec::new();

                if let Some(eg) = self.event_gen.clone() {
                    while self.async_input_credits == 0 {
                        let ev = get_event_with_timeout(
                            &eg,
                            ASYNC_MFT_EVENT_TIMEOUT,
                            "Async encoder GetEvent",
                        )?;
                        let ev_type = ev.GetType().unwrap_or(0);
                        if ev_type == METransformNeedInput.0 as u32 {
                            self.async_input_credits += 1;
                            // Do not block forever if HW MFT requests another warmup input before emitting output
                            break;
                        } else if ev_type == METransformHaveOutput.0 as u32 {
                            if let Ok(Some(out_s)) = pull_output_sample(
                                &self.transform,
                                self.out_provides_samples,
                                self.out_min_size,
                            ) {
                                if let Ok(bytes) = read_sample_bytes(&out_s) {
                                    au.extend_from_slice(&bytes);
                                }
                            }
                        }
                    }
                    self.async_input_credits -= 1;
                    self.transform
                        .ProcessInput(0, &sample, 0)
                        .map_err(|e| format!("Async ProcessInput hatası: {e:?}"))?;
                    loop {
                        let ev = get_event_with_timeout(
                            &eg,
                            ASYNC_MFT_EVENT_TIMEOUT,
                            "Async encoder Output GetEvent",
                        )?;
                        let ev_type = ev.GetType().unwrap_or(0);
                        if ev_type == METransformNeedInput.0 as u32 {
                            self.async_input_credits += 1;
                            // Do not block forever if HW MFT requests another warmup input before emitting output
                            break;
                        } else if ev_type == METransformHaveOutput.0 as u32 {
                            if let Ok(Some(out_s)) = pull_output_sample(
                                &self.transform,
                                self.out_provides_samples,
                                self.out_min_size,
                            ) {
                                if let Ok(bytes) = read_sample_bytes(&out_s) {
                                    au.extend_from_slice(&bytes);
                                }
                            }
                            if !au.is_empty() {
                                break;
                            }
                        }
                    }
                } else {
                    self.transform
                        .ProcessInput(0, &sample, 0)
                        .map_err(|e| format!("Sync ProcessInput hatası: {e:?}"))?;
                    loop {
                        match pull_output_sample(
                            &self.transform,
                            self.out_provides_samples,
                            self.out_min_size,
                        ) {
                            Ok(Some(out_s)) => {
                                if let Ok(bytes) = read_sample_bytes(&out_s) {
                                    au.extend_from_slice(&bytes);
                                }
                            }
                            Ok(None) => break,
                            Err(e) if e.code() == MF_E_TRANSFORM_NEED_MORE_INPUT => break,
                            Err(e) => {
                                return Err(format!("Sync ProcessOutput hatası: {e:?}"));
                            }
                        }
                    }
                }

                if au.is_empty() {
                    return Ok(Vec::new());
                }
                let (normalized, _is_idr) =
                    ensure_annex_b_sps_pps_on_idr(&au, &mut self.cached_sps_pps);
                Ok(normalized)
            }
        }
    }

    impl Drop for H264HwEncoder {
        fn drop(&mut self) {
            unsafe {
                let _ = self
                    .transform
                    .ProcessMessage(MFT_MESSAGE_NOTIFY_END_OF_STREAM, 0);
                let _ = self.transform.ProcessMessage(MFT_MESSAGE_COMMAND_FLUSH, 0);
            }
        }
    }

    pub struct H264HwDecoder {
        pub width: u16,
        pub height: u16,
        pub coded_height: usize,
        pub y_stride: usize,
        pub is_hardware: bool,
        transform: IMFTransform,
        event_gen: Option<IMFMediaEventGenerator>,
        async_input_credits: usize,
        out_provides_samples: bool,
        out_min_size: u32,
        frame_index: u64,
    }

    unsafe impl Send for H264HwDecoder {}

    impl H264HwDecoder {
        pub fn new(initial_w: u16, initial_h: u16) -> Result<Self, String> {
            ensure_mf_started()?;
            let w = (initial_w & !1).max(16);
            let h = (initial_h & !1).max(16);
            let in_reg = MFT_REGISTER_TYPE_INFO {
                guidMajorType: MF_MEDIA_TYPE_VIDEO,
                guidSubtype: MFVideoFormat_H264,
            };

            let mut candidates: Vec<(IMFActivate, bool)> = Vec::new();
            unsafe {
                let hw_acts = enum_mfts(
                    MFT_CATEGORY_VIDEO_DECODER,
                    MFT_ENUM_FLAG_HARDWARE | MFT_ENUM_FLAG_ASYNCMFT | MFT_ENUM_FLAG_SORTANDFILTER,
                    Some(&in_reg),
                    None,
                );
                for a in hw_acts {
                    candidates.push((a, true));
                }
                let sw_acts = enum_mfts(
                    MFT_CATEGORY_VIDEO_DECODER,
                    MFT_ENUM_FLAG_SYNCMFT | MFT_ENUM_FLAG_LOCALMFT | MFT_ENUM_FLAG_SORTANDFILTER,
                    Some(&in_reg),
                    None,
                );
                for a in sw_acts {
                    candidates.push((a, false));
                }
            }

            if candidates.is_empty() {
                return Err("Windows üzerinde H.264 WMF decoder MFT bulunamadı".to_string());
            }

            let mut last_err = String::from("H.264 decoder başlatılamadı");
            for (activate, is_hw) in candidates {
                match unsafe { Self::try_init_activate(&activate, is_hw, w, h) } {
                    Ok(dec) => return Ok(dec),
                    Err(e) => last_err = e,
                }
            }
            Err(last_err)
        }

        unsafe fn select_nv12_output_type(
            transform: &IMFTransform,
        ) -> Result<(u16, u16, usize, usize), String> {
            for idx in 0..32u32 {
                let Ok(mt) = transform.GetOutputAvailableType(0, idx) else {
                    break;
                };
                if mt.GetGUID(&MF_MT_SUBTYPE).ok() == Some(MFVideoFormat_NV12) {
                    transform
                        .SetOutputType(0, &mt, 0)
                        .map_err(|e| format!("Decoder SetOutputType(NV12) hatası: {e:?}"))?;
                    let cur = transform.GetOutputCurrentType(0).unwrap_or(mt);
                    let (coded_w, coded_h) = cur
                        .GetUINT64(&MF_MT_FRAME_SIZE)
                        .map(unpack_u64)
                        .unwrap_or((1600, 900));
                    let mut disp_w = coded_w;
                    let mut disp_h = coded_h;
                    let mut area = MFVideoArea::default();
                    let area_bytes = std::slice::from_raw_parts_mut(
                        (&mut area as *mut MFVideoArea) as *mut u8,
                        std::mem::size_of::<MFVideoArea>(),
                    );
                    let mut got_len = 0u32;
                    if cur
                        .GetBlob(&MF_MT_MINIMUM_DISPLAY_APERTURE, area_bytes, Some(&mut got_len))
                        .is_ok()
                        && got_len as usize >= std::mem::size_of::<MFVideoArea>()
                        && area.Area.cx > 0
                        && area.Area.cy > 0
                    {
                        disp_w = (area.Area.cx as u32).min(coded_w);
                        disp_h = (area.Area.cy as u32).min(coded_h);
                    }
                    let stride = cur.GetUINT32(&MF_MT_DEFAULT_STRIDE).unwrap_or(coded_w) as i32;
                    let abs_stride = stride.unsigned_abs().max(coded_w) as usize;
                    return Ok((
                        (disp_w as u16 & !1).max(16),
                        (disp_h as u16 & !1).max(16),
                        coded_h.max(disp_h) as usize,
                        abs_stride,
                    ));
                }
            }
            Err("H.264 decoder için NV12 çıkış formatı bulunamadı".to_string())
        }

        unsafe fn try_init_activate(
            activate: &IMFActivate,
            is_hardware: bool,
            w: u16,
            h: u16,
        ) -> Result<Self, String> {
            let transform: IMFTransform = activate
                .ActivateObject()
                .map_err(|e| format!("Decoder ActivateObject hatası: {e:?}"))?;
            let event_gen = unlock_if_async(&transform);

            if let Ok(attrs) = transform.GetAttributes() {
                let _ = attrs.SetUINT32(&MF_LOW_LATENCY, 1);
            }
            if let Ok(capi) = transform.cast::<ICodecAPI>() {
                let _ = capi.SetValue(&CODECAPI_AVLowLatencyMode, &VARIANT::from(true));
            }

            let in_type = MFCreateMediaType().map_err(|e| format!("MediaType hatası: {e:?}"))?;
            in_type.SetGUID(&MF_MT_MAJOR_TYPE, &MF_MEDIA_TYPE_VIDEO).ok();
            in_type.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_H264).ok();
            let _ = in_type.SetUINT64(&MF_MT_FRAME_SIZE, pack_u64(w as u32, h as u32));
            let _ = in_type.SetUINT32(&MF_MT_INTERLACE_MODE, MF_VIDEO_INTERLACE_PROGRESSIVE);
            transform
                .SetInputType(0, &in_type, 0)
                .map_err(|e| format!("Decoder SetInputType(H264) hatası: {e:?}"))?;

            let (out_w, out_h, coded_h, y_stride) = Self::select_nv12_output_type(&transform)?;
            let info = transform
                .GetOutputStreamInfo(0)
                .map_err(|e| format!("Decoder GetOutputStreamInfo hatası: {e:?}"))?;
            let out_provides_samples =
                (info.dwFlags & MFT_OUTPUT_STREAM_PROVIDES_SAMPLES.0 as u32) != 0;

            transform
                .ProcessMessage(MFT_MESSAGE_NOTIFY_BEGIN_STREAMING, 0)
                .map_err(|e| format!("Decoder BEGIN_STREAMING hatası: {e:?}"))?;
            transform
                .ProcessMessage(MFT_MESSAGE_NOTIFY_START_OF_STREAM, 0)
                .map_err(|e| format!("Decoder START_OF_STREAM hatası: {e:?}"))?;

            Ok(Self {
                width: out_w,
                height: out_h,
                coded_height: coded_h,
                y_stride,
                is_hardware,
                transform,
                event_gen,
                async_input_credits: 0,
                out_provides_samples,
                out_min_size: info.cbSize,
                frame_index: 0,
            })
        }

        unsafe fn handle_stream_change(&mut self) -> Result<(), String> {
            let (nw, nh, ch, ns) = Self::select_nv12_output_type(&self.transform)?;
            self.width = nw;
            self.height = nh;
            self.coded_height = ch;
            self.y_stride = ns;
            if let Ok(info) = self.transform.GetOutputStreamInfo(0) {
                self.out_min_size = info.cbSize;
                self.out_provides_samples =
                    (info.dwFlags & MFT_OUTPUT_STREAM_PROVIDES_SAMPLES.0 as u32) != 0;
            }
            Ok(())
        }

        unsafe fn extract_decoded_rgba(&self, sample: &IMFSample) -> Option<(u16, u16, Vec<u8>)> {
            let w = self.width as usize;
            let h = self.height as usize;
            let ch = self.coded_height.max(h);
            let mut out_rgba = Vec::with_capacity(w * h * 4);

            // Prefer ContiguousBuffer bounds-checked slice, fallback to 2D surface lock
            if let Ok(bytes) = read_sample_bytes(sample) {
                let mut stride = self.y_stride.max(w);
                if bytes.len() == w * h * 3 / 2 || bytes.len() == w * ch * 3 / 2 {
                    stride = w;
                }
                let uv_off = if bytes.len() >= stride * (ch + h / 2) && ch > h {
                    Some(stride * ch)
                } else {
                    Some(stride * h)
                };
                nv12_to_rgba(&bytes, stride, uv_off, w, h, &mut out_rgba);
                if !out_rgba.is_empty() {
                    return Some((self.width, self.height, out_rgba));
                }
            }

            if let Ok(buf) = sample.GetBufferByIndex(0) {
                if let Ok(b2d) = buf.cast::<IMF2DBuffer>() {
                    let mut scanline0: *mut u8 = std::ptr::null_mut();
                    let mut pitch: i32 = 0;
                    if b2d.Lock2D(&mut scanline0, &mut pitch).is_ok() && !scanline0.is_null() {
                        let abs_pitch = pitch.unsigned_abs() as usize;
                        let rows_total = ch + h / 2;
                        if pitch > 0 {
                            let slice = std::slice::from_raw_parts(scanline0, abs_pitch * rows_total);
                            nv12_to_rgba(
                                slice,
                                abs_pitch,
                                Some(abs_pitch * ch),
                                w,
                                h,
                                &mut out_rgba,
                            );
                        } else if pitch < 0 {
                            let mut packed = vec![0u8; w * rows_total];
                            for row in 0..rows_total {
                                let src_row = scanline0.offset(-(row as isize) * (abs_pitch as isize));
                                let src = std::slice::from_raw_parts(src_row, w);
                                packed[row * w..(row + 1) * w].copy_from_slice(src);
                            }
                            nv12_to_rgba(&packed, w, Some(w * ch), w, h, &mut out_rgba);
                        }
                        let _ = b2d.Unlock2D();
                        if !out_rgba.is_empty() {
                            return Some((self.width, self.height, out_rgba));
                        }
                    }
                }
            }
            None
        }

        pub fn decode_annex_b(
            &mut self,
            annex_b: &[u8],
        ) -> Result<Option<(u16, u16, Vec<u8>)>, String> {
            if annex_b.is_empty() {
                return Ok(None);
            }
            let pts = (self.frame_index as i64) * 166_667;
            self.frame_index = self.frame_index.wrapping_add(1);

            unsafe {
                let sample = MFCreateSample().map_err(|e| format!("Decoder Sample hatası: {e:?}"))?;
                let buf = MFCreateMemoryBuffer(annex_b.len() as u32)
                    .map_err(|e| format!("Decoder MemBuf hatası: {e:?}"))?;
                let mut ptr: *mut u8 = std::ptr::null_mut();
                buf.Lock(&mut ptr, None, None)
                    .map_err(|e| format!("Decoder Lock hatası: {e:?}"))?;
                std::ptr::copy_nonoverlapping(annex_b.as_ptr(), ptr, annex_b.len());
                let _ = buf.Unlock();
                buf.SetCurrentLength(annex_b.len() as u32).ok();
                sample.AddBuffer(&buf).ok();
                let _ = sample.SetSampleTime(pts);
                let _ = sample.SetSampleDuration(166_667);

                let mut latest: Option<(u16, u16, Vec<u8>)> = None;

                if let Some(eg) = self.event_gen.clone() {
                    while self.async_input_credits == 0 {
                        let ev = get_event_with_timeout(
                            &eg,
                            ASYNC_MFT_EVENT_TIMEOUT,
                            "Async decoder GetEvent",
                        )?;
                        let ev_type = ev.GetType().unwrap_or(0);
                        if ev_type == METransformNeedInput.0 as u32 {
                            self.async_input_credits += 1;
                            // Do not block forever if HW MFT requests another warmup input before emitting output
                            break;
                        } else if ev_type == METransformHaveOutput.0 as u32 {
                            match pull_output_sample(
                                &self.transform,
                                self.out_provides_samples,
                                self.out_min_size,
                            ) {
                                Ok(Some(out_s)) => {
                                    if let Some(frame) = self.extract_decoded_rgba(&out_s) {
                                        latest = Some(frame);
                                    }
                                }
                                Err(e) if e.code() == MF_E_TRANSFORM_STREAM_CHANGE => {
                                    self.handle_stream_change()?;
                                }
                                _ => {}
                            }
                        }
                    }
                    self.async_input_credits -= 1;
                    self.transform
                        .ProcessInput(0, &sample, 0)
                        .map_err(|e| format!("Async decoder ProcessInput hatası: {e:?}"))?;
                    // Drain available decoded output or accept next NeedInput credit
                    loop {
                        let ev = get_event_with_timeout(
                            &eg,
                            ASYNC_MFT_EVENT_TIMEOUT,
                            "Async decoder Output GetEvent",
                        )?;
                        let ev_type = ev.GetType().unwrap_or(0);
                        if ev_type == METransformNeedInput.0 as u32 {
                            self.async_input_credits += 1;
                            break;
                        } else if ev_type == METransformHaveOutput.0 as u32 {
                            match pull_output_sample(
                                &self.transform,
                                self.out_provides_samples,
                                self.out_min_size,
                            ) {
                                Ok(Some(out_s)) => {
                                    if let Some(frame) = self.extract_decoded_rgba(&out_s) {
                                        latest = Some(frame);
                                    }
                                    break;
                                }
                                Err(e) if e.code() == MF_E_TRANSFORM_STREAM_CHANGE => {
                                    self.handle_stream_change()?;
                                }
                                _ => break,
                            }
                        }
                    }
                } else {
                    self.transform
                        .ProcessInput(0, &sample, 0)
                        .map_err(|e| format!("Sync decoder ProcessInput hatası: {e:?}"))?;
                    loop {
                        match pull_output_sample(
                            &self.transform,
                            self.out_provides_samples,
                            self.out_min_size,
                        ) {
                            Ok(Some(out_s)) => {
                                if let Some(frame) = self.extract_decoded_rgba(&out_s) {
                                    latest = Some(frame);
                                }
                            }
                            Ok(None) => break,
                            Err(e) if e.code() == MF_E_TRANSFORM_NEED_MORE_INPUT => break,
                            Err(e) if e.code() == MF_E_TRANSFORM_STREAM_CHANGE => {
                                self.handle_stream_change()?;
                            }
                            Err(e) => {
                                return Err(format!("Sync decoder ProcessOutput hatası: {e:?}"));
                            }
                        }
                    }
                }

                Ok(latest)
            }
        }
    }

    impl Drop for H264HwDecoder {
        fn drop(&mut self) {
            unsafe {
                let _ = self
                    .transform
                    .ProcessMessage(MFT_MESSAGE_NOTIFY_END_OF_STREAM, 0);
                let _ = self.transform.ProcessMessage(MFT_MESSAGE_COMMAND_FLUSH, 0);
            }
        }
    }
}

#[cfg(not(windows))]
mod wmf {
    pub struct H264HwEncoder;
    pub struct H264HwDecoder;

    impl H264HwEncoder {
        pub fn new(_w: u16, _h: u16, _fps: u8, _kbps: u32) -> Result<Self, String> {
            Err("WMF H.264 encoder yalnızca Windows üzerinde desteklenir".to_string())
        }
        pub fn request_keyframe(&mut self) {}
        pub fn set_bitrate_kbps(&mut self, _bitrate_kbps: u32) {}
        pub fn encode_bgra(&mut self, _bgra: &[u8], _w: usize, _h: usize) -> Result<Vec<u8>, String> {
            Err("Yalnızca Windows".to_string())
        }
    }

    impl H264HwDecoder {
        pub fn new(_w: u16, _h: u16) -> Result<Self, String> {
            Err("WMF H.264 decoder yalnızca Windows üzerinde desteklenir".to_string())
        }
        pub fn decode_annex_b(&mut self, _au: &[u8]) -> Result<Option<(u16, u16, Vec<u8>)>, String> {
            Err("Yalnızca Windows".to_string())
        }
    }
}

pub use wmf::{H264HwDecoder, H264HwEncoder};

/// Stateful per-stream encoder preferring WMF H.264 (hardware -> SW MFT) with automatic JPEG fallback.
pub struct ScreenStreamEncoder {
    h264: Option<H264HwEncoder>,
    pub use_h264: bool,
    pub is_hardware: bool,
    pub fps: u8,
    pub bitrate_kbps: u32,
    pub quality: u8,
    h264_consecutive_timeouts: u8,
    rgb_scratch: Vec<u8>,
}

impl ScreenStreamEncoder {
    pub fn new(prefer_h264: bool, fps: u8, bitrate_kbps: u32, quality: u8) -> Self {
        Self {
            h264: None,
            use_h264: prefer_h264,
            is_hardware: false,
            fps: fps.clamp(1, 60),
            bitrate_kbps: bitrate_kbps.clamp(300, 25_000),
            quality: quality.clamp(20, 95),
            h264_consecutive_timeouts: 0,
            rgb_scratch: Vec::new(),
        }
    }

    pub fn set_bitrate_kbps(&mut self, bitrate_kbps: u32) {
        let clamped = bitrate_kbps.clamp(300, 25_000);
        self.bitrate_kbps = clamped;
        if let Some(ref mut enc) = self.h264 {
            enc.set_bitrate_kbps(clamped);
        }
    }

    pub fn encode_bgra(
        &mut self,
        bgra: &[u8],
        width: u32,
        height: u32,
        max_width: u16,
        force_keyframe: bool,
    ) -> Result<(u8, bool, u16, u16, Vec<u8>), String> {
        let clamped_max = max_width.clamp(320, 1920) as u32;
        let out_w = (width.min(clamped_max) as u16) & !1;
        let raw_h = ((height as u64 * out_w.max(16) as u64) / width.max(1) as u64).max(16) as u16;
        let out_h = (raw_h & !1).max(16);
        let out_w = out_w.max(16);

        if self.use_h264 {
            let need_recreate = match self.h264.as_ref() {
                Some(enc) => enc.width != out_w || enc.height != out_h,
                None => true,
            };
            if need_recreate {
                match H264HwEncoder::new(out_w, out_h, self.fps, self.bitrate_kbps) {
                    Ok(enc) => {
                        self.is_hardware = enc.is_hardware;
                        self.h264 = Some(enc);
                    }
                    Err(_) => {
                        self.h264 = None;
                        self.use_h264 = false;
                        self.is_hardware = false;
                    }
                }
            }
            if let Some(ref mut enc) = self.h264 {
                if force_keyframe {
                    enc.request_keyframe();
                }
                match enc.encode_bgra(bgra, width as usize, height as usize) {
                    Ok(au) if !au.is_empty() => {
                        self.h264_consecutive_timeouts = 0;
                        return Ok((
                            crate::protocol::SCREEN_CODEC_H264,
                            enc.is_hardware,
                            out_w,
                            out_h,
                            au,
                        ));
                    }
                    Ok(_) => {
                        // Retry once if encoder warmed up on 1st tick
                        if let Ok(au2) = enc.encode_bgra(bgra, width as usize, height as usize) {
                            if !au2.is_empty() {
                                self.h264_consecutive_timeouts = 0;
                                return Ok((
                                    crate::protocol::SCREEN_CODEC_H264,
                                    enc.is_hardware,
                                    out_w,
                                    out_h,
                                    au2,
                                ));
                            }
                        }
                        self.h264 = None;
                        self.use_h264 = false;
                        self.is_hardware = false;
                    }
                    Err(ref err) if err.contains("zaman aşımı") => {
                        // Require 3 consecutive async MFT timeouts before permanently disabling H.264
                        self.h264_consecutive_timeouts =
                            self.h264_consecutive_timeouts.saturating_add(1);
                        self.h264 = None;
                        if self.h264_consecutive_timeouts >= 3 {
                            self.use_h264 = false;
                            self.is_hardware = false;
                        }
                    }
                    Err(_) => {
                        self.h264 = None;
                        self.use_h264 = false;
                        self.is_hardware = false;
                    }
                }
            }
        }

        // JPEG fallback path (SIMD jpeg-encoder)
        let pixel_count = (width as usize) * (height as usize);
        self.rgb_scratch.resize(pixel_count * 3, 0);
        for (src, dst) in bgra
            .as_chunks::<4>()
            .0
            .iter()
            .zip(self.rgb_scratch.as_chunks_mut::<3>().0.iter_mut())
        {
            dst[0] = src[2];
            dst[1] = src[1];
            dst[2] = src[0];
        }
        let (jw, jh, jpeg) = crate::protocol::encode_rgb_screen_jpeg(
            width,
            height,
            &self.rgb_scratch,
            max_width,
            self.quality,
        )?;
        Ok((crate::protocol::SCREEN_CODEC_JPEG, false, jw, jh, jpeg))
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[test]
    fn h264_hw_encode_decode_roundtrip_1080p() {
        let w = 1920usize;
        let h = 1080usize;
        let mut enc = H264HwEncoder::new(w as u16, h as u16, 60, 10_000)
            .expect("WMF H.264 encoder MFT must initialize");
        let mut dec = H264HwDecoder::new(w as u16, h as u16)
            .expect("WMF H.264 decoder MFT must initialize");

        // Build crisp synthetic 1080p BGRA frame: top-left blue, top-right red, bottom-left green, bottom-right warm paper
        let mut bgra = vec![0u8; w * h * 4];
        for y in 0..h {
            for x in 0..w {
                let p = (y * w + x) * 4;
                let (r, g, b) = match (x >= w / 2, y >= h / 2) {
                    (false, false) => (25u8, 80u8, 220u8),
                    (true, false) => (220u8, 50u8, 40u8),
                    (false, true) => (35u8, 195u8, 85u8),
                    (true, true) => (240u8, 235u8, 225u8),
                };
                bgra[p] = b;
                bgra[p + 1] = g;
                bgra[p + 2] = r;
                bgra[p + 3] = 255;
            }
        }

        let mut encoded_idr = Vec::new();
        let mut decoded_rgba: Option<(u16, u16, Vec<u8>)> = None;

        for attempt in 0..4 {
            if attempt == 0 {
                enc.request_keyframe();
            }
            let au = enc
                .encode_bgra(&bgra, w, h)
                .expect("encode_bgra 1080p must succeed");
            if au.is_empty() {
                continue;
            }
            if encoded_idr.is_empty() && has_annex_b_idr_with_sps_pps(&au) {
                encoded_idr = au.clone();
            }
            if let Some(frame) = dec
                .decode_annex_b(&au)
                .expect("decode_annex_b 1080p must succeed")
            {
                decoded_rgba = Some(frame);
                if !encoded_idr.is_empty() {
                    break;
                }
            }
        }

        assert!(
            has_annex_b_idr_with_sps_pps(&encoded_idr),
            "Encoded 1080p keyframe must contain Annex-B SPS + PPS + IDR (len={})",
            encoded_idr.len()
        );
        let (dw, dh, rgba) = decoded_rgba.expect("Decoder must produce a 1920x1080 RGBA frame");
        assert_eq!((dw, dh), (1920, 1080));
        assert_eq!(rgba.len(), 1920 * 1080 * 4);

        // Verify center of top-left (blue-dominant) & top-right (red-dominant) & bottom-left (green-dominant)
        let sample = |sx: usize, sy: usize| -> (u8, u8, u8) {
            let off = (sy * 1920 + sx) * 4;
            (rgba[off], rgba[off + 1], rgba[off + 2])
        };
        let (tl_r, _tl_g, tl_b) = sample(480, 270);
        assert!(tl_b > tl_r + 80, "Top-left must be blue-dominant: r={tl_r}, b={tl_b}");

        let (tr_r, _tr_g, tr_b) = sample(1440, 270);
        assert!(tr_r > tr_b + 80, "Top-right must be red-dominant: r={tr_r}, b={tr_b}");

        let (bl_r, bl_g, bl_b) = sample(480, 810);
        assert!(
            bl_g > bl_r + 60 && bl_g > bl_b + 40,
            "Bottom-left must be green-dominant: r={bl_r}, g={bl_g}, b={bl_b}"
        );
    }
}
