//! Assembly sheets: one sheet per cabinet for the people who build it, on the open drawing
//! (started by hand from the shop's 11 x 17 template). Each sheet has:
//!
//! - a header: the cabinet's number on the plan, its name, size and quantity;
//! - its parts down the left, read from its bodies' boxes (name, quantity, L x W x T);
//! - an axo picture of the cabinet alone, at the largest shop scale that fits, with its width,
//!   depth and height in true length;
//! - its specifications under the picture: size, contents and wall.
//!
//! The first sheet is used for the first cabinet when nothing is on it yet; the rest are added
//! after the last sheet and take its paper and title block. A sheet whose name is already in the
//! drawing is left alone, so running it again adds only the cabinets that are new.

use crate::fmt;
use crate::plan::{self, Box3, Cabinet, Layout};
use crate::shop::Shop;
use crate::Run;
use serde_json::{json, Value};

/// The scales a picture may be drawn at, 1:n, largest first.
pub const LADDER: [f64; 12] = [1.0, 2.0, 3.0, 4.0, 6.0, 8.0, 12.0, 16.0, 24.0, 32.0, 48.0, 96.0];

/// Host calls one cabinet's sheet takes: the sheet, its view, its parts' edges, three
/// dimensions and six notes.
const PER_SHEET: usize = 14;
/// What a run may spend in all (SolidCraft's limit is 256), leaving room to read the design.
const BUDGET: usize = 240;

/// Regions of the sheet, mm from its lower-left corner: [x0, y0, x1, y1].
#[derive(Debug, Clone, PartialEq)]
pub struct Regions {
    pub header_at: [f64; 2],
    pub parts: [f64; 4],
    pub picture: [f64; 4],
    pub specs_at: [f64; 2],
    pub cap: f64,
    pub header_cap: f64,
}

impl Regions {
    /// The shop's regions (`assembly` in shop.json), each one it leaves out laid out in the
    /// sheet's drawing space, with the title strip down the right edge left clear.
    pub fn for_sheet(shop: &Shop, size: [f64; 2]) -> Regions {
        let [w, h] = size;
        let (x0, y0) = (15.0, 15.0);
        let (x1, y1) = (w - (0.08 * w + 15.0), h - 15.0);
        let (aw, ah) = (x1 - x0, y1 - y0);
        let split = x0 + 0.36 * aw;
        let a = &shop.assembly;
        let pt = |k: &str, d: [f64; 2]| match &a[k] {
            v if v.is_array() => [v[0].as_f64().unwrap_or(d[0]), v[1].as_f64().unwrap_or(d[1])],
            _ => d,
        };
        let rect = |k: &str, d: [f64; 4]| match &a[k] {
            v if v.is_array() => [0, 1, 2, 3].map(|i| v[i].as_f64().unwrap_or(d[i])),
            _ => d,
        };
        Regions {
            header_at: pt("header_at_mm", [x0, y1 - 6.0]),
            parts: rect("parts_mm", [x0, y0, split - 8.0, y1 - 16.0]),
            picture: rect("picture_mm", [split + 4.0, y0 + 0.24 * ah, x1, y1 - 14.0]),
            specs_at: pt("specs_at_mm", [split + 4.0, y0 + 0.20 * ah]),
            cap: a["cap_mm"].as_f64().unwrap_or(3.2),
            header_cap: a["header_cap_mm"].as_f64().unwrap_or(5.0),
        }
    }
}

/// The largest scale on the ladder at which a W x H x D box, drawn iso, fits in `w` x `h` mm
/// with room round it for a row of dimensions.
pub fn fit_scale(width: f64, height: f64, depth: f64, w: f64, h: f64) -> f64 {
    let (iso_w, iso_h) = (0.866 * (width + depth), height + 0.5 * (width + depth));
    let room = 28.0;
    (LADDER.iter().copied())
        .find(|n| iso_w / n <= w - room && iso_h / n <= h - room)
        .unwrap_or(*LADDER.last().unwrap())
}

/// The standard iso view that looks at the cabinet from its front and right: the eye stands
/// out in front of it and toward its Side R (`u`).
pub fn iso_for(c: &Cabinet) -> &'static str {
    let eye = [c.front[0] + c.u[0], c.front[1] + c.u[1]];
    match (eye[0] > 0.0, eye[1] > 0.0) {
        (true, false) => "iso_front_right",
        (false, false) => "iso_front_left",
        (true, true) => "iso_back_right",
        (false, true) => "iso_back_left",
    }
}

