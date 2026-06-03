//! E2E snapshot tests for the log viewer UI using ratatui TestBackend and insta.
//!
//! - Run: `cargo test snapshot`
//! - Update snapshots after UI changes: `INSTA_UPDATE=1 cargo test snapshot` or
//!   run tests (they fail), then `cargo insta review` (requires `cargo install cargo-insta`).

use super::component::Component;
use super::components::detail::DetailScreen;
use super::components::menu::MenuScreen;
use super::components::viewer::ViewerScreen;
use super::message::Message;
use super::widgets::table::{self, TableViewState};
use crate::log_entry::{self, MongoLogEntry};
use crossterm::event::KeyCode;
use insta::assert_snapshot;
use ratatui::{backend::TestBackend, Terminal};

const TERM_WIDTH: u16 = 120;
const TERM_HEIGHT: u16 = 24;
/// Tall enough that ViewerScreen shows both table and log entry detail preview (MIN_VISIBLE_ROWS_FOR_PREVIEW).
const TERM_HEIGHT_TALL: u16 = 40;

const FIXTURE_LINE_ACCEPTED: &str = r#"{"t":{"$date":"2024-01-15T10:30:45.123Z"},"s":"I","c":"NETWORK","id":12345,"ctx":"conn123","msg":"Connection accepted"}"#;
const FIXTURE_LINE_CHECKPOINT: &str = r#"{"t":{"$date":"2024-01-15T10:30:46.000Z"},"s":"W","c":"STORAGE","id":67890,"ctx":"ctx2","msg":"Checkpoint started"}"#;
const FIXTURE_LINE_CLIENT_METADATA: &str = r#"{"t":{"$date":"2025-12-10T10:56:38.068+00:00"},"s":"I","c":"NETWORK","id":51800,"ctx":"conn856","msg":"client metadata","attr":{"client":"conn856","doc":{"application":{"name":"MongoDB CPS Module v13.44.0.10048 (git: 1d7fbecd2d056bbe82e150075c63f5852b30b320)"},"driver":{"name":"mongo-go-driver","version":"v1.12.0-cloud"},"os":{"architecture":"arm64","type":"linux"},"platform":"go1.24.10"},"negotiatedCompressors":[],"remote":"203.0.113.1:38448"}}"#;
/// Entry with attr, svc, tags, truncated, size — exercises table column truncation (attr and msg are long).
const FIXTURE_LINE_WITH_ATTR_AND_OPTIONS: &str = r#"{"t":{"$date":"2024-01-15T10:31:00.000Z"},"s":"W","c":"QUERY","id":12345,"ctx":"conn99","svc":"mongos","msg":"Slow query: collection scan on mydb.mycol took 150ms and examined 50000 documents without index","attr":{"type":"cursor","planSummary":"COLLSCAN","millis":150,"remote":"203.0.113.1:40123","filter":{"a":1,"b":{"$gt":100}},"docsExamined":50000},"tags":["slow"],"truncated":{"omitted":1024},"size":{"original":65536}}"#;
const FIXTURE_LINE_DEBUG: &str = r#"{"t":{"$date":"2024-01-15T10:30:47.000Z"},"s":"D1","c":"COMMAND","id":11111,"ctx":"conn3","msg":"trace message"}"#;

fn parse_line(line: &str) -> MongoLogEntry {
    log_entry::parse_log_line(line).expect("fixture must parse")
}

fn fixture(line: &str) -> MongoLogEntry {
    parse_line(line)
}

fn fixtures(lines: &[&str]) -> Vec<MongoLogEntry> {
    lines.iter().map(|line| parse_line(line)).collect()
}

