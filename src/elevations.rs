//! Wall elevations: a front view of each wall's cabinets, bases and uppers together, on a sheet
//! of their own after the drawing's last sheet. Each has the cabinets' plan numbers, the base
//! run's widths below it and the upper run's above (a chain and an overall each), the heights
//! on its right (base, the gap to the uppers, the uppers), and its name and scale under it.

use crate::assembly::LADDER;
use crate::fmt;
use crate::plan::{self, chain_at, dot, end_at, mid, union, Box3, Cabinet, Layout};
use crate::shop::Shop;
use crate::Run;
use serde_json::{json, Value};

/// One wall: its name, its base run and its upper run (indexes into `Layout::runs`), and the
/// cabinets the view draws.
#[derive(Debug, Clone, PartialEq)]
pub struct Wall {
    pub name: String,
    pub base: Option<usize>,
    pub upper: Option<usize>,
    /// Occurrences to draw: the wall's cabinets, and a corner of another run that starts it.
    pub occurrences: Vec<u64>,
    /// The way the cabinets face, on the plan.
    pub front: [f64; 2],
}

/// The walls in plan order, from the layout's runs: an upper run joins the base run of the
/// same wall, or stands alone.
pub fn walls(l: &Layout) -> Vec<Wall> {
    let mut out: Vec<Wall> = Vec::new();
    for (k, r) in l.runs.iter().enumerate() {
        let front = l.cabinets[r.cabinets[0]].front;
        let wall = match out.iter_mut().find(|w| w.name == r.wall) {
            Some(w) => w,
            None => {
                out.push(Wall { name: r.wall.clone(), base: None, upper: None, occurrences: Vec::new(), front });
                out.last_mut().unwrap()
            }
        };
        if r.upper { wall.upper = Some(k) } else { wall.base = Some(k) }
        for (occ, _) in chain_at(l, r, true) {
            if !wall.occurrences.contains(&occ) {
                wall.occurrences.push(occ);
            }
        }
        for &i in &r.cabinets {
            let occ = l.cabinets[i].occurrence;
            if !wall.occurrences.contains(&occ) {
                wall.occurrences.push(occ);
            }
        }
    }
    out
}

/// The standard view that looks at cabinets facing `front` from in front of them.
pub fn view_for(front: [f64; 2]) -> &'static str {
    match (front[0].round() as i64, front[1].round() as i64) {
        (0, 1) => "back",
        (1, 0) => "right",
        (-1, 0) => "left",
        _ => "front",
    }
}

/// The way to the right on paper in that view, on the plan.
pub fn right_of(front: [f64; 2]) -> [f64; 2] {
    [-front[1], front[0]]
}

/// The bodies the view draws.
fn drawn<'a>(l: &'a Layout, w: &'a Wall) -> impl Iterator<Item = &'a Cabinet> {
    l.cabinets.iter().filter(|c| w.occurrences.contains(&c.occurrence))
}

/// The wall's extent in the view, in model mm: (across, up) as [min, max].
pub fn extent(l: &Layout, w: &Wall) -> Option<[[f64; 2]; 2]> {
    let r = right_of(w.front);
    let all: Option<Box3> = union(drawn(l, w).flat_map(|c| c.bodies.iter().map(|(_, b)| *b)));
    let b = all?;
    let across: Vec<f64> = [b[0][0], b[1][0]]
        .iter()
        .flat_map(|&x| [b[0][1], b[1][1]].map(|y| dot([x, y], r)))
        .collect();
    let lo = across.iter().cloned().fold(f64::MAX, f64::min);
    let hi = across.iter().cloned().fold(f64::MIN, f64::max);
    Some([[lo, b[0][2]], [hi, b[1][2]]])
}

/// A corner as a dimension takes it.
fn at((occ, p): &(u64, [f64; 3])) -> Value {
    json!({"point": p, "path": [occ]})
}

