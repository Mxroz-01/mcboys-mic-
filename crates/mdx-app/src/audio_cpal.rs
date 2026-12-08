use std::path::Path;
use std::sync::{Arc, Mutex};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{SampleFormat, Stream, StreamConfig};
use ringbuf::traits::{Consumer, Observer, Producer, Split};
use ringbuf::HeapRb;
use mdx_dsp::{AudioDspEngine, DspConfig, TelemetrySnapshot};

#[derive(Clone, Debug)]
pub struct AudioDeviceItem {
    pub name: String,
    pub is_vb_cable: bool,
    pub is_preferred_vb_cable: bool,
    pub is_vb_16ch: bool,
}

pub fn is_vb_name(name: &str) -> bool {
    let l = name.to_ascii_lowercase();
    l.contains("cable") || l.contains("vb-audio")
}

pub fn is_vb_16ch(name: &str) -> bool {
    let l = name.to_ascii_lowercase();
    l.contains("16ch") || l.contains("16 ch")
}

pub fn is_primary_vb_input(name: &str) -> bool {
    let l = name.to_ascii_lowercase();
    l.contains("cable input") && !is_vb_16ch(name)
}

pub struct AudioController {
    pub shared_dsp: Arc<Mutex<AudioDspEngine>>,
    input_stream: Option<Stream>,
    output_stream: Option<Stream>,
    pub is_live: bool,
    pub output_sample_rate: u32,
    pub last_error: Option<String>,
}

impl AudioController {
    pub fn new(initial_config: DspConfig) -> Self {
        let mut engine = AudioDspEngine::default();
        engine.config = initial_config;
        Self {
            shared_dsp: Arc::new(Mutex::new(engine)),
            input_stream: None,
            output_stream: None,
            is_live: false,
            output_sample_rate: 48000,
            last_error: None,
        }
    }

    pub fn enumerate_devices() -> (Vec<AudioDeviceItem>, Vec<AudioDeviceItem>, bool) {
        let host = cpal::default_host();
        let mut inputs = Vec::new();
        let mut outputs = Vec::new();
        let mut has_vb = false;

        if let Ok(devs) = host.input_devices() {
            for d in devs {
                let name = d.name().unwrap_or_else(|_| "Unknown Mic".to_string());
                let vb = is_vb_name(&name);
                if vb {
                    has_vb = true;
                }
                inputs.push(AudioDeviceItem {
                    name,
                    is_vb_cable: vb,
                    is_preferred_vb_cable: false,
                    is_vb_16ch: false,
                });
            }
        }

        if let Ok(devs) = host.output_devices() {
            for d in devs {
                let name = d.name().unwrap_or_else(|_| "Unknown Output".to_string());
                let vb = is_vb_name(&name);
                let pref = is_primary_vb_input(&name);
                let is16 = is_vb_16ch(&name);
                if vb {
                    has_vb = true;
                }
                outputs.push(AudioDeviceItem {
                    name,
                    is_vb_cable: vb,
                    is_preferred_vb_cable: pref,
                    is_vb_16ch: is16,
                });
            }
        }

        (inputs, outputs, has_vb)
    }

