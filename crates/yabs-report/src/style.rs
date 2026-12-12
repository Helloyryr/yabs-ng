use serde::Serialize;
use unicode_width::UnicodeWidthChar;

pub const NARROW_MIN_WIDTH: usize = 40;
pub const MIN_RENDER_WIDTH: usize = 78;
pub const MAX_RENDER_WIDTH: usize = 88;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColorMode {
    Auto,
    Always,
    Never,
}

/// The common color palette for terminal escapes and exported share snapshots.
#[derive(Debug, Clone, Copy, Serialize)]
pub struct TerminalPalette {
    pub foreground: &'static str,
    pub background: &'static str,
    pub ansi16: [&'static str; 16],
}

pub const TERMINAL_PALETTE: TerminalPalette = TerminalPalette {
    foreground: "#e5efee",
    background: "#101518",
    ansi16: [
        "#101518", "#f4777e", "#83d996", "#f1c674", "#8fb8ef", "#c8a4ef", "#7dd7d8", "#d9e4e6",
        "#9aaab0", "#ffa5aa", "#a8f4b8", "#ffe0a4", "#abcfff", "#e1c3ff", "#9ef1ef", "#f7fbfc",
    ],
};

#[derive(Clone, Copy)]
enum Color {
    Red = 1,
    Green = 2,
    Yellow = 3,
    Magenta = 5,
    Cyan = 6,
}

impl Color {
    fn rgb(self) -> (u8, u8, u8) {
        let hex = TERMINAL_PALETTE.ansi16[self as usize];
        let value = u32::from_str_radix(&hex[1..], 16).expect("terminal palette uses #RRGGBB");
        ((value >> 16) as u8, (value >> 8) as u8, value as u8)
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Styler {
    pub enabled: bool,
}

impl Styler {
    pub fn new(enabled: bool) -> Self {
        Self { enabled }
    }

    fn wrap(&self, code: &str, text: &str) -> String {
        if self.enabled {
            format!("\x1b[{code}m{text}\x1b[0m")
        } else {
            text.to_string()
        }
    }

    pub fn dim(&self, s: &str) -> String {
        self.wrap("2", s)
    }

    pub fn bold(&self, s: &str) -> String {
        self.wrap("1", s)
    }

    fn foreground(&self, color: Color, bold: bool, text: &str) -> String {
        if !self.enabled {
            return text.to_owned();
        }
        let (r, g, b) = color.rgb();
        let emphasis = if bold { "1;" } else { "" };
        format!("\x1b[{emphasis}38;2;{r};{g};{b}m{text}\x1b[0m")
    }

    pub fn cyan(&self, s: &str) -> String {
        self.foreground(Color::Cyan, false, s)
    }

    pub fn bold_cyan(&self, s: &str) -> String {
        self.foreground(Color::Cyan, true, s)
    }

    pub fn green(&self, s: &str) -> String {
        self.foreground(Color::Green, false, s)
    }

    pub fn bold_green(&self, s: &str) -> String {
        self.foreground(Color::Green, true, s)
    }

    pub fn yellow(&self, s: &str) -> String {
        self.foreground(Color::Yellow, false, s)
    }

    pub fn bold_yellow(&self, s: &str) -> String {
        self.foreground(Color::Yellow, true, s)
    }

    pub fn red(&self, s: &str) -> String {
        self.foreground(Color::Red, false, s)
    }

    pub fn bold_red(&self, s: &str) -> String {
        self.foreground(Color::Red, true, s)
    }

    pub fn magenta(&self, s: &str) -> String {
        self.foreground(Color::Magenta, false, s)
    }
}

/// 遵循 NO_COLOR 与 TERM=dumb 规范，仅在 stdout 为交互式 TTY 时自动启用 ANSI 配色
pub fn detect_color_enabled(mode: ColorMode) -> bool {
    match mode {
        ColorMode::Always => true,
        ColorMode::Never => false,
        ColorMode::Auto => {
            if std::env::var_os("NO_COLOR")
                .map(|v| !v.is_empty())
                .unwrap_or(false)
            {
                return false;
            }
            if std::env::var("TERM").map(|t| t == "dumb").unwrap_or(false) {
                return false;
            }
            // SAFETY: standard POSIX isatty check on STDOUT_FILENO
            unsafe { libc::isatty(libc::STDOUT_FILENO) == 1 }
        }
    }
}

/// 读取当前终端列宽并限制在 40..=88 列（< 78 自动切窄屏紧凑卡片，桌面收敛至 78..=88 黄金阅读宽度）；
/// 优先支持 YABS_WIDTH 显式指定，其次交互式 TIOCGWINSZ，其次 COLUMNS，非 TTY 默认 88 列
pub fn detect_terminal_width() -> usize {
    if let Ok(cols) = std::env::var("YABS_WIDTH").and_then(|s| {
        s.parse::<usize>()
            .map_err(|_| std::env::VarError::NotPresent)
    }) {
        if cols > 0 {
            return cols.clamp(NARROW_MIN_WIDTH, MAX_RENDER_WIDTH);
        }
    }

    // SAFETY: POSIX isatty + TIOCGWINSZ ioctl on STDOUT_FILENO with zeroed winsize
    unsafe {
        if libc::isatty(libc::STDOUT_FILENO) == 1 {
            let mut ws: libc::winsize = std::mem::zeroed();
            if libc::ioctl(libc::STDOUT_FILENO, libc::TIOCGWINSZ, &mut ws) == 0 && ws.ws_col > 0 {
                return (ws.ws_col as usize).clamp(NARROW_MIN_WIDTH, MAX_RENDER_WIDTH);
            }
        }
    }

    if let Ok(cols) = std::env::var("COLUMNS").and_then(|s| {
        s.parse::<usize>()
            .map_err(|_| std::env::VarError::NotPresent)
    }) {
        if cols > 0 {
            return cols.clamp(NARROW_MIN_WIDTH, MAX_RENDER_WIDTH);
        }
    }
    MAX_RENDER_WIDTH
}

/// 精确计算去除 CSI ANSI 转义序列后的终端可见列宽（兼容 CJK 双宽字符与组合字符）
pub fn visible_width(s: &str) -> usize {
    let mut width = 0usize;
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\x1b' && chars.peek() == Some(&'[') {
            chars.next();
            for seq_c in chars.by_ref() {
                if ('@'..='~').contains(&seq_c) {
                    break;
                }
            }
        } else {
            width += c.width().unwrap_or(0);
        }
    }
    width
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn terminal_styles_use_the_exported_palette() {
        let palette = TERMINAL_PALETTE;
        for color in palette
            .ansi16
            .into_iter()
            .chain([palette.foreground, palette.background])
        {
            assert_eq!(color.len(), 7);
            assert!(
                color.starts_with('#') && color[1..].bytes().all(|byte| byte.is_ascii_hexdigit())
            );
        }
        let st = Styler::new(true);
        for (rendered, index) in [
            (st.red("text"), 1),
            (st.green("text"), 2),
            (st.yellow("text"), 3),
            (st.magenta("text"), 5),
            (st.cyan("text"), 6),
        ] {
            let rgb = u32::from_str_radix(&palette.ansi16[index][1..], 16).unwrap();
            let sgr = format!("38;2;{};{};{}", rgb >> 16, (rgb >> 8) & 255, rgb & 255);
            assert_eq!(rendered, format!("\x1b[{sgr}mtext\x1b[0m"));
        }
    }

    #[test]
    fn visible_width_ignores_ansi_csi_sequences_and_handles_cjk() {
        let st = Styler::new(true);
        let colored = format!("{} · {}", st.bold_green("[PASS]"), st.cyan("1265.8"));
        assert_eq!(visible_width(&colored), 15);

        let cjk = format!("{} 测试", st.bold_cyan("节点"));
        assert_eq!(visible_width(&cjk), 9); // 4 + 1 + 4
    }
}
