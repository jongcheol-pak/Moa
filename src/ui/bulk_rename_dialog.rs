//! 일괄 이름 바꾸기 대화 (FR-73).
//!
//! 방식 고르기 → 입력칸 → 「확장자도 바꾸기」 → 미리보기 표(현재 → 새 이름, 막힌 줄은 사유)
//! → `적용`·`취소` 차례로 그린다(plan D11). 새 이름을 짓고 막을 사유를 가리는 것은
//! `app::bulk_rename`이 하고, 여기는 입력과 그리기만 한다.
//!
//! **충돌 판정에 쓸 폴더 안 이름은 열 때 워커가 모은다** — 숨김·필터로 목록에 안 보이는
//! 항목까지 디스크 기준이어야 하고, 폴더를 읽는 것은 UI 스레드에서 하지 않는다(AGENTS).
//! 다 오기 전에는 `적용`이 흐리다.
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, TryRecvError};

use crate::app::bulk_rename::{self, Block, FolderNames, Item, Rule};

/// 본문 폭 — 미리보기 표의 두 열이 긴 이름도 반쯤은 보이게 잡았다
const BODY_WIDTH: f32 = 560.0;

/// 미리보기 표의 최대 높이 — 넘으면 표 안에서 굴린다
const TABLE_MAX_HEIGHT: f32 = 260.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BulkEvent {
    Mode(Mode),
    IncludeExt(bool),
    KeepName(bool),
    Dialog(crate::ui::dialog::DialogEvent),
}

pub type OnBulk = std::rc::Rc<dyn Fn(BulkEvent, &mut gpui::Window, &mut gpui::App)>;

pub type BulkInputs = Vec<(BulkField, gpui::Entity<gpui_component::input::InputState>)>;

/// 이름 짓는 방식 — 화면의 세 칸
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Replace,
    Number,
    Regex,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BulkField {
    Find,
    With,
    Prefix,
    Suffix,
    Start,
    Digits,
    Pattern,
    RegexWith,
}

/// 열려 있는 동안의 입력 상태
struct Open {
    items: Vec<Item>,
    mode: Mode,
    find: String,
    with: String,
    prefix: String,
    suffix: String,
    start: u32,
    digits: u32,
    keep_name: bool,
    pattern: String,
    regex_with: String,
    include_ext: bool,
    names: FolderNames,
    names_rx: Option<Receiver<FolderNames>>,
}

impl Open {
    fn rule(&self) -> Rule {
        match self.mode {
            Mode::Replace => Rule::Replace {
                find: self.find.clone(),
                with: self.with.clone(),
            },
            Mode::Number => Rule::Number {
                prefix: self.prefix.clone(),
                suffix: self.suffix.clone(),
                start: self.start,
                digits: self.digits,
                keep_name: self.keep_name,
            },
            Mode::Regex => Rule::Regex {
                pattern: self.pattern.clone(),
                with: self.regex_with.clone(),
            },
        }
    }

    fn rows(&self) -> Vec<bulk_rename::Row> {
        bulk_rename::preview(&self.items, &self.rule(), self.include_ext, &self.names)
    }

    fn ready(&self) -> bool {
        bulk_rename::ready(&self.items, &self.names)
    }

    /// `적용`을 누를 수 있는가 — 이름 목록이 다 왔고, 막힌 줄이 없고, 바뀌는 것이 있다
    fn can_apply(&self, rows: &[bulk_rename::Row]) -> bool {
        self.ready() && bulk_rename::pairs(rows).is_some()
    }

    /// 워커가 모은 이름 목록을 거둔다
    fn poll_names(&mut self) {
        let Some(rx) = &self.names_rx else {
            return;
        };
        match rx.try_recv() {
            Ok(names) => {
                self.names = names;
                self.names_rx = None;
            }
            Err(TryRecvError::Empty) => {}
            Err(TryRecvError::Disconnected) => self.names_rx = None,
        }
    }
}

/// 일괄 이름 바꾸기 대화 — 앱이 하나를 들고 연다
#[derive(Default)]
pub struct BulkRenameDialog {
    open: Option<Open>,
}

impl BulkRenameDialog {
    pub fn new() -> BulkRenameDialog {
        BulkRenameDialog::default()
    }

    pub fn is_open(&self) -> bool {
        self.open.is_some()
    }

