//! macOS 电源状态读取。

use std::process::Command;

fn parse_pmset(text: &str) -> (Option<u8>, bool) {
    let percent = text.find('%').and_then(|at| {
        let digits = text[..at]
            .chars()
            .rev()
            .take_while(|c| c.is_ascii_digit())
            .collect::<String>();
        digits.chars().rev().collect::<String>().parse::<u8>().ok()
    });
    let charging =
        text.contains("AC Power") || text.contains("; charging;") || text.contains("; charged;");
    (percent, charging)
}

/// 返回电池百分比和是否接通外部电源。
pub fn read() -> (Option<u8>, bool) {
    let Ok(output) = Command::new("/usr/bin/pmset").args(["-g", "batt"]).output() else {
        return (None, true);
    };
    if !output.status.success() {
        return (None, true);
    }
    parse_pmset(&String::from_utf8_lossy(&output.stdout))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_battery_and_ac_state() {
        assert_eq!(
            parse_pmset(
                "Now drawing from 'Battery Power'\n -InternalBattery-0 (id=1)\t82%; discharging;"
            ),
            (Some(82), false)
        );
        assert_eq!(
            parse_pmset("Now drawing from 'AC Power'\n -InternalBattery-0 (id=1)\t64%; charging;"),
            (Some(64), true)
        );
        assert_eq!(parse_pmset("no battery"), (None, false));
    }
}
