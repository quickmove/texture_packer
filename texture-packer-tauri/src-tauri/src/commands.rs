use image::RgbaImage;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

use crate::packer;

#[derive(Debug, Serialize, Deserialize)]
pub struct SpriteInput {
    pub name: String,
    pub path: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct PackRequest {
    pub sprites: Vec<SpriteInput>,
    pub output_path: String,
    #[serde(default = "default_image_format")]
    pub image_format: String,
    #[serde(default = "default_padding")]
    pub padding: i32,
    #[serde(default = "default_false")]
    pub trim: bool,
    #[serde(default)]
    pub power_of_two: bool,
    #[serde(default = "default_strategy")]
    pub strategy: String,
    #[serde(default = "default_false")]
    pub save_metadata: bool,
    #[serde(default)]
    pub max_columns: i32,
}

fn default_image_format() -> String {
    "png32".to_string()
}
fn default_padding() -> i32 {
    0
}
fn default_false() -> bool {
    false
}
fn default_strategy() -> String {
    "shelf".to_string()
}

#[derive(Debug, Serialize)]
pub struct PackResponse {
    pub width: i32,
    pub height: i32,
    pub sprite_count: usize,
    pub coverage: f64,
    pub max_width: i32,
    pub max_height: i32,
}

#[derive(Debug, Serialize)]
pub struct BoundsResponse {
    pub max_width: i32,
    pub max_height: i32,
}

fn trim_image(img: &RgbaImage) -> (RgbaImage, i32, i32) {
    let has_opaque = img.pixels().any(|p| p[3] > 0);
    if !has_opaque {
        return (img.clone(), 0, 0);
    }

    let w = img.width() as usize;
    let (mut min_x, mut min_y, mut max_x, mut max_y) = (usize::MAX, usize::MAX, 0usize, 0usize);
    for (i, p) in img.pixels().enumerate() {
        if p[3] > 0 {
            let x = i % w;
            let y = i / w;
            min_x = min_x.min(x);
            min_y = min_y.min(y);
            max_x = max_x.max(x);
            max_y = max_y.max(y);
        }
    }
    let crop_w = (max_x - min_x + 1) as u32;
    let crop_h = (max_y - min_y + 1) as u32;
    let cropped = image::imageops::crop_imm(img, min_x as u32, min_y as u32, crop_w, crop_h).to_image();
    (cropped, min_x as i32, min_y as i32)
}

fn build_pack_inputs(sprites: &[SpriteInput], trim: bool) -> Result<Vec<packer::PackInput>, String> {
    let mut pack_items: Vec<packer::PackInput> = Vec::new();

    for sprite in sprites {
        let img = image::open(&sprite.path)
            .map_err(|e| format!("Failed to load {}: {}", sprite.path, e))?
            .to_rgba8();

        let orig_w = img.width() as i32;
        let orig_h = img.height() as i32;

        let (trimmed, trim_x, trim_y) = if trim {
            trim_image(&img)
        } else {
            (img, 0, 0)
        };

        pack_items.push(packer::PackInput {
            name: sprite.name.clone(),
            file: sprite.path.clone(),
            width: trimmed.width() as i32,
            height: trimmed.height() as i32,
            orig_width: orig_w,
            orig_height: orig_h,
            trim_x,
            trim_y,
        });
    }

    Ok(pack_items)
}

#[tauri::command]
pub fn preview_bounds(
    sprites: Vec<SpriteInput>,
    max_columns: i32,
    padding: i32,
    trim: bool,
) -> Result<BoundsResponse, String> {
    let items = build_pack_inputs(&sprites, trim)?;
    let (max_width, max_height) = packer::derive_bounds(&items, max_columns, padding)?;
    Ok(BoundsResponse {
        max_width,
        max_height,
    })
}

#[tauri::command]
pub fn pack_images(req: PackRequest) -> Result<PackResponse, String> {
    let pack_items = build_pack_inputs(&req.sprites, req.trim)?;

    let strategy = match req.strategy.as_str() {
        "ssf" => packer::PackStrategy::BestShortSideFit,
        "lsf" => packer::PackStrategy::BestLongSideFit,
        "af" => packer::PackStrategy::BestAreaFit,
        "bl" => packer::PackStrategy::BottomLeft,
        "shelf" => packer::PackStrategy::Shelf,
        _ => packer::PackStrategy::Shelf,
    };

    let (max_width, max_height) =
        packer::derive_bounds(&pack_items, req.max_columns, req.padding)?;

    let opts = packer::PackOptions {
        max_width,
        max_height,
        padding: req.padding,
        power_of_two: req.power_of_two,
        strategy,
        max_columns: req.max_columns,
    };

    let result = packer::pack(&pack_items, &opts).ok_or("Failed to pack images")?;

    let mut atlas: RgbaImage = RgbaImage::new(result.width as u32, result.height as u32);

    for (i, sprite) in result.sprites.iter().enumerate() {
        let img = image::open(&pack_items[i].file)
            .map_err(|e| format!("Failed to reload {}: {}", pack_items[i].file, e))?
            .to_rgba8();

        let (trimmed, _, _) = if req.trim {
            trim_image(&img)
        } else {
            (img, 0, 0)
        };

        image::imageops::overlay(&mut atlas, &trimmed, sprite.x as i64, sprite.y as i64);
    }

    let out_path = PathBuf::from(&req.output_path);
    match req.image_format.as_str() {
        "jpg" => {
            let rgb = image::RgbImage::from_raw(
                result.width as u32,
                result.height as u32,
                atlas.pixels().flat_map(|p| [p[0], p[1], p[2]]).collect(),
            ).ok_or("Failed to create RGB image")?;
            rgb.save(&out_path).map_err(|e| format!("Save failed: {}", e))?;
        }
        "png8" => {
            let indexed = image::DynamicImage::ImageRgba8(atlas).into_luma8();
            indexed.save(&out_path).map_err(|e| format!("Save failed: {}", e))?;
        }
        "png24" => {
            let rgb = image::RgbImage::from_raw(
                result.width as u32,
                result.height as u32,
                atlas.pixels().flat_map(|p| [p[0], p[1], p[2]]).collect(),
            ).ok_or("Failed to create RGB image")?;
            rgb.save(&out_path).map_err(|e| format!("Save failed: {}", e))?;
        }
        _ => {
            atlas.save(&out_path).map_err(|e| format!("Save failed: {}", e))?;
        }
    }

    if req.save_metadata {
        let meta_path = out_path.with_extension("json");
        let json = serde_json::to_string_pretty(&result).map_err(|e| format!("JSON error: {}", e))?;
        std::fs::write(&meta_path, json).map_err(|e| format!("Write meta failed: {}", e))?;
    }

    let total_area: i64 = result.sprites.iter().map(|s| (s.width as i64) * (s.height as i64)).sum();
    let atlas_area = (result.width as i64) * (result.height as i64);
    let coverage = if atlas_area > 0 {
        (total_area as f64 / atlas_area as f64) * 100.0
    } else {
        0.0
    };

    Ok(PackResponse {
        width: result.width,
        height: result.height,
        sprite_count: result.sprites.len(),
        coverage,
        max_width,
        max_height,
    })
}

const IMAGE_EXTS: &[&str] = &["png", "jpg", "jpeg", "bmp", "webp", "tga"];

#[tauri::command]
pub fn list_images(dir_path: String) -> Result<Vec<SpriteInput>, String> {
    let dir = std::fs::read_dir(&dir_path).map_err(|e| format!("Cannot read dir: {}", e))?;
    let mut files: Vec<SpriteInput> = Vec::new();
    for entry in dir {
        let entry = entry.map_err(|e| e.to_string())?;
        let path = entry.path();
        if path.is_file() {
            if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
                if IMAGE_EXTS.contains(&ext.to_lowercase().as_str()) {
                    let name = path.file_stem().and_then(|s| s.to_str()).unwrap_or("").to_string();
                    files.push(SpriteInput {
                        name,
                        path: path.to_string_lossy().to_string(),
                    });
                }
            }
        }
    }
    files.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(files)
}
