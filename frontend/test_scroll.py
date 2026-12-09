path = r"c:\Users\Anurag\Desktop\ai\Global chat\frontend\src\main.rs"
with open(path, "r", encoding="utf-8") as f:
    text = f.read()

# Let's test if overflow_y_scroll or scroll_handle exists in GPUI
test_code = """
fn _test_gpui_scroll() {
    let _ = gpui::div().overflow_y_scroll();
}
"""

if "_test_gpui_scroll" not in text:
    text += test_code

with open(path, "w", encoding="utf-8") as f:
    f.write(text)

