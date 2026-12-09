// Rendering: HLAE + CS2 record the clips, ffmpeg builds the video.
pub mod crash;
pub mod display;
pub mod ffmpeg;
pub mod hlae;
pub mod host;
pub mod music;
pub mod overlay;
pub mod pov;
pub mod preflight;
pub mod render;
pub mod reshade;
pub mod sky;
pub mod toast;

/// Resources of the installed app sit next to the exe (parser, pov, sky); without them we use the source tree
pub fn init_resources() {
    let Some(dir) = std::env::current_exe().ok().and_then(|e| e.parent().map(|p| p.to_path_buf())) else { return };
    if dir.join("parser").exists() {
        render::set_parser_dir(dir.join("parser"));
    }
    if dir.join("pov").exists() {
        pov::set_pov_dir(dir.join("pov"));
    }
    if dir.join("sky").exists() {
        sky::set_sky_dir(dir.join("sky"));
    }
}
