// Opened with props { mode: "group", id } it puts that space in a SpaceGroup.
//
// Otherwise sidebar visibility: which machines, space names and SpaceGroups the
// shipped lists leave out, and a way back for the Spaces and Agents panels. Kept in shared("list.visibility")
// = { machines: (string|null)[], names: string[], groups: string[] }, each the hidden
// values (null: this computer). A row is hidden if any rule matches. A list filter,
// not an access boundary: nothing is closed, stopped or disconnected.
import { View, div, svg } from "gpui-kit";
import { v_flex, h_flex, ScrollHandle } from "gpui-base";
import { closeOverlay, layout, machines, openOverlay, props, run, setShared, shared, spaces, theme } from "herdr";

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
  const texts = key => list(key).filter(v => typeof v === "string");
  return { saved: saved ?? {}, machines: list("machines").filter(m => m === null || typeof m === "string"), names: texts("names"), groups: texts("groups") };
}

// Every SpaceGroup the loaded spaces are in, by name then id, with its members.
function catalog(all) {
  const groups = new Map();
  for (const space of all) {
    if (!space.space_group) continue;
    const { id, name } = space.space_group;
    if (!groups.has(id)) groups.set(id, { id, name, members: [] });
    groups.get(id).members.push(space);
  }
  return [...groups.values()].sort((a, b) => a.name.localeCompare(b.name) || a.id.localeCompare(b.id));
}

const member = s => `${s.machine ?? "This computer"} · ${s.name}${s.folder ? ` · ${s.folder}` : ""}`;

export default class SpaceTools extends View {
  init(_props, cx) {
    this.focus = cx.focus_handle();
    this.focus.focus();
    this.selected = null; // the chooser's action, by key: groups come and go from reach
    this.scroll = ScrollHandle.new();
    // { name, where } of groups seen before, to label a filter whose group is gone for now.
    try { this.labels = JSON.parse(localStorage.getItem("group.labels") ?? "{}") ?? {}; } catch { this.labels = {}; }
  }

  choose(t, all) {
    const id = props().id;
    const space = all.find(s => s.id === id);
    const ready = new Set(machines().filter(m => m.layout === "ready").map(m => m.name));
    const close = () => closeOverlay(props().overlay);
    const groups = catalog(all).map(group => ({ ...group, joinable: group.members.some(s => ready.has(s.machine)) }));
    const join = group => { close(); run("space.group_join", { id, group: group.id }); };
    const create = () => {
      close();
      openOverlay({ mod: "prompt", kind: "dialog", width: 380, props: { title: "new SpaceGroup", value: "", hint: "shared by its spaces on every machine", command: { name: "space.group_create", args: { id } } } });
    };
    // What ↑/↓ step through: each group that can be joined, then Create.
    const actions = space ? [...groups.filter(g => g.joinable).map(g => ({ key: g.id, run: () => join(g) })), { key: "create", run: create }] : [];
    const at = Math.max(0, actions.findIndex(a => a.key === this.selected));
    const selected = this.selected = actions[at]?.key;
    // The selection is always in view, so Enter never joins an unseen group.
    if (selected !== this.revealed) {
      this.revealed = selected;
      const row = groups.findIndex(g => g.id === selected);
      if (row >= 0) this.scroll.scroll_to_item(row);
    }
    return this.frame(t, space?.space_group ? "Change SpaceGroup" : "Add to SpaceGroup", (e, cx) => {
      if (e.key === "up" || e.key === "down") this.selected = actions[(at + (e.key === "down" ? 1 : actions.length - 1)) % Math.max(1, actions.length)]?.key;
      // Not before a move has been drawn: Enter acts on what is on screen.
      else if (e.key === "enter") { if (this.selected === selected) actions[at]?.run(); }
      else return;
      cx.stop_propagation();
      cx.notify();
    })
      .when(!space, el => el.child(div().px(8).py(8).text_color(t.dim).child("This space is gone.")))
      .when(Boolean(space), el => el
        .child(div().px(8).pt(4).pb(6).flex_none().text_size(11.5).text_color(t.dim).child(member(space)))
        .child(v_flex().id("space-tools-groups").min_h(0).max_h(320).overflow_y_scrollbar().mode("hover").track_scroll(this.scroll)
          .children(groups.map(group => v_flex().id(`group-${group.id}`).flex_none().px(8).py(6).gap(2).rounded(7)
            .when(selected === group.id, row => row.bg(t.selected))
            .when(group.joinable, row => row.cursor_pointer().hover(s => s.bg(t.hover)).on_click(() => join(group)))
            .when(!group.joinable, row => row.opacity(0.5))
            .child(h_flex().gap(8).items_center()
              .child(div().flex_1().min_w(0).truncate().font_medium().child(group.name))
              .when(space.space_group?.id === group.id, row => row.child(svg("mods/workspace-chrome/check.svg").size(13).flex_none()))
              .when(!group.joinable, row => row.child(div().flex_none().text_size(11).text_color(t.dim).child("offline"))))
            .children(group.members.map(s => div().truncate().text_size(11.5).text_color(t.dim).child(member(s)))))))
        .child(h_flex().pt(12).px(8).gap(8).flex_none()
          .child(this.button(t, "space-tools-create", "Create SpaceGroup…", create).when(selected === "create", b => b.border_color(t.accent)))
          .child(this.button(t, "space-tools-cancel", "Cancel", close))));
  }

