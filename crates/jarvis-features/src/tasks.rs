//! 待办领域模型与本地文件格式。
//!
//! CRUD、重复规则、提醒判定都保持平台无关；调用方显式传入数据目录。

use std::fs;
use std::path::Path;

#[derive(Clone, Debug, Default)]
pub struct TodoItem {
    pub text: String,
    /// 一次性待办：完成日期；每周重复：最近一次完成的日期（只算当天）。YYYY-MM-DD
    pub done_on: Option<String>,
    /// 本地日期与时间：YYYY-MM-DD HH:MM；每周重复只用其中的时间。
    pub due: Option<String>,
    pub reminded: bool,
    /// 每周重复：bit0 = 周一 … bit6 = 周日；0 = 不重复（一次性待办）。
    pub repeat: u8,
    /// 每周重复：当天已提醒的日期，第二天自动重新提醒。
    pub reminded_on: Option<String>,
}

pub const WEEKDAY_NAMES: [&str; 7] = ["一", "二", "三", "四", "五", "六", "日"];
const WEEKDAY_NAMES_ENGLISH: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];

pub fn weekday_names(english: bool) -> &'static [&'static str; 7] {
    if english { &WEEKDAY_NAMES_ENGLISH } else { &WEEKDAY_NAMES }
}
pub const REPEAT_ALL: u8 = 0b111_1111;
pub const REPEAT_WORKDAYS: u8 = 0b001_1111;
pub const REPEAT_WEEKEND: u8 = 0b110_0000;

fn weekday_bit(date: &str) -> Option<u8> {
    use chrono::Datelike;
    let day = chrono::NaiveDate::parse_from_str(date.get(..10)?, "%Y-%m-%d").ok()?;
    Some(1 << day.weekday().num_days_from_monday())
}

/// 「每天」「工作日」「周末」「每周一、三、五」。
pub fn repeat_label(mask: u8, english: bool) -> String {
    match mask & REPEAT_ALL {
        0 => if english { "Does not repeat" } else { "不重复" }.into(),
        REPEAT_ALL => if english { "Daily" } else { "每天" }.into(),
        REPEAT_WORKDAYS => if english { "Weekdays" } else { "工作日" }.into(),
        REPEAT_WEEKEND => if english { "Weekends" } else { "周末" }.into(),
        mask => {
            let days: Vec<&str> = (0..7)
                .filter(|i| mask & (1 << i) != 0)
                .map(|i| weekday_names(english)[i])
                .collect();
            if english { format!("Every {}", days.join(", ")) } else { format!("每周{}", days.join("、")) }
        }
    }
}

/// 列表里的短标签：「每天」「工作日」「周末」「周一三五」。
pub fn repeat_tag(mask: u8, english: bool) -> String {
    match mask & REPEAT_ALL {
        0 => String::new(),
        REPEAT_ALL => if english { "Daily" } else { "每天" }.into(),
        REPEAT_WORKDAYS => if english { "Weekdays" } else { "工作日" }.into(),
        REPEAT_WEEKEND => if english { "Weekends" } else { "周末" }.into(),
        mask => {
            let days: Vec<&str> = (0..7)
                .filter(|i| mask & (1 << i) != 0)
                .map(|i| weekday_names(english)[i])
                .collect();
            if english { days.join("/") } else { format!("周{}", days.join("")) }
        }
    }
}

