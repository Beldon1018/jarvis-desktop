//! 显示器枚举协议。

use crate::PlatformError;

/// 物理像素矩形，统一为左上原点。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DisplayRect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl DisplayRect {
    pub fn width(self) -> i32 {
        (self.right - self.left).max(0)
    }

    pub fn height(self) -> i32 {
        (self.bottom - self.top).max(0)
    }

    pub fn contains(self, point: (i32, i32)) -> bool {
        (self.left..self.right).contains(&point.0) && (self.top..self.bottom).contains(&point.1)
    }
}

/// 平台无关显示器描述。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DisplayInfo {
    pub id: String,
    pub label: String,
    pub bounds: DisplayRect,
    pub work_area: DisplayRect,
    pub primary: bool,
    pub dpi: u32,
    pub refresh_millihertz: u32,
}

pub trait DisplayProvider: Send + Sync {
    fn displays(&self) -> Result<Vec<DisplayInfo>, PlatformError>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rect_uses_half_open_coordinates() {
        let rect = DisplayRect {
            left: 10,
            top: 20,
            right: 30,
            bottom: 40,
        };
        assert!(rect.contains((10, 20)));
        assert!(rect.contains((29, 39)));
        assert!(!rect.contains((30, 39)));
        assert_eq!((rect.width(), rect.height()), (20, 20));
    }
}
