//! 两个可替换的原生角色。只消费 Pet 经现有帧钟更新的状态，不读系统，也不请求额外重绘。
use super::{Pet, PetState};
use crate::{
    paint::Card,
    skin_paint::{self, Palette},
};
use eframe::{
    egui::{Color32, Stroke},
    epaint::EllipseShape,
};
use qiyu_ui::mascot::Avatar;

pub(super) const SHELL: Color32 = Color32::from_rgb(32, 67, 78);
pub(super) const CAP: Color32 = Color32::from_rgb(239, 154, 83);
const MINT: Color32 = Color32::from_rgb(120, 226, 217);
const PAPER: Color32 = Color32::from_rgb(255, 233, 185);
const INK: Color32 = Color32::from_rgb(55, 52, 59);

pub(super) fn draw(kind: Avatar, c: &Card, cx: f32, pet: &Pet, palette: Option<Palette>) {
    let layer = c.painter.layer_id();
    let from = palette.map(|_| skin_paint::shape_count(c.ui.ctx(), layer));
    match kind {
        Avatar::Lens => lens(c, cx, pet),
        Avatar::Courier => courier(c, cx, pet),
        Avatar::PeekingCat => unreachable!(),
    }
    if let Some(from) = from {
        skin_paint::tone_since(c.ui.ctx(), layer, from, |color, _| color);
    }
}

/// 横向镜壳的尺寸固定；只有镜片对焦、跟随或休眠。
fn lens(c: &Card, cx: f32, pet: &Pet) {
    let sleep = matches!(pet.state, PetState::Dozing | PetState::Sleeping);
    let warn = pet.state == PetState::Worried;
    let joy = matches!(pet.state, PetState::Satisfied | PetState::Happy);
    let music = pet.state == PetState::Music;
    let beat = if music && crate::bar_layout::animations_enabled() {
        (pet.music_age * 3.5).sin()
    } else {
        0.0
    };
    let opening = if sleep {
        0.18
    } else if music || joy {
        1.0
    } else {
        (pet.eyes[0].height / 4.4).clamp(0.14, 1.0)
    };
    let iris = if warn {
        Color32::from_rgb(255, 188, 107)
    } else if joy {
        Color32::from_rgb(178, 242, 185)
    } else {
        MINT
    };
    let x = cx + pet.gaze[0] * 0.78;
    let y = 15.0 + pet.gaze[1] * 0.35;
    let radius = 3.9 + 0.9 * pet.peek.lift + 0.30 * beat;
    let oval = |x, y, rx, ry, fill, stroke: f32, rim| {
        c.painter.add(EllipseShape {
            center: c.pos(x, y),
            radius: eframe::egui::vec2(rx, ry) * c.s,
            fill,
            stroke: Stroke::new(stroke * c.s, rim),
        });
    };
    oval(
        cx,
        15.0,
        13.05,
        7.03,
        SHELL,
        0.85,
        Color32::from_rgb(147, 177, 183),
    );
    oval(
        cx,
        15.0,
        10.45,
        5.3,
        Color32::from_rgb(18, 42, 54),
        0.55,
        Color32::from_rgb(70, 108, 121),
    );
    for side in [-1.0, 1.0] {
        c.circle(
            cx + side * 11.52,
            15.0,
            0.70,
            if sleep { SHELL } else { iris },
        );
    }
    if sleep {
        c.seg(
            (cx - 4.2, 15.0),
            (cx + 4.2, 15.0),
            1.1,
            Color32::from_rgb(107, 154, 162),
        );
        return;
    }
    oval(
        x,
        y,
        radius,
        radius * opening,
        iris,
        0.55,
        Color32::from_rgb(133, 182, 188),
    );
    oval(
        x,
        y,
        radius * 0.62,
        radius * 0.65 * opening,
        Color32::from_rgb(22, 61, 75),
        0.0,
        SHELL,
    );
    if opening > 0.4 {
        c.circle(x - 0.75, y - 0.77, 0.84, Color32::from_rgb(235, 255, 249));
    }
}

/// 邮差按像素行合并色块；脚始终在同一行，递信只移动胳膊和信封。
fn courier(c: &Card, cx: f32, pet: &Pet) {
    const SPRITE: [&[u8]; 12] = [
        b"...oooo...",
        b"..ohhooo..",
        b".ooooooho.",
        b"..dssssd..",
        b"..dssss...",
        b"...sss....",
        b"..ttctt...",
        b".sttcttd..",
        b"..tttccs..",
        b"..dddd....",
        b"..dd.dd...",
        b".bbb.bbb..",
    ];
    let unit = 1.82;
    let x0 = cx - 11.20;
    let y0 = 4.08;
    let asleep = matches!(pet.state, PetState::Dozing | PetState::Sleeping);
    let joy = matches!(pet.state, PetState::Happy | PetState::Satisfied);
    let music = pet.state == PetState::Music;
    let beat = if music && crate::bar_layout::animations_enabled() {
        (pet.music_age * 4.2).sin()
    } else {
        0.0
    };
    let uniform = if pet.state == PetState::Worried {
        Color32::from_rgb(193, 123, 83)
    } else {
        Color32::from_rgb(87, 158, 160)
    };
    let color = |b| match b {
        b'o' => CAP,
        b'h' => PAPER,
        b's' => Color32::from_rgb(244, 200, 160),
        b't' => uniform,
        b'c' => Color32::from_rgb(161, 111, 80),
        b'b' => Color32::from_rgb(116, 92, 82),
        _ => INK,
    };
    for (row, line) in SPRITE.iter().enumerate() {
        let bob = if row < 9 { (beat * 0.90).round() } else { 0.0 };
        let mut start = 0;
        while start < line.len() {
            let code = line[start];
            let mut end = start + 1;
            while end < line.len() && line[end] == code {
                end += 1;
            }
            if code != b'.' {
                c.fill(
                    x0 + start as f32 * unit,
                    y0 + row as f32 * unit + bob,
                    (end - start) as f32 * unit,
                    unit + 0.06,
                    0.0,
                    color(code),
                );
            }
            start = end;
        }
    }
    let look = (pet.gaze[0] * 0.25).round();
    let y = y0 + 4.0 * unit + (beat * 0.90).round();
    for x in [3.6, 5.55] {
        c.fill(
            x0 + x * unit + look,
            y,
            1.24,
            if asleep { 0.48 } else { 1.57 },
            0.0,
            INK,
        );
    }
    let lift = if joy { 1.0 } else { pet.peek.lift };
    let ex = cx + 4.5 + 1.65 * lift;
    let ey = 16.4 - 3.05 * lift + beat * 0.42;
    c.fill(cx + 1.3, ey + 2.6, (ex - cx).max(2.0), 2.3, 0.0, uniform);
    c.fill(
        ex - 0.55,
        ey - 0.55,
        8.1,
        5.95,
        0.45,
        Color32::from_rgb(142, 98, 76),
    );
    c.fill(ex, ey, 7.0, 4.85, 0.2, PAPER);
    c.path(
        &[
            (ex + 0.40, ey + 0.70),
            (ex + 3.50, ey + 2.67),
            (ex + 6.55, ey + 0.70),
        ],
        0.65,
        Color32::from_rgb(163, 108, 79),
    );
}
