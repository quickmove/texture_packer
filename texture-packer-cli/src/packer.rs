use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PackStrategy {
    BestShortSideFit,
    BestLongSideFit,
    BestAreaFit,
    BottomLeft,
    Shelf,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl Rect {
    pub fn right(&self) -> i32 {
        self.x + self.width
    }
    pub fn bottom(&self) -> i32 {
        self.y + self.height
    }
    pub fn area(&self) -> i32 {
        self.width * self.height
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SpriteRect {
    pub name: String,
    pub file: String,
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    pub orig_width: i32,
    pub orig_height: i32,
    pub trim_x: i32,
    pub trim_y: i32,
    pub rotated: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PackResult {
    pub width: i32,
    pub height: i32,
    pub sprites: Vec<SpriteRect>,
}

pub struct MaxRectsBin {
    strategy: PackStrategy,
    used_rects: Vec<Rect>,
    free_rects: Vec<Rect>,
}

impl MaxRectsBin {
    pub fn new(_width: i32, _height: i32, _padding: i32, strategy: PackStrategy) -> Self {
        Self {
            strategy,
            used_rects: Vec::new(),
            free_rects: vec![Rect {
                x: 0,
                y: 0,
                width: _width,
                height: _height,
            }],
        }
    }

    fn score_rect(&self, w: i32, h: i32, free: &Rect) -> (i32, i32) {
        let leftover_h = (free.height - h).abs();
        let leftover_w = (free.width - w).abs();
        let short_side = leftover_h.min(leftover_w);
        let long_side = leftover_h.max(leftover_w);
        let area_fit = free.area() - w * h;

        match self.strategy {
            PackStrategy::BestShortSideFit => (short_side, area_fit),
            PackStrategy::BestLongSideFit => (long_side, area_fit),
            PackStrategy::BestAreaFit => (area_fit, short_side),
            PackStrategy::BottomLeft => (free.y + h, free.x),
            PackStrategy::Shelf => unreachable!(),
        }
    }

    pub fn place(&mut self, w: i32, h: i32) -> Option<Rect> {
        let mut best_score_1 = i32::MAX;
        let mut best_score_2 = i32::MAX;
        let mut best_node: Option<Rect> = None;

        for free in &self.free_rects {
            if w <= free.width && h <= free.height {
                let (s1, s2) = self.score_rect(w, h, free);
                if s1 < best_score_1 || (s1 == best_score_1 && s2 < best_score_2) {
                    best_score_1 = s1;
                    best_score_2 = s2;
                    best_node = Some(Rect {
                        x: free.x,
                        y: free.y,
                        width: w,
                        height: h,
                    });
                }
            }
        }

        if let Some(used) = best_node.clone() {
            self.split_free_rects(&used);
            self.prune_free_rects();
            self.used_rects.push(used);
        }

        best_node
    }

    fn split_free_rects(&mut self, used: &Rect) {
        let old = std::mem::take(&mut self.free_rects);
        for free in old {
            if Self::rects_disjoint(used, &free) {
                self.free_rects.push(free);
                continue;
            }
            if used.x > free.x {
                self.free_rects.push(Rect {
                    x: free.x,
                    y: free.y,
                    width: used.x - free.x,
                    height: free.height,
                });
            }
            if used.right() < free.right() {
                self.free_rects.push(Rect {
                    x: used.right(),
                    y: free.y,
                    width: free.right() - used.right(),
                    height: free.height,
                });
            }
            if used.y > free.y {
                self.free_rects.push(Rect {
                    x: free.x,
                    y: free.y,
                    width: free.width,
                    height: used.y - free.y,
                });
            }
            if used.bottom() < free.bottom() {
                self.free_rects.push(Rect {
                    x: free.x,
                    y: used.bottom(),
                    width: free.width,
                    height: free.bottom() - used.bottom(),
                });
            }
        }
    }

    fn prune_free_rects(&mut self) {
        let rects = self.free_rects.clone();
        self.free_rects
            .retain(|r1| !rects.iter().any(|r2| r2 != r1 && Self::rect_contains(r2, r1)));
    }

    fn rects_disjoint(a: &Rect, b: &Rect) -> bool {
        a.x >= b.right() || a.right() <= b.x || a.y >= b.bottom() || a.bottom() <= b.y
    }

    fn rect_contains(outer: &Rect, inner: &Rect) -> bool {
        outer.x <= inner.x
            && outer.y <= inner.y
            && outer.right() >= inner.right()
            && outer.bottom() >= inner.bottom()
    }

    pub fn used_bounds(&self) -> Option<(i32, i32)> {
        if self.used_rects.is_empty() {
            return None;
        }
        let max_x = self.used_rects.iter().map(|r| r.right()).max()?;
        let max_y = self.used_rects.iter().map(|r| r.bottom()).max()?;
        Some((max_x, max_y))
    }
}

fn next_power_of_two(n: i32) -> i32 {
    if n <= 0 {
        return 1;
    }
    let mut p = 1i32;
    while p < n {
        p = p.saturating_mul(2);
    }
    p
}

#[derive(Clone)]
pub struct PackInput {
    pub name: String,
    pub file: String,
    pub width: i32,
    pub height: i32,
    pub orig_width: i32,
    pub orig_height: i32,
    pub trim_x: i32,
    pub trim_y: i32,
}

pub struct PackOptions {
    pub max_size: i32,
    pub padding: i32,
    pub power_of_two: bool,
    pub strategy: PackStrategy,
    pub max_columns: i32,
}

fn pack_shelf(items: &[PackInput], opts: &PackOptions, bin_w: i32, bin_h: i32) -> Option<(i32, i32, Vec<SpriteRect>)> {
    let mut layout = Vec::new();
    let mut x = 0i32;
    let mut y = 0i32;
    let mut row_height = 0i32;
    let mut used_w = 0i32;
    let mut used_h = 0i32;
    let mut col_count = 0i32;

    for item in items {
        let pw = item.width + opts.padding;
        let ph = item.height + opts.padding;

        if opts.max_columns > 0 && col_count >= opts.max_columns {
            x = 0;
            y += row_height;
            row_height = 0;
            col_count = 0;
        }

        if x + pw > bin_w {
            x = 0;
            y += row_height;
            row_height = 0;
            col_count = 0;
        }

        if y + ph > bin_h {
            return None;
        }

        layout.push(SpriteRect {
            name: item.name.clone(),
            file: item.file.clone(),
            x,
            y,
            width: item.width,
            height: item.height,
            orig_width: item.orig_width,
            orig_height: item.orig_height,
            trim_x: item.trim_x,
            trim_y: item.trim_y,
            rotated: false,
        });

        x += pw;
        row_height = row_height.max(ph);
        used_w = used_w.max(x);
        used_h = used_h.max(y + row_height);
        col_count += 1;
    }

    Some((used_w, used_h, layout))
}

fn pack_shelf_strategy(items: &[PackInput], opts: &PackOptions) -> Option<PackResult> {
    let total_area: i64 = items.iter().map(|i| (i.width as i64) * (i.height as i64)).sum();
    let side = ((total_area as f64).sqrt() * 1.2).max(64.0) as i32;
    let side = if opts.power_of_two {
        next_power_of_two(side)
    } else {
        side
    };
    let side = side.min(opts.max_size);

    let mut best: Option<PackResult> = None;
    let mut best_area = i64::MAX;

    for &attempt_h in &[side, side * 2, opts.max_size] {
        for &attempt_w in &[side, side * 2, opts.max_size] {
            let aw = attempt_w.min(opts.max_size);
            let ah = attempt_h.min(opts.max_size);

            if let Some((uw, uh, layout)) = pack_shelf(items, opts, aw, ah) {
                let (final_w, final_h) = if opts.power_of_two {
                    (next_power_of_two(uw).min(opts.max_size), next_power_of_two(uh).min(opts.max_size))
                } else {
                    (uw.min(opts.max_size), uh.min(opts.max_size))
                };

                let area = (final_w as i64) * (final_h as i64);
                if area < best_area {
                    best_area = area;
                    best = Some(PackResult {
                        width: final_w,
                        height: final_h,
                        sprites: layout,
                    });
                }

                if aw >= uw && ah >= uh {
                    return best;
                }
            }
        }
    }

    best
}

pub fn pack(
    items: &[PackInput],
    opts: &PackOptions,
) -> Option<PackResult> {
    if items.is_empty() {
        return None;
    }

    if opts.strategy == PackStrategy::Shelf {
        return pack_shelf_strategy(items, opts);
    }

    let sorted = items.to_vec();

    let total_area: i64 = sorted.iter().map(|i| (i.width as i64) * (i.height as i64)).sum();
    let side = ((total_area as f64).sqrt() * 1.2).max(64.0) as i32;
    let side = if opts.power_of_two {
        next_power_of_two(side)
    } else {
        side
    };
    let side = side.min(opts.max_size);

    let mut side = side;
    if opts.max_columns > 0 && !sorted.is_empty() {
        let max_w = sorted.iter().map(|i| i.width).max().unwrap_or(0);
        let col_limit = opts.max_columns * (max_w + opts.padding);
        side = side.min(col_limit);
    }

    let mut best: Option<PackResult> = None;
    let mut best_area = i64::MAX;

    for &attempt_h in &[side, side * 2, opts.max_size] {
        for &attempt_w in &[side, side * 2, opts.max_size] {
            let mut aw = attempt_w.min(opts.max_size);
            let ah = attempt_h.min(opts.max_size);
            if opts.max_columns > 0 && !sorted.is_empty() {
                let max_w = sorted.iter().map(|i| i.width).max().unwrap_or(0);
                let col_limit = opts.max_columns * (max_w + opts.padding);
                aw = aw.min(col_limit);
            }

            let mut bin = MaxRectsBin::new(aw, ah, opts.padding, opts.strategy);
            let mut layout = Vec::new();
            let mut all_placed = true;

            for item in &sorted {
                let pw = item.width + opts.padding;
                let ph = item.height + opts.padding;
                if let Some(node) = bin.place(pw, ph) {
                    layout.push(SpriteRect {
                        name: item.name.clone(),
                        file: item.file.clone(),
                        x: node.x,
                        y: node.y,
                        width: item.width,
                        height: item.height,
                        orig_width: item.orig_width,
                        orig_height: item.orig_height,
                        trim_x: item.trim_x,
                        trim_y: item.trim_y,
                        rotated: false,
                    });
                } else {
                    all_placed = false;
                    break;
                }
            }

            if all_placed {
                if let Some((uw, uh)) = bin.used_bounds() {
                    let (final_w, final_h) = if opts.power_of_two {
                        (next_power_of_two(uw).min(opts.max_size), next_power_of_two(uh).min(opts.max_size))
                    } else {
                        (uw.min(opts.max_size), uh.min(opts.max_size))
                    };

                    let area = (final_w as i64) * (final_h as i64);
                    if area < best_area {
                        best_area = area;
                        best = Some(PackResult {
                            width: final_w,
                            height: final_h,
                            sprites: layout,
                        });
                    }

                    if aw >= uw && ah >= uh {
                        return best;
                    }
                }
            }
        }
    }

    best
}
