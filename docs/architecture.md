# TUI Architecture

## Mental Model

The architecture is best described as **Elm runtime model with component-scoped state and pragmatic render mutability**:

| Aspect | Pure Elm | This architecture |
|---|---|---|
| State | Single global model | Local to each component |
| Update | `(model, msg) -> (model, cmd)` | `handle(&mut self, msg) -> Option<Message>` |
| View | Pure `model -> Html` | `render(&mut self, frame, area)` — mutable |
| Runtime | Elm runtime | `Coordinator` |

**Why mutable render?** Ratatui stateful widgets (`ListState`, `TableState`) require `&mut State` to be passed during rendering. There is no way around this at the ratatui API boundary, so `render` takes `&mut self`.

**Why component-scoped state?** Each screen has its own concerns and its own stateful widgets. A single global model would be unwieldy and would couple unrelated screens. Components own their state; the coordinator owns nothing except the screen stack and the API handle.

---

## Module Layout

```
src/logviewer/
  mod.rs               — public entry point: view_log(), TerminalManager
  message.rs           — Message + ScreenId: the single type flowing everywhere
  component.rs         — Component trait
  coordinator.rs       — Coordinator: the Elm runtime
  components/
    mod.rs
    menu.rs            — cluster/hostname selection screen
    viewer.rs          — log table + detail preview screen
    detail.rs          — full detail view for a single log entry
  widgets/
    mod.rs
    table.rs           — TableViewState + render_table() helper
  loader.rs            — gzip file extraction utility (test helper)
  snapshot_tests.rs    — insta snapshot tests
```

---

## The Message Type

`Message` is the single type that flows through the entire system. Crossterm events are wrapped into it, components return it, and async tasks send their results back as it.

```rust
pub enum Message {
    // From crossterm — input events
    Key(KeyEvent),
    Mouse(MouseEvent),
    Resize(u16, u16),

    // Navigation — returned by components, handled by coordinator
    Push(ScreenId),   // push a new screen onto the stack
    Pop,              // pop the current screen off the stack
    Exit,             // exit the application

    // Async — intent sent by components, results sent by tasks
    LoadLogs { hostname: String, cluster_name: String },
    LogsLoaded(Vec<MongoLogEntry>),   // task completion result
    LogError(String),                  // task failure result

    NoOp,             // nothing to do this tick
}

pub enum ScreenId {
    Menu,
    Viewer { hostname: String, cluster_name: String },
    Detail(MongoLogEntry),
}
```

`ScreenId` variants carry all the data needed to construct a screen and kick off any associated async work.

---

## The Component Trait

```rust
pub trait Component {
    fn handle(&mut self, msg: Message) -> Option<Message>;
    fn render(&mut self, f: &mut Frame, area: Rect);
}
```

- `handle` receives a `Message`, optionally returns one. The returned message is fed back into the coordinator for routing (navigation, side effects, etc.).
- `render` draws the component into the given `area`. It takes `&mut self` because ratatui stateful widgets require mutation during rendering.

Components are pure message transformers with local state. They never spawn tasks, never touch the terminal directly, and never know about the screen stack.

---

## The Coordinator

The coordinator is the Elm runtime. It:

1. Owns the screen stack (`Vec<Box<dyn Component>>`)
2. Owns the API handle (`Arc<dyn AtlasApi>`)
3. Owns the mpsc channel `(tx, rx)` where async tasks send completion messages
4. Runs the event loop: `tokio::select!` on crossterm events AND the mpsc channel
5. Routes every `Message` — either handling it directly (Push, Pop, Exit, LoadLogs) or forwarding it to the active component
6. Spawns all async tasks and never lets components touch I/O

```
crossterm events ──►
                     tokio::select! ──► coordinator ──► component.handle(msg)
mpsc channel     ──►                        │                    │
                                            │◄── Option<Message> ┘
                                            │
                              ┌─────────────┴────────────────┐
                              │  Push   │  Pop   │  LoadLogs  │
                              │ (stack) │(stack) │  (spawn)   │
                              └─────────────────────────────-─┘
```

The coordinator intercepts `Push`, `Pop`, `Exit`, and `LoadLogs`. Everything else is forwarded to the active component. If the component returns a message, the coordinator processes it recursively.

---

## Selection → Load Flow

When the user selects a hostname in the menu and presses Enter:

1. `MenuScreen::handle(Key(Enter))` returns `Some(Message::Push(ScreenId::Viewer { hostname, cluster_name }))`
2. Coordinator intercepts `Push(ScreenId::Viewer { ... })`:
   - Constructs `ViewerScreen::new(cluster_name)` — starts in `Loading` state
   - Calls `dispatch_load_logs(hostname, cluster_name)` — spawns the tokio task
   - Pushes the new component onto the stack
3. The tokio task calls `api.download_cluster_log(...)` and sends `Message::LogsLoaded(entries)` (or `LogError`) into the mpsc channel
4. The coordinator's `tokio::select!` picks up the message from the channel
5. Coordinator forwards `LogsLoaded(entries)` to the active component (the viewer)
6. `ViewerScreen::handle(LogsLoaded(entries))` transitions state from `Loading` to `Loaded`

The same pattern applies to `Detail`: `ViewerScreen` embeds the selected `MongoLogEntry` in `Push(ScreenId::Detail(entry))`, and the coordinator constructs `DetailScreen::new(&entry)`.

---

## Adding a New Screen

1. **Add a `ScreenId` variant** in `message.rs` with any data the screen needs on construction
2. **Add `Message` variants** for async intent and result (e.g. `LoadFoo`, `FooLoaded(Data)`, `FooError(String)`)
3. **Create `components/foo.rs`** implementing the `Component` trait:
   - `handle` — map `Message::Key` events to navigation/state changes; map result messages to state transitions
   - `render` — draw using `area` (not `frame.area()`)
4. **Add a `make_component` arm** in `coordinator.rs` for the new `ScreenId` variant
5. **Add a `handle_message` arm** in `coordinator.rs` if the new screen needs async work (dispatch task, send result back via `tx`)
6. **Re-export** from `components/mod.rs`