/// A corner of a body's box: toward the cabinet's Side R (`su` +1) or Side L (-1), its front
/// (`sf` +1) or back (-1), its top (`top`) or bottom.
fn corner(c: &Cabinet, b: &Box3, su: f64, sf: f64, top: bool) -> [f64; 3] {
    let d = [su * c.u[0] + sf * c.front[0], su * c.u[1] + sf * c.front[1]];
    // exact: SolidCraft finds a corner only at its own coordinates, so no rounding
    let pick = |i: usize| if d[i] > 0.0 { b[1][i] } else { b[0][i] };
    [pick(0), pick(1), if top { b[1][2] } else { b[0][2] }]
}

fn side(c: &Cabinet, s: &str) -> Option<Box3> {
    let want = format!("{} {s}", c.name);
    c.bodies.iter().find(|(n, _)| *n == want).map(|(_, b)| *b)
}

/// A side's edges as `model.edges` lists them, with the side's body name.
pub struct Edges<'a> {
    pub body: String,
    pub list: &'a [Value],
}

fn end(e: &Value, k: &str) -> Option<[f64; 3]> {
    let v = &e[k];
    Some([v[0].as_f64()?, v[1].as_f64()?, v[2].as_f64()?])
}

fn near(a: [f64; 3], b: [f64; 3]) -> bool {
    (0..3).all(|i| (a[i] - b[i]).abs() < 0.01)
}

/// A corner as a dimension takes it: the two of a side's edges that meet there, by body and
/// index, so that a corner other bodies share too (a side against its neighbour) is never
/// ambiguous; the bare point when the side has no two edges there.
fn corner_ref(c: &Cabinet, e: &Edges, p: [f64; 3]) -> Value {
    let meeting: Vec<Value> = (e.list.iter())
        .filter(|x| end(x, "start").is_some_and(|q| near(q, p)) || end(x, "end").is_some_and(|q| near(q, p)))
        .take(2)
        // the path goes on the corner, not on its edges
        .map(|x| json!({"body": e.body, "index": x["index"]}))
        .collect();
    match meeting.len() {
        2 => json!({"edges": meeting, "path": [c.occurrence]}),
        _ => json!({"point": p, "path": [c.occurrence]}),
    }
}

/// The way to the right on paper in the cabinet's axo view, on the floor plan.
fn screen_right(c: &Cabinet) -> [f64; 2] {
    let eye = [c.front[0] + c.u[0], c.front[1] + c.u[1]];
    [-eye[1], eye[0]]
}

/// The part the height dimension goes on: of the parts as tall as the cabinet, the one that
/// reaches farthest right on paper, so that the dimension stands on the outline. That is
/// Side R on a box cabinet; on a corner cabinet, whose sides stand square, it can be another.
pub fn height_body(c: &Cabinet) -> Option<String> {
    let (lo, hi) = c.bodies.iter().fold((f64::MAX, f64::MIN), |(a, b), (_, x)| (a.min(x[0][2]), b.max(x[1][2])));
    let right = screen_right(c);
    let reach = |b: &Box3| {
        [b[0][0], b[1][0]].iter().flat_map(|&x| [b[0][1], b[1][1]].map(|y| x * right[0] + y * right[1]))
            .fold(f64::MIN, f64::max)
    };
    (c.bodies.iter())
        .filter(|(_, b)| b[1][2] - b[0][2] > 0.95 * (hi - lo))
        .max_by(|(_, a), (_, b)| reach(a).total_cmp(&reach(b)))
        .map(|(n, _)| n.clone())
}