impl TodoItem {
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            ..Self::default()
        }
    }

    pub fn is_repeating(&self) -> bool {
        self.repeat & REPEAT_ALL != 0
    }

    /// 这一天是否要做：一次性待办每天都显示；重复待办只在选中的星期几显示。
    pub fn scheduled_on(&self, today: &str) -> bool {
        !self.is_repeating() || weekday_bit(today).is_some_and(|bit| self.repeat & bit != 0)
    }

    /// 今天是否已完成：重复待办第二天自动变回未完成。
    pub fn done_for(&self, today: &str) -> bool {
        if self.is_repeating() {
            self.done_on.as_deref() == Some(today)
        } else {
            self.done_on.is_some()
        }
    }

    /// 勾选 / 取消勾选。
    pub fn toggle(&mut self, today: &str) {
        self.done_on = if self.done_for(today) {
            None
        } else {
            Some(today.to_string())
        };
    }

    /// `now` 为 `YYYY-MM-DD HH:MM`。一次性待办按完整时间提醒一次；
    /// 重复待办在每个选中的日子到点提醒一次。
    pub fn reminder_due(&self, now: &str) -> bool {
        let Some(due) = self.due.as_deref() else {
            return false;
        };
        let today = now.get(..10).unwrap_or("");
        if self.done_for(today) {
            return false;
        }
        if !self.is_repeating() {
            return !self.reminded && due <= now;
        }
        let (Some(at), Some(clock)) = (due.get(11..16), now.get(11..16)) else {
            return false;
        };
        self.scheduled_on(today) && self.reminded_on.as_deref() != Some(today) && at <= clock
    }

    pub fn mark_reminded(&mut self, now: &str) {
        if self.is_repeating() {
            self.reminded_on = now.get(..10).map(str::to_string);
        } else {
            self.reminded = true;
        }
    }

    /// 悬停提示里的提醒说明。
    pub fn reminder_text(&self, english: bool) -> Option<String> {
        let due = self.due.as_deref()?;
        Some(if self.is_repeating() {
            format!(
                "{} {}",
                repeat_label(self.repeat, english),
                due.get(11..16).unwrap_or(due)
            )
        } else {
            due.to_string()
        })
    }
}

#[derive(Clone, Debug, Default)]
pub struct TodoList {
    pub items: Vec<TodoItem>,
}

impl TodoList {
    pub fn load(data_dir: &Path) -> Self {
        fs::read_to_string(data_dir.join("todo.txt"))
            .map(|text| Self::parse(&text))
            .unwrap_or_default()
    }

    pub fn parse(text: &str) -> Self {
        let mut list = Self::default();
        {
            for line in text.lines() {
                if line.trim().is_empty() {
                    continue;
                }
                // 格式：<x 或 o>|<完成日期或 ->|正文；也接受纯文本行（视为未完成）
                if !line.contains('|') {
                    list.items.push(TodoItem::new(line.trim()));
                    continue;
                }
                // 每周重复的标记写成 `r<星期位>`（旧版本读到会当作未完成的普通待办）。
                let mut parts = line.splitn(3, '|');
                let flag = parts.next().unwrap_or("o");
                let when = parts.next().unwrap_or("-");
                let raw = parts.next().unwrap_or("").trim();
                let repeat = flag
                    .strip_prefix('r')
                    .and_then(|bits| bits.parse::<u8>().ok())
                    .unwrap_or(0)
                    & REPEAT_ALL;
                let (due, reminded_field, text) = if let Some(rest) = raw.strip_prefix("@due:") {
                    let mut fields = rest.splitn(3, '|');
                    let due = fields.next().unwrap_or("").to_string();
                    let reminded = fields.next().unwrap_or("0").to_string();
                    (Some(due), reminded, fields.next().unwrap_or("").to_string())
                } else {
                    (None, "0".to_string(), raw.to_string())
                };
                if text.is_empty() {
                    continue;
                }
                let done = (flag == "x" || repeat != 0) && when != "-";
                list.items.push(TodoItem {
                    text,
                    due,
                    repeat,
                    reminded: repeat == 0 && reminded_field == "1",
                    reminded_on: (repeat != 0 && reminded_field.len() == 10)
                        .then_some(reminded_field),
                    done_on: done.then(|| when.to_string()),
                });
            }
        }
        list
    }

    pub fn save(&self, data_dir: &Path) {
        let body = self.serialize();
        let path = data_dir.join("todo.txt");
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let _ = atomic_write(&path, body.as_bytes());
    }

