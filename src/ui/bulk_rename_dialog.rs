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
use std::sync::mpsc::{Receiver, TryRecvError, channel};

use crate::app::bulk_rename::{self, Block, FolderNames, Item, Rule};
use crate::ui::{dialog, theme, widgets};

pub mod egui_view;
#[allow(unused_imports)]
pub use egui_view::*;

/// 본문 폭 — 미리보기 표의 두 열이 긴 이름도 반쯤은 보이게 잡았다
const BODY_WIDTH: f32 = 560.0;

/// 미리보기 표의 최대 높이 — 넘으면 표 안에서 굴린다
const TABLE_MAX_HEIGHT: f32 = 260.0;

const TITLE_FONT_PX: f32 = 16.0;

/// 이름 짓는 방식 — 화면의 세 칸
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mode {
    Replace,
    Number,
    Regex,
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

    /// 지금 `적용`을 누를 수 있는가 — 버튼의 흐림과 같은 판정이다
    pub fn apply_enabled(&self) -> bool {
        self.open
            .as_ref()
            .is_some_and(|open| open.can_apply(&open.rows()))
    }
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

    mod egui_view;
}
