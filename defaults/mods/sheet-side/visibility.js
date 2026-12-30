// What the sidebar lists leave out, chosen in the space-tools window and kept in
// shared("list.visibility") = { machines, names, groups }: each the values hidden.
// A row is hidden when any rule matches. Lists only: nothing is closed or disconnected,
// and ordering, shortcuts and `spaces()`/`agents()` keep the whole inventory.
import { div, svg } from "gpui-kit";
import { h_flex } from "gpui-base";
import { run, shared, setShared } from "herdr";

export function visibility() {
  const saved = shared("list.visibility");
  const list = key => Array.isArray(saved?.[key]) ? saved[key] : [];
  const machines = new Set(list("machines").filter(m => m === null || typeof m === "string"));
  const names = new Set(list("names").filter(n => typeof n === "string"));
  const groups = new Set(list("groups").filter(g => typeof g === "string"));
  return { machines, names, groups, any: machines.size + names.size + groups.size > 0 };
}

export const visibleMachine = (machine, filters) => !filters.machines.has(machine ?? null);
// By name or SpaceGroup, whichever machine the space is on.
const hiddenSpace = (space, filters) => filters.names.has(space.name) || filters.groups.has(space.space_group?.id);
export const visibleSpace = (space, filters) => visibleMachine(space.machine, filters) && !hiddenSpace(space, filters);
export const machineOf = address => address.includes("/") ? address.slice(0, address.indexOf("/")) : null;

export function hideRule(key, value) {
  const saved = shared("list.visibility") ?? {};
  const list = Array.isArray(saved[key]) ? saved[key] : [];
  if (!list.includes(value)) setShared("list.visibility", { ...saved, [key]: [...list, value] });
}

// `(address, space?) => hidden` for agents and their helpers: the terminal's machine,
// then its space, else where it's shown, its herdr.space label, or its nearest ancestor's.
export function hiddenTerminals(filters, terminals, spaces, panes) {
  const byId = new Map(spaces.map(s => [s.id, s]));
  const byTab = new Map(spaces.flatMap(s => s.tabs.map(tab => [tab.id, s])));
  const placed = new Map(panes.filter(p => p.terminal).map(p => [p.terminal, byTab.get(p.tab)]));
  const all = new Map(terminals.map(k => [k.address, k]));
  const spaceOf = address => {
    const seen = new Set();
    for (let k = all.get(address); k && !seen.has(k.address); k = all.get(k.parent)) {
      seen.add(k.address);
      const machine = machineOf(k.address);
      const label = k.labels?.["herdr.space"];
      const space = placed.get(k.address) ?? byId.get(machine && label ? `${machine}/${label}` : label);
      if (space) return space;
    }
    return null;
  };
  return (address, space) => {
    if (!visibleMachine(machineOf(address), filters)) return true;
    const found = byId.get(space) ?? spaceOf(address);
    // The machine rule is the terminal's own (above); the space decides name and group.
    return Boolean(found) && hiddenSpace(found, filters);
  };
}

// The terminals the lists draw. Under a filtered parent, an agent with its own row
// (`listed`) stands alone; other helpers move up to the nearest one shown.
export function visibleTerminals(terminals, hidden, listed) {
  const all = new Map(terminals.map(k => [k.address, k]));
  return terminals.filter(k => !hidden(k.address)).map(k => {
    if (!all.has(k.parent) || !hidden(k.parent)) return k;
    let parent = listed.has(k.address) ? null : k.parent;
    const seen = new Set();
    while (parent && all.has(parent) && hidden(parent) && !seen.has(parent)) {
      seen.add(parent);
      parent = all.get(parent).parent;
    }
    return { ...k, parent };
  });
}

// Stands where filters left nothing, apart from a list that is really empty.
export function filteredRow(t, id, narrow) {
  return h_flex().id(id).h(28).flex_none().px(narrow ? 0 : 8).gap(7).items_center().rounded(7)
    .when(narrow, el => el.justify_center())
    .text_size(12).text_color(t.dim).hover(s => s.bg(t.hover).text_color(t.foreground)).cursor_pointer()
    .tooltip("Nothing matches the visibility filters. Click to change them.")
    .on_click(() => run("mod.open", { name: "space-tools" }))
    .child(svg("mods/workspace-chrome/eye-off.svg").size(13).flex_none())
    .when(!narrow, el => el.child(div().min_w(0).truncate().child("Nothing matches the filters")));
}