    /// 이름 목록을 줄 수신부와 함께 연다 — 시험은 워커 대신 채널에 직접 넣는다
    fn open_with(&mut self, items: Vec<Item>, names_rx: Receiver<FolderNames>) {
        let Rule::Number { start, digits, .. } = Rule::number_default() else {
            return;
        };
        self.open = Some(Open {
            items,
            mode: Mode::Replace,
            find: String::new(),
            with: String::new(),
            prefix: String::new(),
            suffix: String::new(),
            start,
            digits,
            keep_name: false,
            pattern: String::new(),
            regex_with: String::new(),
            include_ext: false,
            names: FolderNames::new(),
            names_rx: Some(names_rx),
        });
    }

    pub fn open(&mut self, items: Vec<Item>, wake: crate::fs::file_op::Wake) {
        let dirs: Vec<PathBuf> = items
            .iter()
            .filter_map(|item| item.path.parent().map(std::path::Path::to_path_buf))
            .collect();
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(scan_names(&dirs));
            wake();
        });
        self.open_with(items, rx);
    }

    pub fn field_value(&self, field: BulkField) -> String {
        let Some(open) = self.open.as_ref() else {
            return String::new();
        };
        match field {
            BulkField::Find => open.find.clone(),
            BulkField::With => open.with.clone(),
            BulkField::Prefix => open.prefix.clone(),
            BulkField::Suffix => open.suffix.clone(),
            BulkField::Start => open.start.to_string(),
            BulkField::Digits => open.digits.to_string(),
            BulkField::Pattern => open.pattern.clone(),
            BulkField::RegexWith => open.regex_with.clone(),
        }
    }

    pub fn apply(&mut self, event: BulkEvent) -> Option<Vec<(PathBuf, String)>> {
        let open = self.open.as_mut()?;
        match event {
            BulkEvent::Mode(mode) => open.mode = mode,
            BulkEvent::IncludeExt(on) => open.include_ext = on,
            BulkEvent::KeepName(on) => open.keep_name = on,
            BulkEvent::Dialog(crate::ui::dialog::DialogEvent::Button(0)) => {
                let rows = open.rows();
                if !open.can_apply(&rows) {
                    return None;
                }
                let pairs = bulk_rename::pairs(&rows);
                self.open = None;
                return pairs;
            }
            BulkEvent::Dialog(_) => self.open = None,
        }
        None
    }

    pub fn poll(&mut self) -> bool {
        let Some(open) = self.open.as_mut() else {
            return false;
        };
        open.poll_names();
        open.names_rx.is_some()
    }

    pub fn set_field(&mut self, field: BulkField, value: String) {
        let Some(open) = self.open.as_mut() else {
            return;
        };
        let number = |old: u32| value.trim().parse().unwrap_or(old);
        match field {
            BulkField::Find => open.find = value,
            BulkField::With => open.with = value,
            BulkField::Prefix => open.prefix = value,
            BulkField::Suffix => open.suffix = value,
            BulkField::Start => open.start = number(open.start).min(999_999),
            BulkField::Digits => open.digits = number(open.digits).clamp(1, 9),
            BulkField::Pattern => open.pattern = value,
            BulkField::RegexWith => open.regex_with = value,
        }
    }

    /// 지금 `적용`을 누를 수 있는가 — 버튼의 흐림과 같은 판정이다
    pub fn apply_enabled(&self) -> bool {
        self.open
            .as_ref()
            .is_some_and(|open| open.can_apply(&open.rows()))
    }
}

fn field_selector(field: BulkField) -> &'static str {
    match field {
        BulkField::Find => "bulk-field-find",
        BulkField::With => "bulk-field-with",
        BulkField::Prefix => "bulk-field-prefix",
        BulkField::Suffix => "bulk-field-suffix",
        BulkField::Start => "bulk-field-start",
        BulkField::Digits => "bulk-field-digits",
        BulkField::Pattern => "bulk-field-pattern",
        BulkField::RegexWith => "bulk-field-regex-with",
    }
}

fn field_label(field: BulkField) -> &'static str {
    match field {
        BulkField::Find => crate::i18n::bulk_find(),
        BulkField::With | BulkField::RegexWith => crate::i18n::bulk_with(),
        BulkField::Prefix => crate::i18n::bulk_prefix(),
        BulkField::Suffix => crate::i18n::bulk_suffix(),
        BulkField::Start => crate::i18n::bulk_start(),
        BulkField::Digits => crate::i18n::bulk_digits(),
        BulkField::Pattern => crate::i18n::bulk_pattern(),
    }
}

