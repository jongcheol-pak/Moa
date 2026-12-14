//! 자유 분할 레이아웃 — 분할 트리를 화면에 배치하고 스플리터를 드래그한다 (FR-1·FR-2).
//!
//! 배치 계산은 `app::layout::LayoutTree`(순수 로직·단위 테스트 완비)가 그대로 하고,
//! 이 파일은 그 결과를 egui 좌표로 옮겨 그리고 입력을 되돌려주는 일만 한다.
//! egui의 `SidePanel`류 도킹 컨테이너는 쓰지 않는다 — 중첩 자유 분할을 표현하지 못한다.
use crate::app::favorites::{FavoriteAction, FavoriteEntry};
use crate::app::layout::{LayoutTree, PanelId, Rect as LayoutRect, SplitDir};
use crate::fs::drives::DriveRow;
use crate::fs::icons::IconCache;
use crate::remote::connection::ConnectionId;
use crate::remote::url::RemoteUrl;
use crate::ui::icon_tex::IconTextures;
use crate::ui::list_common::DropOutcome;
use crate::ui::menu::{Command, CompareMenu, PanelMenuState};
use crate::ui::panel::{
    DisplayRules, MenuRequest, PanelOutcome, PanelState, RemoteAction, RemoteMenuPick,
    RenameRequest,
};
use crate::ui::remote_states::RemoteView;
use crate::ui::tabs::TransferTargets;
use crate::ui::theme;
use crate::ui::tree::TreeRequest;
use std::collections::HashMap;
use std::path::PathBuf;

pub mod egui_view;
#[allow(unused_imports)]
pub use egui_view::*;

/// 스플리터 히트 영역을 좌우(상하)로 넓히는 여유.
/// 경계선은 얇아야 하고 잡기는 쉬워야 한다 — **조작 영역만** 넓힌다(그리기는 그 두께 그대로)
const SPLITTER_GRAB_PAD: f32 = 3.0;

/// 패널 테두리 두께 — 일반 경계와 활성 강조가 같은 두께를 쓴다
const PANE_BORDER_WIDTH: f32 = 1.0;

/// 이 패널의 `비교` 줄 상태 (FR-79) — `locals`는 활성 탭이 로컬 폴더인 패널들(배치 차례, 폴더 이름)이다.
///
/// 짝에 들어 있으면 켜짐, 이 패널이 로컬이 아니거나 다른 로컬 패널이 없으면 흐림, 하나면 그것,
/// 여럿이면 고르기다
pub fn compare_menu(
    me: PanelId,
    locals: &[(PanelId, String)],
    pair: Option<(PanelId, PanelId)>,
) -> CompareMenu {
    if pair.is_some_and(|(a, b)| a == me || b == me) {
        return CompareMenu::On;
    }
    if !locals.iter().any(|(id, _)| *id == me) {
        return CompareMenu::Unavailable;
    }
    let others: Vec<(PanelId, String)> =
        locals.iter().filter(|(id, _)| *id != me).cloned().collect();
    match others.as_slice() {
        [] => CompareMenu::Unavailable,
        [(only, _)] => CompareMenu::With(*only),
        _ => CompareMenu::Pick(others),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 비교_후보는_다른_로컬_패널이다() {
        // FR-79 — 둘뿐이면 바로, 여럿이면 고르기, 자기 자신·로컬이 아닌 패널은 후보가 아니다
        let (a, b, c, remote) = (PanelId(0), PanelId(1), PanelId(2), PanelId(3));
        let two = [(a, "왼쪽".to_owned()), (b, "오른쪽".to_owned())];
        assert_eq!(compare_menu(a, &two, None), CompareMenu::With(b));
        let three = [
            (a, "왼쪽".to_owned()),
            (b, "가운데".to_owned()),
            (c, "오른쪽".to_owned()),
        ];
        assert_eq!(
            compare_menu(b, &three, None),
            CompareMenu::Pick(vec![(a, "왼쪽".to_owned()), (c, "오른쪽".to_owned())])
        );
        // 원격·zip 탭을 보는 패널은 비교할 수 없다
        assert_eq!(compare_menu(remote, &two, None), CompareMenu::Unavailable);
        // 다른 로컬 패널이 없다
        assert_eq!(
            compare_menu(a, &[(a, "왼쪽".to_owned())], None),
            CompareMenu::Unavailable
        );
        // 짝에 든 패널은 켜짐이다 — 양쪽 모두
        assert_eq!(compare_menu(a, &two, Some((a, b))), CompareMenu::On);
        assert_eq!(compare_menu(b, &two, Some((a, b))), CompareMenu::On);
    }

    mod egui_view;
}
