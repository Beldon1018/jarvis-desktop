//! 探头猫。坐标以常驻槽的中心线 / 上沿为基准，不以窗口或显示器为基准。
use super::{Expression, Eye, Pet, PetState};
use crate::anim::smoothstep;
use crate::{
    paint::Card,
    skin_paint::{self, Palette},
};
use eframe::{
    egui::{self, Color32, Stroke},
    epaint::{CubicBezierShape, EllipseShape},
};
use qiyu_ui::mascot::REST_EYES;

// 旧表情图集和麦克风使用 48×30 的脸部画布，不是猫身体的包围盒。
pub(crate) const FACE_SCALE: f32 = 0.63;
pub(crate) const PAW: Color32 = Color32::from_rgb(234, 222, 207);
pub(crate) const GOLD: Color32 = Color32::from_rgb(255, 228, 163);
const INK: Color32 = Color32::from_rgb(39, 49, 56);

fn oval(c: &Card, x: f32, y: f32, rx: f32, ry: f32, color: Color32) {
    c.painter.add(EllipseShape::filled(
        c.pos(x, y),
        egui::vec2(rx, ry) * c.s,
        color,
    ));
}

/// 在原生金眼睛上做慢眨或张望，不在驻足几秒后突然换成另一张脸。
pub(super) fn ambient_eyes(expr: Expression, t: f32, eyes: &mut [Eye; 2], gaze: &mut [f32; 2]) {
    use Expression::*;
    let beat = smoothstep(0.12, 0.40, t) * (1.0 - smoothstep(0.55, 0.96, t));
    match expr {
        Wink => eyes[1].height *= 1.0 - beat,
        SideGlance | Peek | Scan | Search => {
            let back = smoothstep(1.05, 1.38, t) * (1.0 - smoothstep(1.72, 2.18, t));
            gaze[0] = (gaze[0] + 2.6 * (back - beat)).clamp(-3.0, 3.0);
        }
        _ => {
            for eye in eyes {
                eye.height *= 1.0 - 0.96 * beat;
            }
        }
    }
}

// 只转脑袋。眼睛、耳朵和鼻子用了同一个支点，身体、爪和岛的基线都不动。
struct Head {
    x: f32,
    y: f32,
    sin: f32,
    cos: f32,
}

impl Head {
    fn point(&self, x: f32, y: f32) -> (f32, f32) {
        (
            self.x + x * self.cos - y * self.sin,
            self.y + x * self.sin + y * self.cos,
        )
    }
    fn patch<const N: usize>(
        &self,
        c: &Card,
        points: [(f32, f32); N],
        fill: Color32,
        rim: Option<Color32>,
    ) {
        let points: Vec<_> = points
            .into_iter()
            .map(|(x, y)| {
                let (x, y) = self.point(x, y);
                c.pos(x, y)
            })
            .collect();
        let stroke = rim.map_or(Stroke::NONE, |color| Stroke::new(0.52 * c.s, color));
        c.painter
            .add(egui::Shape::convex_polygon(points, fill, stroke));
    }
    fn spot(&self, c: &Card, x: f32, y: f32, rx: f32, ry: f32, ink: Color32) {
        let (x, y) = self.point(x, y);
        oval(c, x, y, rx, ry, ink);
    }
    fn line<const N: usize>(&self, c: &Card, points: [(f32, f32); N], width: f32, ink: Color32) {
        c.path(&points.map(|(x, y)| self.point(x, y)), width, ink);
    }
}

const COAT: Color32 = Color32::from_rgb(155, 174, 188);
const RIM: Color32 = Color32::from_rgb(195, 205, 208);
const CREAM: Color32 = Color32::from_rgb(247, 230, 209);
const ROSE: Color32 = Color32::from_rgb(239, 179, 176);
const GLINT: Color32 = Color32::from_rgb(255, 250, 237);
const EYE_Y: f32 = 0.70;

