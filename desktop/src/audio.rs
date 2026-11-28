use crate::protocol::{
    now_epoch_ms, AUDIO_CODEC_IMA_ADPCM, AUDIO_FRAME_HEADER_LEN, AUDIO_FRAME_MAGIC,
};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

pub const AUDIO_SAMPLE_RATE_HZ: u16 = 48_000;
pub const AUDIO_FRAME_SAMPLES_20MS: usize = 960; // 20 ms @ 48 kHz

const IMA_STEP_TABLE: [i32; 89] = [
    7, 8, 9, 10, 11, 12, 13, 14, 16, 17, 19, 21, 23, 25, 28, 31, 34, 37, 41, 45, 50, 55, 60, 66,
    73, 80, 88, 97, 107, 118, 130, 143, 157, 173, 190, 209, 230, 253, 279, 307, 337, 371, 408, 449,
    494, 544, 598, 658, 724, 796, 876, 963, 1060, 1166, 1282, 1411, 1552, 1707, 1878, 2066, 2272,
    2499, 2749, 3024, 3327, 3660, 4026, 4428, 4871, 5358, 5894, 6484, 7132, 7845, 8630, 9493,
    10442, 11487, 12635, 13899, 15289, 16818, 18500, 20350, 22385, 24623, 27086, 29794, 32767,
];

