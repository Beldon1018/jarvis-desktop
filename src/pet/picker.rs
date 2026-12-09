//! 选择器直接复用岛上的绘制器，不用易失真的第二套图标，也不推进常驻形象的动画。
use super::{Avatar, Pet};
use crate::paint::Card;
use eframe::egui::{self, pos2, vec2, Color32};

pub(crate) fn label(a: Avatar) -> &'static str {
    match a {
        Avatar::PeekingCat => crate::tr!("探头猫", "Peeking cat"),
        Avatar::Lens => crate::tr!("单眼光核", "Lumen eye"),
        Avatar::Courier => crate::tr!("像素邮差", "Pixel courier"),
    }
}
pub(crate) fn show(ui: &mut egui::Ui, chosen: &mut Avatar) -> bool {
    let mut changed = false;
    ui.label(egui::RichText::new(crate::tr!("内置形象", "Built-in mascots")).strong());
    let mut sample = Pet::default();
    ui.horizontal_wrapped(|ui| {
        for a in Avatar::ALL {
            let name = label(a);
            let sel = *chosen == a;
            let text = ui.painter().layout_no_wrap(
                name.to_owned(),
                egui::FontId::proportional(13.0),
                ui.visuals().text_color(),
            );
            let (rect, mut res) =
                ui.allocate_exact_size(vec2(51.0 + text.size().x, 40.0), egui::Sense::click());
            if res.clicked() && !sel {
                *chosen = a;
                changed = true;
                res.mark_changed();
            }
            res.widget_info(|| {
                egui::WidgetInfo::selected(
                    egui::WidgetType::SelectableLabel,
                    ui.is_enabled(),
                    *chosen == a,
                    name,
                )
            });
            if !ui.is_rect_visible(rect) {
                continue;
            }
            let v = ui.style().interact_selectable(&res, *chosen == a);
            ui.painter().rect(
                rect,
                7.0,
                v.weak_bg_fill,
                v.bg_stroke,
                egui::StrokeKind::Inside,
            );
            // 独立深色底便于在亮/暗设置主题里看清同一幅小像。
            let chip = egui::Rect::from_center_size(
                pos2(rect.left() + 20.0, rect.center().y),
                vec2(33.0, 30.0),
            );
            ui.painter()
                .rect_filled(chip, 6.0, Color32::from_rgb(29, 35, 47));
            let card = Card::new(ui, chip.min, chip.intersect(ui.clip_rect())).ghost();
            sample.draw_builtin(&card, chip.width() / 2.0, 0.0, None, a);
            ui.painter().galley(
                pos2(rect.left() + 42.0, rect.center().y - text.size().y / 2.0),
                text,
                v.text_color(),
            );
        }
    });
    changed
}