/// The wall's dimensions on view `view`: the base run's chain and overall below it, the upper
/// run's above, and the heights on its right. `right` is where the heights' line goes on the
/// sheet (paper mm), clear of the view: an offset alone puts a chain of several points over
/// the cabinets.
pub fn dimensions(l: &Layout, w: &Wall, view: &str, right: Option<[f64; 2]>) -> Vec<Value> {
    let mut out = Vec::new();
    let mut run_dims = |k: usize, top: bool| {
        let p = chain_at(l, &l.runs[k], top);
        let side = if top { 1.0 } else { -1.0 };
        match p.len() {
            0 | 1 => {}
            2 => out.push(json!({"view": view, "offset_mm": side * 10.0,
                "kind": {"linear": {"a": at(&p[0]), "b": at(&p[1]), "direction": "horizontal"}}})),
            _ => {
                out.push(json!({"view": view, "offset_mm": side * 10.0,
                    "kind": {"chain": {"points": p.iter().map(at).collect::<Vec<_>>(), "direction": "horizontal"}}}));
                out.push(json!({"view": view, "offset_mm": side * 20.0,
                    "kind": {"linear": {"a": at(&p[0]), "b": at(p.last().unwrap()), "direction": "horizontal"}}}));
            }
        }
    };
    if let Some(k) = w.base {
        run_dims(k, false);
    }
    if let Some(k) = w.upper {
        run_dims(k, true);
    }
    // heights at the right end: of the cabinet farthest right in each run, its far end's
    // bottom and top
    let r = right_of(w.front);
    let far = |k: usize| -> Option<&Cabinet> {
        (l.runs[k].cabinets.iter().map(|&i| &l.cabinets[i])).max_by(|a, b| {
            let reach = |c: &Cabinet| union(c.bodies.iter().map(|(_, x)| *x)).map_or(f64::MIN, |x| dot([mid(&x, 0), mid(&x, 1)], r));
            reach(a).total_cmp(&reach(b))
        })
    };
    let mut ups: Vec<(u64, [f64; 3])> = Vec::new();
    for k in [w.base, w.upper].into_iter().flatten() {
        if let Some(c) = far(k) {
            for top in [false, true] {
                if let Some(p) = end_at(c, r, 1.0, top) {
                    ups.push((c.occurrence, p));
                }
            }
        }
    }
    ups.sort_by(|a, b| a.1[2].total_cmp(&b.1[2]));
    ups.dedup_by(|a, b| (a.1[2] - b.1[2]).abs() < 0.5);
    let kind = match ups.len() {
        0 | 1 => None,
        2 => Some(json!({"linear": {"a": at(&ups[0]), "b": at(&ups[1]), "direction": "vertical"}})),
        _ => Some(json!({"chain": {"points": ups.iter().map(at).collect::<Vec<_>>(), "direction": "vertical"}})),
    };
    if let Some(kind) = kind {
        out.push(match right {
            Some(p) => json!({"view": view, "line_through_mm": [round(p[0]), round(p[1])], "kind": kind}),
            None => json!({"view": view, "offset_mm": -12.0, "kind": kind}),
        });
    }
    out
}

/// Each cabinet's plan number on its front, on the view (paper mm from the view's centre at
/// 1:`n`): at mid-height, a quarter of the way in from its left, so that it sits in a pair's
/// left door rather than on the stile where they meet.
pub fn numbers(l: &Layout, w: &Wall, view: &str, n: f64, cap: f64) -> Vec<Value> {
    let Some(e) = extent(l, w) else { return Vec::new() };
    let centre = [(e[0][0] + e[1][0]) / 2.0, (e[0][1] + e[1][1]) / 2.0];
    let r = right_of(w.front);
    let mut out = Vec::new();
    for (i, c) in l.cabinets.iter().enumerate() {
        let mine = [w.base, w.upper].into_iter().flatten().any(|k| l.runs[k].cabinets.contains(&i));
        let Some(b) = union(c.bodies.iter().map(|(_, x)| *x)).filter(|_| mine) else { continue };
        let span: Vec<f64> = [b[0][0], b[1][0]].iter().flat_map(|&x| [b[0][1], b[1][1]].map(|y| dot([x, y], r))).collect();
        let (lo, hi) = (span.iter().cloned().fold(f64::MAX, f64::min), span.iter().cloned().fold(f64::MIN, f64::max));
        let across = lo + 0.25 * (hi - lo);
        let p = [(across - centre[0]) / n, (mid(&b, 2) - centre[1]) / n];
        out.push(json!({"anchor": {"view": view}, "at": [round(p[0]), round(p[1])],
            "content": plan::tag(l, i), "cap_mm": cap, "align": "centre"}));
    }
    out
}