const IMA_INDEX_TABLE: [i32; 16] = [
    -1, -1, -1, -1, 2, 4, 6, 8, -1, -1, -1, -1, 2, 4, 6, 8,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SkauHeader {
    pub codec: u8,
    pub channels: u8,
    pub sample_rate: u16,
    pub timestamp_ms: u64,
}

#[derive(Debug, Default, Clone)]
pub struct ImaAdpcmEncoderState {
    step_index: [i32; 2],
}

impl ImaAdpcmEncoderState {
    pub fn new() -> Self {
        Self { step_index: [0, 0] }
    }

    fn encode_sample(sample: i16, predictor: &mut i32, step_index: &mut i32) -> u8 {
        let step = IMA_STEP_TABLE[(*step_index).clamp(0, 88) as usize];
        let mut diff = (sample as i32) - *predictor;
        let mut nibble: u8 = 0;
        if diff < 0 {
            nibble = 8;
            diff = -diff;
        }
        let mut vpdiff = step >> 3;
        if diff >= step {
            nibble |= 4;
            diff -= step;
            vpdiff += step;
        }
        let step2 = step >> 1;
        if diff >= step2 {
            nibble |= 2;
            diff -= step2;
            vpdiff += step2;
        }
        let step4 = step >> 2;
        if diff >= step4 {
            nibble |= 1;
            vpdiff += step4;
        }
        if (nibble & 8) != 0 {
            *predictor -= vpdiff;
        } else {
            *predictor += vpdiff;
        }
        *predictor = (*predictor).clamp(-32768, 32767);
        *step_index = (*step_index + IMA_INDEX_TABLE[nibble as usize]).clamp(0, 88);
        nibble
    }

    /// Encodes interleaved PCM16 samples (`channels == 1` or `2`) into IMA-ADPCM payload per `PROTOCOL.md §10.5`.
    pub fn encode_block(&mut self, pcm: &[i16], channels: u8) -> Result<Vec<u8>, String> {
        let mut out = Vec::new();
        self.encode_block_into(pcm, channels, &mut out)?;
        Ok(out)
    }

    /// Reusable-buffer variant of `encode_block` that clears and fills `out`.
    pub fn encode_block_into(
        &mut self,
        pcm: &[i16],
        channels: u8,
        out: &mut Vec<u8>,
    ) -> Result<(), String> {
        out.clear();
        if channels != 1 && channels != 2 {
            return Err("Yalnızca mono (1) veya stereo (2) ses kanalı desteklenir".to_string());
        }
        let ch = channels as usize;
        if pcm.is_empty() || !pcm.len().is_multiple_of(ch) {
            return Err("Geçersiz PCM örnek uzunluğu".to_string());
        }
        let frames = pcm.len() / ch;
        if ch == 1 {
            let mut pred = pcm[0] as i32;
            let mut si = self.step_index[0].clamp(0, 88);
            let nibble_bytes = frames.saturating_sub(1).div_ceil(2);
            out.reserve(4 + nibble_bytes);
            out.extend_from_slice(&pcm[0].to_le_bytes());
            out.push(si as u8);
            out.push(0u8);

            let mut idx = 1usize;
            while idx < frames {
                let lo = Self::encode_sample(pcm[idx], &mut pred, &mut si);
                let hi = if idx + 1 < frames {
                    Self::encode_sample(pcm[idx + 1], &mut pred, &mut si)
                } else {
                    0
                };
                out.push((lo & 0x0F) | ((hi & 0x0F) << 4));
                idx += 2;
            }
            self.step_index[0] = si;
            Ok(())
        } else {
            let mut pred_l = pcm[0] as i32;
            let mut pred_r = pcm[1] as i32;
            let mut si_l = self.step_index[0].clamp(0, 88);
            let mut si_r = self.step_index[1].clamp(0, 88);
            out.reserve(8 + frames.saturating_sub(1));

            out.extend_from_slice(&pcm[0].to_le_bytes());
            out.push(si_l as u8);
            out.push(0u8);

            out.extend_from_slice(&pcm[1].to_le_bytes());
            out.push(si_r as u8);
            out.push(0u8);

            for frame in 1..frames {
                let l_nib = Self::encode_sample(pcm[frame * 2], &mut pred_l, &mut si_l);
                let r_nib = Self::encode_sample(pcm[frame * 2 + 1], &mut pred_r, &mut si_r);
                out.push((l_nib & 0x0F) | ((r_nib & 0x0F) << 4));
            }
            self.step_index[0] = si_l;
            self.step_index[1] = si_r;
            Ok(())
        }
    }
}

fn decode_ima_nibble(nibble: u8, predictor: &mut i32, step_index: &mut i32) -> i16 {
    let step = IMA_STEP_TABLE[(*step_index).clamp(0, 88) as usize];
    let mut vpdiff = step >> 3;
    if (nibble & 4) != 0 {
        vpdiff += step;
    }
    if (nibble & 2) != 0 {
        vpdiff += step >> 1;
    }
    if (nibble & 1) != 0 {
        vpdiff += step >> 2;
    }
    if (nibble & 8) != 0 {
        *predictor -= vpdiff;
    } else {
        *predictor += vpdiff;
    }
    *predictor = (*predictor).clamp(-32768, 32767);
    *step_index = (*step_index + IMA_INDEX_TABLE[(nibble & 0x0F) as usize]).clamp(0, 88);
    *predictor as i16
}

/// Decodes an IMA-ADPCM payload (from `SKAU`) back to interleaved `i16` PCM samples.
pub fn decode_ima_adpcm_block(
    payload: &[u8],
    channels: u8,
    expected_frames: Option<usize>,
) -> Result<Vec<i16>, String> {
    if channels != 1 && channels != 2 {
        return Err("Desteklenmeyen kanal sayısı".to_string());
    }
    if channels == 1 {
        if payload.len() < 4 {
            return Err("IMA-ADPCM mono başlığı eksik".to_string());
        }
        let mut pred = i16::from_le_bytes([payload[0], payload[1]]) as i32;
        let mut si = (payload[2] as i32).clamp(0, 88);
        let max_samples = 1 + (payload.len() - 4) * 2;
        let target_samples = expected_frames.unwrap_or(max_samples).min(max_samples);
        let mut out = Vec::with_capacity(target_samples);
        out.push(pred as i16);
        for &b in &payload[4..] {
            if out.len() >= target_samples {
                break;
            }
            out.push(decode_ima_nibble(b & 0x0F, &mut pred, &mut si));
            if out.len() >= target_samples {
                break;
            }
            out.push(decode_ima_nibble((b >> 4) & 0x0F, &mut pred, &mut si));
        }
        Ok(out)
    } else {
        if payload.len() < 8 {
            return Err("IMA-ADPCM stereo başlığı eksik".to_string());
        }
        let mut pred_l = i16::from_le_bytes([payload[0], payload[1]]) as i32;
        let mut si_l = (payload[2] as i32).clamp(0, 88);
        let mut pred_r = i16::from_le_bytes([payload[4], payload[5]]) as i32;
        let mut si_r = (payload[6] as i32).clamp(0, 88);
        let max_frames = 1 + (payload.len() - 8);
        let target_frames = expected_frames.unwrap_or(max_frames).min(max_frames);
        let mut out = Vec::with_capacity(target_frames * 2);
        out.push(pred_l as i16);
        out.push(pred_r as i16);
        for &b in &payload[8..] {
            if out.len() >= target_frames * 2 {
                break;
            }
            out.push(decode_ima_nibble(b & 0x0F, &mut pred_l, &mut si_l));
            out.push(decode_ima_nibble((b >> 4) & 0x0F, &mut pred_r, &mut si_r));
        }
        Ok(out)
    }
}

/// Encodes a binary `SKAU` audio frame (`16B header + payload`).
pub fn encode_skau_frame(
    codec: u8,
    channels: u8,
    sample_rate: u16,
    timestamp_ms: u64,
    payload: &[u8],
) -> Vec<u8> {
    let mut out = Vec::with_capacity(AUDIO_FRAME_HEADER_LEN + payload.len());
    out.extend_from_slice(AUDIO_FRAME_MAGIC);
    out.push(codec);
    out.push(channels);
    out.extend_from_slice(&sample_rate.to_be_bytes());
    out.extend_from_slice(&timestamp_ms.to_be_bytes());
    out.extend_from_slice(payload);
    out
}

/// Decodes a binary `SKAU` audio frame header and payload slice.
pub fn decode_skau_frame(frame: &[u8]) -> Result<(SkauHeader, &[u8]), String> {
    if frame.len() < AUDIO_FRAME_HEADER_LEN || &frame[0..4] != AUDIO_FRAME_MAGIC {
        return Err("Geçersiz SKAU ses çerçevesi".to_string());
    }
    let codec = frame[4];
    let channels = frame[5];
    let sample_rate = u16::from_be_bytes([frame[6], frame[7]]);
    let mut ts = [0u8; 8];
    ts.copy_from_slice(&frame[8..16]);
    let timestamp_ms = u64::from_be_bytes(ts);
    Ok((
        SkauHeader {
            codec,
            channels,
            sample_rate,
            timestamp_ms,
        },
        &frame[AUDIO_FRAME_HEADER_LEN..],
    ))
}

/// Linearly resamples interleaved stereo `f32` audio from `src_rate` to `dst_rate`, converting to `i16` into `out`.
fn resample_stereo_f32_to_i16_into(
    src: &[f32],
    src_rate: u32,
    dst_rate: u32,
    out: &mut Vec<i16>,
) {
    out.clear();
    if src.is_empty() || src_rate == 0 {
        return;
    }
    let in_frames = src.len() / 2;
    if in_frames == 0 {
        return;
    }
    if src_rate == dst_rate {
        out.reserve(src.len());
        out.extend(
            src.iter()
                .map(|&s| (s.clamp(-1.0, 1.0) * 32767.0).round() as i16),
        );
        return;
    }
    let out_frames = ((in_frames as u64) * (dst_rate as u64) / (src_rate as u64)).max(1) as usize;
    out.reserve(out_frames * 2);
    for i in 0..out_frames {
        let pos = (i as f64) * (src_rate as f64) / (dst_rate as f64);
        let idx0 = (pos.floor() as usize).min(in_frames - 1);
        let idx1 = (idx0 + 1).min(in_frames - 1);
        let frac = (pos - (idx0 as f64)) as f32;
        let l = src[idx0 * 2] * (1.0 - frac) + src[idx1 * 2] * frac;
        let r = src[idx0 * 2 + 1] * (1.0 - frac) + src[idx1 * 2 + 1] * frac;
        out.push((l.clamp(-1.0, 1.0) * 32767.0).round() as i16);
        out.push((r.clamp(-1.0, 1.0) * 32767.0).round() as i16);
    }
}

/// Handle controlling native Windows WASAPI loopback capture (0 CPU / 0 network while disabled).
pub struct WasapiLoopbackController {
    active: Arc<AtomicBool>,
    join_handle: Option<std::thread::JoinHandle<()>>,
}

impl Default for WasapiLoopbackController {
    fn default() -> Self {
        Self::new()
    }
}

impl WasapiLoopbackController {
    pub fn new() -> Self {
        Self {
            active: Arc::new(AtomicBool::new(false)),
            join_handle: None,
        }
    }

    pub fn is_active(&self) -> bool {
        self.active.load(Ordering::Relaxed)
    }

    /// Starts WASAPI loopback capture if not already running, invoking `on_frame` with 20 ms `SKAU` packets
    /// and `on_stopped` if the capture loop terminates unexpectedly (e.g. device removal/error).
    pub fn start<F, S>(&mut self, on_frame: F, on_stopped: S)
    where
        F: Fn(Vec<u8>) + Send + 'static,
        S: Fn() + Send + 'static,
    {
        if self.active.swap(true, Ordering::SeqCst) {
            return;
        }
        if let Some(prev) = self.join_handle.take() {
            let _ = prev.join();
        }
        let flag = Arc::clone(&self.active);
        let handle = std::thread::spawn(move || {
            #[cfg(windows)]
            {
                const BACKOFF_MS: [u64; 4] = [250, 500, 1000, 1500];
                let mut retries = 0usize;
                while flag.load(Ordering::Relaxed) {
                    let mut stream_recovered = false;
                    match run_wasapi_loopback_loop(&flag, &on_frame, &mut stream_recovered) {
                        Ok(()) => break,
                        Err(e) => {
                            if stream_recovered {
                                retries = 0;
                            }
                            if retries < BACKOFF_MS.len() && flag.load(Ordering::Relaxed) {
                                let wait_ms = BACKOFF_MS[retries];
                                retries += 1;
                                let mut slept = 0u64;
                                while slept < wait_ms && flag.load(Ordering::Relaxed) {
                                    std::thread::sleep(Duration::from_millis(50));
                                    slept += 50;
                                }
                                continue;
                            }
                            eprintln!("WASAPI loopback hatası: {e}");
                            break;
                        }
                    }
                }
            }
            #[cfg(not(windows))]
            {
                let _ = on_frame;
                while flag.load(Ordering::Relaxed) {
                    std::thread::sleep(Duration::from_millis(50));
                }
            }
            if flag.swap(false, Ordering::SeqCst) {
                on_stopped();
            }
        });
        self.join_handle = Some(handle);
    }

    /// Stops WASAPI loopback capture immediately and joins the capture thread.
    pub fn stop(&mut self) {
        self.active.store(false, Ordering::SeqCst);
        if let Some(h) = self.join_handle.take() {
            let _ = h.join();
        }
    }
}

impl Drop for WasapiLoopbackController {
    fn drop(&mut self) {
        self.stop();
    }
}

#[cfg(windows)]
fn run_wasapi_loopback_loop<F>(
    active: &AtomicBool,
    on_frame: &F,
    stream_recovered: &mut bool,
) -> Result<(), String>
where
    F: Fn(Vec<u8>),
{
    use windows::Win32::Media::Audio::{
        eConsole, eRender, IAudioCaptureClient, IAudioClient, IMMDeviceEnumerator,
        MMDeviceEnumerator, AUDCLNT_BUFFERFLAGS_SILENT, AUDCLNT_SHAREMODE_SHARED,
        AUDCLNT_STREAMFLAGS_LOOPBACK, WAVEFORMATEX,
    };
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_ALL,
        COINIT_MULTITHREADED,
    };

    struct ComScope(bool);
    impl Drop for ComScope {
        fn drop(&mut self) {
            if self.0 {
                unsafe { CoUninitialize() };
            }
        }
    }

    let hr = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
    let _com = ComScope(hr.is_ok());

    let enumerator: IMMDeviceEnumerator =
        unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL) }
            .map_err(|e| format!("IMMDeviceEnumerator oluşturulamadı: {e}"))?;

    let device = unsafe { enumerator.GetDefaultAudioEndpoint(eRender, eConsole) }
        .map_err(|e| format!("Varsayılan ses çıkışı alınamadı: {e}"))?;

    let audio_client: IAudioClient = unsafe { device.Activate(CLSCTX_ALL, None) }
        .map_err(|e| format!("IAudioClient etkinleştirilemedi: {e}"))?;

    let mix_fmt_ptr = unsafe { audio_client.GetMixFormat() }
        .map_err(|e| format!("GetMixFormat başarısız: {e}"))?;

    struct MixFmtGuard(*mut WAVEFORMATEX);
    impl Drop for MixFmtGuard {
        fn drop(&mut self) {
            if !self.0.is_null() {
                unsafe { CoTaskMemFree(Some(self.0 as *const std::ffi::c_void)) };
            }
        }
    }
    let _fmt_guard = MixFmtGuard(mix_fmt_ptr);

    let fmt = unsafe { std::ptr::read_unaligned(mix_fmt_ptr) };
    let src_channels = fmt.nChannels.max(1) as usize;
    let src_rate = fmt.nSamplesPerSec.max(8000);
    let bits_per_sample = fmt.wBitsPerSample;
    let block_align = fmt.nBlockAlign as usize;
    let format_tag = fmt.wFormatTag;

    let is_float = if format_tag == 3 {
        true
    } else if format_tag == 1 {
        false
    } else if format_tag == 0xFFFE && fmt.cbSize >= 22 {
        // WAVEFORMATEXTENSIBLE SubFormat.Data1 lives at offset 24 (after 18B WAVEFORMATEX + 2B validBits + 4B channelMask)
        let sub_data1 = unsafe {
            let base = (mix_fmt_ptr as *const u8).add(24);
            u32::from_le_bytes([*base, *base.add(1), *base.add(2), *base.add(3)])
        };
        sub_data1 == 3
    } else {
        bits_per_sample == 32
    };

    // 40 ms shared-mode loopback buffer
    unsafe {
        audio_client.Initialize(
            AUDCLNT_SHAREMODE_SHARED,
            AUDCLNT_STREAMFLAGS_LOOPBACK,
            400_000,
            0,
            mix_fmt_ptr,
            None,
        )
    }
    .map_err(|e| format!("WASAPI loopback Initialize hatası: {e}"))?;

    let capture_client: IAudioCaptureClient = unsafe { audio_client.GetService() }
        .map_err(|e| format!("IAudioCaptureClient alınamadı: {e}"))?;

    unsafe { audio_client.Start() }.map_err(|e| format!("WASAPI Start hatası: {e}"))?;

    struct StopClient<'a>(&'a IAudioClient);
    impl Drop for StopClient<'_> {
        fn drop(&mut self) {
            unsafe {
                let _ = self.0.Stop();
            }
        }
    }
    let _stop_guard = StopClient(&audio_client);

    let mut ima_state = ImaAdpcmEncoderState::new();
    let mut pcm_ring: Vec<i16> = Vec::with_capacity(AUDIO_FRAME_SAMPLES_20MS * 4);
    let mut stereo_f32: Vec<f32> = Vec::with_capacity(AUDIO_FRAME_SAMPLES_20MS * 4);
    let mut resampled_i16: Vec<i16> = Vec::with_capacity(AUDIO_FRAME_SAMPLES_20MS * 4);
    let mut adpcm_buf: Vec<u8> = Vec::with_capacity(AUDIO_FRAME_SAMPLES_20MS + 16);
    let mut consecutive_silent = 0u32;
    let started_at = std::time::Instant::now();

    while active.load(Ordering::Relaxed) {
        if !*stream_recovered && started_at.elapsed() >= Duration::from_secs(3) {
            *stream_recovered = true;
        }
        let packet_len = match unsafe { capture_client.GetNextPacketSize() } {
            Ok(n) => n,
            Err(e) => return Err(format!("GetNextPacketSize başarısız: {e}")),
        };
        if packet_len == 0 {
            std::thread::sleep(Duration::from_millis(8));
            continue;
        }

        while active.load(Ordering::Relaxed) {
            let next_sz = match unsafe { capture_client.GetNextPacketSize() } {
                Ok(n) => n,
                Err(e) => return Err(format!("GetNextPacketSize başarısız: {e}")),
            };
            if next_sz == 0 {
                break;
            }
            let mut data_ptr: *mut u8 = std::ptr::null_mut();
            let mut num_frames: u32 = 0;
            let mut flags: u32 = 0;
            if let Err(e) = unsafe {
                capture_client.GetBuffer(&mut data_ptr, &mut num_frames, &mut flags, None, None)
            } {
                return Err(format!("WASAPI GetBuffer başarısız: {e}"));
            }

            let is_silent = (flags & (AUDCLNT_BUFFERFLAGS_SILENT.0 as u32)) != 0;
            if num_frames > 0 {
                *stream_recovered = true;
                if is_silent {
                    consecutive_silent = consecutive_silent.saturating_add(1);
                    if consecutive_silent <= 2 {
                        let silence_frames =
                            ((num_frames as u64) * (AUDIO_SAMPLE_RATE_HZ as u64) / (src_rate as u64))
                                .max(1) as usize;
                        pcm_ring.resize(pcm_ring.len() + silence_frames * 2, 0);
                    } else {
                        pcm_ring.clear();
                    }
                } else {
                    consecutive_silent = 0;
                    let byte_len = (num_frames as usize).saturating_mul(block_align);
                    if !data_ptr.is_null() && byte_len > 0 {
                        let raw = unsafe { std::slice::from_raw_parts(data_ptr, byte_len) };
                        stereo_f32.clear();
                        stereo_f32.reserve((num_frames as usize) * 2);
                        for frame_idx in 0..(num_frames as usize) {
                            let f_off = frame_idx * block_align;
                            let (l, r) =
                                extract_stereo_sample(&raw[f_off..], src_channels, bits_per_sample, is_float);
                            stereo_f32.push(l);
                            stereo_f32.push(r);
                        }
                        resample_stereo_f32_to_i16_into(
                            &stereo_f32,
                            src_rate,
                            AUDIO_SAMPLE_RATE_HZ as u32,
                            &mut resampled_i16,
                        );
                        pcm_ring.extend_from_slice(&resampled_i16);
                    }
                }
            }

            let _ = unsafe { capture_client.ReleaseBuffer(num_frames) };

            let chunk_samples = AUDIO_FRAME_SAMPLES_20MS * 2;
            let mut consumed = 0usize;
            while consumed + chunk_samples <= pcm_ring.len() && active.load(Ordering::Relaxed) {
                let block = &pcm_ring[consumed..consumed + chunk_samples];
                if ima_state
                    .encode_block_into(block, 2, &mut adpcm_buf)
                    .is_ok()
                {
                    let ts = now_epoch_ms().max(0) as u64;
                    let pkt = encode_skau_frame(
                        AUDIO_CODEC_IMA_ADPCM,
                        2,
                        AUDIO_SAMPLE_RATE_HZ,
                        ts,
                        &adpcm_buf,
                    );
                    on_frame(pkt);
                }
                consumed += chunk_samples;
            }
            if consumed > 0 {
                pcm_ring.drain(..consumed);
            }
        }
    }

    Ok(())
}

