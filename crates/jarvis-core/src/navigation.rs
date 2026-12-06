//! 内置页面身份。
//!
//! 页面使用稳定枚举作为领域身份，索引只用于兼容现有设置文件和 UI 数组。

/// 当前内置页面。数值顺序是持久化兼容顺序，不应随意调整。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(usize)]
pub enum Page {
    Music = 0,
    Focus = 1,
    Health = 2,
    Shelf = 3,
    Tasks = 4,
    Mail = 5,
    Quota = 6,
    Calendar = 7,
    Weather = 8,
    Performance = 9,
    Wireless = 10,
}

impl Page {
    pub const ALL: [Self; 11] = [
        Self::Music,
        Self::Focus,
        Self::Health,
        Self::Shelf,
        Self::Tasks,
        Self::Mail,
        Self::Quota,
        Self::Calendar,
        Self::Weather,
        Self::Performance,
        Self::Wireless,
    ];

    pub const fn index(self) -> usize {
        self as usize
    }

    pub fn from_index(index: usize) -> Option<Self> {
        Self::ALL.get(index).copied()
    }

    /// 产品级可见性。额度页保留枚举值只为兼容旧设置索引，不再出现在 UI。
    pub const fn is_user_visible(self) -> bool {
        !matches!(self, Self::Quota)
    }

    pub const fn shortcut_key(self) -> &'static str {
        match self {
            Self::Music => "music",
            Self::Focus => "focus",
            Self::Health => "health",
            Self::Shelf => "shelf",
            Self::Tasks => "tasks",
            Self::Mail => "mail",
            Self::Quota => "quota",
            Self::Calendar => "calendar",
            Self::Weather => "weather",
            Self::Performance => "performance",
            Self::Wireless => "wireless",
        }
    }
}

pub const PAGE_COUNT: usize = Page::ALL.len();
pub const PAGE_NAMES: [&str; PAGE_COUNT] = [
    "音乐",
    "专注",
    "健康",
    "置物架",
    "待办",
    "邮箱",
    "AI 额度",
    "日程",
    "天气",
    "系统性能",
    "无线设备",
];
pub const PAGE_NAMES_ENGLISH: [&str; PAGE_COUNT] = [
    "Music",
    "Focus",
    "Health",
    "Shelf",
    "Tasks",
    "Mail",
    "AI Usage",
    "Calendar",
    "Weather",
    "Performance",
    "Wireless",
];
pub const PAGE_SHORTCUT_KEYS: [&str; PAGE_COUNT] = [
    "music",
    "focus",
    "health",
    "shelf",
    "tasks",
    "mail",
    "quota",
    "calendar",
    "weather",
    "performance",
    "wireless",
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn page_indices_are_stable_and_unique() {
        for (index, page) in Page::ALL.into_iter().enumerate() {
            assert_eq!(page.index(), index);
            assert_eq!(Page::from_index(index), Some(page));
        }
        assert_eq!(Page::from_index(PAGE_COUNT), None);
    }

    #[test]
    fn metadata_arrays_follow_the_same_order() {
        for (index, page) in Page::ALL.into_iter().enumerate() {
            assert_eq!(PAGE_SHORTCUT_KEYS[index], page.shortcut_key());
            assert!(!PAGE_NAMES[index].is_empty());
            assert!(!PAGE_NAMES_ENGLISH[index].is_empty());
        }
        assert!(!Page::Quota.is_user_visible());
        assert!(Page::Music.is_user_visible());
    }

    #[test]
    fn saved_plugin_slots_interleave_and_new_plugins_append() {
        let builtin = [0usize, 1, 2];
        let plugins = [("saved".to_string(), 1usize)];
        let pages: Vec<_> = ordered_pages(&builtin, &plugins, ["new"].into_iter()).collect();
        assert!(matches!(pages[0], OrderedPage::Builtin(0)));
        assert!(matches!(pages[1], OrderedPage::Plugin("saved")));
        assert!(matches!(pages.last(), Some(OrderedPage::Plugin("new"))));
    }
}


/// 内置页与插件页在同一个槽位序列中的排序结果。
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum OrderedPage<'a> {
    Builtin(usize),
    Plugin(&'a str),
}

/// 把已保存的插件位置插入内置页之间；未保存的新插件追加在末尾。
pub fn ordered_pages<'a>(
    builtin: &'a [usize],
    plugins: &'a [(String, usize)],
    discovered: impl Iterator<Item = &'a str> + 'a,
) -> impl Iterator<Item = OrderedPage<'a>> + 'a {
    (0..=builtin.len())
        .flat_map(move |slot| {
            plugins
                .iter()
                .filter_map(move |(id, position)| {
                    (*position == slot).then_some(OrderedPage::Plugin(id))
                })
                .chain(builtin.get(slot).copied().map(OrderedPage::Builtin))
        })
        .chain(
            discovered
                .filter(move |id| !plugins.iter().any(|(saved, _)| saved == id))
                .map(OrderedPage::Plugin),
        )
}

/// 岛体停靠的屏幕边缘：上下为横向刘海 / 胶囊，左右两侧为竖向排列。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Dock {
    #[default]
    Top,
    Bottom,
    Left,
    Right,
}

impl Dock {
    pub const ALL: [Dock; 4] = [Dock::Top, Dock::Bottom, Dock::Left, Dock::Right];

    pub const fn key(self) -> &'static str {
        match self {
            Self::Top => "top",
            Self::Bottom => "bottom",
            Self::Left => "left",
            Self::Right => "right",
        }
    }

    pub fn parse(value: &str) -> Self {
        match value {
            "bottom" => Self::Bottom,
            "left" => Self::Left,
            "right" => Self::Right,
            _ => Self::Top,
        }
    }

    pub const fn is_side(self) -> bool {
        matches!(self, Self::Left | Self::Right)
    }
}
