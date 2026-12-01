// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Henry Chea

use std::io::Read;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use anyhow::{Result, anyhow, bail};
use rusted_snake_core::paths;
use serde_json::Value;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AudioSource {
    pub id: String,
    pub label: String,
}

const LEVIATHAN_RULE: &str = "monitor.alsa.rules = [\n  {\n    matches = [ { device.name = \"~alsa_card.usb-Razer_Razer_Leviathan_V2_X*\" } ]\n    actions = { update-props = { api.alsa.soft-mixer = true } }\n  }\n]\n";

pub fn leviathan_detected() -> Result<bool> {
    Ok(leviathan_card()?.is_some())
}

pub fn leviathan_soft_volume_configured() -> bool {
    soft_volume_config_path()
        .ok()
        .and_then(|path| std::fs::read_to_string(path).ok())
        .is_some_and(|contents| {
            contents.contains("alsa_card.usb-Razer_Razer_Leviathan_V2_X*")
                && contents.contains("api.alsa.soft-mixer = true")
        })
}

pub fn apply_leviathan_soft_volume() -> Result<()> {
    // shortcut: set PCM 1 on demand; add a udev rule if the device resets it after reconnect.
    let (card_name, card_index) =
        leviathan_card()?.ok_or_else(|| anyhow!("Razer Leviathan V2 X is not connected"))?;
    let sink = leviathan_sink(&card_name)?
        .ok_or_else(|| anyhow!("Razer Leviathan V2 X has no active playback profile"))?;
    ensure_pcm1_control(card_index)?;

    install_leviathan_rule()?;
    run_pactl(&["set-sink-volume".into(), sink, "10%".into()])?;
    let restart = Command::new("systemctl")
        .args(["--user", "restart", "wireplumber"])
        .output()
        .map_err(|error| anyhow!("could not restart WirePlumber: {error}"))?;
    if !restart.status.success() {
        bail!(
            "could not restart WirePlumber: {}",
            String::from_utf8_lossy(&restart.stderr).trim()
        );
    }

    // Keep the sink low across the restart, raise the hardware control, then
    // leave the speaker at normal full volume.
    let sink = wait_for_leviathan_sink(&card_name)?;
    run_pactl(&["set-sink-volume".into(), sink.clone(), "10%".into()])?;
    set_pcm1_max(card_index)?;
    run_pactl(&["set-sink-volume".into(), sink, "100%".into()])?;
    Ok(())
}

fn alsa_mixer(card: u32) -> Result<alsa::mixer::Mixer> {
    alsa::mixer::Mixer::new(&format!("hw:{card}"), false)
        .map_err(|error| anyhow!("could not open the Leviathan ALSA mixer: {error}"))
}

fn pcm1_control<'a>(mixer: &'a alsa::mixer::Mixer) -> Result<alsa::mixer::Selem<'a>> {
    // The Leviathan exposes two controls named PCM; the speaker level is PCM 1.
    // Never fall back to PCM index 0.
    let control = mixer
        .find_selem(&alsa::mixer::SelemId::new("PCM", 1))
        .ok_or_else(|| anyhow!("the kernel did not expose the Leviathan PCM 1 mixer control"))?;
    if !control.has_playback_volume() {
        bail!("the Leviathan PCM 1 mixer control has no playback volume");
    }
    Ok(control)
}

fn ensure_pcm1_control(card: u32) -> Result<()> {
    let mixer = alsa_mixer(card)?;
    pcm1_control(&mixer).map(|_| ())
}

fn set_pcm1_max(card: u32) -> Result<()> {
    let mixer = alsa_mixer(card)?;
    let control = pcm1_control(&mixer)?;
    let (_, max) = control.get_playback_volume_range();
    control
        .set_playback_volume_all(max)
        .map_err(|error| anyhow!("could not set the Leviathan PCM 1 volume: {error}"))
}

fn leviathan_card() -> Result<Option<(String, u32)>> {
    let cards = pactl_list("cards")?;
    let card = cards
        .as_array()
        .ok_or_else(|| anyhow!("pactl returned an invalid card list"))?
        .iter()
        .find(|card| is_leviathan_card(card));
    let Some(card) = card else {
        return Ok(None);
    };
    let card_name = card["name"]
        .as_str()
        .ok_or_else(|| anyhow!("Leviathan card has no name"))?
        .to_string();
    let card_number = card["properties"]["api.alsa.card"]
        .as_str()
        .and_then(|number| number.parse::<u32>().ok())
        .ok_or_else(|| anyhow!("could not read the Leviathan ALSA card number"))?;
    Ok(Some((card_name, card_number)))
}

