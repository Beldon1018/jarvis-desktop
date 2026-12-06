//! 毛玻璃窗口轮廓与合成引擎模糊块。

use crate::shape;
use eframe::egui::{Pos2, Rect};
use jarvis_core::navigation::Dock;

/// 毛玻璃皮肤下原生窗口区域的组成部分（相对 `win` 左上角，逻辑点）。
/// 系统模糊只出现在窗口区域内，所以区域要贴合岛体轮廓，而不是外接矩形。
#[derive(Clone, Debug, PartialEq)]
pub enum GlassShape {
    /// 任意闭合轮廓。
    Outline(Vec<Pos2>),
    /// 岛体 / 通知胶囊：顶部外翻肩部 + 竖直侧边 + 底部圆角（参数同 `shape::fill`）。
    Notch {
        rect: Rect,
        flare: f32,
        flare_h: f32,
        radius: f32,
    },
    /// 停靠在左右边缘的岛体：肩部沿屏幕边缘展开（参数同 `shape::fill_docked`）。
    Docked {
        rect: Rect,
        dock: Dock,
        flare: f32,
        flare_h: f32,
        radius: f32,
    },
    /// 圆角矩形（通知详情、提示、浮动确认）。
    Round(Rect, f32),
}

impl GlassShape {
    /// 闭合轮廓（逻辑点）；窗口区域按它裁剪。
    pub fn outline(&self) -> Vec<Pos2> {
        match self {
            Self::Outline(points) => points.clone(),
            Self::Notch {
                rect,
                flare,
                flare_h,
                radius,
            } => shape::outline(*rect, *flare, *flare_h, *radius),
            Self::Docked {
                rect,
                dock,
                flare,
                flare_h,
                radius,
            } => shape::outline_docked(*rect, *dock, *flare, *flare_h, *radius),
            Self::Round(r, radius) => shape::outline(*r, 0.0, 0.5, *radius),
        }
    }
}

/// 一块系统模糊：物理像素的窗口坐标与圆角半径（0 = 直角）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BlurPiece {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub radius: f32,
}

