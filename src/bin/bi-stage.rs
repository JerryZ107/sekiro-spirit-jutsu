//! Transform only installer staging copies.
#[path = "../ground_merge.rs"]
mod ground_merge;
#[path = "../skill_gfx.rs"]
mod skill_gfx;
#[allow(dead_code)]
#[path = "../skill_layout.rs"]
mod skill_layout;

use anyhow::{Context, Result, ensure};
use std::{fs, path::PathBuf};

fn main() -> Result<()> {
    let mut args = std::env::args_os().skip(1);
    let root = PathBuf::from(args.next().context("missing staging folder")?);
    let editor = match args.next() {
        None => true,
        Some(flag) if flag == "--no-editor" => false,
        _ => anyhow::bail!("unknown staging option"),
    };
    for (file, patch) in [
        (
            "02_200_mainmenu.gfx",
            skill_gfx::transform as fn(&[u8], bool) -> Result<Vec<u8>>,
        ),
        ("02_202_equipweaponselect.gfx", skill_gfx::transform_picker),
    ] {
        let path = root.join("menu").join(file);
        let resource = format!("menu/{file}");
        let input = fs::read(&path).context(resource.clone())?;
        let merged = patch(&input, editor).context(resource.clone())?;
        ensure!(patch(&merged, editor).context(resource.clone())? == merged, "{resource}: invalid GFX merge");
        fs::write(path, merged).context(resource)?;
    }
    let shop = "menu/03_001_shop.gfx";
    let path = root.join(shop);
    if path.try_exists()? {
        let input = fs::read(&path)?;
        let output = skill_gfx::fix_shop_tabs(&input).context(shop)?;
        if output != input {
            ensure!(skill_gfx::fix_shop_tabs(&output)? == output, "{shop}: invalid tab correction");
            fs::write(path, output)?;
        }
    }
    let script = "action/script/c0000_transition.hks";
    let path = root.join(script);
    let input = fs::read_to_string(&path).context(script)?;
    if let Some(out) = ground_merge::merge_camera_actions(&input).context(script)? {
        fs::write(path, out).context(script)?;
    }
    Ok(())
}