/// The cabinet's width, depth and height dimensions on its axo view, in true length, on edges
/// of its outline so that their lines stand clear of it: width along the top back edge and
/// depth along Side L's top edge (both above), height on an upright edge of `eh`, the
/// full-height part farthest right on paper (`height_body`), to its right. On the top front edge a dimension would lie over the top face. A corner
/// cabinet, whose sides stand square, gets its height only.
pub fn dimensions(c: &Cabinet, view: &str, el: &Edges, er: &Edges, eh: &Edges) -> Vec<Value> {
    let (Some(l), Some(r)) = (side(c, "Side L"), side(c, "Side R")) else { return Vec::new() };
    let linear = |a: Value, b: Value, offset: f64| {
        json!({"view": view, "offset_mm": offset, "kind": {"linear": {"a": a, "b": b, "reading": "true"}}})
    };
    let mut out = Vec::new();
    if c.entry != "corner" {
        let back_left_top = corner(c, &l, -1.0, -1.0, true);
        let back_right_top = corner(c, &r, 1.0, -1.0, true);
        let front_left_top = corner(c, &l, -1.0, 1.0, true);
        out.push(linear(corner_ref(c, el, back_left_top), corner_ref(c, er, back_right_top), 10.0));
        out.push(linear(corner_ref(c, el, front_left_top), corner_ref(c, el, back_left_top), 10.0));
    }
    let right = screen_right(c);
    let upright = |x: &Value| match (end(x, "start"), end(x, "end")) {
        (Some(a), Some(b)) => (a[0] - b[0]).abs() < 0.01 && (a[1] - b[1]).abs() < 0.01 && (a[2] - b[2]).abs() > 1.0,
        _ => false,
    };
    let tall = |x: &Value| (end(x, "start").unwrap()[2] - end(x, "end").unwrap()[2]).abs();
    let reach = |x: &Value| {
        let a = end(x, "start").unwrap();
        a[0] * right[0] + a[1] * right[1]
    };
    let best = [eh]
        .into_iter()
        .flat_map(|e| e.list.iter().filter(|x| upright(x)).map(move |x| (e, x)))
        .max_by(|(_, a), (_, b)| {
            // the full-height edges first, then the one farthest right
            (tall(a) > tall(b) + 1.0).cmp(&(tall(b) > tall(a) + 1.0))
                .then(reach(a).total_cmp(&reach(b)))
        });
    if let Some((e, x)) = best {
        out.push(json!({"view": view, "offset_mm": -8.0, "kind": {"length": {"edge":
            {"body": e.body, "index": x["index"], "path": [c.occurrence]}, "reading": "true"}}}));
    }
    out
}

/// A body's part name: the cabinet's name taken off, a last L, R or number dropped, so Door L
/// and Door R are one part twice. In capitals.
pub fn part_name(cabinet: &str, body: &str) -> String {
    let own = body.strip_prefix(cabinet).unwrap_or(body).trim();
    let mut words: Vec<&str> = own.split_whitespace().collect();
    if words.len() > 1 {
        let last = *words.last().unwrap();
        if last == "L" || last == "R" || last.chars().all(|ch| ch.is_ascii_digit()) {
            words.pop();
        }
    }
    words.join(" ").to_uppercase()
}

/// The cabinet's parts from its bodies' boxes: name, quantity and size (longest first, the
/// thickness last), alike ones counted together, in the order first met. The sizes are boxes,
/// so a shaped part reads its overall size.
pub fn parts(c: &Cabinet, shop: &Shop) -> Vec<(String, usize, String)> {
    let mut out: Vec<(String, usize, String)> = Vec::new();
    for (name, b) in &c.bodies {
        let mut s = [0, 1, 2].map(|i| b[1][i] - b[0][i]);
        s.sort_by(|a, b| b.total_cmp(a));
        let size = s.map(|v| fmt::length(v, "mm", &shop.units, shop.fraction)).join(" x ");
        let part = part_name(&c.name, name);
        match out.iter_mut().find(|(p, _, z)| *p == part && *z == size) {
            Some(row) => row.1 += 1,
            None => out.push((part, 1, size)),
        }
    }
    out
}

/// The header: 4  BASE  36 W x 34-1/2 H x 23-5/8 D  QTY 1.
pub fn header(l: &Layout, i: usize, shop: &Shop) -> String {
    let c = &l.cabinets[i];
    format!("{}  {}  {}  QTY 1", tag(l, i), plan::code(c, &shop.codes), plan::size(c, shop))
}

fn tag(l: &Layout, i: usize) -> String {
    match l.cabinets[i].upper {
        true => format!("({})", l.numbers[i]),
        false => l.numbers[i].to_string(),
    }
}