pub fn round(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

/// Where the walls go on a sheet `size` mm: in rows from the top left, at the largest scale on
/// the ladder from `start` down at which they all fit, with room round each for its dimensions
/// and labels. Gives the scale and each view's centre.
pub fn lay_out(sizes: &[[f64; 2]], size: [f64; 2], start: f64) -> (f64, Vec<[f64; 2]>) {
    let [w, h] = size;
    // room round a view: dimensions above and below, the heights on the right, labels under
    lay_out_in(sizes, [25.0, 25.0, w - (0.08 * w + 15.0), h - 20.0], start, [30.0, 32.0, 52.0])
}

/// As `lay_out`, in the region `[x0, y0, x1, y1]` (paper mm), with `room` [each side, above,
/// below] round each view.
pub fn lay_out_in(sizes: &[[f64; 2]], region: [f64; 4], start: f64, room: [f64; 3]) -> (f64, Vec<[f64; 2]>) {
    let [x0, y0, x1, y1] = region;
    let [side, top, foot] = room;
    for n in LADDER.iter().copied().filter(|n| *n >= start) {
        let mut at = Vec::new();
        let (mut x, mut y, mut row) = (x0, y1, 0.0f64);
        let mut fits = true;
        for s in sizes {
            let (vw, vh) = (s[0] / n + 2.0 * side, s[1] / n + top + foot);
            if x + vw > x1 && x > x0 {
                x = x0;
                y -= row;
                row = 0.0;
            }
            if x + vw > x1 || y - vh < y0 {
                fits = false;
                break;
            }
            at.push([x + vw / 2.0, y - top - s[1] / n / 2.0]);
            x += vw;
            row = row.max(vh);
        }
        if fits {
            return (n, at);
        }
    }
    let n = *LADDER.last().unwrap();
    (n, sizes.iter().enumerate().map(|(i, _)| [x0 + 100.0 * i as f64, y1 - 100.0]).collect())
}

/// The Elevations entry.
pub fn elevations(params: &Value, shop: &Shop, run: &mut Run) -> Result<Value, String> {
    let l = plan::read(run)?;
    let ws = walls(&l);
    if ws.is_empty() {
        return Err("the design has no Woodwork cabinets to draw".into());
    }
    let drawing = crate::sheet::open_drawing(run)?;
    let sheets = drawing["sheets"].as_array().cloned().unwrap_or_default();
    let name = shop.elevation_sheet.clone();
    if sheets.iter().any(|s| s["name"] == name.as_str()) {
        return Err(format!("the drawing already has a sheet `{name}`: delete it to draw the elevations again"));
    }
    let last = sheets.last().ok_or("the open drawing has no sheet")?;
    let size = [last["size_mm"][0].as_f64().unwrap_or(914.4), last["size_mm"][1].as_f64().unwrap_or(609.6)];
    let start = match params["scale"].as_str() {
        Some(s) if !s.trim().is_empty() => fmt::scale_n(s.trim())?,
        _ => fmt::scale_n(&shop.elevation_scale)?,
    };
    let sizes: Vec<[f64; 2]> = ws
        .iter()
        .map(|w| extent(&l, w).map_or([1000.0, 1000.0], |e| [e[1][0] - e[0][0], e[1][1] - e[0][1]]))
        .collect();
    let (n, centres) = lay_out(&sizes, size, start);
    let sheet = run("drawing.sheet.add", json!({"name": name}))?["sheet"]
        .as_str()
        .ok_or("drawing.sheet.add gave no sheet id")?
        .to_string();
    let dims = params["dimensions"].as_bool().unwrap_or(true);
    let fractions = shop.units == "in"
        && drawing["units"]["fixed"]["unit"] == "in"
        && [2, 4, 8, 16, 32, 64].contains(&shop.fraction);
    let mut drawn = Vec::new();
    for (w, (centre, s)) in ws.iter().zip(centres.iter().zip(&sizes)) {
        let mut args = json!({"sheet": sheet, "view": view_for(w.front), "scale": format!("1:{n}"),
            "position_mm": [round(centre[0]), round(centre[1])],
            "source": {"occurrences": w.occurrences.iter().map(|o| json!([o])).collect::<Vec<_>>()}});
        if let Some(h) = l.hardware {
            args["hide"] = json!([[h]]);
        }
        let view = run("drawing.view.base", args)?;
        let vid = view["view"].as_str().ok_or("drawing.view.base gave no view id")?.to_string();
        for note in numbers(&l, w, &vid, n, shop.label_cap * 0.6) {
            run("drawing.note.add", note)?;
        }
        if dims {
            let right = view["boundary_mm"]["max"][0].as_f64().zip(view["boundary_mm"]["min"][1].as_f64())
                .zip(view["boundary_mm"]["max"][1].as_f64())
                .map(|((x, y0), y1)| [x + 12.0, (y0 + y1) / 2.0]);
            for mut d in dimensions(&l, w, &vid, right) {
                if fractions {
                    d["length_format"] = json!("fractional_inch");
                    d["fraction_denominator"] = json!(shop.fraction);
                }
                run("drawing.dimension.add", d)?;
            }
        }
        // its name and scale under it, clear of the dimensions below
        let under = [round(centre[0] - s[0] / n / 2.0), round(centre[1] - s[1] / n / 2.0 - 32.0)];
        run("drawing.note.add", json!({"anchor": {"sheet": sheet}, "at": under, "align": "left", "cap_mm": 5.0,
            "content": format!("{} ELEVATION", w.name)}))?;
        run("drawing.note.add", json!({"anchor": {"sheet": sheet}, "at": [under[0], round(under[1] - 7.0)], "align": "left",
            "cap_mm": 3.0, "content": format!("SCALE: {}", fmt::arch_scale(n, &shop.units))}))?;
        drawn.push(json!({"wall": w.name, "view": vid}));
    }
    Ok(json!({"sheet": sheet, "name": name, "scale": format!("1:{n}"), "walls": drawn}))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plan::tests::kitchen_pub as kitchen;

    fn names(l: &Layout, occs: &[u64]) -> Vec<String> {
        occs.iter().map(|o| l.cabinets.iter().find(|c| c.occurrence == *o).unwrap().name.clone()).collect()
    }

    #[test]
    fn groups_the_walls() {
        let l = kitchen();
        let ws = walls(&l);
        assert_eq!(ws.iter().map(|w| w.name.as_str()).collect::<Vec<_>>(), ["BACK WALL", "RIGHT WALL"]);
        let back = &ws[0];
        assert!(back.base.is_some() && back.upper.is_some());
        assert_eq!(names(&l, &back.occurrences), ["Tall", "Base", "Base 2", "Sink", "Corner", "Upper"]);
        // the right wall draws the corner its run starts from
        assert_eq!(names(&l, &ws[1].occurrences), ["Corner", "Return"]);
        assert_eq!(view_for(back.front), "front");
        assert_eq!(view_for(ws[1].front), "left");
    }

    #[test]
    fn dimensions_the_back_wall() {
        let l = kitchen();
        let ws = walls(&l);
        let d = dimensions(&l, &ws[0], "v", None);
        let placed = dimensions(&l, &ws[0], "v", Some([286.08, 490.93]));
        assert_eq!(placed[3]["line_through_mm"], json!([286.08, 490.93]));
        assert!(placed[3]["offset_mm"].is_null());
        // base chain + overall below, the upper's single width above, the heights
        assert_eq!(d.len(), 4, "{d:?}");
        assert_eq!(d[0]["kind"]["chain"]["points"].as_array().unwrap().len(), 6);
        assert!(d[0]["offset_mm"].as_f64().unwrap() < 0.0);
        assert!(d[2]["offset_mm"].as_f64().unwrap() > 0.0);
        // the base chain holds on the bottoms
        assert!(d[0]["kind"]["chain"]["points"].as_array().unwrap().iter().all(|p| p["point"][2] == 0.0));
        let heights: Vec<f64> = (d[3]["kind"]["chain"]["points"].as_array().unwrap().iter())
            .map(|p| (p["point"][2].as_f64().unwrap() / 25.4 * 16.0).round() / 16.0)
            .collect();
        // floor, base top, upper top: the test kitchen's upper hangs at the base's height
        assert_eq!(heights, [0.0, 34.5, 64.5]);
    }

    #[test]
    fn numbers_sit_on_the_fronts() {
        let l = kitchen();
        let ws = walls(&l);
        let notes = numbers(&l, &ws[0], "v", 16.0, 4.0);
        assert_eq!(notes.len(), 6);
        // the corner (5) is the back wall's right end, the tall (1) its left
        let x = |t: &str| notes.iter().find(|n| n["content"] == t).unwrap()["at"][0].as_f64().unwrap();
        assert!(x("1") < x("2") && x("4") < x("5"));
        // the sink's number is in its left door, off the middle where its doors meet
        assert!((x("4") - 23.81).abs() > 5.0, "{}", x("4"));
        // the right wall numbers only its own cabinet
        assert_eq!(numbers(&l, &ws[1], "v", 16.0, 4.0).len(), 1);
    }

    #[test]
    fn lays_out_at_a_scale_that_fits() {
        // the test kitchen's two walls on Arch D, from 3/4" = 1'-0"
        let (n, at) = lay_out(&[[3505.0, 2134.0], [1676.0, 876.0]], [914.4, 609.6], 16.0);
        assert_eq!(n, 16.0);
        assert_eq!(at.len(), 2);
        assert!(at[1][0] > at[0][0]);
        // a long wall on 11 x 17 steps down the ladder
        let (n, _) = lay_out(&[[6000.0, 2400.0]], [431.8, 279.4], 16.0);
        assert!(n > 16.0, "{n}");
    }

    #[test]
    fn draws_a_sheet_of_elevations() {
        let comps: Value = serde_json::from_str(include_str!("../fixtures/components.json")).unwrap();
        let measure: Value = serde_json::from_str(include_str!("../fixtures/measure.json")).unwrap();
        let md: std::collections::BTreeMap<String, Value> =
            serde_json::from_str(include_str!("../fixtures/metadata.json")).unwrap();
        let mut seen: Vec<(String, Value)> = Vec::new();
        let mut run = |cmd: &str, args: Value| -> Result<Value, String> {
            seen.push((cmd.to_string(), args.clone()));
            Ok(match cmd {
                "component.list" => comps.clone(),
                "inspect.measure" => measure.clone(),
                "component.metadata" => md.get(args["component"].as_str().unwrap()).cloned().unwrap_or(json!({})),
                "drawing.list" => json!({"drawings": [{"id": "d", "open": true}]}),
                "drawing.inspect" => json!({"id": "d", "units": {"fixed": {"unit": "in"}},
                    "sheets": [{"id": "s1", "name": "1.0 PLAN", "size_mm": [914.4, 609.6], "views": ["v"]}]}),
                "drawing.sheet.add" => json!({"sheet": "s2"}),
                "drawing.view.base" => json!({"view": "v9", "boundary_mm": {"min": [55.0, 424.3], "max": [274.1, 557.6]}}),
                _ => json!({}),
            })
        };
        let shop = Shop::parse("{}").unwrap();
        let out = elevations(&json!({}), &shop, &mut run).unwrap();
        assert_eq!(out["name"], "2.0 ELEVATIONS");
        assert_eq!(out["walls"].as_array().unwrap().len(), 2);
        assert!(seen.len() < 60, "{} calls", seen.len());
        let d = seen.iter().find(|(c, _)| c == "drawing.dimension.add").unwrap();
        assert_eq!(d.1["length_format"], "fractional_inch");
        assert!(seen.iter().any(|(_, a)| a["line_through_mm"] == json!([286.1, 490.95])));
        // a second run is refused rather than doubled
        let mut again = |cmd: &str, args: Value| -> Result<Value, String> {
            Ok(match cmd {
                "component.list" => comps.clone(),
                "inspect.measure" => measure.clone(),
                "component.metadata" => md.get(args["component"].as_str().unwrap()).cloned().unwrap_or(json!({})),
                "drawing.list" => json!({"drawings": [{"id": "d", "open": true}]}),
                "drawing.inspect" => json!({"sheets": [{"id": "s2", "name": "2.0 ELEVATIONS", "size_mm": [914.4, 609.6]}]}),
                _ => json!({}),
            })
        };
        assert!(elevations(&json!({}), &shop, &mut again).unwrap_err().contains("already has a sheet"));
    }
}