fn ear(c: &Card, head: &Head, side: f32, perk: f32, sleeping: bool) {
    let h = if sleeping { 7.65 } else { 8.85 } + 1.15 * perk;
    // 顶端留一小段圆弧，不用尖三角。镜像后仍按相同绕序填色。
    let reflect = |p: &mut [(f32, f32)]| {
        for v in p.iter_mut() {
            v.0 *= side;
        }
        if side < 0.0 {
            p.reverse();
        }
    };
    let mut outer = [
        (2.75, -4.3),
        (6.85, -h + 0.45),
        (7.70, -h),
        (8.26, -h + 0.06),
        (8.66, -h + 0.65),
        (9.05, -5.0),
        (8.80, -1.30),
        (5.0, -2.0),
    ];
    reflect(&mut outer);
    head.patch(c, outer, COAT, Some(RIM));
    let mut inside = [
        (4.80, -4.2),
        (7.20, -h + 1.54),
        (7.74, -h + 1.28),
        (8.03, -h + 1.74),
        (8.30, -4.0),
        (7.78, -2.7),
    ];
    reflect(&mut inside);
    head.patch(c, inside, ROSE, None);
}

fn curled_tail(c: &Card, cx: f32, follow: f32) {
    let fur = Color32::from_rgb(147, 166, 178);
    let joint = (-13.30, 17.4 - 1.75 * follow);
    let tip = (-10.8 + 0.48 * follow, joint.1 - 0.8 - 0.72 * follow);
    let stroke = |pts: [(f32, f32); 4], width, color| {
        c.painter.add(CubicBezierShape::from_points_stroke(
            pts.map(|(x, y)| c.pos(cx + x, y)),
            false,
            Color32::TRANSPARENT,
            Stroke::new(width * c.s, color),
        ));
    };
    stroke(
        [(-4.6, 22.15), (-11.5, 25.2), (-15.55, 21.0), joint],
        2.72,
        fur,
    );
    stroke(
        [
            joint,
            (joint.0 + 0.72, joint.1 - 1.64),
            (tip.0 - 0.65, tip.1 - 0.90),
            tip,
        ],
        2.47,
        PAW,
    );
    c.circle(cx + tip.0, tip.1, 1.22, PAW);
}

fn kitten_face(c: &Card, head: &Head, pet: &Pet, sleeping: bool) {
    let peek = pet.peek;
    // 两团浅毛只铺在鼻子下面，眼睛仍有自己的轮廓；不画在表情图集之上。
    for side in [-1.0, 1.0] {
        head.spot(c, side * 1.98, 3.74, 3.36, 2.00, CREAM);
        let blush = Color32::from_rgba_unmultiplied(234, 157, 156, (92.0 + 88.0 * peek.lift) as u8);
        head.spot(c, side * 7.25, 2.45, 1.46, 0.75, blush);
    }
    for (eye, side) in pet.eyes.iter().zip([-1.0, 1.0]) {
        let x = side * 4.03 + pet.gaze[0] * 0.09;
        let y = EYE_Y + pet.y * 0.18 + eye.y * 0.16 + pet.gaze[1] * 0.13;
        let ry = (eye.height / 4.4).clamp(0.0, 1.14) * (2.02 + 0.33 * peek.lift);
        if sleeping || ry < 0.48 {
            head.line(
                c,
                [
                    (x - 1.97, y - 0.27),
                    (x - 0.9, y + 0.37),
                    (x, y + 0.51),
                    (x + 0.9, y + 0.37),
                    (x + 1.97, y - 0.27),
                ],
                0.95,
                INK,
            );
        } else {
            head.spot(c, x, y, 2.39, ry, INK);
            head.spot(c, x, y + 0.05, 2.12, ry * 0.88, GOLD);
            let px = x + (pet.gaze[0] * 0.13).clamp(-0.42, 0.42);
            let py = y - 0.13 + pet.gaze[1] * 0.10;
            head.spot(c, px, py, 1.50, ry * 0.73, INK);
            if ry > 1.0 {
                head.spot(
                    c,
                    px - 0.46,
                    py - ry * 0.29,
                    0.64,
                    0.58_f32.min(ry * 0.29),
                    GLINT,
                );
            }
        }
    }
    let mouth = Color32::from_rgb(111, 86, 88);
    head.line(
        c,
        [
            (-1.28, 4.78),
            (-0.74, 4.99),
            (-0.33, 4.86),
            (0.0, 4.51),
            (0.35, 4.86),
            (0.78, 4.99),
            (1.28, 4.78),
        ],
        0.58,
        mouth,
    );
    head.patch(
        c,
        [
            (-1.12, 3.50),
            (-0.73, 3.20),
            (0.70, 3.20),
            (1.12, 3.49),
            (0.88, 3.85),
            (0.18, 4.40),
            (-0.18, 4.40),
            (-0.88, 3.85),
        ],
        Color32::from_rgb(149, 92, 98),
        None,
    );
}

