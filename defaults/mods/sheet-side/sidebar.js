import { layout, layoutOptions, run, setShared, shared, window } from "herdr";

export const SIDEBAR = { id: "sidebar" };
export const DEFAULT_SIDEBAR_WIDTH = 268;
export const expanded = width => typeof width === "number" && width >= 160;
export const railWidth = () => window()?.platform === "macos" ? 76 : 44;
export const sidebarMode = () => layoutOptions().sidebar_button === "hide" ? "hide" : "rail";
export const sidebarWidthKey = (name = shared("layout")) => JSON.stringify(["sidebar.width", name]);
export const resizeSidebar = px => run("layout.resize", { ...SIDEBAR, px });
// A hidden sidebar leaves the sheet at the window's edge, so a margin takes its place.
// Both changes go out together: one resize for the terminals, not two.
const MARGIN = { id: "sheet-left-margin" };
export const hideSidebar = () => { run("layout.hide", SIDEBAR); run("layout.show", MARGIN); };
export const showSidebar = () => { run("layout.show", SIDEBAR); run("layout.hide", MARGIN); };

export function rememberWidth(root, sidebar) {
  if (!sidebar || (!sidebar.hidden && expanded(sidebar.size?.px))) return;
  const key = sidebarWidthKey();
  if (expanded(shared(key))) return;
  const source = root?.cloned_from?.name;
  const inherited = [
    sidebar.size?.px,
    source ? shared(sidebarWidthKey(source)) : null,
    shared("sidebar.width"),
  ].find(expanded);
  if (inherited !== undefined) setShared(key, inherited);
}

export function findNode(node, id) {
  if (node?.id === id) return node;
  for (const child of node?.children ?? []) {
    const found = findNode(child, id);
    if (found) return found;
  }
  return null;
}

export function toggleSidebar() {
  const root = layout();
  const sidebar = findNode(root, SIDEBAR.id);
  if (!sidebar) return;
  const width = sidebar.size?.px ?? DEFAULT_SIDEBAR_WIDTH;
  if (sidebar.hidden || !expanded(width)) {
    rememberWidth(root, sidebar);
    const remembered = shared(sidebarWidthKey());
    resizeSidebar(expanded(width) ? width : expanded(remembered) ? remembered : DEFAULT_SIDEBAR_WIDTH);
    if (sidebar.hidden) showSidebar();
    return;
  }
  setShared(sidebarWidthKey(), width);
  if (sidebarMode() === "hide") hideSidebar();
  else resizeSidebar(railWidth());
}

// The Spaces and Agents lists are `spaces`/`agents` nodes holding a `-head` and `-rows`
// block. A personal layout saved before that keeps one block and its own heading.
export const splitPanel = (root, panel) => {
  const node = findNode(root, panel);
  return node && findNode(node, `${panel}-head`) && findNode(node, `${panel}-rows`) ? node : null;
};
export const panelGone = (root, panel) => {
  const node = findNode(root, panel);
  return !node || Boolean(node.hidden || findNode(node, `${panel}-rows`)?.hidden);
};

const FOLDED_HEIGHT = 32;
const foldKey = (panel, name = shared("layout")) => JSON.stringify(["sidebar.list-size", name, panel]);

// Folding shrinks the list to its heading and remembers its span for unfolding.
export function toggleFold(panel) {
  const node = splitPanel(layout(), panel);
  if (!node) return;
  const rows = { id: `${panel}-rows` };
  if (findNode(node, rows.id).hidden) {
    const saved = shared(foldKey(panel));
    run("layout.show", rows);
    run("layout.resize", { id: panel, ...(typeof saved?.px === "number" ? { px: saved.px } : { weight: saved?.weight ?? 1 }) });
    return;
  }
  setShared(foldKey(panel), node.size ?? { weight: 1 });
  run("layout.hide", rows);
  run("layout.resize", { id: panel, px: FOLDED_HEIGHT });
}

// A duplicated layout takes its own copy of the folded spans, so a copy of that copy
// has them too. Run from the footer, which stays when the lists are hidden.
export function keepFoldSpans(root) {
  const source = root?.cloned_from?.name;
  if (!source) return;
  for (const panel of ["spaces", "agents"]) {
    if (shared(foldKey(panel))) continue;
    const saved = shared(foldKey(panel, source));
    if (saved) setShared(foldKey(panel), saved);
  }
}

// Run when a folded list's heading is drawn. The divider beside it still drags: pulled
// open it unfolds there, and a short pull snaps back.
export function tendFold(root, panel) {
  const node = splitPanel(root, panel);
  if (!node || !findNode(node, `${panel}-rows`).hidden) return;
  const height = node.size?.px;
  if (height > FOLDED_HEIGHT + 8) run("layout.show", { id: `${panel}-rows` });
  else if (height !== undefined && height !== FOLDED_HEIGHT) run("layout.resize", { id: panel, px: FOLDED_HEIGHT });
}