fn is_leviathan_card(card: &Value) -> bool {
    let properties = &card["properties"];
    is_usb_id(properties["device.vendor.id"].as_str(), "1532")
        && is_usb_id(properties["device.product.id"].as_str(), "054a")
}

fn is_usb_id(value: Option<&str>, expected: &str) -> bool {
    value.is_some_and(|value| {
        value
            .trim_start_matches("0x")
            .eq_ignore_ascii_case(expected)
    })
}

fn leviathan_sink(card_name: &str) -> Result<Option<String>> {
    let sinks = pactl_list("sinks")?;
    Ok(sinks
        .as_array()
        .ok_or_else(|| anyhow!("pactl returned an invalid sink list"))?
        .iter()
        .find(|sink| sink["properties"]["device.name"] == card_name)
        .and_then(|sink| sink["name"].as_str())
        .map(str::to_string))
}

/// WirePlumber needs a moment to bring the sink back after a restart.
fn wait_for_leviathan_sink(card_name: &str) -> Result<String> {
    const RETRY: Duration = Duration::from_millis(250);
    const TIMEOUT: Duration = Duration::from_secs(10);
    let deadline = Instant::now() + TIMEOUT;
    loop {
        let failure = match leviathan_sink(card_name) {
            Ok(Some(sink)) => return Ok(sink),
            Ok(None) => "the Leviathan sink is not listed".to_string(),
            Err(error) => error.to_string(),
        };
        if Instant::now() >= deadline {
            bail!(
                "Razer Leviathan V2 X output did not return within {}s: {failure}",
                TIMEOUT.as_secs()
            );
        }
        thread::sleep(RETRY);
    }
}

fn install_leviathan_rule() -> Result<()> {
    let path = soft_volume_config_path()?;
    match std::fs::read_to_string(&path) {
        Ok(contents)
            if contents.contains("alsa_card.usb-Razer_Razer_Leviathan_V2_X*")
                && contents.contains("api.alsa.soft-mixer = true") =>
        {
            Ok(())
        }
        Ok(_) => bail!("{} already exists and was not changed", path.display()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            paths::write_atomic(&path, LEVIATHAN_RULE)?;
            Ok(())
        }
        Err(error) => Err(error.into()),
    }
}

fn soft_volume_config_path() -> Result<PathBuf> {
    let config = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))
        .ok_or_else(|| anyhow!("could not find the user config directory"))?;
    Ok(config.join("wireplumber/wireplumber.conf.d/51-razer-leviathan-soft-volume.conf"))
}

