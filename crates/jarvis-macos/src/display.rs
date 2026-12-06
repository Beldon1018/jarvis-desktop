//! NSScreen → 平台无关显示器快照。

use jarvis_platform::display::{DisplayInfo, DisplayRect};
use objc2::MainThreadMarker;
use objc2_app_kit::NSScreen;

#[derive(Clone, Copy, Debug, PartialEq)]
struct ScreenFrame {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
}

fn to_rect(frame: ScreenFrame, reference_top: f64) -> DisplayRect {
    DisplayRect {
        left: frame.x.round() as i32,
        top: (reference_top - frame.y - frame.height).round() as i32,
        right: (frame.x + frame.width).round() as i32,
        bottom: (reference_top - frame.y).round() as i32,
    }
}

fn same_frame(a: ScreenFrame, b: ScreenFrame) -> bool {
    (a.x - b.x).abs() < 0.5
        && (a.y - b.y).abs() < 0.5
        && (a.width - b.width).abs() < 0.5
        && (a.height - b.height).abs() < 0.5
}

/// 枚举当前 NSScreen。坐标统一为左上原点，主屏以系统第一块屏幕为参考。
pub fn connected() -> Vec<DisplayInfo> {
    let Some(mtm) = MainThreadMarker::new() else {
        return Vec::new();
    };
    let screens = NSScreen::screens(mtm);
    let main_frame = screens.iter().next().map(|screen| screen.frame());
    let reference_top = main_frame
        .map(|frame| frame.origin.y + frame.size.height)
        .unwrap_or(0.0);
    let mut displays = screens
        .iter()
        .enumerate()
        .filter_map(|(index, screen)| {
            let frame = screen.frame();
            if frame.size.width <= 0.0 || frame.size.height <= 0.0 {
                return None;
            }
            let visible = screen.visibleFrame();
            let frame = ScreenFrame {
                x: frame.origin.x,
                y: frame.origin.y,
                width: frame.size.width,
                height: frame.size.height,
            };
            let visible = ScreenFrame {
                x: visible.origin.x,
                y: visible.origin.y,
                width: visible.size.width,
                height: visible.size.height,
            };
            let bounds = to_rect(frame, reference_top);
            let work_area = to_rect(visible, reference_top);
            let name = screen.localizedName().to_string();
            let primary = main_frame.is_some_and(|main| {
                same_frame(
                    frame,
                    ScreenFrame {
                        x: main.origin.x,
                        y: main.origin.y,
                        width: main.size.width,
                        height: main.size.height,
                    },
                )
            });
            Some(DisplayInfo {
                id: format!("mac-screen-{index}-{name}"),
                label: if primary {
                    format!("{name} · {} × {} · 主屏", bounds.width(), bounds.height())
                } else {
                    format!("{name} · {} × {}", bounds.width(), bounds.height())
                },
                bounds,
                work_area,
                primary,
                dpi: 96,
                refresh_millihertz: 0,
            })
        })
        .collect::<Vec<_>>();
    displays.sort_by(|a, b| (b.primary, a.bounds.left).cmp(&(a.primary, b.bounds.left)));
    displays
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_appkit_coordinates_to_top_left_origin() {
        let primary = ScreenFrame {
            x: 0.0,
            y: 0.0,
            width: 1920.0,
            height: 1080.0,
        };
        let secondary = ScreenFrame {
            x: -2560.0,
            y: -400.0,
            width: 2560.0,
            height: 1440.0,
        };
        assert_eq!(
            to_rect(primary, 1080.0),
            DisplayRect {
                left: 0,
                top: 0,
                right: 1920,
                bottom: 1080
            }
        );
        assert_eq!(
            to_rect(secondary, 1080.0),
            DisplayRect {
                left: -2560,
                top: 40,
                right: 0,
                bottom: 1480
            }
        );
    }

    #[test]
    fn frame_equality_uses_display_epsilon() {
        let frame = ScreenFrame {
            x: 0.0,
            y: 0.0,
            width: 1920.0,
            height: 1080.0,
        };
        assert!(same_frame(frame, ScreenFrame { x: 0.25, ..frame }));
        assert!(!same_frame(frame, ScreenFrame { x: 1.0, ..frame }));
    }
}