/// The sheet's name: its number on the plan and its name, "4 BASE".
pub fn sheet_name(l: &Layout, i: usize, shop: &Shop) -> String {
    format!("{} {}", tag(l, i), plan::code(&l.cabinets[i], &shop.codes))
}

fn wall_of(l: &Layout, i: usize) -> String {
    (l.runs.iter())
        .find(|r| r.cabinets.contains(&i))
        .map(|r| if r.upper { format!("UPPERS - {}", r.wall) } else { r.wall.clone() })
        .unwrap_or_default()
}

fn round2(p: [f64; 2]) -> Value {
    json!([(p[0] * 100.0).round() / 100.0, (p[1] * 100.0).round() / 100.0])
}

/// A note's line pitch, in text heights (measured on SolidCraft 0.64's sheets).
const LINE: f64 = 1.667;

/// Where a note of `lines` lines goes so that its first line hangs from `top`: SolidCraft
/// places a note by the middle of its block of lines (measured: a 16-line list at 3.2 mm
/// spans 80 mm round its `at`).
fn hang(top: [f64; 2], lines: usize, cap: f64) -> [f64; 2] {
    [top[0], top[1] - lines as f64 * LINE * cap / 2.0]
}

/// The notes of one sheet, after its view: header, parts columns and specifications.
pub fn notes(l: &Layout, i: usize, shop: &Shop, sheet: &str, r: &Regions, scale: f64) -> Vec<Value> {
    let c = &l.cabinets[i];
    let note = |at: [f64; 2], cap: f64, content: String| {
        json!({"anchor": {"sheet": sheet}, "at": round2(at), "align": "left", "cap_mm": cap, "content": content})
    };
    let mut out = vec![note(r.header_at, r.header_cap, header(l, i, shop))];
    let rows = parts(c, shop);
    let pad = |v: String| if v.is_empty() { " ".to_string() } else { v };
    let mut qty = vec!["QTY".to_string()];
    let mut name = vec!["PART".to_string()];
    let mut size = vec!["L x W x T".to_string()];
    for (p, n, z) in &rows {
        qty.push(n.to_string());
        name.push(pad(p.clone()));
        size.push(z.clone());
    }
    let widest = |col: &[String]| col.iter().map(|t| t.chars().count()).max().unwrap_or(0) as f64;
    // the parts hang from under the header; set smaller when they would run past the region
    let top = r.header_at[1] - r.header_cap * 2.4;
    let room = top - r.parts[1];
    let cap = r.cap.min(room / (qty.len() as f64 * LINE));
    let x0 = r.parts[0];
    let step = |col: &[String]| widest(col) * cap * 0.88 + cap * 2.0;
    let x1 = x0 + step(&qty);
    let x2 = x1 + step(&name);
    out.push(note(hang([x0, top], qty.len(), cap), cap, qty.join("\n")));
    out.push(note(hang([x1, top], name.len(), cap), cap, name.join("\n")));
    out.push(note(hang([x2, top], size.len(), cap), cap, size.join("\n")));
    let labels = ["SIZE", "CONTENTS", "WALL", "SCALE"];
    let contents = plan::contents(c);
    let values = [
        plan::size(c, shop),
        if contents.is_empty() { "-".into() } else { contents },
        wall_of(l, i),
        fmt::arch_scale(scale, &shop.units),
    ];
    let lw = labels.iter().map(|t| t.len()).max().unwrap_or(0) as f64 * r.cap * 0.88 + r.cap * 2.0;
    out.push(note(hang(r.specs_at, 4, r.cap), r.cap, labels.join("\n")));
    out.push(note(hang([r.specs_at[0] + lw, r.specs_at[1]], 4, r.cap), r.cap, values.join("\n")));
    out
}