#[test]
fn snapshot_menu() {
    use crate::atlas::ClusterInfo;

    let clusters = vec![
        ClusterInfo {
            name: "cluster-a".into(),
            hostnames: vec![
                "cluster-a-shard-00-00.example.net".into(),
                "cluster-a-shard-00-01.example.net".into(),
                "cluster-a-shard-00-02.example.net".into(),
            ],
        },
        ClusterInfo {
            name: "cluster-b".into(),
            hostnames: vec!["cluster-b-node-0.example.net".into()],
        },
        ClusterInfo {
            name: "my-replica-set".into(),
            hostnames: vec![
                "rs0-node-0.example.net".into(),
                "rs0-node-1.example.net".into(),
            ],
        },
    ];
    let mut menu = MenuScreen::new(clusters);
    let mut terminal =
        Terminal::new(TestBackend::new(TERM_WIDTH, TERM_HEIGHT)).expect("test terminal");

    terminal
        .draw(|frame| {
            let area = frame.area();
            menu.render(frame, area);
        })
        .unwrap();

    assert_snapshot!(terminal.backend());
}

#[test]
fn snapshot_detail_screen() {
    let entry = fixture(FIXTURE_LINE_ACCEPTED);
    let mut detail_screen = DetailScreen::new(&entry);
    let mut terminal =
        Terminal::new(TestBackend::new(TERM_WIDTH, TERM_HEIGHT)).expect("test terminal");

    terminal
        .draw(|frame| {
            let area = frame.area();
            detail_screen.render(frame, area);
        })
        .unwrap();

    assert_snapshot!(terminal.backend());
}

#[test]
fn snapshot_detail_screen_client_metadata() {
    let entry = fixture(FIXTURE_LINE_CLIENT_METADATA);
    let mut detail_screen = DetailScreen::new(&entry);
    let mut terminal =
        Terminal::new(TestBackend::new(TERM_WIDTH, TERM_HEIGHT)).expect("test terminal");

    terminal
        .draw(|frame| {
            let area = frame.area();
            detail_screen.render(frame, area);
        })
        .unwrap();

    assert_snapshot!(terminal.backend());
}

#[test]
fn snapshot_table_view() {
    let entries = fixtures(&[FIXTURE_LINE_ACCEPTED, FIXTURE_LINE_CHECKPOINT]);
    let state = TableViewState::default();
    let visible_height = 10;
    let filename = "test.log";
    let mut terminal =
        Terminal::new(TestBackend::new(TERM_WIDTH, TERM_HEIGHT)).expect("test terminal");

    terminal
        .draw(|frame| {
            let area = frame.area();
            let widget =
                table::render_table(&entries, &state, visible_height, filename, area.width);
            frame.render_widget(widget, area);
        })
        .unwrap();

    assert_snapshot!(terminal.backend());
}

#[test]
fn snapshot_table_view_with_attr_truncation() {
    let entries = fixtures(&[
        FIXTURE_LINE_ACCEPTED,
        FIXTURE_LINE_WITH_ATTR_AND_OPTIONS,
        FIXTURE_LINE_CHECKPOINT,
    ]);
    let state = TableViewState::default();
    let visible_height = 10;
    let filename = "test.log";
    let mut terminal =
        Terminal::new(TestBackend::new(TERM_WIDTH, TERM_HEIGHT)).expect("test terminal");

    terminal
        .draw(|frame| {
            let area = frame.area();
            let widget =
                table::render_table(&entries, &state, visible_height, filename, area.width);
            frame.render_widget(widget, area);
        })
        .unwrap();

    assert_snapshot!(terminal.backend());
}

#[test]
fn snapshot_viewer_with_table_and_detail_preview() {
    let entries = fixtures(&[FIXTURE_LINE_ACCEPTED, FIXTURE_LINE_CHECKPOINT]);
    let mut viewer = ViewerScreen::from_entries(entries, "test.log");
    let mut terminal =
        Terminal::new(TestBackend::new(TERM_WIDTH, TERM_HEIGHT_TALL)).expect("test terminal");

    terminal
        .draw(|frame| {
            let area = frame.area();
            viewer.render(frame, area);
        })
        .unwrap();

    assert_snapshot!(terminal.backend());
}

