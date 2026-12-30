//! Machine-owned layout documents and this screen's private view.
use crate::{
    layout::{Content, Kind, Node},
    model::{Agent, Model, Recent, Space, Tab},
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Document {
    #[serde(default)]
    pub spaces: Vec<SharedSpace>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SharedSpace {
    id: String,
    name: String,
    folder: String,
    tabs: Vec<SharedTab>,
    /// Fields this build doesn't read, kept so a newer build's survive this one's write.
    #[serde(flatten)]
    rest: serde_json::Map<String, serde_json::Value>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct SharedTab {
    #[serde(default)]
    id: String,
    #[serde(default)]
    name: String,
    #[serde(default = "empty_root")]
    root: Node,
    /// Fields this build doesn't read, kept so a newer build's survive this one's write.
    #[serde(flatten)]
    rest: serde_json::Map<String, serde_json::Value>,
}

fn empty_root() -> Node {
    Node::container("", crate::layout::Axis::Row, vec![])
}

#[derive(Clone, Default, Serialize, Deserialize)]
pub struct View {
    active: Option<String>,
    spaces: BTreeMap<String, Option<String>>,
    tabs: BTreeMap<String, TabView>,
    recent: Vec<Recent>,
    attention: BTreeMap<String, Seen>,
}

#[derive(Clone, Default, Serialize, Deserialize)]
struct TabView {
    focused: Option<String>,
    before: Vec<String>,
    zoomed: Option<String>,
    settled: Option<u64>,
}

#[derive(Clone, Serialize, Deserialize)]
struct Seen {
    word: Option<String>,
    seen: bool,
}

pub fn qualify(id: &str, machine: Option<&str>) -> String {
    machine.map_or_else(|| id.to_owned(), |m| format!("{m}/{id}"))
}

pub fn local<'a>(id: &'a str, machine: Option<&str>) -> &'a str {
    machine.and_then(|m| id.strip_prefix(m).and_then(|s| s.strip_prefix('/'))).unwrap_or(id)
}

fn map_node(node: &mut Node, map: &impl Fn(&str) -> String) {
    node.id = map(&node.id);
    match &mut node.kind {
        Kind::Block { content: Content::Terminal { terminal } } => *terminal = map(terminal),
        Kind::Stack { active: Some(active), .. } => *active = map(active),
        _ => {}
    }
    for float in &mut node.floating {
        float.id = map(&float.id);
        if let Content::Terminal { terminal } = &mut float.content {
            *terminal = map(terminal);
        }
    }
    if let Some(children) = node.children_mut() {
        for child in children {
            map_node(child, map);
        }
    }
}

impl Document {
    pub fn capture(model: &Model, machine: Option<&str>) -> Self {
        let map = |s: &str| local(s, machine).to_owned();
        Self {
            spaces: model
                .spaces
                .iter()
                .filter(|s| s.machine.as_deref() == machine)
                .map(|s| SharedSpace {
                    id: map(&s.id),
                    name: s.name.clone(),
                    folder: s.folder.clone(),
                    tabs: s
                        .tabs
                        .iter()
                        .map(|t| {
                            let mut root = t.root.clone();
                            map_node(&mut root, &map);
                            SharedTab { id: map(&t.id), name: t.name.clone(), root, rest: t.rest.clone() }
                        })
                        .collect(),
                    rest: s.rest.clone(),
                })
                .collect(),
        }
    }

    /// Each saved space: its id on its core, its saved name and the fields
    /// this build keeps as they are.
    pub fn saved_spaces(&self) -> impl Iterator<Item = (&str, &str, &serde_json::Map<String, serde_json::Value>)> {
        self.spaces.iter().map(|s| (s.id.as_str(), s.name.as_str(), &s.rest))
    }

    pub fn replace(&self, model: &mut Model, machine: Option<&str>) {
        let view = View::capture(model);
        let at = model.spaces.iter().position(|s| s.machine.as_deref() == machine).unwrap_or(model.spaces.len());
        model.spaces.retain(|s| s.machine.as_deref() != machine);
        let map = |s: &str| qualify(s, machine);
        let spaces = self.spaces.iter().map(|s| Space {
            id: map(&s.id),
            name: s.name.clone(),
            folder: s.folder.clone(),
            machine: machine.map(str::to_owned),
            active: None,
            tabs: s
                .tabs
                .iter()
                .map(|t| {
                    let mut root = t.root.clone();
                    map_node(&mut root, &map);
                    Tab { id: map(&t.id), name: t.name.clone(), root, focused: None, before: vec![], zoomed: None, settled: None, rest: t.rest.clone() }
                })
                .collect(),
            rest: s.rest.clone(),
        });
        model.spaces.splice(at..at, spaces);
        model.order_spaces();
        view.apply(model);
    }
}

/// Gives each explicitly named space with no group the one group that spaces of
/// the same saved name on other machines are in. Creates nothing; with none or
/// several, leaves it. Everything is read from saved documents before anything
/// changes, so a space joined now seeds nothing in the same pass.
pub fn auto_join(model: &mut Model, saved: &[(Option<&str>, &Document)]) -> bool {
    use crate::model::{space_group_of, space_group_open};
    let mut joins = Vec::new();
    for space in &model.spaces {
        let name = space.name.trim();
        if name.is_empty() || !space_group_open(&space.rest) {
            continue;
        }
        let machine = space.machine.as_deref();
        let own = local(&space.id, machine);
        let unchanged = saved.iter().any(|(m, d)| {
            *m == machine && d.saved_spaces().any(|(id, n, rest)| id == own && n.trim() == name && space_group_open(rest))
        });
        if !unchanged {
            continue;
        }
        let mut groups = saved
            .iter()
            .filter(|(m, _)| *m != machine)
            .flat_map(|(_, d)| d.saved_spaces())
            .filter(|(_, n, _)| n.trim() == name)
            .filter_map(|(_, _, rest)| space_group_of(rest));
        let Some(first) = groups.next() else { continue };
        if groups.any(|g| g.id != first.id) {
            continue;
        }
        let label = model.space_group_label(first.id).unwrap_or(first.name);
        joins.push((space.id.clone(), first.id.to_owned(), label.to_owned()));
    }
    for (space, id, name) in &joins {
        if let Some(space) = model.space_mut(space) {
            space.join_space_group(crate::model::SpaceGroup { id, name });
        }
    }
    !joins.is_empty()
}

impl View {
    pub fn capture(model: &Model) -> Self {
        Self {
            active: model.active.clone(),
            recent: model.recent.clone(),
            spaces: model.spaces.iter().map(|s| (s.id.clone(), s.active.clone())).collect(),
            tabs: model.tabs().map(|t| (t.id.clone(), TabView { focused: t.focused.clone(), before: t.before.clone(), zoomed: t.zoomed.clone(), settled: t.settled })).collect(),
            attention: model.agents.iter().map(|(a, s)| (a.clone(), Seen { word: s.word.clone(), seen: s.seen })).collect(),
        }
    }

    /// Restore saved choices when a machine's first document arrives, without
    /// resetting choices already made on other machines during startup.
    pub fn apply_machine(&self, model: &mut Model, machine: Option<&str>) {
        let mut merged = Self::capture(model);
        for space in model.spaces.iter().filter(|s| s.machine.as_deref() == machine) {
            if let Some(active) = self.spaces.get(&space.id) {
                merged.spaces.insert(space.id.clone(), active.clone());
            }
            for tab in &space.tabs {
                if let Some(view) = self.tabs.get(&tab.id) {
                    merged.tabs.insert(tab.id.clone(), view.clone());
                }
            }
            if self.active.as_deref() == Some(&space.id) {
                merged.active = self.active.clone();
            }
        }
        for (address, seen) in &self.attention {
            if address.split_once('/').map(|(m, _)| m) == machine {
                merged.attention.insert(address.clone(), seen.clone());
            }
        }
        if machine.is_none() {
            merged.recent = self.recent.clone();
        }
        merged.apply(model);
        for (address, seen) in &self.attention {
            if address.split_once('/').map(|(m, _)| m) == machine
                && let Some(agent) = model.agents.get_mut(address)
                && agent.word == seen.word
            {
                agent.seen = seen.seen;
            }
        }
    }

    pub fn preserve_unloaded(&mut self, saved: &Self, loaded: impl Fn(Option<&str>) -> bool) {
        let unloaded = |id: &str| !loaded(id.split_once('/').map(|(m, _)| m));
        self.spaces.extend(saved.spaces.iter().filter(|(id, _)| unloaded(id)).map(|(id, v)| (id.clone(), v.clone())));
        self.tabs.extend(saved.tabs.iter().filter(|(id, _)| unloaded(id)).map(|(id, v)| (id.clone(), v.clone())));
        self.attention.extend(saved.attention.iter().filter(|(id, _)| unloaded(id)).map(|(id, v)| (id.clone(), v.clone())));
    }

    pub fn apply(&self, model: &mut Model) {
        for s in &mut model.spaces {
            s.active = self.spaces.get(&s.id).cloned().flatten().filter(|id| s.tab(id).is_some()).or_else(|| s.tabs.first().map(|t| t.id.clone()));
            for t in &mut s.tabs {
                if let Some(v) = self.tabs.get(&t.id) {
                    t.focused = v.focused.clone().filter(|id| t.root.find(id).is_some());
                    t.zoomed = v.zoomed.as_ref().filter(|id| t.root.panes().len() >= 2 && t.root.find(id).is_some()).cloned();
                    t.before = v.before.iter().filter(|id| t.root.find(id).is_some()).cloned().collect();
                    t.settled = v.settled;
                }
                if t.focused.is_none() {
                    t.focused = t.root.panes().first().map(|n| n.id.clone());
                }
            }
        }
        model.active = self.active.clone().filter(|id| model.space(id).is_some()).or_else(|| model.spaces.first().map(|s| s.id.clone()));
        model.recent = self.recent.clone();
        for (a, s) in &self.attention {
            model.agents.entry(a.clone()).or_insert_with(|| Agent { word: s.word.clone(), seen: s.seen, ..Default::default() });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::Axis;
    fn model() -> Model {
        let mut m = Model::default();
        m.add_space("s", "work", "/work", Tab::new("t", "task", "p", "t1"));
        m
    }
    #[test]
    fn focus_zoom_and_settle_are_private() {
        let mut m = model();
        m.split("p", Axis::Row, "p2", "t2");
        let before = Document::capture(&m, None);
        assert!(m.toggle_zoom("p"));
        m.settle("t", 12);
        assert_eq!(before, Document::capture(&m, None));
        let view = View::capture(&m);
        let mut other = Model::default();
        before.replace(&mut other, None);
        assert_eq!(other.tab("t").unwrap().zoomed, None);
        view.apply(&mut other);
        assert_eq!(other.tab("t").unwrap().zoomed.as_deref(), Some("p"));
        assert_eq!(other.tab("t").unwrap().settled, Some(12));
    }
    #[test]
    fn a_single_pane_does_not_restore_zoom() {
        let mut m = model();
        m.split("p", Axis::Row, "p2", "t2");
        assert!(m.toggle_zoom("p"));
        let saved = View::capture(&m);

        Document::capture(&model(), None).replace(&mut m, None);
        assert_eq!(m.tab("t").unwrap().zoomed, None);

        saved.apply_machine(&mut m, None);
        assert_eq!(m.tab("t").unwrap().zoomed, None);
    }
    #[test]
    fn remote_roundtrip_qualifies_only_identity_not_mod_props() {
        let mut m = model();
        m.split_with("p", Axis::Row, Node::block("mod", Content::Mod { name: "test".into(), props: serde_json::json!({"terminal":"t1"}) }));
        let doc = Document::capture(&m, None);
        doc.replace(&mut m, Some("mac"));
        assert_eq!(m.address_of("mac/p").as_deref(), Some("mac/t1"));
        assert_eq!(doc, Document::capture(&m, Some("mac")));
        assert!(m.space("s").is_some());
        assert!(m.space("mac/s").is_some());
    }
    #[test]
    fn replacement_preserves_valid_view_and_falls_back_when_deleted() {
        let mut m = model();
        m.split("p", Axis::Row, "p2", "t2");
        let doc = Document::capture(&m, None);
        m.focus_pane("p");
        doc.replace(&mut m, None);
        assert_eq!(m.focused_pane().as_deref(), Some("p"));
        let mut other = model();
        other.remove_pane("p");
        Document::capture(&other, None).replace(&mut m, None);
        assert!(m.active_space().is_none());
    }
    #[test]
    fn late_remote_load_restores_only_that_machines_view() {
        let mut m = model();
        Document::capture(&m, None).replace(&mut m, Some("mac"));
        m.split("mac/p", Axis::Row, "mac/p2", "mac/t2");
        assert!(m.toggle_zoom("mac/p"));
        m.active = Some("mac/s".into());
        let saved = View::capture(&m);
        let doc = Document::capture(&m, Some("mac"));
        m.spaces.retain(|s| s.machine.is_none());
        m.active = Some("s".into());
        m.tab_mut("t").unwrap().settled = Some(42);
        doc.replace(&mut m, Some("mac"));
        saved.apply_machine(&mut m, Some("mac"));
        assert_eq!(m.tab("t").unwrap().settled, Some(42));
        assert_eq!(m.tab("mac/t").unwrap().zoomed.as_deref(), Some("mac/p"));
        assert_eq!(m.active.as_deref(), Some("mac/s"));
    }
    #[test]
    fn seen_attention_survives_a_screen_restart_but_not_a_new_word() {
        let mut m = model();
        m.set_word("t1", Some("done".into()), None, false);
        m.agents.get_mut("t1").unwrap().seen = false;
        let saved = View::capture(&m);
        m.agents.clear();
        saved.apply_machine(&mut m, None);
        assert!(!m.agents["t1"].seen);
        m.set_word("t1", Some("working".into()), None, false);
        saved.apply_machine(&mut m, None);
        assert!(m.agents["t1"].seen);
    }
    /// A newer build may add fields to a space or tab (#718's `floating`): this
    /// build writes them back as they were, so a mixed-version machine keeps them.
    #[test]
    fn unknown_space_and_tab_fields_survive_a_read_and_write() {
        let text = serde_json::json!({"spaces":[{"id":"s","name":"work","folder":"/w","color":"teal","tabs":[{"id":"t","name":"","root":
            {"id":"t","type":"row","children":[{"id":"p","type":"block","content":{"terminal":"t1"}}]},
            "floating":[{"pane":{"id":"q","type":"block","content":{"terminal":"t2"}},"rect":[0.2,0.2,0.6,0.6]}]}]}]});
        let read: Document = serde_json::from_value(text.clone()).unwrap();
        for machine in [None, Some("mac")] {
            let mut m = Model::default();
            read.replace(&mut m, machine);
            let id = |s: &str| qualify(s, machine);
            m.split(&id("p"), Axis::Row, &id("p2"), &id("t3"));
            let written = serde_json::to_value(Document::capture(&m, machine)).unwrap();
            assert_eq!(written["spaces"][0]["color"], "teal", "{machine:?}");
            assert_eq!(written["spaces"][0]["tabs"][0]["floating"], text["spaces"][0]["tabs"][0]["floating"], "{machine:?}");
        }
        // Read and written alone: the same document.
        let mut m = Model::default();
        read.replace(&mut m, None);
        assert_eq!(serde_json::to_value(Document::capture(&m, None)).unwrap(), text);
        assert!(!serde_json::to_string(&Document::capture(&model(), None)).unwrap().contains("rest"), "nothing extra: no field");
    }

    #[test]
    fn shared_fields_can_be_omitted() {
        let doc: Document = serde_json::from_value(serde_json::json!({"spaces":[{"id":"s","tabs":[{"id":"t"}]}]})).unwrap();
        assert_eq!(doc.spaces[0].name, "");
        assert_eq!(doc.spaces[0].folder, "");
        assert_eq!(doc.spaces[0].tabs[0].name, "");
        assert!(doc.spaces[0].tabs[0].root.children().is_empty());
        assert_eq!(serde_json::from_value::<Document>(serde_json::json!({})).unwrap(), Document::default());
    }
    #[test]
    fn machine_blocks_are_deterministic_and_moves_stay_inside_them() {
        let doc = Document::capture(&model(), None);
        let mut m = Model::default();
        doc.replace(&mut m, Some("z"));
        doc.replace(&mut m, Some("a"));
        doc.replace(&mut m, None);
        assert_eq!(m.spaces.iter().map(|s| s.id.as_str()).collect::<Vec<_>>(), ["s", "a/s", "z/s"]);
        m.add_space("s2", "", "", Tab::new("t2", "", "p2", "t2"));
        m.order_spaces();
        assert!(m.move_space("s", usize::MAX));
        assert_eq!(m.spaces.iter().map(|s| s.id.as_str()).collect::<Vec<_>>(), ["s2", "s", "a/s", "z/s"]);
        assert!(m.move_space("z/s", 1));
        assert_eq!(m.spaces.last().unwrap().id, "z/s");
        doc.replace(&mut m, Some("a"));
        assert_eq!(m.spaces.iter().map(|s| s.id.as_str()).collect::<Vec<_>>(), ["s2", "s", "a/s", "z/s"]);
    }
    #[test]
    fn fresh_ids_are_not_a_per_screen_counter() {
        assert_ne!(Model::default().fresh_id("p"), Model::default().fresh_id("p"));
    }

    const GROUP: &str = "sg0123456789abcdef0123456789abcdef";
    const OTHER: &str = "sgfedcba9876543210fedcba9876543210";

    fn doc(spaces: serde_json::Value) -> Document {
        serde_json::from_value(serde_json::json!({ "spaces": spaces })).unwrap()
    }

    fn loaded(docs: &[(Option<&str>, &Document)]) -> Model {
        let mut m = Model::default();
        for (machine, d) in docs {
            d.replace(&mut m, *machine);
        }
        m
    }

    fn entry(id: &str, name: &str, extra: serde_json::Value) -> serde_json::Value {
        let mut entry = serde_json::json!({ "id": id, "name": name, "folder": "", "tabs": [] });
        entry.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
        entry
    }

    fn member(group: &str) -> serde_json::Value {
        serde_json::json!({ "space_group": { "id": group, "name": "Platform" } })
    }

    #[test]
    fn space_group_records_survive_and_unreadable_ones_are_no_group() {
        for record in [serde_json::json!({ "id": "sgXYZ", "name": "x" }), serde_json::json!("newer"), serde_json::json!({ "id": GROUP, "name": " \n" })] {
            let d = doc(serde_json::json!([entry("s", "API", serde_json::json!({ "space_group": record }))]));
            let m = loaded(&[(Some("edge"), &d)]);
            assert_eq!(m.spaces[0].space_group(), None);
            assert_eq!(Document::capture(&m, Some("edge")), d);
        }
        let d = doc(serde_json::json!([entry("s", "API", member(GROUP))]));
        let mut m = loaded(&[(None, &d), (Some("edge"), &d)]);
        assert_eq!(m.spaces.iter().map(|s| s.space_group().unwrap().id).collect::<Vec<_>>(), [GROUP, GROUP]);
        assert_ne!(m.spaces[0].id, m.spaces[1].id);
        assert_eq!(Document::capture(&m, Some("edge")), d);
        // Leaving opts out; joining again opts back in.
        m.spaces[1].leave_space_group();
        assert_eq!(m.spaces[1].space_group(), None);
        assert!(!crate::model::space_group_open(&m.spaces[1].rest));
        m.spaces[1].join_space_group(crate::model::SpaceGroup { id: OTHER, name: "Other" });
        assert_eq!(m.spaces[1].space_group().unwrap().id, OTHER);
        assert!(!m.spaces[1].rest.contains_key("space_group_auto_join"));
    }

    #[test]
    fn space_group_auto_join_takes_the_one_group_of_that_name_elsewhere() {
        let local = doc(serde_json::json!([
            entry("new", "API", serde_json::json!({})),
            entry("auto", "", serde_json::json!({})),
            entry("out", "API", serde_json::json!({ "space_group_auto_join": false })),
            entry("kept", "API", serde_json::json!({ "space_group": "newer" })),
            entry("case", "api", serde_json::json!({})),
        ]));
        let edge = doc(serde_json::json!([entry("seed", " API ", member(GROUP))]));
        let docs = [(None, &local), (Some("edge"), &edge)];
        let mut m = loaded(&docs);
        assert!(auto_join(&mut m, &docs));
        let groups: Vec<_> = m.spaces.iter().filter(|s| s.machine.is_none()).map(|s| (s.id.as_str(), s.space_group().map(|g| g.id))).collect();
        assert_eq!(groups, [("new", Some(GROUP)), ("auto", None), ("out", None), ("kept", None), ("case", None)]);
        // Two groups of that name, a seed on the same machine only, or a name
        // changed since it was saved: nothing to go on.
        let two = doc(serde_json::json!([entry("a", "API", member(GROUP)), entry("b", "API", member(OTHER))]));
        let docs = [(None, &local), (Some("edge"), &two)];
        assert!(!auto_join(&mut loaded(&docs), &docs));
        let same = doc(serde_json::json!([entry("new", "API", serde_json::json!({})), entry("seed", "API", member(GROUP))]));
        let docs = [(None, &same)];
        assert!(!auto_join(&mut loaded(&docs), &docs));
        let docs = [(None, &local), (Some("edge"), &edge)];
        let mut renamed = loaded(&docs);
        renamed.space_mut("new").unwrap().name = "Web".into();
        assert!(!auto_join(&mut renamed, &docs));
        // A space joined in this pass is no seed for another machine's.
        let far = doc(serde_json::json!([entry("x", "Web", serde_json::json!({}))]));
        let near = doc(serde_json::json!([entry("y", "Web", serde_json::json!({}))]));
        let docs = [(None, &far), (Some("edge"), &near)];
        assert!(!auto_join(&mut loaded(&docs), &docs));
    }
}