pub(crate) fn extract_stereo_sample(
    frame_bytes: &[u8],
    channels: usize,
    bits_per_sample: u16,
    is_float: bool,
) -> (f32, f32) {
    let read_ch = |ch_idx: usize| -> f32 {
        let bps = (bits_per_sample / 8) as usize;
        let off = ch_idx * bps;
        if bps == 0 || off + bps > frame_bytes.len() {
            return 0.0;
        }
        if is_float && bits_per_sample == 32 {
            f32::from_le_bytes([
                frame_bytes[off],
                frame_bytes[off + 1],
                frame_bytes[off + 2],
                frame_bytes[off + 3],
            ])
        } else if bits_per_sample == 16 {
            i16::from_le_bytes([frame_bytes[off], frame_bytes[off + 1]]) as f32 / 32768.0
        } else if bits_per_sample == 24 {
            let b0 = frame_bytes[off] as i32;
            let b1 = (frame_bytes[off + 1] as i32) << 8;
            let b2 = ((frame_bytes[off + 2] as i8) as i32) << 16;
            (b0 | b1 | b2) as f32 / 8_388_608.0
        } else if bits_per_sample == 32 {
            i32::from_le_bytes([
                frame_bytes[off],
                frame_bytes[off + 1],
                frame_bytes[off + 2],
                frame_bytes[off + 3],
            ]) as f32
                / 2_147_483_648.0
        } else {
            0.0
        }
    };
    let l = read_ch(0);
    let r = if channels >= 2 { read_ch(1) } else { l };
    (l, r)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ima_adpcm_stereo_and_mono_roundtrip_and_skau_packet_size() {
        let mut enc = ImaAdpcmEncoderState::new();
        // 20 ms stereo @ 48 kHz = 960 frames = 1920 i16 samples
        let mut stereo_pcm = Vec::with_capacity(AUDIO_FRAME_SAMPLES_20MS * 2);
        for i in 0..AUDIO_FRAME_SAMPLES_20MS {
            let phase = (i as f32) * 0.06;
            let l = (phase.sin() * 14_000.0) as i16;
            let r = ((phase * 1.5).cos() * 12_000.0) as i16;
            stereo_pcm.push(l);
            stereo_pcm.push(r);
        }

        let payload = enc.encode_block(&stereo_pcm, 2).expect("encode stereo");
        assert_eq!(payload.len(), 8 + (AUDIO_FRAME_SAMPLES_20MS - 1));
        let frame = encode_skau_frame(AUDIO_CODEC_IMA_ADPCM, 2, 48_000, 1_732_630_000_000, &payload);
        // Fits inside 1200 B WAN UDP MTU without fragmentation (16 + 8 + 959 = 983 B)
        assert_eq!(frame.len(), 983);
        assert!(frame.len() <= 1200);

        let (hdr, raw_payload) = decode_skau_frame(&frame).expect("decode skau");
        assert_eq!(hdr.codec, AUDIO_CODEC_IMA_ADPCM);
        assert_eq!(hdr.channels, 2);
        assert_eq!(hdr.sample_rate, 48_000);
        assert_eq!(hdr.timestamp_ms, 1_732_630_000_000);

        let decoded = decode_ima_adpcm_block(raw_payload, 2, Some(AUDIO_FRAME_SAMPLES_20MS))
            .expect("decode stereo");
        assert_eq!(decoded.len(), stereo_pcm.len());
        assert_eq!(decoded[0], stereo_pcm[0]);
        assert_eq!(decoded[1], stereo_pcm[1]);
        let max_err: i32 = stereo_pcm
            .iter()
            .zip(decoded.iter())
            .map(|(&a, &b)| (a as i32 - b as i32).abs())
            .max()
            .unwrap_or(0);
        let steady_max_err: i32 = stereo_pcm[32..]
            .iter()
            .zip(decoded[32..].iter())
            .map(|(&a, &b)| (a as i32 - b as i32).abs())
            .max()
            .unwrap_or(0);
        let mean_abs_err: f64 = stereo_pcm
            .iter()
            .zip(decoded.iter())
            .map(|(&a, &b)| (a as i32 - b as i32).abs() as f64)
            .sum::<f64>()
            / stereo_pcm.len() as f64;
        assert!(max_err < 5000, "cold-start stereo ADPCM error too high: {max_err}");
        assert!(
            steady_max_err < 1200,
            "steady-state stereo ADPCM error too high: {steady_max_err}"
        );
        assert!(mean_abs_err < 350.0, "mean stereo ADPCM error too high: {mean_abs_err}");

        // Mono roundtrip
        let mut mono_enc = ImaAdpcmEncoderState::new();
        let mono_pcm: Vec<i16> = (0..AUDIO_FRAME_SAMPLES_20MS)
            .map(|i| (((i as f32) * 0.05).sin() * 10_000.0) as i16)
            .collect();
        let mono_payload = mono_enc.encode_block(&mono_pcm, 1).expect("encode mono");
        assert_eq!(mono_payload.len(), 4 + (AUDIO_FRAME_SAMPLES_20MS - 1).div_ceil(2));
        let mono_dec = decode_ima_adpcm_block(&mono_payload, 1, Some(AUDIO_FRAME_SAMPLES_20MS))
            .expect("decode mono");
        assert_eq!(mono_dec.len(), mono_pcm.len());
        assert_eq!(mono_dec[0], mono_pcm[0]);
    }

    #[test]
    fn extract_stereo_sample_supports_24bit_signed_pcm() {
        // Left: +0.5 (~+4194304 = 0x400000 LE), Right: -0.5 (~-4194304 = 0xC00000 LE)
        let bytes = [0x00u8, 0x00, 0x40, 0x00, 0x00, 0xC0];
        let (l, r) = extract_stereo_sample(&bytes, 2, 24, false);
        assert!((l - 0.5).abs() < 1e-5, "unexpected 24-bit +L: {l}");
        assert!((r + 0.5).abs() < 1e-5, "unexpected 24-bit -R: {r}");

        // Min negative 24-bit (-8388608 = 0x800000 LE) and max positive (+8388607 = 0x7FFFFF LE)
        let extreme = [0x00u8, 0x00, 0x80, 0xFF, 0xFF, 0x7F];
        let (l_min, r_max) = extract_stereo_sample(&extreme, 2, 24, false);
        assert!((l_min + 1.0).abs() < 1e-5, "unexpected 24-bit min: {l_min}");
        assert!((r_max - 1.0).abs() < 1e-5, "unexpected 24-bit max: {r_max}");
    }
}
