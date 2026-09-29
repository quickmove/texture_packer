mod packer;

use clap::{Parser, ValueEnum};
use image::RgbaImage;
use packer::{PackInput, PackOptions, PackStrategy};
use std::path::{Path, PathBuf};
use std::time::Instant;

const IMAGE_EXTS: &[&str] = &["png", "jpg", "jpeg", "bmp", "webp", "tga"];

#[derive(Parser)]
#[command(name = "tpack", about = "Texture Packer CLI - Combine images into a sprite atlas")]
struct Cli {
    /// Input image files or directories
    #[arg(required = true)]
    inputs: Vec<PathBuf>,

    /// Output atlas image path
    #[arg(short, long)]
    output: Option<PathBuf>,

    /// Output image format
    #[arg(long, value_enum, default_value_t = ImageFormat::Png32)]
    image_format: ImageFormat,

    /// Enable metadata output
    #[arg(long)]
    metadata: bool,

    /// Metadata format
    #[arg(long, value_enum, default_value_t = MetaFormat::Json)]
    format: MetaFormat,

    /// Padding between sprites in pixels
    #[arg(long, default_value_t = 0)]
    padding: i32,

    /// Max sprites per row (0 = pack everything in a single row)
    #[arg(long, default_value_t = 0)]
    max_columns: i32,

    /// Enable transparent border trimming
    #[arg(long)]
    trim: bool,

    /// Force atlas dimensions to power of two
    #[arg(long)]
    power_of_two: bool,

    /// Packing strategy
    #[arg(long, value_enum, default_value_t = Strategy::Shelf)]
    strategy: Strategy,
}

#[derive(Clone, Copy, ValueEnum)]
enum ImageFormat {
    Png32,
    Png24,
    Png8,
    Jpg,
}

#[derive(Clone, Copy, ValueEnum)]
enum MetaFormat {
    Json,
}

#[derive(Clone, Copy, ValueEnum)]
enum Strategy {
    Ssf,
    Lsf,
    Af,
    Bl,
    Shelf,
}

fn collect_images(path: &Path) -> Vec<PathBuf> {
    if path.is_file() {
        if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
            if IMAGE_EXTS.contains(&ext.to_lowercase().as_str()) {
                return vec![path.to_path_buf()];
            }
        }
        return vec![];
    }
    if path.is_dir() {
        let mut files: Vec<PathBuf> = std::fs::read_dir(path)
            .into_iter()
            .flatten()
            .filter_map(|e| e.ok())
            .map(|e| e.path())
            .filter(|p| {
                p.is_file()
                    && p.extension()
                        .and_then(|e| e.to_str())
                        .map(|ext| IMAGE_EXTS.contains(&ext.to_lowercase().as_str()))
                        .unwrap_or(false)
            })
            .collect();
        files.sort();
        return files;
    }
    vec![]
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

fn save_image(img: &RgbaImage, path: &Path, fmt: ImageFormat) -> Result<(), String> {
    match fmt {
        ImageFormat::Jpg => {
            let rgb = image::RgbImage::from_raw(
                img.width(),
                img.height(),
                img.pixels().flat_map(|p| [p[0], p[1], p[2]]).collect(),
            ).ok_or("Failed to create RGB image")?;
            rgb.save(path).map_err(|e| format!("Save failed: {}", e))?;
        }
        ImageFormat::Png8 => {
            let dyn_img = image::DynamicImage::ImageRgba8(img.clone());
            let indexed = dyn_img.into_luma8();
            indexed.save(path).map_err(|e| format!("Save failed: {}", e))?;
        }
        ImageFormat::Png24 => {
            let rgb = image::RgbImage::from_raw(
                img.width(),
                img.height(),
                img.pixels().flat_map(|p| [p[0], p[1], p[2]]).collect(),
            ).ok_or("Failed to create RGB image")?;
            rgb.save(path).map_err(|e| format!("Save failed: {}", e))?;
        }
        ImageFormat::Png32 => {
            img.save(path).map_err(|e| format!("Save failed: {}", e))?;
        }
    }
    Ok(())
}