    pub fn start(&mut self, input_name: Option<&str>, output_name: Option<&str>) -> bool {
        self.stop();
        self.last_error = None;

        let host = cpal::default_host();

        let in_dev = match input_name {
            Some(target) => host
                .input_devices()
                .ok()
                .and_then(|mut it| it.find(|d| d.name().ok().as_deref() == Some(target)))
                .or_else(|| host.default_input_device()),
            None => host.default_input_device(),
        };

        let out_dev = match output_name {
            Some(target) => host
                .output_devices()
                .ok()
                .and_then(|mut it| it.find(|d| d.name().ok().as_deref() == Some(target)))
                .or_else(|| host.default_output_device()),
            None => host.default_output_device(),
        };

        let (Some(in_dev), Some(out_dev)) = (in_dev, out_dev) else {
            self.last_error = Some("No audio input/output device available.".to_string());
            return false;
        };

        let in_supported = match in_dev.default_input_config() {
            Ok(c) => c,
            Err(e) => {
                self.last_error = Some(format!("Mic config error: {e}"));
                return false;
            }
        };

        let out_supported = match out_dev.default_output_config() {
            Ok(c) => c,
            Err(e) => {
                self.last_error = Some(format!("Output config error: {e}"));
                return false;
            }
        };

        let in_sr = in_supported.sample_rate().0;
        let out_sr = out_supported.sample_rate().0;
        let in_ch = in_supported.channels() as usize;
        let out_ch = out_supported.channels() as usize;
        self.output_sample_rate = out_sr;

        if let Ok(mut dsp) = self.shared_dsp.lock() {
            dsp.configure(in_sr);
        }

        // Low-latency ring buffer (~85ms capacity, clamped ~35ms target fill)
        let rb = HeapRb::<f32>::new((in_sr as usize).max(8192));
        let (mut prod, mut cons) = rb.split();
        let max_buffered = ((in_sr as usize) * 35 / 1000).max(256);

        let in_cfg: StreamConfig = in_supported.clone().into();
        let out_cfg: StreamConfig = out_supported.clone().into();

        let dsp_in = Arc::clone(&self.shared_dsp);
        let mut mono_scratch = Vec::<f32>::with_capacity(2048);

        let err_in = |e: cpal::StreamError| {
            eprintln!("Input stream error: {e}");
        };
        let err_out = |e: cpal::StreamError| {
            eprintln!("Output stream error: {e}");
        };

        let in_stream = match in_supported.sample_format() {
            SampleFormat::F32 => in_dev.build_input_stream(
                &in_cfg,
                move |data: &[f32], _| {
                    let frames = data.len() / in_ch.max(1);
                    mono_scratch.resize(frames, 0.0);
                    for f in 0..frames {
                        let mut sum = 0.0f32;
                        for c in 0..in_ch {
                            sum += data[f * in_ch + c];
                        }
                        mono_scratch[f] = sum / in_ch.max(1) as f32;
                    }
                    if let Ok(mut dsp) = dsp_in.try_lock() {
                        dsp.process_in_place(&mut mono_scratch);
                    }
                    for &s in &mono_scratch {
                        let _ = prod.try_push(s);
                    }
                },
                err_in,
                None,
            ),
            SampleFormat::I16 => in_dev.build_input_stream(
                &in_cfg,
                move |data: &[i16], _| {
                    let frames = data.len() / in_ch.max(1);
                    mono_scratch.resize(frames, 0.0);
                    for f in 0..frames {
                        let mut sum = 0.0f32;
                        for c in 0..in_ch {
                            sum += data[f * in_ch + c] as f32 / 32768.0;
                        }
                        mono_scratch[f] = sum / in_ch.max(1) as f32;
                    }
                    if let Ok(mut dsp) = dsp_in.try_lock() {
                        dsp.process_in_place(&mut mono_scratch);
                    }
                    for &s in &mono_scratch {
                        let _ = prod.try_push(s);
                    }
                },
                err_in,
                None,
            ),
            _ => {
                self.last_error = Some("Unsupported microphone sample format.".to_string());
                return false;
            }
        };

        let in_stream = match in_stream {
            Ok(s) => s,
            Err(e) => {
                self.last_error = Some(format!("Mic open failed: {e}"));
                return false;
            }
        };

        // Linear resampler state for output callback when in_sr != out_sr
        let ratio = in_sr as f64 / out_sr as f64;
        let mut frac_pos = 0.0f64;
        let mut last_s = 0.0f32;
        let mut curr_s = 0.0f32;

        let out_stream = match out_supported.sample_format() {
            SampleFormat::F32 => out_dev.build_output_stream(
                &out_cfg,
                move |data: &mut [f32], _| {
                    // Trim excess buffered samples to keep latency ultra-low
                    let occ = cons.occupied_len();
                    if occ > max_buffered {
                        cons.skip(occ - max_buffered);
                    }
                    for frame in data.chunks_exact_mut(out_ch.max(1)) {
                        let out_s = if in_sr == out_sr {
                            cons.try_pop().unwrap_or(0.0)
                        } else {
                            while frac_pos >= 1.0 {
                                last_s = curr_s;
                                curr_s = cons.try_pop().unwrap_or(0.0);
                                frac_pos -= 1.0;
                            }
                            let interp = last_s + (curr_s - last_s) * frac_pos as f32;
                            frac_pos += ratio;
                            interp
                        };
                        for ch in frame.iter_mut() {
                            *ch = out_s;
                        }
                    }
                },
                err_out,
                None,
            ),
            SampleFormat::I16 => out_dev.build_output_stream(
                &out_cfg,
                move |data: &mut [i16], _| {
                    let occ = cons.occupied_len();
                    if occ > max_buffered {
                        cons.skip(occ - max_buffered);
                    }
                    for frame in data.chunks_exact_mut(out_ch.max(1)) {
                        let out_s = if in_sr == out_sr {
                            cons.try_pop().unwrap_or(0.0)
                        } else {
                            while frac_pos >= 1.0 {
                                last_s = curr_s;
                                curr_s = cons.try_pop().unwrap_or(0.0);
                                frac_pos -= 1.0;
                            }
                            let interp = last_s + (curr_s - last_s) * frac_pos as f32;
                            frac_pos += ratio;
                            interp
                        };
                        let pcm = (out_s.clamp(-1.0, 1.0) * 32767.0) as i16;
                        for ch in frame.iter_mut() {
                            *ch = pcm;
                        }
                    }
                },
                err_out,
                None,
            ),
            _ => {
                self.last_error = Some("Unsupported output sample format.".to_string());
                return false;
            }
        };

        let out_stream = match out_stream {
            Ok(s) => s,
            Err(e) => {
                self.last_error = Some(format!("Output open failed: {e}"));
                return false;
            }
        };

        if let Err(e) = out_stream.play() {
            self.last_error = Some(format!("Output play failed: {e}"));
            return false;
        }
        if let Err(e) = in_stream.play() {
            self.last_error = Some(format!("Mic capture failed: {e}"));
            return false;
        }

        self.input_stream = Some(in_stream);
        self.output_stream = Some(out_stream);
        self.is_live = true;
        true
    }