/// 原生猫用圆脸、大瞳孔和奶油前爪；音乐道具和自定义表情仍以原来的眼位为基准。
pub(super) fn portrait<'a>(
    c: &Card<'a>,
    cx: f32,
    pet: &Pet,
    native_eyes: bool,
    palette: Option<Palette>,
) -> Card<'a> {
    let layer = c.painter.layer_id();
    let from = palette.map(|_| skin_paint::shape_count(c.ui.ctx(), layer));
    let peek = pet.peek;
    let sleeping = matches!(pet.state, PetState::Dozing | PetState::Sleeping);
    // 图集和道具是正面画布；它们接管脸时不对底下的脑袋单独施加旋转。
    let roll = if native_eyes && !sleeping {
        0.205 * peek.tilt
    } else {
        0.0
    };
    let (sin, cos) = roll.sin_cos();
    let hx = cx + REST_EYES[0] + 1.12 * peek.lift * pet.head_turn;
    let hy = REST_EYES[1] - EYE_Y - 3.20 * peek.lift + if sleeping { 0.55 } else { 0.0 };
    let head = Head {
        x: hx,
        y: hy,
        sin,
        cos,
    };
    curled_tail(c, cx, peek.tail);
    oval(
        c,
        cx - 4.52,
        20.60,
        8.30,
        4.15,
        Color32::from_rgb(113, 133, 150),
    );
    let chin = hy + 5.34;
    oval(
        c,
        cx + 2.80,
        (chin + 24.1) * 0.5,
        5.48,
        (24.1 - chin) * 0.5 + 0.65,
        Color32::from_rgb(127, 148, 162),
    );
    oval(
        c,
        cx + 3.05,
        (chin + 23.8) * 0.5,
        3.40,
        (23.8 - chin) * 0.5 + 0.59,
        Color32::from_rgb(220, 211, 199),
    );
    for side in [-1.0, 1.0] {
        let lead = if side * pet.head_turn >= 0.0 {
            peek.ear
        } else {
            0.36 * peek.ear + 0.40 * peek.lift
        };
        ear(c, &head, side, lead, sleeping);
    }
    // 轮廓底部比额头宽且平缓，两颊在逻辑点尺寸下仍能辨认。
    head.patch(
        c,
        [
            (0.0, -6.76),
            (3.28, -6.49),
            (6.05, -5.60),
            (8.12, -4.06),
            (9.48, -1.97),
            (9.94, 0.18),
            (9.85, 2.14),
            (9.10, 3.95),
            (7.63, 5.42),
            (5.45, 6.53),
            (2.82, 7.14),
            (0.0, 7.26),
            (-2.82, 7.14),
            (-5.45, 6.53),
            (-7.63, 5.42),
            (-9.10, 3.95),
            (-9.85, 2.14),
            (-9.94, 0.18),
            (-9.48, -1.97),
            (-8.12, -4.06),
            (-6.05, -5.60),
            (-3.28, -6.49),
        ],
        COAT,
        Some(RIM),
    );
    if native_eyes {
        kitten_face(c, &head, pet, sleeping);
    }
    for dx in [0.15, 6.45] {
        oval(
            c,
            cx + dx,
            23.61,
            2.71,
            1.62,
            Color32::from_rgb(142, 154, 160),
        );
        oval(c, cx + dx, 23.55, 2.40, 1.30, PAW);
    }
    if let Some(from) = from {
        skin_paint::tone_since(c.ui.ctx(), layer, from, |color, _| color);
    }
    let (eye_x, eye_y) = head.point(0.0, EYE_Y);
    c.shifted(eye_x, eye_y - 14.5).scaled(0.0, 14.5, FACE_SCALE)
}
