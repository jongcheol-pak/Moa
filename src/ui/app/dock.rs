use super::{ExplorerApp, system_time_now};
use crate::remote::connection::{TransferDirection, TransferId};
use crate::remote::queue::QueueFilter;
use crate::remote::types::SiteId;
use crate::ui::dock::{DockAction, DockPanel};
use crate::ui::queue_panel::{
    self, QueueAction, QueueColumnKind, QueueTone, RowMenuItem, SiteTab, SiteTabInput,
};
use crate::ui::status_bar::{StatusMessage, StatusView};

#[derive(Debug, Clone, PartialEq)]
pub enum DockEvent {
    ToggleQueue,
    Filter(QueueFilter),
    Log,
    Collapse,
    Action(DockAction),
    Site(Option<SiteId>),
    Click {
        index: usize,
        ctrl: bool,
        shift: bool,
    },
    Secondary(usize),
    Queue(QueueAction),
    ToggleColumn(QueueColumnKind),
    ResizeColumn {
        slot: usize,
        delta: f32,
    },
    MoveColumn {
        from: usize,
        to: usize,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct DockStrip {
    pub panel: Option<DockPanel>,
    pub filter: QueueFilter,
    pub counts: [usize; 3],
    pub paused: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum QueueCell {
    Text(String, QueueTone),
    Direction(TransferDirection),
    Progress(Option<f32>, QueueTone),
}

#[derive(Debug, Clone, PartialEq)]
pub struct QueueRowView {
    pub index: usize,
    pub id: TransferId,
    pub selected: bool,
    pub cells: Vec<(QueueColumnKind, QueueCell)>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct QueueMenuRow {
    pub item: RowMenuItem,
    pub action: QueueAction,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AppStatus {
    pub dock_open: bool,
    pub summary: String,
    pub progress: Option<f32>,
    pub failures: usize,
    pub message: StatusMessage,
}

impl ExplorerApp {
    pub(crate) fn dock_strip(&self) -> DockStrip {
        DockStrip {
            panel: self.dock.panel,
            filter: self.dock.filter,
            counts: [
                self.queue.count(QueueFilter::All),
                self.queue.count(QueueFilter::Done),
                self.queue.count(QueueFilter::Error),
            ],
            paused: self.queue.is_paused(),
        }
    }

    pub(crate) fn queue_site_tabs(&self, show_counts: bool) -> (Option<SiteId>, Vec<SiteTab>) {
        let failed = self.failed_sites();
        let connected = self.connected_conn_sites();
        let tabs = queue_panel::site_tabs(&SiteTabInput {
            queue: &self.queue,
            filter: self.dock.filter,
            sites: &self.sites,
            failed: &failed,
            connected: &connected,
            show_counts,
        });
        (self.dock.site, tabs)
    }

    pub(crate) fn queue_columns(&self, total: f32) -> (Vec<QueueColumnKind>, Vec<f32>) {
        let filter = self.dock.filter;
        (
            self.dock.columns.visible(filter),
            self.dock.columns.effective(filter, total),
        )
    }

    pub(crate) fn queue_column_menu(&self) -> Vec<(QueueColumnKind, bool)> {
        let filter = self.dock.filter;
        let hidden = self.dock.columns.hidden_kinds(filter);
        queue_panel::columns_for(filter)
            .iter()
            .map(|kind| (*kind, !hidden.contains(kind)))
            .collect()
    }

    pub(crate) fn queue_visible_len(&mut self) -> usize {
        let items = queue_panel::visible_items(&self.queue, self.dock.filter, self.dock.site);
        let (kept, anchor) = queue_panel::prune_selection(
            &self.dock.queue_selection,
            self.dock.queue_anchor,
            &items,
        );
        let len = items.len();
        self.dock.queue_selection = kept;
        self.dock.queue_anchor = anchor;
        len
    }

    pub(crate) fn queue_rows(&self, range: std::ops::Range<usize>) -> Vec<QueueRowView> {
        let items = queue_panel::visible_items(&self.queue, self.dock.filter, self.dock.site);
        let kinds = self.dock.columns.visible(self.dock.filter);
        let today = crate::panel::file_list::local_time_parts(system_time_now()).unwrap_or(
            crate::panel::file_list::LocalTime {
                year: 0,
                month: 0,
                day: 0,
                hour: 0,
                minute: 0,
                second: 0,
            },
        );
        let retry_limit =
            crate::app::settings::transfer_retry_count(self.settings.transfer_retry_count);
        range
            .filter_map(|index| {
                let item = items.get(index)?;
                let cells = kinds
                    .iter()
                    .map(|kind| {
                        let cell = match kind {
                            QueueColumnKind::Direction => QueueCell::Direction(item.direction),
                            QueueColumnKind::Local => QueueCell::Text(
                                item.local.to_string_lossy().into_owned(),
                                QueueTone::Plain,
                            ),
                            QueueColumnKind::Remote => {
                                QueueCell::Text(item.remote.as_str().to_owned(), QueueTone::Plain)
                            }
                            QueueColumnKind::Server => QueueCell::Text(
                                self.sites
                                    .get(item.site)
                                    .map(|record| record.name.clone())
                                    .unwrap_or_else(|| {
                                        crate::i18n::dynamic::queue_site_fallback(item.site.0)
                                    }),
                                QueueTone::Muted,
                            ),
                            QueueColumnKind::Size => QueueCell::Text(
                                queue_panel::format_size(item.size),
                                QueueTone::Plain,
                            ),
                            QueueColumnKind::Progress => QueueCell::Progress(
                                item.progress(),
                                queue_panel::bar_tone(&item.state),
                            ),
                            QueueColumnKind::State => {
                                let (text, tone) = queue_panel::state_text(item, retry_limit);
                                QueueCell::Text(text, tone)
                            }
                            QueueColumnKind::Time => QueueCell::Text(
                                queue_panel::format_time_range(
                                    item.started_at,
                                    item.finished_at,
                                    today,
                                ),
                                QueueTone::Muted,
                            ),
                            QueueColumnKind::Reason => {
                                let (text, tone) = queue_panel::reason_text(&item.state);
                                QueueCell::Text(text, tone)
                            }
                        };
                        (*kind, cell)
                    })
                    .collect();
                Some(QueueRowView {
                    index,
                    id: item.id,
                    selected: self.dock.queue_selection.contains(&item.id),
                    cells,
                })
            })
            .collect()
    }

    pub(crate) fn queue_row_menu(&self, index: usize) -> Vec<QueueMenuRow> {
        let items = queue_panel::visible_items(&self.queue, self.dock.filter, self.dock.site);
        let Some(item) = items.get(index) else {
            return Vec::new();
        };
        let targets = queue_panel::effective_selection(&self.dock.queue_selection, item, &items);
        let ids: Vec<TransferId> = targets.iter().map(|item| item.id).collect();
        let states: Vec<_> = targets.iter().map(|item| item.state.clone()).collect();
        let retryable = items.iter().any(|item| item.state.is_retryable());
        queue_panel::row_menu_items(&states, retryable)
            .into_iter()
            .map(|entry| QueueMenuRow {
                item: entry,
                action: match entry {
                    RowMenuItem::Retry => QueueAction::Retry(ids.clone()),
                    RowMenuItem::RetryAll => QueueAction::RetryAll,
                    RowMenuItem::Cancel => QueueAction::Cancel(ids.clone()),
                    RowMenuItem::Remove => QueueAction::Remove(ids.clone()),
                    RowMenuItem::RemoveAll => QueueAction::RemoveAll,
                },
            })
            .collect()
    }

    pub(crate) fn app_status(&mut self, now: f64) -> AppStatus {
        let notice = self.notice(now).map(|(text, _)| text.to_owned());
        let message = crate::ui::status_bar::status_message(&StatusView {
            queue: &self.queue,
            expanding: self.expanding,
            notice: notice.as_deref(),
        });
        AppStatus {
            dock_open: self.dock.is_open(),
            summary: crate::ui::status_bar::format_queue_summary(&self.queue),
            progress: self.queue.overall_progress(),
            failures: self.queue.failure_count(),
            message,
        }
    }

    #[cfg(test)]
    pub(crate) fn queue_push_for_test(
        &mut self,
        site: SiteId,
        name: &str,
        state: crate::remote::queue::TransferState,
    ) -> TransferId {
        self.queue.set_paused(true);
        let id = self.queue.enqueue(
            site,
            TransferDirection::Upload,
            std::env::temp_dir().join(name),
            crate::remote::types::RemotePath::new(&format!("/{name}")),
            1024,
        );
        self.queue.update(id, state);
        id
    }

    #[cfg(test)]
    pub(crate) fn queue_state_for_test(
        &self,
        id: TransferId,
    ) -> Option<crate::remote::queue::TransferState> {
        self.queue.get(id).map(|item| item.state.clone())
    }

    #[cfg(test)]
    pub(crate) fn dock_state(&self) -> &crate::ui::dock::DockState {
        &self.dock
    }

    pub(crate) fn log_len(&self) -> usize {
        self.log_connection()
            .and_then(|conn| self.manager.get(conn))
            .map_or(0, |connection| connection.log().len())
    }

    pub(crate) fn log_lines(
        &self,
        range: std::ops::Range<usize>,
    ) -> Vec<crate::remote::log::LogLine> {
        self.log_connection()
            .and_then(|conn| self.manager.get(conn))
            .map(|connection| {
                connection
                    .log()
                    .iter()
                    .skip(range.start)
                    .take(range.len())
                    .cloned()
                    .collect()
            })
            .unwrap_or_default()
    }

    pub(crate) fn take_clipboard(&mut self) -> Option<String> {
        self.pending_clipboard.take()
    }

    pub(crate) fn dock_event(&mut self, event: DockEvent) {
        let dock = &mut self.dock;
        match event {
            DockEvent::ToggleQueue => dock.toggle(DockPanel::Queue),
            DockEvent::Filter(filter) => {
                dock.panel = Some(DockPanel::Queue);
                if dock.filter != filter {
                    dock.filter = filter;
                    dock.queue_selection.clear();
                    dock.queue_anchor = None;
                }
            }
            DockEvent::Log => dock.panel = Some(DockPanel::Log),
            DockEvent::Collapse => dock.panel = None,
            DockEvent::Action(action) => self.apply_dock_action(action),
            DockEvent::Site(site) => {
                if dock.site != site {
                    dock.site = site;
                    dock.queue_selection.clear();
                    dock.queue_anchor = None;
                }
            }
            DockEvent::Click { index, ctrl, shift } => {
                let items = queue_panel::visible_items(&self.queue, dock.filter, dock.site);
                let (next, anchor) = queue_panel::select_rows(
                    &dock.queue_selection,
                    dock.queue_anchor,
                    &items,
                    index,
                    (ctrl, shift),
                );
                dock.queue_selection = next;
                dock.queue_anchor = anchor;
            }
            DockEvent::Secondary(index) => {
                let items = queue_panel::visible_items(&self.queue, dock.filter, dock.site);
                if let Some(item) = items.get(index)
                    && !dock.queue_selection.contains(&item.id)
                {
                    dock.queue_selection = std::iter::once(item.id).collect();
                    dock.queue_anchor = Some(item.id);
                }
            }
            DockEvent::Queue(action) => self.apply_queue_action(action),
            DockEvent::ToggleColumn(kind) => dock.columns.toggle(dock.filter, kind),
            DockEvent::ResizeColumn { slot, delta } => {
                dock.columns.apply_drag(dock.filter, slot, delta)
            }
            DockEvent::MoveColumn { from, to } => dock.columns.reorder(dock.filter, from, to),
        }
    }
}
