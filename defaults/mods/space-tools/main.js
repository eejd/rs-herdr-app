// Sidebar visibility: which machines and space names the shipped lists leave out,
// and a way back for the Spaces and Agents panels. Kept in shared("list.visibility")
// = { machines: (string|null)[], names: string[], groups: string[] }, each the hidden
// values (null: this computer). A row is hidden if any rule matches. A list filter,
// not an access boundary: nothing is closed, stopped or disconnected.
import { View, div, svg } from "gpui-kit";
import { v_flex, h_flex } from "gpui-base";
import { closeOverlay, layout, machines, props, run, setShared, shared, spaces, theme } from "herdr";

function find(node, id) {
  if (node?.id === id) return node;
  for (const child of node?.children ?? []) {
    const found = find(child, id);
    if (found) return found;
  }
  return null;
}

function rules() {
  const saved = shared("list.visibility");
  const list = key => Array.isArray(saved?.[key]) ? saved[key] : [];
  // Skips ill-typed values, as the lists do.
  return { saved: saved ?? {}, machines: list("machines").filter(m => m === null || typeof m === "string"), names: list("names").filter(n => typeof n === "string") };
}

export default class SpaceTools extends View {
  init(_props, cx) {
    this.focus = cx.focus_handle();
    this.focus.focus();
  }

  toggle(key, value) {
    const { saved, ...hidden } = rules();
    const list = hidden[key];
    setShared("list.visibility", { ...saved, [key]: list.includes(value) ? list.filter(v => v !== value) : [...new Set([...list, value])] });
  }

  row(t, id, label, shown, onClick) {
    return h_flex().id(id).h(30).flex_none().px(8).gap(9).items_center().rounded(7).cursor_pointer()
      .hover(s => s.bg(t.hover)).on_click(onClick)
      .child(h_flex().size(15).flex_none().items_center().justify_center().rounded(4).border_1()
        .border_color(shown ? t.solid : t.input).bg(shown ? t.solid : t.background)
        .when(shown, el => el.child(svg("mods/workspace-chrome/check.svg").size(11).text_color(t.solid_foreground))))
      .child(div().flex_1().min_w(0).truncate().text_color(shown ? t.foreground : t.dim).child(label));
  }

  button(t, id, label, onClick) {
    return h_flex().id(id).h(30).px(12).items_center().rounded(8).border_1().border_color(t.input).bg(t.raised)
      .text_size(12.5).cursor_pointer().hover(s => s.opacity(0.88)).on_click(onClick).child(label);
  }

  // A panel can be hidden with the whole sidebar: bring both back.
  showPanel(panel) {
    run("layout.show", { id: "sidebar" });
    run("layout.hide", { id: "sheet-left-margin" });
    run("layout.show", { id: panel });
  }

  render() {
    const t = theme();
    const hidden = rules();
    const all = spaces();
    // Stored rules stay listed, so one for a machine or name that is gone can be cleared.
    const hosts = [null, ...[...new Set([...machines().map(m => m.name), ...all.map(s => s.machine), ...hidden.machines].filter(Boolean))].sort()];
    const names = [...new Set([...all.map(s => s.name), ...hidden.names])].sort();
    const root = layout();
    const panels = [["spaces", "Show Spaces panel"], ["agents", "Show Agents panel"]].filter(([id]) => find(root, id));
    const section = title => div().px(8).pt(10).pb(4).flex_none().text_size(11.5).text_color(t.dim).child(title);
    return v_flex().id("space-tools").track_focus(this.focus).w_full().min_h(0).p(12).bg(t.popover).text_color(t.foreground).text_size(12.8)
      .on_key_down((e, cx) => {
        if (e.key !== "escape") return;
        closeOverlay(props().overlay);
        cx.stop_propagation();
      })
      .child(h_flex().px(8).items_center().flex_none()
        .child(div().flex_1().text_size(15).font_semibold().child("Sidebar visibility"))
        .child(div().text_size(11).text_color(t.dim).child("Esc")))
      .child(div().px(8).pt(4).flex_none().text_size(11.5).text_color(t.dim).child("Checked is shown. A row is hidden if any rule matches."))
      .child(v_flex().id("space-tools-rules").min_h(0).max_h(360).overflow_y_scrollbar().mode("hover")
        .child(section("Machines"))
        .children(hosts.map(m => this.row(t, `visible-machine-${m ?? ""}`, m ?? "This computer", !hidden.machines.includes(m), () => this.toggle("machines", m))))
        .child(section("Space names"))
        .children(names.map(n => this.row(t, `visible-name-${n}`, n, !hidden.names.includes(n), () => this.toggle("names", n)))))
      .child(h_flex().pt(12).px(8).gap(8).flex_none().flex_wrap()
        .child(this.button(t, "space-tools-all", "Show all", () => setShared("list.visibility", { machines: [], names: [], groups: [] })))
        .children(panels.map(([id, label]) => this.button(t, `space-tools-${id}`, label, () => this.showPanel(id)))));
  }
}