fn pactl_list(kind: &str) -> Result<Value> {
    let output = Command::new("pactl")
        .args(["--format=json", "list", kind])
        .output()
        .map_err(|error| anyhow!("could not run pactl: {error}"))?;
    if !output.status.success() {
        bail!(
            "pactl list {kind} failed: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        );
    }
    Ok(serde_json::from_slice(&output.stdout)?)
}

fn run_pactl(args: &[String]) -> Result<()> {
    let output = Command::new("pactl")
        .args(args)
        .output()
        .map_err(|error| anyhow!("could not run pactl: {error}"))?;
    if !output.status.success() {
        bail!(
            "pactl failed: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        );
    }
    Ok(())
}

/// Sources offered by PipeWire/PulseAudio, including monitor sources for what is playing.
pub fn sources() -> Vec<AudioSource> {
    let output = match Command::new("pactl").args(["list", "sources"]).output() {
        Ok(output) if output.status.success() => {
            String::from_utf8_lossy(&output.stdout).to_string()
        }
        _ => return Vec::new(),
    };
    let mut sources = Vec::new();
    let mut name: Option<String> = None;
    let mut description: Option<String> = None;
    for line in output.lines().map(str::trim) {
        if let Some(value) = line.strip_prefix("Name:") {
            name = Some(value.trim().to_string());
        } else if let Some(value) = line.strip_prefix("Description:") {
            description = Some(value.trim().to_string());
        } else if line.is_empty()
            && let (Some(id), Some(label)) = (name.take(), description.take())
        {
            sources.push(AudioSource { id, label });
        }
    }
    if let (Some(id), Some(label)) = (name.take(), description.take()) {
        sources.push(AudioSource { id, label });
    }
    sources.sort_by(|a, b| a.label.cmp(&b.label));
    sources
}

/// The monitor source for what is playing on the default output.
pub fn default_monitor() -> Option<String> {
    let output = Command::new("pactl")
        .args(["get-default-sink"])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let sink = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if sink.is_empty() {
        None
    } else {
        Some(format!("{sink}.monitor"))
    }
}

pub struct LevelMeter {
    level: Arc<AtomicU32>,
    stop: Arc<AtomicBool>,
    child: Arc<Mutex<Option<std::process::Child>>>,
    thread: Option<thread::JoinHandle<()>>,
    error: Arc<Mutex<Option<String>>>,
}

impl LevelMeter {
    pub fn start(source: Option<String>, gain: f32) -> Self {
        let level = Arc::new(AtomicU32::new(0f32.to_bits()));
        let stop = Arc::new(AtomicBool::new(false));
        let child = Arc::new(Mutex::new(None));
        let error = Arc::new(Mutex::new(None));
        let thread = {
            let level = level.clone();
            let stop = stop.clone();
            let child = child.clone();
            let error = error.clone();
            thread::spawn(move || {
                while !stop.load(Ordering::Relaxed) {
                    let mut command = Command::new("parec");
                    command.args([
                        "--format=float32le",
                        "--rate=44100",
                        "--channels=1",
                        "--latency-msec=20",
                        "--raw",
                    ]);
                    if let Some(source) = source.as_deref().filter(|source| !source.is_empty()) {
                        command.arg(format!("--device={source}"));
                    }
                    command.stdout(Stdio::piped()).stderr(Stdio::null());
                    let mut process = match command.spawn() {
                        Ok(process) => process,
                        Err(spawn_error) => {
                            *error_lock(&error) = Some(match spawn_error.kind() {
                                std::io::ErrorKind::NotFound => {
                                    "parec is not installed. Install pulseaudio-utils or pipewire-pulse.".into()
                                }
                                _ => format!("cannot start parec: {spawn_error}"),
                            });
                            wait_stopped(&stop, Duration::from_secs(2));
                            continue;
                        }
                    };
                    let stdout = process.stdout.take();
                    *child.lock().unwrap() = Some(process);
                    *error_lock(&error) = None;
                    if let Some(mut stdout) = stdout {
                        let mut buffer = [0u8; 4096];
                        let mut smoothed = 0f32;
                        loop {
                            if stop.load(Ordering::Relaxed) {
                                break;
                            }
                            match stdout.read(&mut buffer) {
                                Ok(0) => break,
                                Ok(read) => {
                                    let samples = buffer[..read].chunks_exact(4).map(|chunk| {
                                        f32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]])
                                    });
                                    let mut sum = 0f32;
                                    let mut count = 0usize;
                                    for sample in samples {
                                        sum += sample * sample;
                                        count += 1;
                                    }
                                    if count > 0 {
                                        let rms = (sum / count as f32).sqrt();
                                        let target = (rms * gain * 6.0).clamp(0.0, 1.0);
                                        smoothed = smoothed * 0.62 + target * 0.38;
                                        level.store(smoothed.to_bits(), Ordering::Relaxed);
                                    }
                                }
                                Err(error) if error.kind() == std::io::ErrorKind::Interrupted => {
                                    continue;
                                }
                                Err(_) => break,
                            }
                        }
                    }
                    if !stop.load(Ordering::Relaxed) {
                        *error_lock(&error) =
                            Some("Audio capture stopped. Check the selected source.".into());
                    }
                    if let Some(mut process) = child.lock().unwrap().take() {
                        let _ = process.kill();
                        let _ = process.wait();
                    }
                    level.store(0f32.to_bits(), Ordering::Relaxed);
                    if !stop.load(Ordering::Relaxed) {
                        wait_stopped(&stop, Duration::from_millis(700));
                    }
                }
            })
        };
        Self {
            level,
            stop,
            child,
            thread: Some(thread),
            error,
        }
    }

    pub fn level(&self) -> f32 {
        f32::from_bits(self.level.load(Ordering::Relaxed))
    }

    pub fn error(&self) -> Option<String> {
        self.error.lock().unwrap().clone()
    }
}

impl Drop for LevelMeter {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(mut child) = self.child.lock().unwrap().take() {
            let _ = child.kill();
            let _ = child.wait();
        }
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

fn error_lock(lock: &Mutex<Option<String>>) -> std::sync::MutexGuard<'_, Option<String>> {
    lock.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn wait_stopped(stop: &AtomicBool, total: Duration) {
    let step = Duration::from_millis(50);
    let mut waited = Duration::ZERO;
    while waited < total && !stop.load(Ordering::Relaxed) {
        thread::sleep(step);
        waited += step;
    }
}
