import { readFileSync, writeFileSync } from "node:fs";
import { renderToStaticMarkup } from "react-dom/server";
import { EmptyState } from "./empty-state";

const pagePath = "../collaboration_web.html";
const page = readFileSync(pagePath, "utf8");
const styles = readFileSync(".build/empty-state.css", "utf8").trim();
const panel = renderToStaticMarkup(
  <EmptyState
    headingAs="h2"
    align="start"
    title="No messages yet"
    description="This conversation is waiting for its first message."
  />,
);
const block = /<!-- ui-stacks:start -->[\s\S]*?<!-- ui-stacks:end -->/;
if (!block.test(page)) throw new Error("Missing UI Stacks build markers");
writeFileSync(pagePath, page.replace(block, () =>
  `<!-- ui-stacks:start -->\n<style>${styles}</style>\n<div id="emptyRoom" hidden>${panel}</div>\n<!-- ui-stacks:end -->`,
));