    pub fn stop(&mut self) {
        self.input_stream = None;
        self.output_stream = None;
        self.is_live = false;
        if let Ok(mut dsp) = self.shared_dsp.lock() {
            dsp.soundboard.stop_all();
        }
    }

    pub fn sync_config(&self, cfg: &DspConfig, sb_master_vol: f32) {
        if let Ok(mut dsp) = self.shared_dsp.lock() {
            dsp.config = cfg.clone();
            dsp.soundboard.master_volume = sb_master_vol;
        }
    }

    pub fn play_or_toggle_clip(&mut self, id: &str, path: &Path, volume: f32) {
        let already = self
            .shared_dsp
            .lock()
            .map(|d| d.soundboard.is_playing(id))
            .unwrap_or(false);
        if already {
            if let Ok(mut d) = self.shared_dsp.lock() {
                d.soundboard.stop_clip(id);
            }
            return;
        }

        match mdx_dsp::soundboard::decode_audio_to_mono(path) {
            Ok((samples, clip_sr)) => {
                if let Ok(mut d) = self.shared_dsp.lock() {
                    let out_sr = self.output_sample_rate;
                    d.soundboard.play_decoded(id.to_string(), samples, clip_sr, out_sr, volume);
                }
            }
            Err(e) => {
                self.last_error = Some(e);
            }
        }
    }

    pub fn stop_all_sounds(&self) {
        if let Ok(mut d) = self.shared_dsp.lock() {
            d.soundboard.stop_all();
        }
    }

    pub fn take_telemetry(&self) -> TelemetrySnapshot {
        if let Ok(mut d) = self.shared_dsp.lock() {
            d.take_telemetry()
        } else {
            TelemetrySnapshot::default()
        }
    }
}