/// The cabinets the user chose: those selected (any of their bodies, or the cabinet itself), or
/// every one. In plan order.
pub fn chosen(l: &Layout, which: &str, selection: &Value) -> Result<Vec<usize>, String> {
    let mut order: Vec<usize> = (0..l.cabinets.len()).collect();
    order.sort_by_key(|&i| l.numbers[i]);
    if which != "selected" {
        return Ok(order);
    }
    let items = selection["items"].as_array().cloned().unwrap_or_default();
    let picked = |i: usize| {
        let c = &l.cabinets[i];
        items.iter().any(|it| {
            let path = it["occurrence_path"].as_array().or(it["path"].as_array());
            let top = path.and_then(|p| p.first()).and_then(Value::as_u64);
            top == Some(c.occurrence)
                || it["component"]["name"].as_str() == Some(&c.name)
                || it["body"].as_str().is_some_and(|b| b.strip_prefix(&*c.name).is_some_and(|r| r.starts_with(' ')))
        })
    };
    let out: Vec<usize> = order.into_iter().filter(|&i| picked(i)).collect();
    if out.is_empty() {
        return Err("no cabinet is selected: select one or more cabinets in the model (Ctrl for several), or choose All cabinets".into());
    }
    Ok(out)
}

/// The Assembly sheets entry.
pub fn assembly(params: &Value, shop: &Shop, run: &mut Run) -> Result<Value, String> {
    let which = params["cabinets"].as_str().unwrap_or("selected");
    let selection = match which {
        "selected" => run("selection.get", json!({"detail": false}))?,
        _ => Value::Null,
    };
    let l = plan::read(run)?;
    let picked = chosen(&l, which, &selection)?;
    let drawing = crate::sheet::open_drawing(run)?;
    let sheets = drawing["sheets"].as_array().cloned().unwrap_or_default();
    let first = sheets.first().ok_or("the open drawing has no sheet")?;
    let size = [
        first["size_mm"][0].as_f64().unwrap_or(431.8),
        first["size_mm"][1].as_f64().unwrap_or(279.4),
    ];
    let regions = Regions::for_sheet(shop, size);
    // fractions where the shop and the drawing are both in inches
    let fractions = shop.units == "in" && drawing["units"]["fixed"]["unit"] == "in"
        && [2, 4, 8, 16, 32, 64].contains(&shop.fraction);
    let exists = |name: &str| sheets.iter().any(|s| s["name"] == name);
    let mut first_free = (first["views"].as_array().is_none_or(|v| v.is_empty()))
        .then(|| first["id"].as_str().unwrap_or_default().to_string());
    let room = BUDGET.saturating_sub(10 + l.cabinets.len() * 2) / PER_SHEET;
    let mut made = Vec::new();
    let mut skipped = Vec::new();
    let mut left_out = Vec::new();
    for &i in &picked {
        let name = sheet_name(&l, i, shop);
        if exists(&name) {
            skipped.push(name);
            continue;
        }
        if made.len() >= room {
            left_out.push(name);
            continue;
        }
        let c = &l.cabinets[i];
        let sheet = match first_free.take() {
            Some(id) => {
                run("drawing.sheet.set", json!({"sheet": id, "name": name}))?;
                id
            }
            None => {
                let added = run("drawing.sheet.add", json!({"name": name}))?;
                added["sheet"].as_str().ok_or("drawing.sheet.add gave no sheet id")?.to_string()
            }
        };
        let r = &regions;
        let n = fit_scale(
            in_mm(c, "width"),
            in_mm(c, "height"),
            in_mm(c, "depth").max(if c.entry == "corner" { in_mm(c, "return") } else { 0.0 }),
            r.picture[2] - r.picture[0],
            r.picture[3] - r.picture[1],
        );
        let centre = [(r.picture[0] + r.picture[2]) / 2.0, (r.picture[1] + r.picture[3]) / 2.0];
        let mut args = json!({"sheet": sheet, "view": iso_for(c), "scale": format!("1:{n}"),
            "position_mm": round2(centre), "source": {"occurrences": [[c.occurrence]]}});
        if let Some(h) = l.hardware {
            args["hide"] = json!([[h]]);
        }
        let view = run("drawing.view.base", args)?;
        let vid = view["view"].as_str().ok_or("drawing.view.base gave no view id")?.to_string();
        let edges = |run: &mut Run, s: &str| -> Result<(String, Vec<Value>), String> {
            let body = format!("{} {s}", c.name);
            let got = run("model.edges", json!({"body": body}))?;
            Ok((body, got["edges"].as_array().cloned().unwrap_or_default()))
        };
        if side(c, "Side L").is_some() && side(c, "Side R").is_some() {
            let (bl, ll) = edges(run, "Side L")?;
            let (br, lr) = edges(run, "Side R")?;
            let (el, er) = (Edges { body: bl.clone(), list: &ll }, Edges { body: br.clone(), list: &lr });
            let hb = height_body(c).unwrap_or(br.clone());
            let lh = match &hb {
                b if *b == bl => ll.clone(),
                b if *b == br => lr.clone(),
                b => run("model.edges", json!({"body": b}))?["edges"].as_array().cloned().unwrap_or_default(),
            };
            let eh = Edges { body: hb, list: &lh };
            for mut d in dimensions(c, &vid, &el, &er, &eh) {
                if fractions {
                    d["length_format"] = json!("fractional_inch");
                    d["fraction_denominator"] = json!(shop.fraction);
                }
                run("drawing.dimension.add", d)?;
            }
        }
        for note in notes(&l, i, shop, &sheet, r, n) {
            run("drawing.note.add", note)?;
        }
        made.push(json!({"sheet": sheet, "name": name, "scale": format!("1:{n}")}));
    }
    let mut out = json!({"sheets": made, "already_there": skipped});
    if !left_out.is_empty() {
        out["left_out"] = json!(left_out);
        out["note"] = json!("one run makes a limited number of sheets: run it again for the rest");
    }
    Ok(out)
}

