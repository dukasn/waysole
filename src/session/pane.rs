use super::links::open_link_target;
use super::theme::map_terminal_event;
use super::*;
use crate::context_menu::{append_context_action, attach_context_menu_at, make_context_popover};
use gtk::gio;
use std::path::PathBuf;

pub struct TerminalSessionPane {
    pub(super) root: gtk::Box,
    pub(super) area: TerminalCanvas,
    pub(super) cwd: String,
    pub(super) live_cwd: Rc<RefCell<PathBuf>>,
    pub(super) focus_when_mapped: Rc<Cell<bool>>,
    pub(super) grid: Arc<Mutex<TerminalGrid>>,
    pub(super) pty: Rc<RefCell<Option<Arc<PtyHandle>>>>,
    pub(super) started: Cell<bool>,
    pub(super) on_event: Rc<dyn Fn(SessionEvent)>,
    pub(super) hadj: gtk::Adjustment,
    pub(super) hscroll: gtk::Scrollbar,
    pub(super) vadj: gtk::Adjustment,
    pub(super) vscroll: gtk::Scrollbar,
    pub(super) syncing_scroll: Rc<Cell<bool>>,
    pub(super) preview: Rc<RefCell<PreviewCache>>,
}

impl TerminalSessionPane {
    pub fn new(
        cwd: &str,
        theme: Rc<RefCell<TerminalTheme>>,
        on_event: impl Fn(SessionEvent) + 'static,
        append_context_menu: impl Fn(&gio::Menu, &gio::SimpleActionGroup) + 'static,
    ) -> Self {
        let root = gtk::Box::new(gtk::Orientation::Vertical, 0);
        root.add_css_class("terminal-session");
        root.set_hexpand(true);
        root.set_vexpand(true);

        let area = TerminalCanvas::new();
        area.set_hexpand(true);
        area.set_vexpand(true);
        area.set_focusable(true);
        area.set_can_focus(true);
        area.set_cursor_from_name(Some("text"));
        let focus_when_mapped = Rc::new(Cell::new(false));
        {
            let focus_when_mapped = focus_when_mapped.clone();
            area.connect_map(move |area| {
                if focus_when_mapped.replace(false) {
                    area.grab_focus();
                }
            });
        }

        let hadj = gtk::Adjustment::new(0.0, 0.0, 0.0, 1.0, 10.0, 0.0);
        let hscroll = gtk::Scrollbar::new(gtk::Orientation::Horizontal, Some(&hadj));
        hscroll.set_valign(gtk::Align::End);
        hscroll.set_visible(false);

        let vadj = gtk::Adjustment::new(0.0, 0.0, 0.0, 1.0, 10.0, 0.0);
        let vscroll = gtk::Scrollbar::new(gtk::Orientation::Vertical, Some(&vadj));
        vscroll.set_halign(gtk::Align::End);
        vscroll.set_visible(false);

        let syncing_scroll = Rc::new(Cell::new(false));

        let grid = Arc::new(Mutex::new({
            let mut g = TerminalGrid::new(80, 24);
            g.set_max_scrollback(theme.borrow().max_scrollback);
            g
        }));
        let pty: Rc<RefCell<Option<Arc<PtyHandle>>>> = Rc::new(RefCell::new(None));
        let on_event: Rc<dyn Fn(SessionEvent)> = Rc::new(on_event);
        let preview = Rc::new(RefCell::new(PreviewCache::new(cwd)));
        let live_cwd = Rc::new(RefCell::new(expand_tilde(cwd)));
        let last_hover_xy: Rc<Cell<Option<(f64, f64)>>> = Rc::new(Cell::new(None));
        let last_hover_cell: Rc<Cell<Option<(usize, usize)>>> = Rc::new(Cell::new(None));

        {
            let imp = area.imp();
            *imp.grid.borrow_mut() = Some(grid.clone());
            *imp.theme.borrow_mut() = Some(theme);
            *imp.pty.borrow_mut() = Some(pty.clone());
            imp.cell_metrics.set((9.5, 18.0));
            let hadj = hadj.clone();
            let hscroll = hscroll.clone();
            let vadj = vadj.clone();
            let vscroll = vscroll.clone();
            let syncing_scroll = syncing_scroll.clone();
            let scroll_update_pending = Rc::new(Cell::new(false));
            let grid = grid.clone();
            let area = area.downgrade();
            let preview = preview.clone();
            *imp.on_resize.borrow_mut() = Some(Box::new(move |locked| {
                // A resize can run during allocation or snapshot; update overlays afterward.
                if !scroll_update_pending.replace(true) {
                    let grid = grid.clone();
                    let hadj = hadj.clone();
                    let hscroll = hscroll.downgrade();
                    let vadj = vadj.clone();
                    let vscroll = vscroll.downgrade();
                    let syncing_scroll = syncing_scroll.clone();
                    let scroll_update_pending = scroll_update_pending.clone();
                    gtk::glib::idle_add_local_once(move || {
                        scroll_update_pending.set(false);
                        if let (Some(hscroll), Some(vscroll)) =
                            (hscroll.upgrade(), vscroll.upgrade())
                        {
                            let grid = grid.lock().expect("terminal grid lock poisoned");
                            sync_scrollbars(
                                &grid,
                                &hadj,
                                &hscroll,
                                &vadj,
                                &vscroll,
                                &syncing_scroll,
                            );
                        }
                    });
                }
                if let Some(area) = area.upgrade() {
                    refresh_preview(&area, locked, &preview);
                }
            }));
        }

        {
            let grid = grid.clone();
            let area_ref = area.clone();
            let syncing_scroll = syncing_scroll.clone();
            hadj.connect_value_changed(move |adj| {
                if syncing_scroll.get() {
                    return;
                }
                if let Ok(mut locked) = grid.lock() {
                    locked.h_scroll_offset =
                        (adj.value().round() as usize).min(locked.max_h_scroll());
                }
                area_ref.queue_draw();
            });
        }

        {
            let grid = grid.clone();
            let area_ref = area.clone();
            let syncing_scroll = syncing_scroll.clone();
            vadj.connect_value_changed(move |adj| {
                if syncing_scroll.get() {
                    return;
                }
                if let Ok(mut locked) = grid.lock() {
                    let value = adj
                        .value()
                        .round()
                        .clamp(0.0, locked.max_viewport_top() as f64)
                        as usize;
                    locked.set_viewport_top(value);
                }
                area_ref.queue_draw();
            });
        }

        // Click to focus, Ctrl+Click to open links, double/triple-click to select word/line
        {
            let click = gtk::GestureClick::builder().button(1).build();
            let area_ref = area.clone();
            let grid = grid.clone();
            let live_cwd = live_cwd.clone();
            click.connect_pressed(move |gesture, n_press, x, y| {
                area_ref.grab_focus();
                area_ref.reset_cursor_blink();
                let (cell_w, cell_h) = area_ref.imp().cell_metrics.get();
                let (view_row, view_col) = point_to_cell(x, y, cell_w, cell_h);
                let ctrl = gesture
                    .current_event_state()
                    .contains(gtk::gdk::ModifierType::CONTROL_MASK);
                if n_press == 1 && ctrl {
                    let link = grid.lock().ok().and_then(|locked| {
                        let cwd = live_cwd.borrow();
                        locked.link_at(view_row, view_col, Some(cwd.as_path()))
                    });
                    if let Some(link) = link {
                        gesture.set_state(gtk::EventSequenceState::Claimed);
                        open_link_target(area_ref.upcast_ref(), &link.target);
                        return;
                    }
                }
                if let Ok(mut locked) = grid.lock() {
                    match n_press {
                        2 => locked.select_word_at(view_row, view_col),
                        3 => locked.select_line_at(view_row),
                        _ => locked.clear_selection(),
                    }
                }
                area_ref.queue_draw();
            });
            area.add_controller(click);
        }

        // Ctrl+hover link highlighting & pointer cursor
        {
            let motion = gtk::EventControllerMotion::new();
            {
                let area_ref = area.clone();
                let grid = grid.clone();
                let live_cwd = live_cwd.clone();
                let last_hover_xy = last_hover_xy.clone();
                let last_hover_cell = last_hover_cell.clone();
                motion.connect_motion(move |ctrl, x, y| {
                    last_hover_xy.set(Some((x, y)));
                    let ctrl_held = ctrl
                        .current_event_state()
                        .contains(gtk::gdk::ModifierType::CONTROL_MASK);
                    if !ctrl_held {
                        last_hover_cell.set(None);
                        area_ref.set_hovered_link(None);
                        return;
                    }
                    let (cell_w, cell_h) = area_ref.imp().cell_metrics.get();
                    let cell = point_to_cell(x, y, cell_w, cell_h);
                    if last_hover_cell.get() == Some(cell) {
                        return;
                    }
                    last_hover_cell.set(Some(cell));
                    let link = grid.lock().ok().and_then(|locked| {
                        let cwd = live_cwd.borrow();
                        locked.link_at(cell.0, cell.1, Some(cwd.as_path()))
                    });
                    area_ref.set_hovered_link(link);
                });
            }
            {
                let area_ref = area.clone();
                let last_hover_xy = last_hover_xy.clone();
                let last_hover_cell = last_hover_cell.clone();
                motion.connect_leave(move |_| {
                    last_hover_xy.set(None);
                    last_hover_cell.set(None);
                    area_ref.set_hovered_link(None);
                });
            }
            area.add_controller(motion);
        }

        // Drag to select text
        {
            let drag = gtk::GestureDrag::builder().button(1).build();
            let anchor: Rc<Cell<Option<(usize, usize)>>> = Rc::new(Cell::new(None));
            let start_xy: Rc<Cell<(f64, f64)>> = Rc::new(Cell::new((0.0, 0.0)));
            {
                let grid = grid.clone();
                let area_ref = area.clone();
                let anchor = anchor.clone();
                let start_xy = start_xy.clone();
                drag.connect_drag_begin(move |_, x, y| {
                    start_xy.set((x, y));
                    let (cell_w, cell_h) = area_ref.imp().cell_metrics.get();
                    let (view_row, view_col) = point_to_cell(x, y, cell_w, cell_h);
                    if let Ok(locked) = grid.lock() {
                        anchor.set(Some(locked.view_to_abs(view_row, view_col)));
                    }
                });
            }
            {
                let grid = grid.clone();
                let area_ref = area.clone();
                let anchor = anchor.clone();
                let start_xy = start_xy.clone();
                drag.connect_drag_update(move |_, dx, dy| {
                    if dx.abs() < 2.0 && dy.abs() < 2.0 {
                        return;
                    }
                    let Some(anc) = anchor.get() else {
                        return;
                    };
                    let (sx, sy) = start_xy.get();
                    let (cell_w, cell_h) = area_ref.imp().cell_metrics.get();
                    let (view_row, view_col) = point_to_cell(sx + dx, sy + dy, cell_w, cell_h);
                    if let Ok(mut locked) = grid.lock() {
                        let head = locked.view_to_abs(view_row, view_col);
                        locked.set_selection(anc, head);
                    }
                    area_ref.queue_draw();
                });
            }
            area.add_controller(drag);
        }

        {
            let grid = grid.clone();
            let pty = pty.clone();
            let live_cwd = live_cwd.clone();
            let area_weak = area.downgrade();
            attach_context_menu_at(&area, move |anchor, x, y| {
                let area = area_weak.upgrade().expect("terminal canvas unavailable");
                let (cell_w, cell_h) = area.imp().cell_metrics.get();
                let (view_row, view_col) = point_to_cell(x, y, cell_w, cell_h);
                let link = grid.lock().ok().and_then(|locked| {
                    let cwd = live_cwd.borrow();
                    locked.link_at(view_row, view_col, Some(cwd.as_path()))
                });
                make_terminal_context_menu(
                    anchor,
                    area.upcast_ref(),
                    &grid,
                    &pty,
                    link,
                    &append_context_menu,
                )
            });
        }

        // Scrollback wheel (vertical + horizontal + Shift+wheel)
        {
            let scroll =
                gtk::EventControllerScroll::new(gtk::EventControllerScrollFlags::BOTH_AXES);
            let grid = grid.clone();
            let area_ref = area.clone();
            let hadj = hadj.clone();
            let hscroll = hscroll.clone();
            let vadj = vadj.clone();
            let vscroll = vscroll.clone();
            let syncing_scroll = syncing_scroll.clone();
            let scroll_remainder = Rc::new(Cell::new(0.0_f64));
            let horizontal_scroll_remainder = Rc::new(Cell::new(0.0_f64));
            scroll.connect_scroll(move |ctrl, dx, dy| {
                let (cell_w, cell_h) = area_ref.imp().cell_metrics.get();
                let (dx_cells, dy_cells, dy_rows) = match ctrl.unit() {
                    gtk::gdk::ScrollUnit::Wheel => (dx * 4.0, dy * 4.0, dy * 3.0),
                    gtk::gdk::ScrollUnit::Surface => (
                        dx / cell_w.max(1.0),
                        dy / cell_w.max(1.0),
                        dy / cell_h.max(1.0),
                    ),
                    _ => (dx, dy, dy),
                };
                let shift = ctrl
                    .current_event_state()
                    .contains(gtk::gdk::ModifierType::SHIFT_MASK);
                if let Ok(mut locked) = grid.lock() {
                    if shift && dy.abs() > 0.0 && dx == 0.0 {
                        let h_delta = horizontal_scroll_remainder.get() + dy_cells;
                        let whole_delta = h_delta.trunc() as i32;
                        horizontal_scroll_remainder.set(h_delta - whole_delta as f64);
                        if whole_delta != 0 {
                            locked.scroll_horizontal(whole_delta);
                        }
                    } else {
                        if dy.abs() > 0.0 {
                            let accumulated = scroll_remainder.get() - dy_rows;
                            let delta = accumulated.trunc() as i32;
                            scroll_remainder.set(accumulated - delta as f64);
                            if delta != 0 {
                                locked.scroll_view(delta);
                            }
                        }

                        if dx.abs() > 0.0 {
                            let h_delta = horizontal_scroll_remainder.get() + dx_cells;
                            let whole_delta = h_delta.trunc() as i32;
                            horizontal_scroll_remainder.set(h_delta - whole_delta as f64);
                            if whole_delta != 0 {
                                locked.scroll_horizontal(whole_delta);
                            }
                        }
                    }
                    sync_scrollbars(&locked, &hadj, &hscroll, &vadj, &vscroll, &syncing_scroll);
                }
                area_ref.queue_draw();
                gtk::glib::Propagation::Stop
            });
            area.add_controller(scroll);
        }

        // Keyboard input & IME (dead keys like ~, ^, accents) -> PTY
        {
            let im_context = gtk::IMMulticontext::new();
            im_context.set_client_widget(Some(&area));
            {
                let pty = pty.clone();
                let area = area.downgrade();
                im_context.connect_commit(move |_, text| {
                    if let Some(area) = area.upgrade() {
                        area.reset_cursor_blink();
                    }
                    if let Some(pty) = pty.borrow().as_ref() {
                        pty.write_bytes(text.as_bytes());
                    }
                });
            }

            let focus_ctrl = gtk::EventControllerFocus::new();
            {
                let im = im_context.clone();
                let area = area.downgrade();
                focus_ctrl.connect_enter(move |_| {
                    im.focus_in();
                    if let Some(area) = area.upgrade() {
                        area.reset_cursor_blink();
                    }
                });
            }
            {
                let im = im_context.clone();
                let area = area.downgrade();
                focus_ctrl.connect_leave(move |_| {
                    im.focus_out();
                    if let Some(area) = area.upgrade() {
                        area.reset_cursor_blink();
                    }
                });
            }
            area.add_controller(focus_ctrl);

            let key_ctrl = gtk::EventControllerKey::new();
            key_ctrl.set_im_context(Some(&im_context));
            let pty = pty.clone();
            let grid = grid.clone();
            let area_ref = area.clone();
            let im = im_context.clone();
            let live_cwd_key = live_cwd.clone();
            let last_hover_xy_key = last_hover_xy.clone();
            let last_hover_cell_key = last_hover_cell.clone();
            key_ctrl.connect_key_pressed(move |ctrl_ref, keyval, _keycode, state| {
                area_ref.reset_cursor_blink();
                if matches!(keyval, gtk::gdk::Key::Control_L | gtk::gdk::Key::Control_R)
                    && let Some((x, y)) = last_hover_xy_key.get()
                {
                    let (cell_w, cell_h) = area_ref.imp().cell_metrics.get();
                    let cell = point_to_cell(x, y, cell_w, cell_h);
                    last_hover_cell_key.set(Some(cell));
                    let link = grid.lock().ok().and_then(|locked| {
                        let cwd = live_cwd_key.borrow();
                        locked.link_at(cell.0, cell.1, Some(cwd.as_path()))
                    });
                    area_ref.set_hovered_link(link);
                }
                let ctrl = state.contains(gtk::gdk::ModifierType::CONTROL_MASK);
                let shift = state.contains(gtk::gdk::ModifierType::SHIFT_MASK);
                let alt = state.contains(gtk::gdk::ModifierType::ALT_MASK);

                if ctrl && shift && (keyval == gtk::gdk::Key::C || keyval == gtk::gdk::Key::c) {
                    if let Ok(locked) = grid.lock()
                        && let Some(text) = locked.selected_text()
                    {
                        area_ref.clipboard().set_text(&text);
                    }
                    return gtk::glib::Propagation::Stop;
                }

                if ctrl && shift && (keyval == gtk::gdk::Key::V || keyval == gtk::gdk::Key::v) {
                    if let Some(pty) = pty.borrow().as_ref().cloned() {
                        let grid = grid.clone();
                        area_ref.clipboard().read_text_async(
                            None::<&gtk::gio::Cancellable>,
                            move |res| {
                                if let Ok(Some(text)) = res {
                                    paste_clipboard_text(&grid, &pty, &text);
                                }
                            },
                        );
                    }
                    return gtk::glib::Propagation::Stop;
                }

                if !ctrl
                    && !alt
                    && let Some(event) = ctrl_ref.current_event()
                    && im.filter_keypress(&event)
                {
                    return gtk::glib::Propagation::Stop;
                }

                let app_cursor_keys = grid
                    .lock()
                    .map(|locked| locked.application_cursor_keys())
                    .unwrap_or(false);
                if let Some(bytes) = encode_key(keyval, ctrl, shift, alt, app_cursor_keys) {
                    if let Some(pty) = pty.borrow().as_ref() {
                        pty.write_bytes(&bytes);
                    }
                    return gtk::glib::Propagation::Stop;
                }
                gtk::glib::Propagation::Proceed
            });
            {
                let area_ref = area.clone();
                let last_hover_cell_rel = last_hover_cell.clone();
                key_ctrl.connect_key_released(move |_, keyval, _, _| {
                    if matches!(keyval, gtk::gdk::Key::Control_L | gtk::gdk::Key::Control_R) {
                        last_hover_cell_rel.set(None);
                        area_ref.set_hovered_link(None);
                    }
                });
            }
            area.add_controller(key_ctrl);
        }

        let overlay = gtk::Overlay::new();
        overlay.set_hexpand(true);
        overlay.set_vexpand(true);
        overlay.set_child(Some(&area));
        overlay.add_overlay(&hscroll);
        overlay.add_overlay(&vscroll);
        root.append(&overlay);
        Self {
            root,
            area,
            cwd: cwd.to_string(),
            live_cwd,
            focus_when_mapped,
            grid,
            pty,
            started: Cell::new(false),
            on_event,
            hadj,
            hscroll,
            vadj,
            vscroll,
            syncing_scroll,
            preview,
        }
    }

