// Starry sky for the night intro (Night preset): the real CS2 skybox, not something composited over the video.
// HLAE swaps the sky material with mirv_sky material; the material itself (.vmat_c + .vtex_c) goes to
// game\csgo\materials\clipforge, which CS2 reads directly (HLAE in Program Files isn't writable
// without admin rights).
// With Workshop Tools the sky is built for each intro (moon where the camera looks), without them
// a prebuilt sky from the app resources is used.
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;

use crate::rec::render::no_window;

static SKY_DIR: OnceLock<PathBuf> = OnceLock::new();

// sky folder next to the installed exe; without it, res/sky from source
pub fn set_sky_dir(dir: PathBuf) {
    let _ = SKY_DIR.set(dir);
}

fn bundled() -> PathBuf {
    SKY_DIR.get().filter(|d| d.exists()).cloned()
        .unwrap_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("../res/sky"))
}

pub const SKY_MATERIAL: &str = "materials/clipforge/night_sky.vmat_c";

const VMAT: &str = "// clipforge: starry sky for the night intro (mirv_sky material)
Layer0
{
\tshader \"sky.vfx\"
\tF_TEXTURE_FORMAT2 3
\tg_flBrightnessExposureBias \"0.000\"
\tg_flRenderOnlyExposureBias \"0.000\"
\tg_vTint \"[1.000000 1.000000 1.000000 0.000000]\"
\tSkyTexture \"materials/clipforge/night_sky.png\"
}
";

// compiled sky files from `from` (vmat_c and the newest texture) into the game folder
fn copy_sky(from: &Path, dst: &Path) -> Result<(), String> {
    fs::create_dir_all(dst).map_err(|e| e.to_string())?;
    let tex = fs::read_dir(from).map_err(|e| e.to_string())?.flatten().map(|e| e.path())
        .filter(|p| p.file_name().is_some_and(|n| { let n = n.to_string_lossy(); n.starts_with("night_sky_png_") && n.ends_with(".vtex_c") }))
        .max_by_key(|p| fs::metadata(p).and_then(|m| m.modified()).ok())
        .ok_or(t!("no sky texture"))?;
    // old sky textures (the name changes with every build) get removed
    if let Ok(rd) = fs::read_dir(dst) {
        for e in rd.flatten() {
            if e.file_name().to_string_lossy().starts_with("night_sky_png_") { let _ = fs::remove_file(e.path()); }
        }
    }
    fs::copy(from.join("night_sky.vmat_c"), dst.join("night_sky.vmat_c")).map_err(|e| e.to_string())?;
    fs::copy(&tex, dst.join(tex.file_name().unwrap_or_default())).map_err(|e| e.to_string())?;
    Ok(())
}

// Installs the sky. png is a 2:1 panorama with the moon placed for this intro .
// Returns true if the sky was built from it (Workshop Tools present), false if the prebuilt one was used.
pub fn install_sky(cs2: String, png: Option<String>) -> Result<bool, String> {
    let game = Path::new(&cs2).ancestors().nth(3).ok_or(t!("invalid cs2.exe path"))?.to_path_buf();
    let root = game.parent().ok_or(t!("invalid CS2 path"))?.to_path_buf();
    let dst = game.join("csgo").join("materials").join("clipforge");
    let rc = game.join("bin").join("win64").join("resourcecompiler.exe");
    if let (true, Some(png)) = (rc.exists(), png.filter(|p| Path::new(p).exists())) {
        let content = root.join("content").join("csgo_addons").join("clipforge_sky").join("materials").join("clipforge");
        let out = game.join("csgo_addons").join("clipforge_sky").join("materials").join("clipforge");
        fs::create_dir_all(&content).map_err(|e| e.to_string())?;
        fs::create_dir_all(&out).map_err(|e| e.to_string())?;
        fs::copy(&png, content.join("night_sky.png")).map_err(|e| e.to_string())?;
        fs::write(content.join("night_sky.vmat"), VMAT).map_err(|e| e.to_string())?;
        let mut cmd = Command::new(&rc);
        cmd.args(["-f", "-i"]).arg(content.join("night_sky.vmat")).current_dir(rc.parent().unwrap_or(&game));
        no_window(&mut cmd);
        let ok = cmd.output().map(|o| o.status.success()).unwrap_or(false);
        if ok && copy_sky(&out, &dst).is_ok() { return Ok(true); }
    }
    copy_sky(&bundled(), &dst)?;
    Ok(false)
}

