// Where ffmpeg comes from: path in HLAE\ffmpeg\ffmpeg.ini → HLAE\ffmpeg\bin → our own copy in
// %LOCALAPPDATA%\clipforge\ffmpeg → the installed HLAE's ffmpeg. Downloading happens as part of the render.
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn hlae_dir(hlae: &str) -> Option<PathBuf> {
    Path::new(hlae).parent().map(Path::to_path_buf)
}

fn from_ini(dir: &Path) -> Option<PathBuf> {
    let ini = fs::read_to_string(dir.join("ffmpeg").join("ffmpeg.ini")).ok()?;
    let p = ini.lines().find_map(|l| l.trim().strip_prefix("Path=").map(|v| PathBuf::from(v.trim())))?;
    p.exists().then_some(p)
}

fn hlae_bin(dir: &Path) -> Option<PathBuf> {
    let p = dir.join("ffmpeg").join("bin").join("ffmpeg.exe");
    p.exists().then_some(p)
}

fn own() -> Option<PathBuf> {
    let base = std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
    let p = base.join("clipforge").join("ffmpeg").join("ffmpeg.exe");
    p.exists().then_some(p)
}

fn installed() -> Option<PathBuf> {
    [r"C:\Program Files (x86)\HLAE", r"C:\Program Files\HLAE"].iter().find_map(|d| hlae_bin(Path::new(d)))
}

pub fn find(hlae: &str) -> Option<PathBuf> {
    let dir = hlae_dir(hlae);
    dir.as_deref().and_then(hlae_bin).or_else(|| dir.as_deref().and_then(from_ini)).or_else(own).or_else(installed)
}

pub const GPU_ENCODERS: [&str; 3] = ["h264_nvenc", "h264_amf", "h264_qsv"];

pub fn gpu_name(enc: &str) -> &'static str {
    match enc {
        "h264_nvenc" => "NVIDIA NVENC",
        "h264_amf" => "AMD AMF",
        "h264_qsv" => "Intel Quick Sync",
        _ => "GPU",
    }
}

/// Video codec args; q is the target quality on the crf scale (lower is better)
pub fn codec_args(enc: Option<&str>, q: u32) -> Vec<String> {
    let q = q.to_string();
    let a: Vec<&str> = match enc {
        Some("h264_nvenc") => vec!["-c:v", "h264_nvenc", "-preset", "p5", "-tune", "hq", "-rc", "vbr", "-cq", &q, "-b:v", "0", "-pix_fmt", "yuv420p"],
        Some("h264_amf") => vec!["-c:v", "h264_amf", "-quality", "quality", "-rc", "cqp", "-qp_i", &q, "-qp_p", &q, "-pix_fmt", "yuv420p"],
        Some("h264_qsv") => vec!["-c:v", "h264_qsv", "-preset", "slow", "-global_quality", &q, "-pix_fmt", "nv12"],
        _ => vec!["-c:v", "libx264", "-crf", &q, "-pix_fmt", "yuv420p"],
    };
    a.into_iter().map(String::from).collect()
}

/// First hardware encoder that actually encodes a couple of frames (being listed by ffmpeg isn't enough)
pub fn detect_gpu_encoder(hlae: &str) -> Option<String> {
    let ff = find(hlae)?;
    GPU_ENCODERS
        .iter()
        .find(|enc| {
            let mut cmd = Command::new(&ff);
            cmd.args(["-hide_banner", "-loglevel", "error", "-f", "lavfi", "-i", "color=black:s=256x256:d=0.2"])
                .args(codec_args(Some(enc), 23))
                .args(["-f", "null", "-"]);
            crate::util::no_window(&mut cmd);
            cmd.output().map(|o| o.status.success()).unwrap_or(false)
        })
        .map(|e| e.to_string())
}