    pub fn serialize(&self) -> String {
        self.items
            .iter()
            .map(|i| {
                let state = if i.is_repeating() {
                    format!(
                        "r{}|{}",
                        i.repeat & REPEAT_ALL,
                        i.done_on.as_deref().unwrap_or("-")
                    )
                } else {
                    i.done_on
                        .as_ref()
                        .map(|d| format!("x|{d}"))
                        .unwrap_or_else(|| "o|-".into())
                };
                let text = i.text.replace(['\n', '\r'], " ");
                let reminded = if i.is_repeating() {
                    i.reminded_on.clone().unwrap_or_else(|| "0".into())
                } else {
                    (i.reminded as u8).to_string()
                };
                match &i.due {
                    Some(due) => format!("{state}|@due:{due}|{reminded}|{text}\n"),
                    None => format!("{state}|{text}\n"),
                }
            })
            .collect()
    }

    pub fn done_today(&self, today: &str) -> usize {
        self.items
            .iter()
            .filter(|i| i.done_on.as_deref() == Some(today))
            .count()
    }

    /// 今天要做的待办（不在今天的重复待办除外）中，(已完成, 总数)。
    pub fn progress(&self, today: &str) -> (usize, usize) {
        let scheduled = self.items.iter().filter(|i| i.scheduled_on(today));
        let (mut done, mut total) = (0, 0);
        for item in scheduled {
            total += 1;
            if item.done_for(today) {
                done += 1;
            }
        }
        (done, total)
    }

    /// 今天未完成在前，其他日期的未完成其次，已完成沉底；原始存储顺序不变。
    pub fn display_order(&self, today: &str) -> Vec<usize> {
        let mut order: Vec<_> = (0..self.items.len()).collect();
        order.sort_by_key(|&i| {
            let item = &self.items[i];
            (item.done_for(today), !item.scheduled_on(today))
        });
        order
    }
}

fn atomic_write(path: &Path, body: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    use std::sync::atomic::{AtomicU64, Ordering};
    static SERIAL: AtomicU64 = AtomicU64::new(0);
    let mut name = path
        .file_name()
        .ok_or_else(|| std::io::Error::other("missing file name"))?
        .to_os_string();
    name.push(format!(".{}-{}.tmp", std::process::id(), SERIAL.fetch_add(1, Ordering::Relaxed)));
    let tmp = path.with_file_name(name);
    let result = (|| {
        let mut file = std::fs::OpenOptions::new().write(true).create_new(true).open(&tmp)?;
        file.write_all(body)?;
        file.sync_all()?;
        drop(file);
        std::fs::rename(&tmp, path)
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repeated_tasks_follow_weekday_mask_and_remind_once_per_day() {
        let mut task = TodoItem::new("站会");
        task.repeat = REPEAT_WORKDAYS;
        task.due = Some("2026-11-04 09:30".into());
        assert!(task.scheduled_on("2026-11-04"));
        assert!(!task.scheduled_on("2026-11-08"));
        assert!(task.reminder_due("2026-11-04 09:30"));
        task.mark_reminded("2026-11-04 09:30");
        assert!(!task.reminder_due("2026-11-04 10:00"));
        assert!(task.reminder_due("2026-11-05 09:30"));
    }

    #[test]
    fn todo_file_roundtrip_preserves_due_repeat_and_completion() {
        let mut done = TodoItem::new("交周报");
        done.done_on = Some("2026-11-04".into());
        let mut repeated = TodoItem::new("健身");
        repeated.repeat = 0b000_0101;
        repeated.due = Some("2026-11-04 19:00".into());
        repeated.reminded_on = Some("2026-11-04".into());
        let list = TodoList { items: vec![done, repeated] };
        let restored = TodoList::parse(&list.serialize());
        assert_eq!(restored.serialize(), list.serialize());
        assert_eq!(restored.progress("2026-11-04"), (1, 2));
    }
}