    /// Spawns the shell PTY lazily the first time this session becomes active.
    pub fn ensure_started(&self) {
        if self.started.replace(true) {
            return;
        }
        let (cell_w, cell_h) = self.area.measure_cell_metrics();
        let (width, height) = (self.area.width(), self.area.height());
        let (cols, rows) = if width > 16 && height > 8 {
            (
                ((width as f64 - 16.0) / cell_w).floor().max(10.0) as u16,
                ((height as f64 - 8.0) / cell_h).floor().max(4.0) as u16,
            )
        } else {
            (80, 24)
        };
        if let Ok(mut locked) = self.grid.lock() {
            locked.resize(cols as usize, rows as usize, true);
            refresh_preview(&self.area, &locked, &self.preview);
        }

        let dirty = Arc::new(AtomicBool::new(false));
        let (event_tx, event_rx) = std::sync::mpsc::channel();
        if let Ok(handle) = PtyHandle::spawn(
            &self.cwd,
            cols,
            rows,
            self.grid.clone(),
            dirty.clone(),
            event_tx,
        ) {
            *self.pty.borrow_mut() = Some(Arc::new(handle));
            let area_weak = self.area.downgrade();
            let grid = self.grid.clone();
            let hadj = self.hadj.clone();
            let hscroll = self.hscroll.clone();
            let vadj = self.vadj.clone();
            let vscroll = self.vscroll.clone();
            let syncing_scroll = self.syncing_scroll.clone();
            let on_event = self.on_event.clone();
            let preview = self.preview.clone();
            let pty = self.pty.clone();
            let live_cwd = self.live_cwd.clone();
            let mut last_cwd = self.cwd.clone();
            let mut last_cwd_poll = std::time::Instant::now();
            let last_cursor = Cell::new(None);
            gtk::glib::timeout_add_local(Duration::from_millis(16), move || {
                let Some(area) = area_weak.upgrade() else {
                    return gtk::glib::ControlFlow::Break;
                };
                if dirty.swap(false, Ordering::AcqRel) {
                    if let Ok(locked) = grid.lock() {
                        sync_scrollbars(&locked, &hadj, &hscroll, &vadj, &vscroll, &syncing_scroll);
                        refresh_preview(&area, &locked, &preview);
                        let cursor = (
                            locked.cursor_col(),
                            locked.cursor_row(),
                            locked.cursor_visible(),
                        );
                        if last_cursor.replace(Some(cursor)) != Some(cursor) {
                            area.reset_cursor_blink();
                        }
                    }
                    area.queue_draw();
                }
                loop {
                    match event_rx.try_recv() {
                        Ok(term_event) => {
                            if let TerminalEvent::CwdChanged(ref path) = term_event {
                                *live_cwd.borrow_mut() = expand_tilde(path);
                            }
                            let mapped = map_terminal_event(term_event, || area.error_bell());
                            on_event(mapped);
                        }
                        Err(std::sync::mpsc::TryRecvError::Empty) => break,
                        Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                            return gtk::glib::ControlFlow::Break;
                        }
                    }
                }
                if last_cwd_poll.elapsed() >= Duration::from_millis(500) {
                    last_cwd_poll = std::time::Instant::now();
                    let current_dir =
                        pty.borrow()
                            .as_ref()
                            .and_then(|pty| pty.current_dir())
                            .map(|path| {
                                let path = path.to_string_lossy().into_owned();
                                if let Some(home) = dirs::home_dir()
                                    && let Some(home) = home.to_str()
                                    && let Some(relative) = path.strip_prefix(home)
                                {
                                    if relative.is_empty() {
                                        "~".to_string()
                                    } else if relative.starts_with('/') {
                                        format!("~{relative}")
                                    } else {
                                        path
                                    }
                                } else {
                                    path
                                }
                            });
                    if let Some(current_dir) = current_dir
                        && current_dir != last_cwd
                    {
                        *live_cwd.borrow_mut() = expand_tilde(&current_dir);
                        last_cwd = current_dir.clone();
                        on_event(SessionEvent::CwdChanged(current_dir));
                    }
                }
                gtk::glib::ControlFlow::Continue
            });
        }
    }

    pub fn has_started(&self) -> bool {
        self.started.get()
    }

    pub fn restore_snapshot_bytes(&self, bytes: &[u8]) {
        if let Ok(mut locked) = self.grid.lock() {
            locked.restore_snapshot(bytes);
            sync_scrollbars(
                &locked,
                &self.hadj,
                &self.hscroll,
                &self.vadj,
                &self.vscroll,
                &self.syncing_scroll,
            );
            refresh_preview(&self.area, &locked, &self.preview);
        }
        self.area.queue_draw();
    }

    pub fn encode_snapshot_bytes(&self) -> Option<Vec<u8>> {
        self.grid.lock().ok().map(|locked| locked.encode_snapshot())
    }

    pub fn set_palette_override(&self, palette_id: Option<String>) {
        *self.area.imp().palette_override.borrow_mut() = palette_id;
        self.queue_draw();
    }

    pub fn preview_theme(&self) -> TerminalTheme {
        self.area
            .effective_theme()
            .expect("terminal theme must be configured")
    }

    pub fn bind_preview(&self, label: &gtk::Label) {
        let mut preview = self.preview.borrow_mut();
        label.set_markup(preview.display_markup());
        preview.labels.retain(|label| label.upgrade().is_some());
        preview.labels.push(label.downgrade());
    }

    pub fn set_preview_fallback(&self, fallback: &str) {
        let mut preview = self.preview.borrow_mut();
        preview.fallback = glib::markup_escape_text(fallback).to_string();
        preview.publish();
    }

    pub fn widget(&self) -> &gtk::Widget {
        self.root.upcast_ref()
    }

    pub fn connect_focus(&self, callback: impl Fn() + 'static) {
        let focus = gtk::EventControllerFocus::new();
        focus.connect_enter(move |_| callback());
        self.area.add_controller(focus);
    }

    pub fn minimum_tile_size(&self) -> (i32, i32) {
        let (cell_w, cell_h) = self.area.measure_cell_metrics();
        (
            ((cell_w.max(6.0) * 10.0) + 16.0).ceil() as i32,
            ((cell_h.max(10.0) * 4.0) + 8.0).ceil() as i32,
        )
    }

    pub fn focus(&self) {
        if self.area.is_mapped() {
            self.area.grab_focus();
        } else {
            self.focus_when_mapped.set(true);
        }
    }

    pub fn queue_draw(&self) {
        let grid = self.grid.lock().expect("terminal grid lock poisoned");
        refresh_preview(&self.area, &grid, &self.preview);
        self.area.reset_cursor_blink();
    }
}

