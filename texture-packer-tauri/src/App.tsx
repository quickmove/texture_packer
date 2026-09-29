import { useState, useEffect, useRef } from "react";
import { invoke } from "@tauri-apps/api/core";
import { open, save } from "@tauri-apps/plugin-dialog";
import { getCurrentWebview } from "@tauri-apps/api/webview";

const IMAGE_EXTS = ["png", "jpg", "jpeg", "bmp", "webp", "tga"];

function isImageFile(path: string): boolean {
  const ext = path.split(/[\\/]/).pop()?.split(".").pop()?.toLowerCase() || "";
  return IMAGE_EXTS.includes(ext);
}

interface SpriteFile {
  name: string;
  path: string;
}

interface PackResponse {
  width: number;
  height: number;
  sprite_count: number;
  coverage: number;
  max_width: number;
  max_height: number;
}

interface BoundsResponse {
  max_width: number;
  max_height: number;
}

export default function App() {
  const [sprites, setSprites] = useState<SpriteFile[]>([]);
  const [outputPath, setOutputPath] = useState("");
  const [imageFormat, setImageFormat] = useState("png32");
  const [bounds, setBounds] = useState<BoundsResponse | null>(null);
  const [padding, setPadding] = useState(0);
  const [trim, setTrim] = useState(false);
  const [powerOfTwo, setPowerOfTwo] = useState(false);
  const [strategy, setStrategy] = useState("shelf");
  const [saveMetadata, setSaveMetadata] = useState(false);
  const [maxColumns, setMaxColumns] = useState(0);
  const [packing, setPacking] = useState(false);
  const [status, setStatus] = useState("Ready");
  const [statusType, setStatusType] = useState<"idle" | "success" | "error" | "packing">("idle");
  const [dragging, setDragging] = useState(false);
  const outputPathRef = useRef(outputPath);
  outputPathRef.current = outputPath;

  useEffect(() => {
    const unlistenPromise = getCurrentWebview().onDragDropEvent((event) => {
      if (event.payload.type === "enter" || event.payload.type === "over") {
        setDragging(true);
      } else if (event.payload.type === "drop") {
        setDragging(false);
        handleDroppedPaths(event.payload.paths);
      } else {
        setDragging(false);
      }
    });
    return () => { unlistenPromise.then((unlisten) => unlisten()); };
  }, []);

  useEffect(() => {
    if (sprites.length === 0) {
      setBounds(null);
      return;
    }
    let cancelled = false;
    const timer = setTimeout(async () => {
      try {
        const resp: BoundsResponse = await invoke("preview_bounds", {
          sprites,
          maxColumns,
          padding,
          trim,
        });
        if (!cancelled) setBounds(resp);
      } catch {
        if (!cancelled) setBounds(null);
      }
    }, 250);
    return () => {
      cancelled = true;
      clearTimeout(timer);
    };
  }, [sprites, maxColumns, padding, trim]);

  const handleDroppedPaths = async (paths: string[]) => {
    const files: string[] = [];
    const dirs: string[] = [];
    for (const p of paths) {
      if (isImageFile(p)) {
        files.push(p);
      } else {
        dirs.push(p);
      }
    }

    const newSprites: SpriteFile[] = [];

    for (const dir of dirs) {
      try {
        const resp = await invoke<{ name: string; path: string }[]>("list_images", { dirPath: dir });
        if (resp) newSprites.push(...resp);
      } catch {}
    }

    for (const f of files) {
      if (!dirs.some((d) => f.startsWith(d + "/") || f.startsWith(d + "\\"))) {
        newSprites.push({
          name: f.split(/[\\/]/).pop()?.replace(/\.[^.]+$/, "") || "",
          path: f,
        });
      }
    }

    if (newSprites.length > 0) {
      setSprites((prev) => [...prev, ...newSprites]);
      if (!outputPathRef.current) {
        if (dirs.length > 0) {
          const folderPath = dirs[0];
          const parent = folderPath.replace(/[\\/][^\\/]+$/, "");
          const name = folderPath.replace(/^.*[\\/]/, "");
          setOutputPath(`${parent}/${name}.png`);
        } else {
          const dir = newSprites[0].path.replace(/[\\/][^\\/]+$/, "");
          setOutputPath(`${dir}/atlas.png`);
        }
      }
    }
  };

  const addFiles = async () => {
    try {
      const files = await open({
        multiple: true,
        filters: [{ name: "Images", extensions: ["png", "jpg", "jpeg", "bmp", "webp", "tga"] }],
      });
      if (files) {
        const paths = Array.isArray(files) ? files : [files];
        const newSprites = paths.map((p) => ({
          name: p.split(/[\\/]/).pop()?.replace(/\.[^.]+$/, "") || "",
          path: p,
        }));
        setSprites((prev) => [...prev, ...newSprites]);
        if (!outputPath && newSprites.length > 0) {
          const dir = newSprites[0].path.replace(/[\\/][^\\/]+$/, "");
          setOutputPath(`${dir}/atlas.png`);
        }
      }
    } catch (e) {
      setStatus(`Error: ${e}`);
      setStatusType("error");
    }
  };

  const addFolder = async () => {
    try {
      const folder = await open({ directory: true });
      if (folder) {
        const folderPath = Array.isArray(folder) ? folder[0] : folder;
        const resp = await invoke<{ name: string; path: string }[]>("list_images", { dirPath: folderPath });
        if (resp && resp.length > 0) {
          setSprites((prev) => [...prev, ...resp]);
          if (!outputPath) {
            const parent = folderPath.replace(/[\\/][^\\/]+$/, "");
            const name = folderPath.replace(/^.*[\\/]/, "");
            setOutputPath(`${parent}/${name}.png`);
          }
        }
      }
    } catch (e) {
      setStatus(`Error: ${e}`);
      setStatusType("error");
    }
  };

  const clearFiles = () => {
    setSprites([]);
    setOutputPath("");
    setStatus("Ready");
    setStatusType("idle");
  };

  const pickOutput = async () => {
    try {
      const ext = imageFormat === "jpg" ? "jpg" : "png";
      const file = await save({
        defaultPath: outputPath || "atlas",
        filters: [{ name: "Image", extensions: [ext] }],
      });
      if (file) setOutputPath(file);
    } catch (e) {
      setStatus(`Error: ${e}`);
      setStatusType("error");
    }
  };

  const doPack = async () => {
    if (sprites.length === 0 || !outputPath) {
      setStatus("Please select input files and output path");
      setStatusType("error");
      return;
    }
    setPacking(true);
    setStatus("Packing...");
    setStatusType("packing");
    try {
      const resp: PackResponse = await invoke("pack_images", {
        req: {
          sprites,
          output_path: outputPath,
          image_format: imageFormat,
          padding,
          trim,
          power_of_two: powerOfTwo,
          strategy,
          save_metadata: saveMetadata,
          max_columns: maxColumns,
        },
      });
      setBounds({ max_width: resp.max_width, max_height: resp.max_height });
      setStatus(
        `Done: ${resp.width}×${resp.height} · ${resp.sprite_count} sprites · ${resp.coverage.toFixed(1)}% coverage`
      );
      setStatusType("success");
    } catch (e) {
      setStatus(`Error: ${e}`);
      setStatusType("error");
    } finally {
      setPacking(false);
    }
  };

  return (
    <div className="app">
      {dragging && (
        <div className="drag-overlay">
          <div className="drag-overlay-icon">↓</div>
          <div className="drag-overlay-text">Drop files or folders</div>
          <div className="drag-overlay-sub">Images will be added to the pack list</div>
        </div>
      )}

      <div className="header">
        <div className="header-brand">
          <div className="header-logo">TP</div>
          <div>
            <div className="header-title">Texture Packer</div>
            <div className="header-subtitle">Sprite atlas generator</div>
          </div>
        </div>
        <div className="header-status">
          <span className="dot" />
          {sprites.length} sprites loaded
        </div>
      </div>

      <div className="main-content">
        <div className="left-col">
          <div className="panel" style={{ flex: 1, display: "flex", flexDirection: "column" }}>
            <div className="panel-title">Input</div>
            <div className="row">
              <button className="btn" onClick={addFiles}>Add Files</button>
              <button className="btn" onClick={addFolder}>Add Folder</button>
              <button className="btn btn-danger" onClick={clearFiles}>Clear</button>
            </div>
            <div className="file-list">
              {sprites.map((s, i) => (
                <div key={i}>{s.name}</div>
              ))}
            </div>
          </div>
        </div>

        <div className="right-col">
          <div className="panel">
            <div className="panel-title">Options</div>
            <div className="row-label">
              <div>
                <label>Format</label>
                <select value={imageFormat} onChange={(e) => setImageFormat(e.target.value)}>
                  <option value="png32">PNG 32-bit</option>
                  <option value="png24">PNG 24-bit</option>
                  <option value="png8">PNG 8-bit</option>
                  <option value="jpg">JPEG</option>
                </select>
              </div>
              <div>
                <label>Strategy</label>
                <select value={strategy} onChange={(e) => setStrategy(e.target.value)}>
                  <option value="ssf">Best Short Side</option>
                  <option value="lsf">Best Long Side</option>
                  <option value="af">Best Area</option>
                  <option value="bl">Bottom Left</option>
                  <option value="shelf">Shelf</option>
                </select>
              </div>
              <div>
                <label>Max Size</label>
                <div className="readonly-field">
                  {bounds ? `${bounds.max_width} × ${bounds.max_height}` : "—"}
                </div>
              </div>
              <div>
                <label>Padding</label>
                <input type="number" value={padding} min={0} max={32}
                  onChange={(e) => setPadding(+e.target.value)} />
              </div>
              <div>
                <label>Max Columns</label>
                <input type="number" value={maxColumns} min={0} max={100}
                  onChange={(e) => setMaxColumns(+e.target.value)}
                  placeholder="0 = single row" />
              </div>
            </div>
            <div className="checkbox-group" style={{ marginTop: 12 }}>
              <label className="checkbox">
                <input type="checkbox" checked={trim} onChange={(e) => setTrim(e.target.checked)} />
                Trim borders
              </label>
              <label className="checkbox">
                <input type="checkbox" checked={powerOfTwo} onChange={(e) => setPowerOfTwo(e.target.checked)} />
                Power of 2
              </label>
              <label className="checkbox">
                <input type="checkbox" checked={saveMetadata} onChange={(e) => setSaveMetadata(e.target.checked)} />
                Save metadata
              </label>
            </div>
          </div>

          <div className="panel">
            <div className="panel-title">Output</div>
            <div className="row">
              <input type="text" value={outputPath}
                placeholder="Select output path..."
                onChange={(e) => setOutputPath(e.target.value)} />
              <button className="btn" onClick={pickOutput}>Browse</button>
              <button className="btn btn-primary" onClick={doPack} disabled={packing}>
                {packing ? "Packing..." : "Pack Atlas"}
              </button>
            </div>
          </div>
        </div>
      </div>

      <div className="bottom">
        <div className="panel" style={{ padding: "8px 16px" }}>
          <div className={`status-bar`}>
            <div className={`status-text ${statusType}`}>{status}</div>
          </div>
        </div>
      </div>
    </div>
  );
}
