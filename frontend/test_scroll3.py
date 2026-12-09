path = r"c:\Users\Anurag\Desktop\ai\Global chat\frontend\src\main.rs"
with open(path, "r", encoding="utf-8") as f:
    text = f.read()

# Remove old test
text = text.replace("""fn _test_gpui_scroll() {
    let _ = gpui::div().overflow_scroll();
}
""", "")

# Import ScrollHandle and StatefulInteractiveElement
text = text.replace(
    "use gpui::{\n    div, prelude::*, px, rgb, App, Application, Bounds, ClickEvent, Context, ElementId,",
    "use gpui::{\n    div, prelude::*, px, rgb, App, Application, Bounds, ClickEvent, Context, ElementId, ScrollHandle, StatefulInteractiveElement,"
)

test_code = """
fn _test_gpui_scroll() {
    let handle = ScrollHandle::new();
    let _ = gpui::div().id("test-scroll").overflow_y_scroll().track_scroll(&handle);
    handle.scroll_to_bottom();
}
"""

text += test_code

with open(path, "w", encoding="utf-8") as f:
    f.write(text)

print("Test written")