pub fn view(
    dialog: &BulkRenameDialog,
    inputs: &BulkInputs,
    on: OnBulk,
    cx: &gpui::App,
) -> Option<gpui::AnyElement> {
    use gpui::{InteractiveElement, IntoElement, ParentElement, Styled, div, px};
    use gpui_component::checkbox::Checkbox;
    use gpui_component::input::Input;
    use gpui_component::scroll::ScrollableElement as _;
    use gpui_component::{ActiveTheme, Sizable};
    let open = dialog.open.as_ref()?;
    let theme = cx.theme();
    let rows = open.rows();
    let ready = open.ready();
    let can_apply = open.can_apply(&rows);
    let input = |field: BulkField| {
        let state = inputs.iter().find(|(at, _)| *at == field)?;
        let selector = field_selector(field);
        Some(
            div()
                .flex_1()
                .flex()
                .flex_col()
                .gap_1()
                .child(
                    div()
                        .text_sm()
                        .text_color(theme.muted_foreground)
                        .child(field_label(field)),
                )
                .child(
                    div()
                        .debug_selector(move || selector.into())
                        .child(Input::new(&state.1).small()),
                ),
        )
    };
    let pair = |left: BulkField, right: BulkField| {
        div()
            .flex()
            .gap_3()
            .children(input(left))
            .children(input(right))
    };
    let modes = [
        (Mode::Replace, crate::i18n::bulk_mode_replace()),
        (Mode::Number, crate::i18n::bulk_mode_number()),
        (Mode::Regex, crate::i18n::bulk_mode_regex()),
    ]
    .into_iter()
    .map(|(mode, label)| {
        use gpui_component::button::{Button, ButtonVariants};
        let on = on.clone();
        let button = Button::new(gpui::ElementId::Name(format!("bulk-mode-{mode:?}").into()))
            .label(label)
            .small()
            .on_click(move |_, window, cx| on(BulkEvent::Mode(mode), window, cx));
        if open.mode == mode {
            button.primary()
        } else {
            button.ghost()
        }
    });
    let fields = match open.mode {
        Mode::Replace => pair(BulkField::Find, BulkField::With).into_any_element(),
        Mode::Number => {
            let keep = on.clone();
            div()
                .flex()
                .flex_col()
                .gap_2()
                .child(pair(BulkField::Prefix, BulkField::Suffix))
                .child(pair(BulkField::Start, BulkField::Digits))
                .child(
                    Checkbox::new("bulk-keep-name")
                        .label(crate::i18n::bulk_keep_name())
                        .checked(open.keep_name)
                        .on_click(move |checked, window, cx| {
                            keep(BulkEvent::KeepName(*checked), window, cx)
                        }),
                )
                .into_any_element()
        }
        Mode::Regex => pair(BulkField::Pattern, BulkField::RegexWith).into_any_element(),
    };
    let ext = on.clone();
    let cell = |text: String, color: gpui::Hsla| {
        div()
            .flex_1()
            .min_w_0()
            .truncate()
            .text_color(color)
            .child(text)
    };
    let table_rows = rows.iter().enumerate().map(|(index, row)| {
        let current = row
            .from
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        let (text, color) = match row.block {
            Some(block) => (format!("{} — {}", row.to, block_text(block)), theme.danger),
            None if row.unchanged() => (row.to.clone(), theme.muted_foreground),
            None => (row.to.clone(), theme.foreground),
        };
        div()
            .debug_selector(move || format!("bulk-row-{index}"))
            .flex()
            .gap_3()
            .text_sm()
            .child(cell(current, theme.foreground))
            .child(cell(text, color))
    });
    let body = div()
        .flex()
        .flex_col()
        .gap_2()
        .child(div().flex().gap_1().children(modes))
        .child(fields)
        .child(
            Checkbox::new("bulk-include-ext")
                .label(crate::i18n::bulk_include_ext())
                .checked(open.include_ext)
                .on_click(move |checked, window, cx| {
                    ext(BulkEvent::IncludeExt(*checked), window, cx)
                }),
        )
        .children((!ready).then(|| {
            div()
                .text_sm()
                .text_color(theme.muted_foreground)
                .child(crate::i18n::bulk_scanning())
        }))
        .child(
            div()
                .flex()
                .gap_3()
                .text_sm()
                .text_color(theme.muted_foreground)
                .child(cell(
                    crate::i18n::bulk_col_current().to_owned(),
                    theme.muted_foreground,
                ))
                .child(cell(
                    crate::i18n::bulk_col_new().to_owned(),
                    theme.muted_foreground,
                )),
        )
        .child(
            div()
                .id("bulk-table")
                .max_h(px(TABLE_MAX_HEIGHT))
                .overflow_y_scrollbar()
                .flex()
                .flex_col()
                .gap_1()
                .children(table_rows),
        )
        .into_any_element();
    let buttons = [
        crate::ui::dialog::ButtonSpec::strong(crate::i18n::bulk_apply()).enabled_if(can_apply),
        crate::ui::dialog::ButtonSpec::plain(crate::i18n::cancel()),
    ];
    let dismiss = on.clone();
    Some(crate::ui::dialog::modal(
        crate::ui::dialog::Dialog {
            id: "bulk-rename",
            title: crate::i18n::bulk_rename_title().into(),
            width: BODY_WIDTH,
            buttons: &buttons,
        },
        body,
        std::rc::Rc::new(move |event, window, cx| dismiss(BulkEvent::Dialog(event), window, cx)),
        cx,
    ))
}