/// 把毛玻璃轮廓拆成合成引擎能直接表达的圆角矩形块：
/// 主体向上多延伸一个圆角半径，让顶部两角落在窗口外，只留下底部圆角；
/// 外翻的肩部按物理像素逐行拼出（相邻同宽的行合并），边缘误差不超过半个像素。
pub fn blur_pieces(shapes: &[GlassShape], ppp: f32) -> Vec<BlurPiece> {
    let mut out = Vec::new();
    for shape in shapes {
        match shape {
            GlassShape::Docked {
                rect,
                dock,
                flare,
                flare_h,
                radius,
            } => {
                if rect.width() <= 0.0 || rect.height() <= 0.0 {
                    continue;
                }
                // 在贴顶坐标系里按刘海拆块，再把每块映射到当前停靠边。
                let (map, frame) = shape::EdgeMap::of(*rect, *dock);
                let mut pieces = blur_pieces(
                    &[GlassShape::Notch {
                        rect: frame,
                        flare: *flare,
                        flare_h: *flare_h,
                        radius: *radius,
                    }],
                    ppp,
                );
                let anchor = map.apply(Pos2::ZERO);
                let edge = (anchor.x * ppp).round();
                for p in &mut pieces {
                    let (x, y, w, h) = (p.x, p.y, p.w, p.h);
                    if *dock == Dock::Bottom {
                        p.y = (anchor.y * ppp).round() - y - h;
                        continue;
                    }
                    *p = BlurPiece {
                        x: if *dock == Dock::Left {
                            edge + y
                        } else {
                            edge - y - h
                        },
                        y: x,
                        w: h,
                        h: w,
                        radius: p.radius,
                    };
                }
                out.extend(pieces);
            }
            GlassShape::Notch {
                rect,
                flare,
                flare_h,
                radius,
            } => {
                if rect.width() <= 0.0 || rect.height() <= 0.0 {
                    continue;
                }
                let r = radius
                    .min(rect.height() * 0.5)
                    .min(rect.width() * 0.5)
                    .max(0.0)
                    * ppp;
                let fh = flare_h.min(rect.height() * 0.5).max(0.5) * ppp;
                let (x0, x1, y0, y1) = (
                    (rect.left() * ppp).round(),
                    (rect.right() * ppp).round(),
                    (rect.top() * ppp).round(),
                    (rect.bottom() * ppp).round(),
                );
                if *flare <= 0.01 {
                    out.push(BlurPiece {
                        x: x0,
                        y: y0,
                        w: x1 - x0,
                        h: y1 - y0,
                        radius: r,
                    });
                    continue;
                }
                out.push(BlurPiece {
                    x: x0,
                    y: y0 - r,
                    w: x1 - x0,
                    h: y1 - y0 + r,
                    radius: r,
                });
                let rows = fh.ceil() as i32;
                let mut i = 0;
                while i < rows {
                    let wing = |row: i32| {
                        let t = ((row as f32 + 0.5) / fh).min(1.0);
                        (flare * ppp * 0.5 * (1.0 + (std::f32::consts::PI * t).cos())).round()
                    };
                    let w = wing(i);
                    if w < 1.0 {
                        break;
                    }
                    let mut h = 1;
                    while i + h < rows && wing(i + h) == w {
                        h += 1;
                    }
                    let y = y0 + i as f32;
                    out.push(BlurPiece {
                        x: x0 - w,
                        y,
                        w,
                        h: h as f32,
                        radius: 0.0,
                    });
                    out.push(BlurPiece {
                        x: x1,
                        y,
                        w,
                        h: h as f32,
                        radius: 0.0,
                    });
                    i += h;
                }
            }
            GlassShape::Round(r, radius) => {
                let (x, y, right, bottom) = (
                    (r.left() * ppp).round(),
                    (r.top() * ppp).round(),
                    (r.right() * ppp).round(),
                    (r.bottom() * ppp).round(),
                );
                let (w, h) = (right - x, bottom - y);
                if w <= 0.0 || h <= 0.0 {
                    continue;
                }
                // 收起动画先按物理边界取整，再限制圆角，避免上下圆弧在中线交叠。
                out.push(BlurPiece {
                    x,
                    y,
                    w,
                    h,
                    radius: (radius * ppp).max(0.0).min(w.min(h) * 0.5),
                });
            }
            GlassShape::Outline(points) => {
                // 任意轮廓只能退化为外接矩形；岛体本身走 Notch，不会用到这里。
                let b = Rect::from_points(points);
                if b.is_positive() {
                    out.push(BlurPiece {
                        x: (b.left() * ppp).round(),
                        y: (b.top() * ppp).round(),
                        w: (b.width() * ppp).round(),
                        h: (b.height() * ppp).round(),
                        radius: 0.0,
                    });
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod blur_piece_tests {
    use eframe::egui::Vec2;
    use super::*;

    fn covered(pieces: &[BlurPiece], x: f32, y: f32) -> bool {
        pieces.iter().any(|p| {
            if !(x >= p.x && x < p.x + p.w && y >= p.y && y < p.y + p.h) {
                return false;
            }
            // 圆角：只判断四角的圆弧外侧
            let r = p.radius;
            let cx = x.clamp(p.x + r, p.x + p.w - r);
            let cy = y.clamp(p.y + r, p.y + p.h - r);
            (x - cx).powi(2) + (y - cy).powi(2) <= r * r + 1e-3
        })
    }

    #[test]
    fn blur_follows_the_island_outline_not_its_bounding_box() {
        for ppp in [1.0, 1.25, 1.5, 2.0] {
            let rect = Rect::from_min_size(Pos2::new(110.0, 0.0), Vec2::new(419.0, 140.0));
            let shape = GlassShape::Notch {
                rect,
                flare: 17.6,
                flare_h: 16.0,
                radius: 33.0,
            };
            let pieces = blur_pieces(std::slice::from_ref(&shape), ppp);
            let outline = shape.outline();
            // 轮廓内部的点都被模糊覆盖，外部（含底部圆角外、肩部外）都不覆盖；边缘留 1.5 像素容差。
            let inside = |x: f32, y: f32| {
                let mut c = false;
                let mut prev = *outline.last().unwrap();
                for &next in &outline {
                    if (next.y > y) != (prev.y > y)
                        && x < (prev.x - next.x) * (y - next.y) / (prev.y - next.y) + next.x
                    {
                        c = !c;
                    }
                    prev = next;
                }
                c
            };
            let mut checked = 0;
            for yi in 0..(150.0 * ppp) as i32 {
                for xi in ((80.0 * ppp) as i32..(560.0 * ppp) as i32).step_by(3) {
                    let (x, y) = (xi as f32 + 0.5, yi as f32 + 0.5);
                    let (lx, ly) = (x / ppp, y / ppp);
                    let deep_in = inside(lx, ly)
                        && [(-1.5, 0.0), (1.5, 0.0), (0.0, 1.5), (0.0, -1.5)]
                            .iter()
                            .all(|(dx, dy)| inside(lx + dx / ppp, (ly + dy / ppp).max(0.01)));
                    let far_out = !inside(lx, ly)
                        && [(-1.5, 0.0), (1.5, 0.0), (0.0, 1.5), (0.0, -1.5)]
                            .iter()
                            .all(|(dx, dy)| !inside(lx + dx / ppp, ly + dy / ppp));
                    if deep_in {
                        assert!(
                            covered(&pieces, x, y),
                            "{ppp} 缩放下岛体内 ({x},{y}) 没有模糊"
                        );
                        checked += 1;
                    }
                    if far_out && y >= 0.0 {
                        assert!(
                            !covered(&pieces, x, y),
                            "{ppp} 缩放下岛体外 ({x},{y}) 不能出现模糊"
                        );
                    }
                }
            }
            assert!(checked > 1000);
            assert!(pieces.len() < 60, "肩部合并后块数应很少：{}", pieces.len());
        }
    }

    #[test]
    fn docked_blur_follows_the_mapped_outline() {
        for dock in [Dock::Left, Dock::Right, Dock::Bottom] {
            for ppp in [1.0, 1.5] {
                let x = if dock == Dock::Left { 0.0 } else { 81.0 };
                let shape = GlassShape::Docked {
                    rect: Rect::from_min_size(Pos2::new(x, 200.0), Vec2::new(419.0, 140.0)),
                    dock,
                    flare: 17.6,
                    flare_h: 16.0,
                    radius: 33.0,
                };
                let pieces = blur_pieces(std::slice::from_ref(&shape), ppp);
                let outline = shape.outline();
                let inside = |x: f32, y: f32| {
                    let mut c = false;
                    let mut prev = *outline.last().unwrap();
                    for &next in &outline {
                        if (next.y > y) != (prev.y > y)
                            && x < (prev.x - next.x) * (y - next.y) / (prev.y - next.y) + next.x
                        {
                            c = !c;
                        }
                        prev = next;
                    }
                    c
                };
                let mut checked = 0;
                for yi in ((170.0 * ppp) as i32..(370.0 * ppp) as i32).step_by(2) {
                    for xi in (0..(500.0 * ppp) as i32).step_by(3) {
                        let (px, py) = (xi as f32 + 0.5, yi as f32 + 0.5);
                        let (lx, ly) = (px / ppp, py / ppp);
                        let near = [(-1.5, 0.0), (1.5, 0.0), (0.0, 1.5), (0.0, -1.5)];
                        let deep_in = inside(lx, ly)
                            && near.iter().all(|(dx, dy)| {
                                inside((lx + dx / ppp).clamp(0.01, 499.99), ly + dy / ppp)
                            });
                        let far_out = !inside(lx, ly)
                            && near
                                .iter()
                                .all(|(dx, dy)| !inside(lx + dx / ppp, ly + dy / ppp));
                        if deep_in {
                            assert!(
                                covered(&pieces, px, py),
                                "{dock:?} {ppp}: 岛体内 ({px},{py}) 没有模糊"
                            );
                            checked += 1;
                        }
                        let on_canvas =
                            lx > 0.5 && lx < 499.5 && (dock != Dock::Bottom || ly < 340.0);
                        if far_out && on_canvas {
                            assert!(
                                !covered(&pieces, px, py),
                                "{dock:?} {ppp}: 岛体外 ({px},{py}) 不能有模糊"
                            );
                        }
                    }
                }
                assert!(checked > 1000);
            }
        }
    }

    #[test]
    fn collapsing_pill_blur_radius_fits_the_physical_bounds() {
        for ppp in [1.0, 1.25, 1.5, 2.0] {
            for height in [30.02, 30.3, 30.49, 30.5, 30.8, 31.0, 31.2, 32.1, 35.3] {
                let rect = Rect::from_min_size(Pos2::new(230.23, 6.0), Vec2::new(179.31, height));
                let radius = 15.0 + (height - 30.0) * 0.1;
                let pieces = blur_pieces(&[GlassShape::Round(rect, radius)], ppp);
                assert_eq!(pieces.len(), 1);
                let p = pieces[0];
                assert!(
                    p.radius * 2.0 <= p.w.min(p.h),
                    "收起时圆弧不能超过物理边界：ppp={ppp}, height={height}, piece={p:?}"
                );
                assert_eq!(
                    p.x + p.w,
                    (rect.right() * ppp).round(),
                    "模糊与岛体右边界应使用同一像素位置"
                );
                assert_eq!(
                    p.y + p.h,
                    (rect.bottom() * ppp).round(),
                    "模糊与岛体下边界应使用同一像素位置"
                );
            }
        }
    }

    #[test]
    fn no_flare_blur_is_one_plain_rounded_rectangle() {
        let shape = GlassShape::Notch {
            rect: Rect::from_min_size(Pos2::new(110.0, 20.0), Vec2::new(419.0, 140.0)),
            flare: 0.0,
            flare_h: 16.0,
            radius: 33.0,
        };
        let pieces = blur_pieces(&[shape], 1.0);
        assert_eq!(pieces.len(), 1);
        assert_eq!(
            (
                pieces[0].x,
                pieces[0].y,
                pieces[0].w,
                pieces[0].h,
                pieces[0].radius
            ),
            (110.0, 20.0, 419.0, 140.0, 33.0)
        );
    }

    #[test]
    fn rounded_rectangles_and_empty_shapes() {
        let pieces = blur_pieces(
            &[GlassShape::Round(
                Rect::from_min_size(Pos2::new(10.0, 20.0), Vec2::new(100.0, 40.0)),
                10.0,
            )],
            1.5,
        );
        assert_eq!(
            pieces,
            vec![BlurPiece {
                x: 15.0,
                y: 30.0,
                w: 150.0,
                h: 60.0,
                radius: 15.0
            }]
        );
        assert!(blur_pieces(
            &[GlassShape::Notch {
                rect: Rect::NOTHING,
                flare: 5.0,
                flare_h: 8.0,
                radius: 12.0
            }],
            1.0
        )
        .is_empty());
        // 极简细条：没有肩部，只有一块
        let tiny = blur_pieces(
            &[GlassShape::Notch {
                rect: Rect::from_min_size(Pos2::new(298.0, 0.0), Vec2::new(44.0, 4.5)),
                flare: 0.0,
                flare_h: 8.0,
                radius: 2.25,
            }],
            1.25,
        );
        assert_eq!(tiny.len(), 1);
    }
}
