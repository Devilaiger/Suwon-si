# GPUI Guide and Best Practices

A comprehensive guide to building GPU-accelerated desktop applications with GPUI, based on the [Learning GPUI](https://blog.0xshadow.dev/series/learning-gpui/) series by 0xshadow.

## Table of Contents

- [What is GPUI?](#what-is-gpui)
- [Core Concepts](#core-concepts)
- [Project Setup](#project-setup)
- [Building Views](#building-views)
- [Interactivity and Events](#interactivity-and-events)
- [Building a Todo App](#building-a-todo-app)
- [Best Practices](#best-practices)

---

## What is GPUI?

GPUI is a **hybrid immediate and retained mode, GPU-accelerated** UI framework for Rust created by the Zed Industries team.

### Why GPUI Exists

Traditional desktop UI frameworks use CPU for rendering, which becomes a bottleneck with complex interfaces. GPUI leverages the GPU—which has thousands of cores processing in parallel—delivering exceptional performance for rich interfaces.

### Hybrid Rendering Model

- **Immediate mode**: UI is redrawn from scratch every frame
- **Retained mode**: The framework remembers the UI structure and only updates what changes

GPUI combines both approaches: it asks views to describe the entire UI every frame, then intelligently diffs to update only changed elements (similar to React's virtual DOM, but for GPU rendering).

---

## Core Concepts

### Application Lifecycle and AppContext

The `Application` object coordinates all activity. Call `Application::new().run()` to start managing the app.

```rust
Application::new().run(|cx: &mut App| {
    // Setup code here
});
```

The `AppContext` (`cx`) is your handle to communicate with the application for creating windows, handling events, and updating display.

### Views and the Render Trait

Everything on screen is a **View**—a Rust struct representing a piece of your interface.

GPUI uses a **declarative** approach rather than imperative:

```rust
// Imperative (traditional): modify existing objects
button.setText("New Label");

// Declarative (GPUI): describe what should appear
div().child("New Label")
```

Implement the `Render` trait to make a struct displayable:

```rust
impl Render for MyView {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .bg(rgb(0x2e3440))
            .child("Hello, World!")
    }
}
```

GPUI calls `render()` every frame to get a fresh description of the UI, then efficiently updates only what changed.

### Elements and the Component Tree

Elements are temporary objects returned by `render()` that describe visual components:

- `div()` — container element
- `button()` — interactive button
- `text()` — styled text content

Chain methods to configure appearance:

```rust
div()
    .flex()              // enable flexbox layout
    .flex_col()          // vertical stacking direction
    .gap_4()             // 4px gap between children
    .bg(rgb(0x2e3440))   // background color
    .size(px(500.0))     // dimensions
    .justify_center()    // center along main axis
    .items_center()      // center along cross axis
    .text_xl()           // text size
    .text_color(rgb(0xd8dee9)) // text color
    .child("Content")    // add child element
```

---

## Project Setup

### Install Rust Nightly

GPUI requires nightly Rust:

```sh
rustup install nightly
```

Create `rust-toolchain.toml` in your project root:

```toml
[toolchain]
channel = "nightly"
```

### Configure Cargo.toml

```toml
[package]
name = "my-gpui-app"
version = "0.1.0"
edition = "2024"

[dependencies]
gpui = { git = "https://github.com/zed-industries/zed" }
```

### Standard Imports

```rust
use gpui::{
    App, Application, Bounds, Context, Div, FocusHandle, Focusable,
    MouseButton, MouseUpEvent, Render, SharedString, Window,
    WindowBounds, WindowOptions, actions, div, prelude::*, px, rgb, size,
};
```

---

## Building Views

### View Structure with State

```rust
struct HelloWorld {
    text: SharedString,
}
```

Use `SharedString` instead of `String` for efficient text sharing without memory overhead.

### Constructor Pattern

```rust
impl HelloWorld {
    fn new(cx: &mut Context<Self>) -> Self {
        Self {
            text: "GPUI World".into(),
        }
    }
}
```

### Complete Hello World App

```rust
use gpui::{
    div, prelude::*, px, rgb, size, App, Application, Bounds, Context, SharedString, Window,
    WindowBounds, WindowOptions,
};

struct HelloWorld {
    text: SharedString,
}

impl Render for HelloWorld {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .bg(rgb(0x2e3440))
            .size(px(500.0))
            .justify_center()
            .items_center()
            .text_xl()
            .text_color(rgb(0xd8dee9))
            .child(format!("Hello, {}!", &self.text))
    }
}

fn main() {
    Application::new().run(|cx: &mut App| {
        let bounds = Bounds::centered(None, size(px(500.), px(500.)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                ..Default::default()
            },
            |_, cx| cx.new(|_| HelloWorld {
                text: "GPUI World".into(),
            }),
        )
        .unwrap();
    });
}
```

---

## Interactivity and Events

### The Focus System

Focus determines which element can receive keyboard input. The complete chain for keyboard shortcuts:

1. **Focus Handle Creation**: `cx.focus_handle()` in constructor
2. **Focusable Implementation**: Implement the `Focusable` trait
3. **UI Connection**: Use `track_focus()` on visual elements
4. **Action Registration**: Register handlers with `on_action()`
5. **Key Bindings**: Bind keys to actions via `cx.bind_keys()`

### Define Actions

```rust
actions!(counter, [Increment, Reset]);
```

### View with Focus

```rust
struct Counter {
    count: i32,
    focus_handle: FocusHandle,
}

impl Counter {
    fn new(cx: &mut Context<Self>) -> Self {
        Self {
            count: 0,
            focus_handle: cx.focus_handle(),
        }
    }
}

impl Focusable for Counter {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}
```

### Action Handlers

```rust
fn increment(&mut self, _: &Increment, _: &mut Window, cx: &mut Context<Self>) {
    self.count += 1;
    cx.notify();
}

fn reset(&mut self, _: &Reset, _: &mut Window, cx: &mut Context<Self>) {
    self.count = 0;
    cx.notify();
}
```

Always call `cx.notify()` after state changes to trigger re-rendering.

### Mouse Event Handlers

```rust
fn on_click(&mut self, _: &MouseUpEvent, _: &mut Window, cx: &mut Context<Self>) {
    self.count += 1;
    cx.notify();
}
```

Mouse handlers work regardless of focus state—use them for button clicks.

### Keyboard Bindings

```rust
cx.bind_keys([
    gpui::KeyBinding::new("space", Increment, None),
    gpui::KeyBinding::new("r", Reset, None),
]);
```

### Complete Counter App

```rust
use gpui::{
    App, Application, Bounds, Context, FocusHandle, Focusable, MouseButton, MouseUpEvent, Window,
    WindowBounds, WindowOptions, actions, div, prelude::*, px, rgb, size,
};

actions!(counter, [Increment, Reset]);

struct Counter {
    count: i32,
    focus_handle: FocusHandle,
}

impl Counter {
    fn new(cx: &mut Context<Self>) -> Self {
        Self {
            count: 0,
            focus_handle: cx.focus_handle(),
        }
    }

    fn increment(&mut self, _: &Increment, _: &mut Window, cx: &mut Context<Self>) {
        self.count += 1;
        cx.notify();
    }

    fn reset(&mut self, _: &Reset, _: &mut Window, cx: &mut Context<Self>) {
        self.count = 0;
        cx.notify();
    }

    fn on_increment_click(&mut self, _: &MouseUpEvent, _: &mut Window, cx: &mut Context<Self>) {
        self.count += 1;
        cx.notify();
    }

    fn on_reset_click(&mut self, _: &MouseUpEvent, _: &mut Window, cx: &mut Context<Self>) {
        self.count = 0;
        cx.notify();
    }
}

impl Focusable for Counter {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for Counter {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap_4()
            .bg(rgb(0x2e3440))
            .size(px(400.0))
            .justify_center()
            .items_center()
            .text_xl()
            .text_color(rgb(0xd8dee9))
            .track_focus(&self.focus_handle(cx))
            .on_action(cx.listener(Self::increment))
            .on_action(cx.listener(Self::reset))
            .child(div().text_2xl().child(format!("Count: {}", self.count)))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .gap_3()
                    .child(
                        div()
                            .bg(rgb(0x4c566a))
                            .hover(|style| style.bg(rgb(0x5e81ac)).cursor_pointer())
                            .border_1()
                            .border_color(rgb(0x88c0d0))
                            .rounded_lg()
                            .px_6()
                            .py_3()
                            .child("Increment")
                            .on_mouse_up(MouseButton::Left, cx.listener(Self::on_increment_click)),
                    )
                    .child(
                        div()
                            .bg(rgb(0xbf616a))
                            .hover(|style| style.bg(rgb(0xd08770)).cursor_pointer())
                            .border_1()
                            .border_color(rgb(0x88c0d0))
                            .rounded_lg()
                            .px_6()
                            .py_3()
                            .child("Reset")
                            .on_mouse_up(MouseButton::Left, cx.listener(Self::on_reset_click)),
                    ),
            )
    }
}

fn main() {
    Application::new().run(|cx: &mut App| {
        let bounds = Bounds::centered(None, size(px(400.), px(300.)), cx);

        cx.bind_keys([
            gpui::KeyBinding::new("space", Increment, None),
            gpui::KeyBinding::new("r", Reset, None),
        ]);

        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                ..Default::default()
            },
            |_, cx| cx.new(|cx| Counter::new(cx)),
        )
        .unwrap();
    });
}
```

---

## Building a Todo App

### Data Structures

```rust
#[derive(Clone, Debug)]
struct Todo {
    id: usize,
    text: String,
}

impl Todo {
    fn new(id: usize, text: String) -> Self {
        Self { id, text }
    }
}

struct TodoApp {
    todos: Vec<Todo>,
    input_text: String,
    next_id: usize,
    focus_handle: FocusHandle,
}
```

### Text Input Handling

GPUI uses two mechanisms for keyboard input:

**Special keys via actions:**
```rust
.on_action(cx.listener(Self::add_todo))
.on_action(cx.listener(Self::backspace))
.on_action(cx.listener(Self::clear_input))
```

**Regular character input via raw events:**
```rust
.on_key_down(cx.listener(|this, event: &KeyDownEvent, _, cx| {
    if let Some(key_char) = &event.keystroke.key_char {
        if key_char.len() == 1 && !event.keystroke.modifiers.control {
            this.input_text.push_str(key_char);
            cx.notify();
        }
    }
}))
```

### Dynamic Lists with Closure Capture

When rendering lists with buttons that need to know which item to affect:

```rust
.children(self.todos.iter().map(|todo| {
    let todo_id = todo.id;  // Capture as owned value BEFORE closure

    div()
        .child(...)
        .on_mouse_up(MouseButton::Left, cx.listener(move |this, _e, _w, cx| {
            this.delete_todo(todo_id, cx);  // Each closure owns its specific ID
        }))
}))
```

The `move` keyword transfers ownership of `todo_id` into the closure. Without this pattern, all delete buttons would reference the same (last) todo.

### Conditional Rendering with `.when()`

```rust
.when(self.todos.is_empty(), |container| {
    container.child(
        div()
            .text_center()
            .text_color(rgb(0x888888))
            .py_8()
            .child("No todos yet. Start typing and press Enter!"),
    )
})
```

### Focus Activation on Startup

```rust
window
    .update(cx, |view, window, cx| {
        window.focus(&view.focus_handle(cx));
        cx.activate(true);
    })
    .unwrap();
```

This gives the view keyboard focus immediately, making shortcuts work right away.

---

## Best Practices

### State Management

- **Always call `cx.notify()` after modifying state** to trigger re-rendering
- Use `SharedString` for text that may be shared across views
- Clone data when rendering to avoid borrow conflicts: `self.input_text.clone()`

### Focus System

- **Never skip any step** in the focus chain if you need keyboard shortcuts
- Call `window.focus(&view.focus_handle(cx))` on startup for immediate keyboard access
- Use `cx.activate(true)` to bring the window to foreground

### Event Handlers

| Use Case | Handler Type | Works Without Focus |
|----------|--------------|-------------------|
| Button clicks | `on_mouse_up` | Yes |
| Keyboard shortcuts | `on_action` + `cx.bind_keys` | No |
| Text input | `on_key_down` | No |

### Performance

- GPUI's diffing is efficient—don't optimize prematurely
- Use `.children()` with iterators for dynamic lists
- Avoid cloning in hot paths when possible

### Closure Patterns

```rust
// For methods that don't capture:
cx.listener(Self::my_method)

// For methods that capture local state:
let local_id = item.id;
cx.listener(move |this, _event, _window, cx| {
    this.delete_item(local_id, cx)
})
```

### UI/UX

- Use hover states for interactive elements: `.hover(|style| style.bg(...).cursor_pointer())`
- Show placeholder text for empty input fields
- Use `when()` for empty states to guide users
- Prefer `on_mouse_up` over `on_click` for more reliable event handling

---

## Running Your App

```sh
cargo run
```

First run compiles GPUI and dependencies—expect several minutes. Subsequent runs are fast.

---

## Credits

This guide is based on the [Learning GPUI](https://blog.0xshadow.dev/series/learning-gpui/) series by [0xshadow](https://blog.0xshadow.dev/).