fn block_text(block: Block) -> &'static str {
    match block {
        Block::Empty => crate::i18n::bulk_block_empty(),
        Block::InvalidChars => crate::i18n::bulk_block_invalid(),
        Block::Duplicate => crate::i18n::bulk_block_duplicate(),
        Block::Exists => crate::i18n::bulk_block_exists(),
        Block::BadPattern => crate::i18n::bulk_block_pattern(),
    }
}

/// 폴더들의 이름을 모은다 — **워커에서 부른다**. 읽지 못한 폴더는 빈 목록이다
/// (그 겹침은 셸이 자기 대화로 묻는다)
fn scan_names(dirs: &[PathBuf]) -> FolderNames {
    let mut names = FolderNames::new();
    for dir in dirs {
        let key = bulk_rename::folder_key(dir);
        if names.contains_key(&key) {
            continue;
        }
        let found: HashSet<String> = std::fs::read_dir(dir)
            .map(|entries| {
                entries
                    .filter_map(Result::ok)
                    .map(|entry| entry.file_name().to_string_lossy().to_lowercase())
                    .collect()
            })
            .unwrap_or_default();
        names.insert(key, found);
    }
    names
}

#[cfg(test)]
mod tests {
    use super::*;

    fn 파일(path: &str) -> Item {
        Item {
            path: PathBuf::from(path),
            is_dir: false,
        }
    }

    fn 이름표(dir: &str, names: &[&str]) -> FolderNames {
        let mut table = FolderNames::new();
        table.insert(
            bulk_rename::folder_key(std::path::Path::new(dir)),
            names.iter().map(|name| name.to_lowercase()).collect(),
        );
        table
    }

    #[test]
    fn 이름_목록이_오기_전에는_적용이_흐리다() {
        let mut dialog = BulkRenameDialog::new();
        let (tx, rx) = std::sync::mpsc::channel();
        dialog.open_with(vec![파일(r"C:\w\a.txt"), 파일(r"C:\w\b.txt")], rx);
        dialog.set_field(BulkField::Find, "a".to_owned());
        dialog.set_field(BulkField::With, "z".to_owned());
        assert!(dialog.poll(), "목록을 기다리는 중이다");
        assert!(
            !dialog.apply_enabled(),
            "이름 목록이 오기 전에는 겹침을 가를 수 없다"
        );
        tx.send(이름표(r"C:\w", &["a.txt", "b.txt"]))
            .expect("보내기");
        assert!(!dialog.poll(), "목록이 왔다");
        assert!(dialog.apply_enabled(), "목록이 오고 겹침이 없으면 열린다");
    }

    #[test]
    fn 충돌이_있으면_적용이_흐리다() {
        let mut dialog = BulkRenameDialog::new();
        let (tx, rx) = std::sync::mpsc::channel();
        dialog.open_with(vec![파일(r"C:\w\a.txt"), 파일(r"C:\w\b.txt")], rx);
        dialog.set_field(BulkField::Find, "a".to_owned());
        dialog.set_field(BulkField::With, "b".to_owned());
        tx.send(이름표(r"C:\w", &["a.txt", "b.txt"]))
            .expect("보내기");
        dialog.poll();
        assert!(dialog.is_open());
        assert!(!dialog.apply_enabled(), "a→b 는 b 가 남아 있어 겹친다");
    }
}