/// A size parameter in mm.
fn in_mm(c: &Cabinet, key: &str) -> f64 {
    let v = c.params[key].as_f64().unwrap_or(0.0);
    match c.params["units"].as_str() {
        Some("in") => v * 25.4,
        _ => v,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plan::tests::kitchen_pub as kitchen;

    fn find<'a>(l: &'a Layout, name: &str) -> usize {
        l.cabinets.iter().position(|c| c.name == name).unwrap()
    }

    #[test]
    fn fits_the_largest_scale() {
        // a 36 x 34-1/2 x 23-5/8 base in the default 11 x 17 picture region
        let shop = Shop::parse("{}").unwrap();
        let r = Regions::for_sheet(&shop, [431.8, 279.4]);
        let (w, h) = (r.picture[2] - r.picture[0], r.picture[3] - r.picture[1]);
        assert!(w > 200.0 && h > 150.0, "{r:?}");
        let n = fit_scale(914.4, 876.3, 600.0, w, h);
        assert_eq!(n, 12.0);
        // a tall one drops a step
        assert!(fit_scale(609.6, 2133.6, 600.0, w, h) > n);
    }

    #[test]
    fn looks_from_the_front_right() {
        let l = kitchen();
        assert_eq!(iso_for(&l.cabinets[find(&l, "Sink")]), "iso_front_right");
        // the return faces the left wall's way (-X), its Side R toward the room's front (-Y)
        let ret = &l.cabinets[find(&l, "Return")];
        assert_eq!((ret.front, ret.u), ([-1.0, 0.0], [0.0, -1.0]));
        assert_eq!(iso_for(ret), "iso_front_left");
    }

    /// A box's twelve edges as `model.edges` lists them.
    pub fn box_edges(b: &Box3) -> Vec<Value> {
        let p = |i: usize, j: usize, k: usize| [b[i][0], b[j][1], b[k][2]];
        let mut out = Vec::new();
        for (a, z) in [(p(0, 0, 0), p(1, 0, 0)), (p(0, 1, 0), p(1, 1, 0)), (p(0, 0, 1), p(1, 0, 1)), (p(0, 1, 1), p(1, 1, 1)),
            (p(0, 0, 0), p(0, 1, 0)), (p(1, 0, 0), p(1, 1, 0)), (p(0, 0, 1), p(0, 1, 1)), (p(1, 0, 1), p(1, 1, 1)),
            (p(0, 0, 0), p(0, 0, 1)), (p(1, 0, 0), p(1, 0, 1)), (p(0, 1, 0), p(0, 1, 1)), (p(1, 1, 0), p(1, 1, 1))] {
            out.push(json!({"index": out.len(), "start": a, "end": z}));
        }
        out
    }

    #[test]
    fn dimensions_hold_on_the_sides() {
        let l = kitchen();
        let dims = |name: &str| {
            let c = &l.cabinets[find(&l, name)];
            let (bl, br) = (side(c, "Side L").unwrap(), side(c, "Side R").unwrap());
            let (ll, lr) = (box_edges(&bl), box_edges(&br));
            let el = Edges { body: format!("{name} Side L"), list: &ll };
            let er = Edges { body: format!("{name} Side R"), list: &lr };
            let hb = height_body(c).unwrap();
            let lh = box_edges(&c.bodies.iter().find(|(n, _)| *n == hb).unwrap().1);
            let eh = Edges { body: hb, list: &lh };
            (dimensions(c, "v", &el, &er, &eh), ll, lr)
        };
        let (d, ll, lr) = dims("Sink");
        assert_eq!(d.len(), 3);
        // each corner is two edges of its side, by index
        let a = &d[0]["kind"]["linear"]["a"];
        assert_eq!(a["edges"].as_array().unwrap().len(), 2, "{a}");
        assert_eq!(a["edges"][0]["body"], "Sink Side L");
        assert!(a["edges"][0]["path"].is_null() && a["path"].is_array(), "{a}");
        let at = |r: &Value, list: &[Value]| {
            let i = r["edges"][0]["index"].as_u64().unwrap() as usize;
            let j = r["edges"][1]["index"].as_u64().unwrap() as usize;
            let (e, f) = (&list[i], &list[j]);
            let pts = [&e["start"], &e["end"], &f["start"], &f["end"]];
            let same = |p: &Value, q: &Value| (0..3).all(|k| (p[k].as_f64().unwrap() - q[k].as_f64().unwrap()).abs() < 0.01);
            (pts.iter().find(|p| same(p, pts[2]) || same(p, pts[3])).unwrap()).to_owned().clone()
        };
        let len = |a: &Value, b: &Value| {
            let s: f64 = (0..3).map(|i| (a[i].as_f64().unwrap() - b[i].as_f64().unwrap()).powi(2)).sum();
            (s.sqrt() / 25.4 * 16.0).round() / 16.0
        };
        let w = &d[0]["kind"]["linear"];
        assert_eq!(len(&at(&w["a"], &ll), &at(&w["b"], &lr)), 36.0);
        let dd = &d[1]["kind"]["linear"];
        assert_eq!(len(&at(&dd["a"], &ll), &at(&dd["b"], &ll)), 23.625);
        // height: Side R's back edge, farthest right in a front-right view
        let h = &d[2]["kind"]["length"]["edge"];
        assert_eq!(h["body"], "Sink Side R");
        let e = &lr[h["index"].as_u64().unwrap() as usize];
        assert_eq!((e["start"][0].as_f64().unwrap(), e["start"][1].as_f64().unwrap() > 0.0), (1676.4, true), "{e}");
        let (corner, _, _) = dims("Corner");
        assert_eq!(corner.len(), 1);
        // the corner's height goes on the part farthest right in its view, not on a side
        let c = &l.cabinets[find(&l, "Corner")];
        assert_ne!(height_body(c).unwrap(), "Corner Side L");
    }

    #[test]
    fn lists_the_parts() {
        let l = kitchen();
        let shop = Shop::parse("{}").unwrap();
        let p = parts(&l.cabinets[find(&l, "Sink")], &shop);
        let names: Vec<&str> = p.iter().map(|(n, _, _)| n.as_str()).collect();
        assert_eq!(names, ["SIDE", "BOTTOM", "RAIL FRONT", "RAIL BACK", "SHELF", "PLINTH", "BACK", "DOOR"], "{p:?}");
        let side = &p[0];
        assert_eq!((side.1, side.2.as_str()), (2, "34-1/2 x 23-5/8 x 3/4"), "{p:?}");
        assert_eq!(p.iter().find(|r| r.0 == "DOOR").unwrap().1, 2);
        assert_eq!(part_name("Base 2", "Base 2 Shelf 1"), "SHELF");
        assert_eq!(part_name("Sink", "Sink Back"), "BACK");
    }

    #[test]
    fn heads_and_names_the_sheet() {
        let l = kitchen();
        let shop = Shop::parse("{}").unwrap();
        let i = find(&l, "Sink");
        assert_eq!(header(&l, i, &shop), "4  BASE  36 W x 34-1/2 H x 23-5/8 D  QTY 1");
        assert_eq!(sheet_name(&l, find(&l, "Upper"), &shop), "(7) UPPER");
        let r = Regions::for_sheet(&shop, [431.8, 279.4]);
        let n = notes(&l, i, &shop, "s", &r, 8.0);
        assert_eq!(n.len(), 6);
        assert!(n[5]["content"].as_str().unwrap().contains("BACK WALL\n1-1/2\" = 1'-0\""), "{}", n[5]);
        // every list hangs below the header, and stays above the region's floor
        let y = |v: &Value| v["at"][1].as_f64().unwrap();
        assert!(n[1..4].iter().all(|v| y(v) < r.header_at[1] && y(v) >= r.parts[1]), "{n:?}");
    }

    #[test]
    fn chooses_the_selected_cabinets() {
        let l = kitchen();
        let sink = l.cabinets[find(&l, "Sink")].occurrence;
        let sel = json!({"items": [{"kind": "body", "body": "Upper Door L"}, {"kind": "occurrence", "path": [sink]}]});
        let names = |v: Vec<usize>| v.into_iter().map(|i| l.cabinets[i].name.clone()).collect::<Vec<_>>();
        assert_eq!(names(chosen(&l, "selected", &sel).unwrap()), ["Sink", "Upper"]);
        assert_eq!(chosen(&l, "all", &Value::Null).unwrap().len(), 7);
        assert!(chosen(&l, "selected", &json!({"items": []})).is_err());
    }

    #[test]
    fn makes_a_sheet_per_cabinet() {
        let comps: Value = serde_json::from_str(include_str!("../fixtures/components.json")).unwrap();
        let measure: Value = serde_json::from_str(include_str!("../fixtures/measure.json")).unwrap();
        let md: std::collections::BTreeMap<String, Value> =
            serde_json::from_str(include_str!("../fixtures/metadata.json")).unwrap();
        let mut seen: Vec<(String, Value)> = Vec::new();
        let mut added = 0;
        let mut run = |cmd: &str, args: Value| -> Result<Value, String> {
            seen.push((cmd.to_string(), args.clone()));
            Ok(match cmd {
                "component.list" => comps.clone(),
                "inspect.measure" => measure.clone(),
                "component.metadata" => md.get(args["component"].as_str().unwrap()).cloned().unwrap_or(json!({})),
                "drawing.list" => json!({"drawings": [{"id": "d", "open": true}]}),
                "drawing.inspect" => json!({"id": "d", "sheets": [
                    {"id": "s1", "name": "Sheet 1", "size_mm": [431.8, 279.4], "views": []},
                    {"id": "s2", "name": "2 BASE", "size_mm": [431.8, 279.4], "views": ["v"]}]}),
                "drawing.sheet.add" => { added += 1; json!({"sheet": format!("n{added}")}) }
                "drawing.view.base" => json!({"view": "v9"}),
                _ => json!({}),
            })
        };
        let shop = Shop::parse("{}").unwrap();
        let out = assembly(&json!({"cabinets": "all"}), &shop, &mut run).unwrap();
        assert_eq!(out["already_there"], json!(["2 BASE"]));
        assert_eq!(out["sheets"].as_array().unwrap().len(), 6);
        assert_eq!(out["sheets"][0], json!({"sheet": "s1", "name": "1 TALL", "scale": "1:24"}));
        assert!(!seen.iter().any(|(c, _)| c == "selection.get"));
        let calls = seen.len();
        assert!(calls < 256, "{calls} host calls");
        let views: Vec<&Value> = seen.iter().filter(|(c, _)| c == "drawing.view.base").map(|(_, a)| a).collect();
        assert_eq!(views[0]["source"]["occurrences"][0].as_array().unwrap().len(), 1);
    }
}

#[cfg(test)]
mod dump {
    /// `DUMP_DIMS=1 cargo test dump_dims -- --nocapture` writes each cabinet's view and
    /// dimension arguments for the test kitchen, to try them through MCP.
    #[test]
    fn dump_dims() {
        if std::env::var("DUMP_DIMS").is_err() { return }
        let l = crate::plan::tests::kitchen_pub();
        let out: Vec<_> = l.cabinets.iter().map(|c| serde_json::json!({"name": c.name, "occ": c.occurrence,
            "iso": super::iso_for(c)})).collect();
        std::fs::write("/tmp/dims.json", serde_json::to_string_pretty(&out).unwrap()).unwrap();
    }
}

