path = r"c:\Users\Anurag\Desktop\ai\Global chat\frontend\src\main.rs"
with open(path, "r", encoding="utf-8") as f:
    text = f.read()

# Replace test with overflow methods
test_code = """
fn _test_gpui_scroll() {
    let _ = gpui::div().overflow_scroll();
}
"""

text = text.replace("let _ = gpui::div().overflow_y_scroll();", "let _ = gpui::div().overflow_scroll();")

with open(path, "w", encoding="utf-8") as f:
    f.write(text)