  frame(t, title, onKey) {
    return v_flex().id("space-tools").track_focus(this.focus).w_full().min_h(0).p(12).bg(t.popover).text_color(t.foreground).text_size(12.8)
      .on_key_down((e, cx) => {
        if (e.key !== "escape") return onKey?.(e, cx);
        closeOverlay(props().overlay);
        cx.stop_propagation();
      })
      .child(h_flex().px(8).items_center().flex_none()
        .child(div().flex_1().text_size(15).font_semibold().child(title))
        .child(div().text_size(11).text_color(t.dim).child("Esc")));
  }

  toggle(key, value) {
    const { saved, ...hidden } = rules();
    const list = hidden[key];
    setShared("list.visibility", { ...saved, [key]: list.includes(value) ? list.filter(v => v !== value) : [...new Set([...list, value])] });
  }

  row(t, id, label, shown, onClick, detail) {
    return h_flex().id(id).min_h(30).py(3).flex_none().px(8).gap(9).items_center().rounded(7).cursor_pointer()
      .hover(s => s.bg(t.hover)).on_click(onClick)
      .child(h_flex().size(15).flex_none().items_center().justify_center().rounded(4).border_1()
        .border_color(shown ? t.solid : t.input).bg(shown ? t.solid : t.background)
        .when(shown, el => el.child(svg("mods/workspace-chrome/check.svg").size(11).text_color(t.solid_foreground))))
      .child(v_flex().flex_1().min_w(0)
        .child(div().truncate().text_color(shown ? t.foreground : t.dim).child(label))
        // On its own line, whole: it is what tells two groups of one name apart.
        .when(Boolean(detail), el => el.child(div().text_size(11.5).text_color(t.dim).child(detail))));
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
    const all = spaces();
    if (props()?.mode === "group") return this.choose(t, all);
    const hidden = rules();
    const groups = catalog(all);
    const seen = Object.fromEntries(groups.map(g => [g.id, { name: g.name, where: g.members.map(member).join("; ") }]));
    if (groups.some(g => JSON.stringify(this.labels[g.id]) !== JSON.stringify(seen[g.id]))) {
      Object.assign(this.labels, seen);
      localStorage.setItem("group.labels", JSON.stringify(this.labels));
    }
    const gone = hidden.groups.filter(id => !groups.some(g => g.id === id));
    // Stored rules stay listed, so one for a machine or name that is gone can be cleared.
    const hosts = [null, ...[...new Set([...machines().map(m => m.name), ...all.map(s => s.machine), ...hidden.machines].filter(Boolean))].sort()];
    const names = [...new Set([...all.map(s => s.name), ...hidden.names])].sort();
    const root = layout();
    const panels = [["spaces", "Show Spaces panel"], ["agents", "Show Agents panel"]].filter(([id]) => find(root, id));
    const section = title => div().px(8).pt(10).pb(4).flex_none().text_size(11.5).text_color(t.dim).child(title);
    return this.frame(t, "Sidebar visibility")
      .child(div().px(8).pt(4).flex_none().text_size(11.5).text_color(t.dim).child("Checked is shown. A row is hidden if any rule matches."))
      .child(v_flex().id("space-tools-rules").min_h(0).max_h(360).overflow_y_scrollbar().mode("hover")
        .child(section("Machines"))
        .children(hosts.map(m => this.row(t, `visible-machine-${m ?? ""}`, m ?? "This computer", !hidden.machines.includes(m), () => this.toggle("machines", m))))
        .child(section("Space names"))
        .children(names.map(n => this.row(t, `visible-name-${n}`, n, !hidden.names.includes(n), () => this.toggle("names", n))))
        .when(groups.length + gone.length > 0, el => el.child(section("SpaceGroups")))
        .children([...groups.map(g => ({ id: g.id, ...seen[g.id] })), ...gone.map(id => ({ id, name: "Unavailable SpaceGroup", ...this.labels[id] }))]
          // Two groups may share a name: then each says where its spaces are, or were.
          .map((g, _i, all) => this.row(t, `visible-group-${g.id}`, g.name,
            !hidden.groups.includes(g.id), () => this.toggle("groups", g.id),
            all.some(o => o.id !== g.id && o.name === g.name) ? g.where : null))))
      .child(h_flex().pt(12).px(8).gap(8).flex_none().flex_wrap()
        .child(this.button(t, "space-tools-all", "Show all", () => setShared("list.visibility", { machines: [], names: [], groups: [] })))
        .children(panels.map(([id, label]) => this.button(t, `space-tools-${id}`, label, () => this.showPanel(id)))));
  }
}
