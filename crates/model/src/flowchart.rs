//! Diagrams from code: the flowchart subset of Mermaid (`graph TD` / `flowchart LR`, boxes,
//! rounded boxes, choices, arrows with labels) read and laid out in layers.
//! Owns: `Flowchart::parse`, `Flowchart::layout`, `Placed`.
//! Not supported: other diagram types, subgraphs and styling (such lines are refused or, for
//! styling, ignored).

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    Box,
    Round,
    Choice,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Node {
    pub id: String,
    pub label: String,
    pub shape: Shape,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Edge {
    pub from: usize,
    pub to: usize,
    pub label: String,
    pub arrow: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Flowchart {
    /// Left to right instead of top to bottom.
    pub sideways: bool,
    pub nodes: Vec<Node>,
    pub edges: Vec<Edge>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PlacedNode {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub label: String,
    pub shape: Shape,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PlacedEdge {
    /// Corners of the line, each segment horizontal or vertical.
    pub points: Vec<(f32, f32)>,
    pub label: String,
    pub arrow: bool,
}

/// A chart laid out from `(0, 0)`.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Placed {
    pub width: f32,
    pub height: f32,
    pub nodes: Vec<PlacedNode>,
    pub edges: Vec<PlacedEdge>,
}

/// Nodes beyond this make the chart unreadable; the source is shown instead.
const MAX_NODES: usize = 60;
const NODE_H: f32 = 32.;
const NODE_MIN_W: f32 = 64.;
const NODE_PAD: f32 = 24.;
/// Room between two layers and between two nodes of a layer.
const LAYER_GAP: f32 = 36.;
const SIBLING_GAP: f32 = 24.;
/// How far a line that goes back runs beside the chart.
const BACK_LANE: f32 = 16.;

const ARROWS: [(&str, bool); 5] = [
    ("-.->", true),
    ("==>", true),
    ("-->", true),
    ("---", false),
    ("===", false),
];

impl Flowchart {
    /// Read `source`; the error names the first line that is not understood.
    pub fn parse(source: &str) -> Result<Flowchart, String> {
        let mut chart = Flowchart::default();
        let mut started = false;
        for line in source.split(['\n', ';']) {
            let line = line.trim();
            if line.is_empty() || line.starts_with("%%") {
                continue;
            }
            let mut words = line.split_whitespace();
            let first = words.next().unwrap_or("");
            if !started && matches!(first, "graph" | "flowchart") {
                chart.sideways = matches!(words.next(), Some("LR" | "RL"));
                started = true;
                continue;
            }
            started = true;
            if matches!(
                first,
                "style" | "classDef" | "class" | "linkStyle" | "click"
            ) {
                continue;
            }
            chart
                .statement(line)
                .ok_or_else(|| format!("not understood: {line}"))?;
            if chart.nodes.len() > MAX_NODES {
                return Err(format!("more than {MAX_NODES} boxes"));
            }
        }
        if chart.nodes.is_empty() {
            return Err("nothing to draw".into());
        }
        Ok(chart)
    }

    /// `node (arrow node)*`
    fn statement(&mut self, line: &str) -> Option<()> {
        let (mut from, mut rest) = self.node(line)?;
        while !rest.is_empty() {
            let (arrow, label, after) = arrow(rest)?;
            let (to, after) = self.node(after)?;
            self.edges.push(Edge {
                from,
                to,
                label,
                arrow,
            });
            (from, rest) = (to, after);
        }
        Some(())
    }

    /// A node at the start of `text`: its index and what follows it.
    fn node<'a>(&mut self, text: &'a str) -> Option<(usize, &'a str)> {
        let text = text.trim_start();
        let end = text
            .find(|c: char| !(c.is_alphanumeric() || c == '_'))
            .unwrap_or(text.len());
        let (id, mut rest) = text.split_at(end);
        if id.is_empty() {
            return None;
        }
        let mut named = None;
        for (open, close, shape) in [
            ("([", "])", Shape::Round),
            ("((", "))", Shape::Round),
            ("[", "]", Shape::Box),
            ("(", ")", Shape::Round),
            ("{", "}", Shape::Choice),
        ] {
            if let Some(body) = rest.strip_prefix(open) {
                let at = body.find(close)?;
                let label = body[..at].trim().trim_matches('"').to_string();
                named = Some((label, shape));
                rest = &body[at + close.len()..];
                break;
            }
        }
        let index = match self.nodes.iter().position(|n| n.id == id) {
            Some(i) => i,
            None => {
                self.nodes.push(Node {
                    id: id.into(),
                    label: id.into(),
                    shape: Shape::Box,
                });
                self.nodes.len() - 1
            }
        };
        if let Some((label, shape)) = named {
            self.nodes[index].label = label;
            self.nodes[index].shape = shape;
        }
        Some((index, rest.trim_start()))
    }

    /// The layer of every node: the longest way to it, lines that close a loop aside.
    fn layers(&self) -> Vec<usize> {
        let n = self.nodes.len();
        // Edges that point back to a node still being visited close a loop.
        let mut state = vec![0u8; n];
        let mut order = vec![];
        let mut back = vec![false; self.edges.len()];
        for start in 0..n {
            self.visit(start, &mut state, &mut back, &mut order);
        }
        let mut layer = vec![0usize; n];
        for &node in order.iter().rev() {
            for (i, e) in self.edges.iter().enumerate() {
                if e.from == node && !back[i] && e.to != node {
                    layer[e.to] = layer[e.to].max(layer[node] + 1);
                }
            }
        }
        layer
    }

    fn visit(&self, node: usize, state: &mut [u8], back: &mut [bool], order: &mut Vec<usize>) {
        if state[node] != 0 {
            return;
        }
        state[node] = 1;
        for (i, e) in self.edges.iter().enumerate() {
            if e.from != node {
                continue;
            }
            if state[e.to] == 1 {
                back[i] = true;
            } else {
                self.visit(e.to, state, back, order);
            }
        }
        state[node] = 2;
        order.push(node);
    }

    /// Place everything, `char_w` being the width of an average character of a label.
    pub fn layout(&self, char_w: f32) -> Placed {
        let layer = self.layers();
        let count = layer.iter().max().map_or(0, |m| m + 1);
        let width = |n: &Node| (n.label.chars().count() as f32 * char_w + NODE_PAD).max(NODE_MIN_W);
        // (along the flow, across it) sizes of each node.
        let sizes: Vec<(f32, f32)> = self
            .nodes
            .iter()
            .map(|n| match self.sideways {
                true => (width(n), NODE_H),
                false => (NODE_H, width(n)),
            })
            .collect();
        let rows: Vec<Vec<usize>> = (0..count)
            .map(|l| (0..self.nodes.len()).filter(|i| layer[*i] == l).collect())
            .collect();
        let span = |row: &[usize]| {
            let sum: f32 = row.iter().map(|&i| sizes[i].1).sum();
            sum + SIBLING_GAP * row.len().saturating_sub(1) as f32
        };
        let across_all = rows.iter().map(|r| span(r)).fold(0., f32::max);
        // Arrows' labels sit on their last stretch: leave it room for the longest.
        let longest = self.edges.iter().map(|e| e.label.chars().count()).max();
        let gap = match longest.unwrap_or(0) {
            0 => LAYER_GAP,
            n if self.sideways => (n as f32 * char_w * 2. + SIBLING_GAP).max(LAYER_GAP),
            _ => LAYER_GAP + BACK_LANE,
        };
        // (along, across) of each node's corner.
        let mut at = vec![(0.0f32, 0.0f32); self.nodes.len()];
        let mut along = 0.;
        for row in &rows {
            let depth = row.iter().map(|&i| sizes[i].0).fold(0., f32::max);
            let mut across = (across_all - span(row)) / 2.;
            for &i in row {
                at[i] = (along, across);
                across += sizes[i].1 + SIBLING_GAP;
            }
            along += depth + gap;
        }
        let along_all = (along - gap).max(0.);
        let xy = |along: f32, across: f32| match self.sideways {
            true => (along, across),
            false => (across, along),
        };
        let mut lanes = 0.;
        let edges: Vec<PlacedEdge> = self
            .edges
            .iter()
            .map(|e| {
                let (a, b) = (at[e.from], at[e.to]);
                let (sa, sb) = (sizes[e.from], sizes[e.to]);
                let mid_a = a.1 + sa.1 / 2.;
                let mid_b = b.1 + sb.1 / 2.;
                let points = if layer[e.to] > layer[e.from] {
                    let (out, into) = (a.0 + sa.0, b.0);
                    // A labelled arrow turns early, to keep its last stretch long.
                    let turn = out + LAYER_GAP / 2.;
                    vec![(out, mid_a), (turn, mid_a), (turn, mid_b), (into, mid_b)]
                } else {
                    // Back or sideways: out to a lane beside the chart and in again.
                    lanes += BACK_LANE;
                    let lane = across_all + lanes;
                    let (ya, yb) = (a.0 + sa.0 / 2., b.0 + sb.0 / 2.);
                    vec![(ya, a.1 + sa.1), (ya, lane), (yb, lane), (yb, b.1 + sb.1)]
                };
                PlacedEdge {
                    points: points.into_iter().map(|(l, c)| xy(l, c)).collect(),
                    label: e.label.clone(),
                    arrow: e.arrow,
                }
            })
            .collect();
        let nodes = self
            .nodes
            .iter()
            .enumerate()
            .map(|(i, n)| {
                let (x, y) = xy(at[i].0, at[i].1);
                let (w, h) = xy(sizes[i].0, sizes[i].1);
                PlacedNode {
                    x,
                    y,
                    w,
                    h,
                    label: n.label.clone(),
                    shape: n.shape,
                }
            })
            .collect();
        let (w, h) = xy(along_all, across_all + lanes);
        Placed {
            width: w,
            height: h,
            nodes,
            edges,
        }
    }
}

/// An arrow at the start of `text`: whether it has a head, its label, and what follows.
fn arrow(text: &str) -> Option<(bool, String, &str)> {
    for (token, head) in ARROWS {
        if let Some(rest) = text.strip_prefix(token) {
            let rest = rest.trim_start();
            if let Some(body) = rest.strip_prefix('|') {
                let at = body.find('|')?;
                return Some((head, body[..at].trim().to_string(), &body[at + 1..]));
            }
            return Some((head, String::new(), rest));
        }
    }
    // `-- label -->`
    let body = text.strip_prefix("-- ")?;
    for (token, head) in [("-->", true), ("---", false)] {
        if let Some(at) = body.find(token) {
            let label = body[..at].trim().to_string();
            return Some((head, label, &body[at + token.len()..]));
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    const CHART: &str = "flowchart TD\n  A[Start] --> B{Ready?}\n  B -->|yes| C(Ship)\n  \
                         B -- no --> D\n  D --> A\n  style A fill:#fff";

    #[test]
    fn boxes_arrows_and_labels_are_read() {
        let c = Flowchart::parse(CHART).expect("a chart");
        assert_eq!(c.nodes.len(), 4);
        assert_eq!(c.nodes[1].shape, Shape::Choice);
        assert_eq!(c.nodes[2].label, "Ship");
        let labels: Vec<&str> = c.edges.iter().map(|e| e.label.as_str()).collect();
        assert_eq!(labels, ["", "yes", "no", ""]);
        assert!(Flowchart::parse("sequenceDiagram\n A->>B: hi").is_err());
        assert!(Flowchart::parse("graph TD").is_err());
    }

    #[test]
    fn layers_go_down_a_loop_goes_round_and_nothing_overlaps() {
        let c = Flowchart::parse(CHART).expect("a chart");
        let p = c.layout(7.);
        assert!(p.nodes[0].y < p.nodes[1].y && p.nodes[1].y < p.nodes[2].y);
        assert_eq!(p.nodes[2].y, p.nodes[3].y);
        for (i, a) in p.nodes.iter().enumerate() {
            assert!(a.x >= 0. && a.x + a.w <= p.width && a.y + a.h <= p.height);
            for b in &p.nodes[i + 1..] {
                let apart =
                    a.x + a.w <= b.x || b.x + b.w <= a.x || a.y + a.h <= b.y || b.y + b.h <= a.y;
                assert!(apart, "{a:?} {b:?}");
            }
        }
        for e in &p.edges {
            assert!(
                e.points
                    .windows(2)
                    .all(|s| s[0].0 == s[1].0 || s[0].1 == s[1].1),
                "{e:?}"
            );
        }
        let across = Flowchart::parse("graph LR; A --> B").expect("a chart");
        let p = across.layout(7.);
        assert!(p.nodes[0].x < p.nodes[1].x && p.nodes[0].y == p.nodes[1].y);
    }
}
