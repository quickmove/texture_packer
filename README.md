# Texture Packer

将多张图片合并为一张图集（sprite atlas），支持 CLI 和 GUI 两种使用方式。

## 功能特性

- **图片格式**：PNG 32-bit / 24-bit / 8-bit、JPEG
- **装箱策略**：Best Short Side Fit、Best Long Side Fit、Best Area Fit、Bottom Left
- **选项配置**：间距、最大尺寸、最大列数、裁剪透明边距、2 的幂次尺寸、元数据输出
- **输出**：图集图片 + JSON 元数据

## 项目结构

```
texture_packer/
├── texture-packer-cli/          # Rust CLI 工具
│   ├── Cargo.toml
│   └── src/
│       ├── main.rs              # CLI 入口
│       └── packer.rs            # MaxRects 装箱算法
├── texture-packer-tauri/        # Tauri v2 桌面应用
│   ├── src/                     # React 前端
│   │   ├── App.tsx
│   │   └── styles.css
│   └── src-tauri/               # Rust 后端
│       └── src/
│           ├── packer.rs        # MaxRects 装箱算法
│           └── commands.rs      # Tauri 命令
└── AGENTS.md
```

## 快速开始

### CLI（Rust）

```bash
cd texture-packer-cli
cargo build --release

# 打包目录下所有图片
./target/release/tpack ./sprites/ -o atlas.png

# 指定格式和选项
./target/release/tpack ./sprites/ --image-format jpg --max-size 2048 --trim

# 查看所有选项
./target/release/tpack --help
```

### GUI（Tauri）

```bash
cd texture-packer-tauri
npm install
npx tauri dev
```

打包为独立应用：

```bash
npx tauri build
# 生成文件位于 src-tauri/target/release/bundle/
```

## CLI 参数

| 参数 | 默认值 | 说明 |
|------|--------|------|
| `-o, --output` | `<文件夹名>.png` | 输出路径 |
| `--image-format` | png32 | 图片格式：`png32` `png24` `png8` `jpg` |
| `--padding` | 0 | 精灵间距（像素） |
| `--max-columns` | 0 | 每行最大图块数，0 表示全部横向排成一行 |
| `--strategy` | shelf | 装箱策略：`shelf` `ssf` `lsf` `af` `bl` |
| `--trim` | 关闭 | 启用透明边距裁剪 |
| `--power-of-two` | 关闭 | 强制 2 的幂次尺寸 |
| `--metadata` | 关闭 | 输出 JSON 元数据 |
| `--format` | json | 元数据格式：`json` |

## 图集尺寸推导

不再需要手动指定 `--max-size`，尺寸由图块实际像素和 `--max-columns` 自动推导：

| 场景 | 宽 | 高 |
|------|-----|-----|
| `max-columns = 0` | 所有图块宽度之和 + n·padding | 最高图块 + padding |
| `max-columns = N` | 最宽的 N 张宽度之和 + N·padding | `ceil(n/N) · (最高 + padding)` |

任一维度超过 **16384 px** 会直接报错并给出调整建议（避免巨量内存分配）。桌面版界面只读显示推导结果。

## 装箱策略说明

| 策略 | 说明 |
|------|------|
| **shelf** (默认) | 逐行排列，到达 `--max-columns` 或宽度上限即换行 |
| **ssf** (Best Short Side Fit) | 选择短边剩余最小的位置，整体紧凑 |
| **lsf** (Best Long Side Fit) | 选择长边剩余最小的位置，倾向方正 |
| **af** (Best Area Fit) | 选择面积最匹配的位置，适合大小差异大的场景 |
| **bl** (Bottom Left) | 优先放在左下角，排列整齐 |

## 输出示例

```
Packing 12 images...
Atlas: 256x192  (12 sprites)
Bounds: 320x256
Coverage: 72.3%
Saved: atlas.png
Done in 0.01s
```

## 依赖

- **CLI**：Rust 1.70+、clap、image
- **GUI**：Node.js 18+、Rust、Tauri v2