fn main() -> Result<(), String> {
    let cli = Cli::parse();

    let mut images: Vec<PathBuf> = Vec::new();
    let mut input_dirs: Vec<PathBuf> = Vec::new();
    for input in &cli.inputs {
        images.extend(collect_images(input));
        if input.is_dir() {
            input_dirs.push(input.clone());
        }
    }

    if images.is_empty() {
        eprintln!("Error: No image files found");
        std::process::exit(1);
    }

    let out_path = if let Some(ref p) = cli.output {
        p.clone()
    } else if input_dirs.len() == 1 {
        let ext = match cli.image_format {
            ImageFormat::Jpg => "jpg",
            _ => "png",
        };
        match input_dirs[0].parent() {
            Some(parent) => parent.join(format!("{}.{}", input_dirs[0].file_name().unwrap().to_string_lossy(), ext)),
            None => input_dirs[0].join(format!("{}.{}", input_dirs[0].file_name().unwrap().to_string_lossy(), ext)),
        }
    } else {
        let ext = match cli.image_format {
            ImageFormat::Jpg => "jpg",
            _ => "png",
        };
        PathBuf::from(format!("atlas.{}", ext))
    };

    println!("Packing {} images...", images.len());

    let t0 = Instant::now();

    let mut pack_items: Vec<PackInput> = Vec::new();
    for path in &images {
        let img = image::open(path)
            .map_err(|e| format!("Failed to load {}: {}", path.display(), e))?
            .to_rgba8();
        let orig_w = img.width() as i32;
        let orig_h = img.height() as i32;

        let (trimmed, trim_x, trim_y) = if cli.trim {
            trim_image(&img)
        } else {
            (img, 0, 0)
        };

        pack_items.push(PackInput {
            name: path.file_stem().unwrap().to_string_lossy().to_string(),
            file: path.to_string_lossy().to_string(),
            width: trimmed.width() as i32,
            height: trimmed.height() as i32,
            orig_width: orig_w,
            orig_height: orig_h,
            trim_x,
            trim_y,
        });
    }

    let strategy = match cli.strategy {
        Strategy::Ssf => PackStrategy::BestShortSideFit,
        Strategy::Lsf => PackStrategy::BestLongSideFit,
        Strategy::Af => PackStrategy::BestAreaFit,
        Strategy::Bl => PackStrategy::BottomLeft,
        Strategy::Shelf => PackStrategy::Shelf,
    };

    let (max_width, max_height) =
        match packer::derive_bounds(&pack_items, cli.max_columns, cli.padding) {
            Ok(bounds) => bounds,
            Err(e) => {
                eprintln!("Error: {}", e);
                std::process::exit(1);
            }
        };

    let opts = PackOptions {
        max_width,
        max_height,
        padding: cli.padding,
        power_of_two: cli.power_of_two,
        strategy,
        max_columns: cli.max_columns,
    };

    let result = packer::pack(&pack_items, &opts).ok_or("Failed to pack images")?;

    let mut atlas = RgbaImage::new(result.width as u32, result.height as u32);
    for (i, sprite) in result.sprites.iter().enumerate() {
        let img = image::open(&pack_items[i].file)
            .map_err(|e| format!("Failed to reload {}: {}", pack_items[i].file, e))?
            .to_rgba8();
        let (trimmed, _, _) = if cli.trim {
            trim_image(&img)
        } else {
            (img, 0, 0)
        };
        image::imageops::overlay(&mut atlas, &trimmed, sprite.x as i64, sprite.y as i64);
    }

    save_image(&atlas, &out_path, cli.image_format)?;

    if cli.metadata {
        let meta_path = out_path.with_extension("json");
        let json = serde_json::to_string_pretty(&result).map_err(|e| format!("JSON error: {}", e))?;
        std::fs::write(&meta_path, json).map_err(|e| format!("Write meta failed: {}", e))?;
    }

    let elapsed = t0.elapsed();
    let total_area: i64 = result.sprites.iter().map(|s| (s.width as i64) * (s.height as i64)).sum();
    let atlas_area = (result.width as i64) * (result.height as i64);
    let coverage = if atlas_area > 0 { (total_area as f64 / atlas_area as f64) * 100.0 } else { 0.0 };

    println!("Atlas: {}x{}  ({} sprites)", result.width, result.height, result.sprites.len());
    println!("Bounds: {}x{}", max_width, max_height);
    println!("Coverage: {:.1}%", coverage);
    if cli.metadata {
        println!("Saved: {} + {}", out_path.display(), out_path.with_extension("json").display());
    } else {
        println!("Saved: {}", out_path.display());
    }
    println!("Done in {:.2}s", elapsed.as_secs_f64());

    Ok(())
}