pub(super) fn make_terminal_context_menu(
    anchor: &gtk::Widget,
    terminal: &gtk::Widget,
    grid: &Arc<Mutex<TerminalGrid>>,
    pty: &Rc<RefCell<Option<Arc<PtyHandle>>>>,
    link: Option<LinkMatch>,
    append_menu: &impl Fn(&gio::Menu, &gio::SimpleActionGroup),
) -> gtk::PopoverMenu {
    let menu = gio::Menu::new();
    let actions = gio::SimpleActionGroup::new();
    if let Some(link) = link {
        let link_section = gio::Menu::new();
        let target_open = link.target.clone();
        let terminal_open = terminal.downgrade();
        append_context_action(
            &link_section,
            &actions,
            "open-link",
            "Open Link",
            move || {
                if let Some(terminal) = terminal_open.upgrade() {
                    open_link_target(&terminal, &target_open);
                }
            },
        );
        let copy_value = link.target.copy_text();
        let terminal_copy = terminal.downgrade();
        append_context_action(
            &link_section,
            &actions,
            "copy-link",
            "Copy Link Address",
            move || {
                if let Some(terminal) = terminal_copy.upgrade() {
                    terminal.clipboard().set_text(&copy_value);
                }
            },
        );
        menu.append_section(None, &link_section);
    }
    let edit = gio::Menu::new();
    let selected = grid
        .lock()
        .expect("terminal grid lock poisoned")
        .selected_text();
    let copy = gio::SimpleAction::new("copy", None);
    copy.set_enabled(selected.is_some());
    {
        let anchor = terminal.downgrade();
        copy.connect_activate(move |_, _| {
            if let (Some(anchor), Some(text)) = (anchor.upgrade(), selected.as_ref()) {
                anchor.clipboard().set_text(text);
            }
        });
    }
    actions.add_action(&copy);
    edit.append(Some("Copy"), Some("context.copy"));
    append_context_action(&edit, &actions, "paste", "Paste", {
        let anchor = terminal.downgrade();
        let grid = grid.clone();
        let pty = pty.clone();
        move || {
            if let (Some(anchor), Some(pty)) = (anchor.upgrade(), pty.borrow().as_ref().cloned()) {
                let grid = grid.clone();
                anchor
                    .clipboard()
                    .read_text_async(None::<&gio::Cancellable>, move |result| match result {
                        Ok(Some(text)) => paste_clipboard_text(&grid, &pty, &text),
                        Ok(None) => {}
                        Err(error) => eprintln!("failed to read clipboard: {error}"),
                    });
            }
        }
    });
    append_context_action(&edit, &actions, "select-all", "Select All", {
        let grid = grid.clone();
        let anchor = terminal.downgrade();
        move || {
            grid.lock()
                .expect("terminal grid lock poisoned")
                .select_all();
            if let Some(anchor) = anchor.upgrade() {
                anchor.queue_draw();
            }
        }
    });
    menu.append_section(None, &edit);
    append_menu(&menu, &actions);
    let popover = make_context_popover(anchor, &menu, &actions);
    let terminal = terminal.downgrade();
    popover.connect_closed(move |_| {
        if let Some(terminal) = terminal.upgrade()
            && terminal.is_mapped()
        {
            terminal.grab_focus();
        }
    });
    popover
}

fn paste_clipboard_text(grid: &Arc<Mutex<TerminalGrid>>, pty: &Arc<PtyHandle>, text: &str) {
    let bracketed = grid
        .lock()
        .map(|locked| locked.bracketed_paste())
        .unwrap_or(false);
    let bytes = encode_paste(text, bracketed);
    pty.write_bytes(&bytes);
}