#[test]
fn snapshot_viewer_table_only() {
    let entries = fixtures(&[FIXTURE_LINE_ACCEPTED, FIXTURE_LINE_CHECKPOINT]);
    let mut viewer = ViewerScreen::from_entries(entries, "test.log");
    let mut terminal =
        Terminal::new(TestBackend::new(TERM_WIDTH, TERM_HEIGHT)).expect("test terminal");

    terminal
        .draw(|frame| {
            let area = frame.area();
            viewer.render(frame, area);
        })
        .unwrap();

    assert_snapshot!(terminal.backend());
}

fn render_viewer(viewer: &mut ViewerScreen, height: u16) -> Terminal<TestBackend> {
    let mut terminal = Terminal::new(TestBackend::new(TERM_WIDTH, height)).expect("test terminal");
    terminal
        .draw(|frame| {
            let area = frame.area();
            viewer.render(frame, area);
        })
        .unwrap();
    terminal
}

fn send_key(viewer: &mut ViewerScreen, code: KeyCode) {
    let _ = viewer.handle(Message::Key(code.into()));
}

#[test]
fn snapshot_viewer_filter_bar_no_filters() {
    let entries = fixtures(&[
        FIXTURE_LINE_ACCEPTED,
        FIXTURE_LINE_CHECKPOINT,
        FIXTURE_LINE_DEBUG,
    ]);
    let mut viewer = ViewerScreen::from_entries(entries, "test.log");
    let terminal = render_viewer(&mut viewer, TERM_HEIGHT);
    assert_snapshot!(terminal.backend());
}

#[test]
fn snapshot_viewer_filter_panel_open() {
    let entries = fixtures(&[
        FIXTURE_LINE_ACCEPTED,
        FIXTURE_LINE_CHECKPOINT,
        FIXTURE_LINE_DEBUG,
    ]);
    let mut viewer = ViewerScreen::from_entries(entries, "test.log");
    send_key(&mut viewer, KeyCode::Char('f'));
    let terminal = render_viewer(&mut viewer, TERM_HEIGHT);
    assert_snapshot!(terminal.backend());
}

#[test]
fn snapshot_viewer_active_severity_filter() {
    let entries = fixtures(&[
        FIXTURE_LINE_ACCEPTED,
        FIXTURE_LINE_CHECKPOINT,
        FIXTURE_LINE_DEBUG,
    ]);
    let mut viewer = ViewerScreen::from_entries(entries, "test.log");
    send_key(&mut viewer, KeyCode::Char('f'));
    send_key(&mut viewer, KeyCode::Right);
    send_key(&mut viewer, KeyCode::Right);
    send_key(&mut viewer, KeyCode::Right);
    send_key(&mut viewer, KeyCode::Char(' '));
    send_key(&mut viewer, KeyCode::Esc);
    let terminal = render_viewer(&mut viewer, TERM_HEIGHT);
    assert_snapshot!(terminal.backend());
}

#[test]
fn snapshot_viewer_text_input_open() {
    let entries = fixtures(&[
        FIXTURE_LINE_ACCEPTED,
        FIXTURE_LINE_CHECKPOINT,
        FIXTURE_LINE_DEBUG,
    ]);
    let mut viewer = ViewerScreen::from_entries(entries, "test.log");
    send_key(&mut viewer, KeyCode::Char('/'));
    let terminal = render_viewer(&mut viewer, TERM_HEIGHT);
    assert_snapshot!(terminal.backend());
}

#[test]
fn snapshot_viewer_active_text_filter() {
    let entries = fixtures(&[
        FIXTURE_LINE_ACCEPTED,
        FIXTURE_LINE_CHECKPOINT,
        FIXTURE_LINE_DEBUG,
    ]);
    let mut viewer = ViewerScreen::from_entries(entries, "test.log");
    send_key(&mut viewer, KeyCode::Char('/'));
    for c in "checkpoint".chars() {
        send_key(&mut viewer, KeyCode::Char(c));
    }
    send_key(&mut viewer, KeyCode::Enter);
    let terminal = render_viewer(&mut viewer, TERM_HEIGHT);
    assert_snapshot!(terminal.backend());
}
