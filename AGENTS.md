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
      --padding <N>                Pixels between sprites (default: 0)
      --max-columns <N>            Max sprites per row, 0=single row
      --strategy <S>               shelf | ssf | lsf | af | bl
      --trim                       Enable transparent border trimming
      --power-of-two               Force 2^n dimensions
      --metadata                   Enable JSON output
      --format <FMT>               json
```

## Features

- Image formats: png32, png24, png8, jpg
- Packing strategies: shelf (default), ssf, lsf, af, bl
- Options: padding, max columns, trim, power of 2, metadata
- Atlas bounds derived from sprite sizes + max-columns; hard limit 16384 px per dimension
- Output: atlas image + JSON metadata

## Shared Code

`texture-packer-cli/src/packer.rs` and `texture-packer-tauri/src-tauri/src/packer.rs` are byte-identical copies. Change one and copy it to the other.
