# MIC DESTRUCTION X — Rust Cross-Platform Edition (PC & Android)

Full Rust rewrite matching the C# **MIC DESTRUCTION X** feature set across **Windows / Linux / macOS** (`cpal` + `eframe`/`egui`) and **Android** (`android-activity` `NativeActivity` + `cpal` AAudio/Oboe + Gradle APK shell).

## Workspace Layout

- `crates/mdx-dsp`: Pure Rust real-time audio DSP engine (`no_std`-friendly math, zero UI dependencies):
  - **Destruction Mode** (`9` FX + `PowerBoost` + `WordClarity` + safety limiter + `7` presets + `Random Chaos`)
  - **Clear Destruction / Vocal Obliterator** (`VocalObliteratorDspChain`: `75 Hz` HPF, 3-stage presence shelf + `2.8 kHz` consonant boost, aggressive saturation + octave sub-bass, noise gate, safety limiter, `5` presets)
  - **Nuclear Mic Mode** (VAD, Extreme Auto Gain, Compressor with attack/release, Vocal Presence EQ, Monster Pitch Shift, Smart Limiter, `5` presets)
  - **Bypass Mode**
  - **Soundboard** (Symphonia MP3/WAV/AAC/OGG/FLAC decoder -> mono resampled mix directly into mic output)
  - **32-Band FFT + Waveform Analyzer**
- `crates/mdx-app`: Cross-platform responsive `eframe`/`egui` desktop & mobile UI, audio host (`cpal`), JSON settings persistence, soundboard loader, and `android_main` entry point.
- `android/`: Android Gradle wrapper project (`com.mcboys.micdestructionx`) loading `libmdx_app.so` via `NativeActivity` with runtime `RECORD_AUDIO` and `READ_MEDIA_AUDIO` permissions.

## Build & Run on PC (Windows / Linux / macOS)

```powershell
cd MicDestructionX-Rust
cargo build --release
.\target\release\mic-destruction-x.exe
```

## Build Android APK

Prerequisites (not pre-installed in the default Windows SDK without NDK):

1. Install Android NDK (via Android Studio SDK Manager -> NDK Side by side) and `cargo-ndk`:
   ```powershell
   rustup target add aarch64-linux-android armv7-linux-androideabi
   cargo install cargo-ndk
   ```
2. Compile `mdx-app` into `android/app/src/main/jniLibs`:
   ```powershell
   cargo ndk -t arm64-v8a -t armeabi-v7a -o android/app/src/main/jniLibs build --release -p mdx-app
   ```
3. Build the APK with Gradle:
   ```powershell
   cd android
   gradle assembleRelease
   ```
   Output APK: `android/app/build/outputs/apk/release/app-release-unsigned.apk` (or `assembleDebug` for debug testing).

## Windows Installer for Original .NET Edition

Run `MicDestructionX-Setup.exe` in the repository root to launch the standalone setup wizard (`Installer/`), which installs `MCBoysMic.exe`, optional Desktop/Start Menu shortcuts, Windows startup registration, uninstall entry in Apps & Features, and optional VB-Audio Virtual Cable setup.
