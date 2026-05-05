# Texture Packer

## Project Structure

- `texture-packer-tauri/` — Tauri v2 application (Rust + React + TypeScript)
  - `src-tauri/src/packer.rs` — MaxRects bin packing algorithm (Rust)
  - `src-tauri/src/commands.rs` — Tauri commands (pack_images, list_images)
  - `src/App.tsx` — React UI
- `texture-packer-cli/` — Standalone Rust CLI
  - `src/main.rs` — CLI entry point (binary: `tpack`)
  - `src/packer.rs` — MaxRects bin packing algorithm (shared with Tauri)

## Commands

```bash
# Tauri GUI
cd texture-packer-tauri
npm install
npx tauri dev

# Rust CLI
cd texture-packer-cli
cargo build --release
./target/release/tpack ./sprites/ -o atlas.png
```

## CLI Usage

```bash
tpack <inputs>... [OPTIONS]
  -o, --output <PATH>              Output image path
      --image-format <FMT>         png32 | png24 | png8 | jpg
      --max-size <N>               Max atlas dimension (default: 4096)
      --padding <N>                Pixels between sprites (default: 0)
      --max-columns <N>            Max sprites per row, 0=unlimited
      --strategy <S>               ssf | lsf | af | bl
      --no-trim                    Disable transparent border trimming
      --power-of-two               Force 2^n dimensions
      --no-metadata                Skip JSON output
```

## Features

- Image formats: png32, png24, png8, jpg
- Packing strategies: ssf, lsf, af, bl
- Options: padding, max size, max columns, trim, power of 2, metadata
- Output: atlas image + JSON metadata
