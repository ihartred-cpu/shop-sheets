//! The report engine's core: the data tables every report reads, report definitions (JSON in
//! the shop folder's `reports/`), and running a definition into rows of text and CSV.
//!
//! It follows Cabinet Vision's Report Center: one data model built from the design each run,
//! and reports that are definitions (a table, columns, sort, grouping, filter, paper) rather
//! than code, so a shop copies a report and changes its sort without touching the plugin.
//!
//! The tables are built from the design as `plan::read` sees it. Part sizes come from the
//! bodies' boxes until Woodwork writes its cut list as rows per part (upstream post 7); then
//! `Parts` takes cut sizes, grain and banding from there, and the reports don't change.

use crate::fmt;
use crate::plan::{self, Layout};
use crate::shop::Shop;
use serde_json::{json, Value};
use std::collections::BTreeMap;

/// The tables, as CV's data menus name them.
pub const TABLES: [&str; 9] =
    ["job", "assemblies", "parts", "sheets", "boards", "fronts", "drawer_boxes", "rollouts", "hardware"];

/// One value in a row: text, a whole number, or a length in mm (written in the shop's units).
#[derive(Debug, Clone, PartialEq)]
pub enum Field {
    Text(String),
    Count(i64),
    Length(f64),
    /// An area in mm², written in square feet (or square metres in a metric shop).
    Area(f64),
}

/// An area in the shop's units: square feet to a tenth, or square metres to a hundredth.
pub fn area(mm2: f64, shop: &Shop) -> String {
    match shop.units.as_str() {
        "mm" => format!("{:.2}", mm2 / 1e6),
        _ => format!("{:.1}", mm2 / (304.8 * 304.8)),
    }
}

impl Field {
    pub fn show(&self, shop: &Shop) -> String {
        match self {
            Field::Text(t) => t.clone(),
            Field::Count(n) => n.to_string(),
            Field::Length(mm) => fmt::length(*mm, "mm", &shop.units, shop.fraction),
            Field::Area(mm2) => area(*mm2, shop),
        }
    }
    fn key(&self) -> (f64, String) {
        match self {
            Field::Text(t) => (0.0, t.clone()),
            Field::Count(n) => (*n as f64, String::new()),
            Field::Length(mm) => ((mm * 10.0).round() / 10.0, String::new()),
            Field::Area(mm2) => (mm2.round(), String::new()),
        }
    }
}

pub type Row = BTreeMap<String, Field>;

fn text(s: impl Into<String>) -> Field {
    Field::Text(s.into())
}

/// Every table, built from the design. A table the design has no data for yet is empty.
pub struct Data {
    pub tables: BTreeMap<&'static str, Vec<Row>>,
}

/// A body's kind of part in its cabinet: `Door L` is a front, `Drawer 2 Left` a drawer box's,
/// `Stile L` a face frame's, `Crown` a molding. (Woodwork's `Rail front` is a case rail.)
pub fn kind(part: &str) -> &'static str {
    let words: Vec<&str> = part.split_whitespace().collect();
    let first = words.first().map(|w| w.to_lowercase()).unwrap_or_default();
    match words.as_slice() {
        ["Door", ..] => "fronts",
        ["Drawer", _, "Front"] => "fronts",
        ["Drawer", ..] => "drawer_boxes",
        ["Sled", ..] => "rollouts",
        ["Face", "Frame", ..] | ["FF", ..] => "frames",
        ["Light", "Rail", ..] | ["Light", "rail", ..] => "moldings",
        _ if ["stile", "mullion"].contains(&first.as_str()) => "frames",
        _ if ["crown", "molding", "moulding", "scribe", "shoe", "cove"].contains(&first.as_str()) => "moldings",
        _ => "case",
    }
}

/// Words in a material's name that make it sheet goods (panel stock); any other named
/// material is solid wood (board stock). A shop lists its own in `shop.json`'s
/// `reports.panel_materials` and `reports.board_materials`, which come first.
pub const PANEL_WORDS: [&str; 10] =
    ["ply", "mdf", "melamine", "particle", "tfl", "lpl", "hpl", "laminate", "hardboard", "veneer core"];

/// Whether a material is `panel` or `board` stock. A part with no material is panel stock, as
/// Woodwork's cases are.
pub fn stock(material: &str, shop: &Shop) -> &'static str {
    let m = material.to_lowercase();
    let listed = |key: &str| {
        (shop.reports[key].as_array().into_iter().flatten())
            .filter_map(Value::as_str)
            .any(|w| !w.is_empty() && m.contains(&w.to_lowercase()))
    };
    if listed("board_materials") {
        "board"
    } else if listed("panel_materials") || m.trim().is_empty() || PANEL_WORDS.iter().any(|w| m.contains(w)) {
        "panel"
    } else {
        "board"
    }
}

/// A part's name as a cut list counts it: the assembly sheet's name, and for a drawer box's part
/// its drawer's number dropped and its left and right called sides, so that every drawer's
/// alike parts are one row: `Drawer 2 Left` is DRAWER SIDE.
pub fn cut_name(cabinet: &str, body: &str, own: &str) -> String {
    if let ["Drawer", _, "Front"] = own.split_whitespace().collect::<Vec<_>>().as_slice() {
        return "DRAWER FRONT".into();
    }
    if kind(own) != "drawer_boxes" {
        return crate::assembly::part_name(cabinet, body);
    }
    let rest: Vec<&str> = own.split_whitespace().skip(2).collect();
    let rest = match rest.as_slice() {
        ["Left"] | ["Right"] => "SIDE".to_string(),
        r => r.join(" ").to_uppercase(),
    };
    format!("DRAWER {rest}").trim().to_string()
}

/// The drawer a drawer box's part belongs to: "Drawer 2".
fn drawer_of(part: &str) -> Option<String> {
    let w: Vec<&str> = part.split_whitespace().collect();
    (w.len() >= 2 && w[0] == "Drawer").then(|| format!("{} {}", w[0], w[1]))
}

impl Data {
    /// The tables for `l`: the job from the drawing's properties, and the rest from the
    /// cabinets and the hardware bodies (`HW hinge (Return:1/...)`) the measure listed.
    pub fn build(l: &Layout, shop: &Shop, properties: &Value, hardware_bodies: &[String]) -> Data {
        let mut t: BTreeMap<&'static str, Vec<Row>> = TABLES.iter().map(|&n| (n, Vec::new())).collect();
        let mut job = Row::new();
        job.insert("job".into(), text(properties["project"].as_str().unwrap_or_default()));
        job.insert("area".into(), text(properties["description"].as_str().unwrap_or_default()));
        t.get_mut("job").unwrap().push(job);
        for (i, c) in l.cabinets.iter().enumerate() {
            let number = l.numbers[i];
            let tag = if c.upper { format!("({number})") } else { number.to_string() };
            let wall = (l.runs.iter())
                .find(|r| r.cabinets.contains(&i))
                .map(|r| if r.upper { format!("UPPERS - {}", r.wall) } else { r.wall.clone() })
                .unwrap_or_default();
            let base = |row: &mut Row| {
                row.insert("cabinet".into(), Field::Count(number as i64));
                row.insert("tag".into(), text(tag.clone()));
                row.insert("cabinet_name".into(), text(c.name.clone()));
                row.insert("wall".into(), text(wall.clone()));
            };
            let mut a = Row::new();
            base(&mut a);
            a.insert("code".into(), text(plan::code(c, &shop.codes)));
            a.insert("size".into(), text(plan::size(c, shop)));
            a.insert("contents".into(), text(plan::contents(c)));
            let mm = |k: &str| {
                let v = c.params[k].as_f64().unwrap_or(0.0);
                if c.params["units"] == "in" { v * 25.4 } else { v }
            };
            a.insert("width".into(), Field::Length(mm("width")));
            a.insert("height".into(), Field::Length(mm("height")));
            a.insert("depth".into(), Field::Length(mm("depth")));
            for k in ["doors", "drawers", "shelves"] {
                a.insert(k.into(), Field::Count(c.params[k].as_i64().unwrap_or(0)));
            }
            t.get_mut("assemblies").unwrap().push(a);
            let mut drawers: BTreeMap<String, Vec<plan::Box3>> = BTreeMap::new();
            for (name, b) in &c.bodies {
                let own = name.strip_prefix(&*c.name).unwrap_or(name).trim().to_string();
                let mut s = [0, 1, 2].map(|k| b[1][k] - b[0][k]);
                s.sort_by(|x, y| y.total_cmp(x));
                let material = c.materials.get(name).cloned().unwrap_or_default();
                let mut p = Row::new();
                base(&mut p);
                p.insert("part".into(), text(own.clone()));
                p.insert("name".into(), text(cut_name(&c.name, name, &own)));
                p.insert("length".into(), Field::Length(s[0]));
                p.insert("width".into(), Field::Length(s[1]));
                p.insert("thickness".into(), Field::Length(s[2]));
                p.insert("area".into(), Field::Area(s[0] * s[1]));
                p.insert("kind".into(), text(kind(&own)));
                p.insert("material".into(), text(crate::assembly::material(&material, s[2], shop)));
                p.insert("material_name".into(), text(if material.is_empty() { "NO MATERIAL IN MODEL".into() } else { material.clone() }));
                p.insert("stock".into(), text(stock(&material, shop).to_uppercase()));
                p.insert("qty".into(), Field::Count(1));
                if kind(&own) == "fronts" {
                    let mut f = p.clone();
                    let front = if own.starts_with("Door") { "DOOR" } else { "DRAWER FRONT" };
                    f.insert("front".into(), text(front));
                    t.get_mut("fronts").unwrap().push(f);
                }
                if let Some(d) = drawer_of(&own).filter(|_| kind(&own) == "drawer_boxes") {
                    drawers.entry(d).or_default().push(*b);
                }
                if kind(&own) == "rollouts" {
                    t.get_mut("rollouts").unwrap().push(p.clone());
                }
                t.get_mut("parts").unwrap().push(p);
            }
            // a drawer box's size: the box round its parts, its width along the cabinet's
            // width, its depth front to back, until Woodwork gives drawers as rows
            for (d, boxes) in drawers {
                let n = boxes.len();
                let Some(u) = plan::union(boxes.into_iter()) else { continue };
                let (dx, dy) = (u[1][0] - u[0][0], u[1][1] - u[0][1]);
                let (w, dp) = if c.u[0].abs() > c.u[1].abs() { (dx, dy) } else { (dy, dx) };
                let mut r = Row::new();
                base(&mut r);
                r.insert("drawer".into(), text(d.to_uppercase()));
                r.insert("parts".into(), Field::Count(n as i64));
                r.insert("width".into(), Field::Length(w));
                r.insert("height".into(), Field::Length(u[1][2] - u[0][2]));
                r.insert("depth".into(), Field::Length(dp));
                r.insert("qty".into(), Field::Count(1));
                t.get_mut("drawer_boxes").unwrap().push(r);
            }
        }
        // hardware: one row per kind and cabinet, counted
        let mut hw: BTreeMap<(String, String), i64> = BTreeMap::new();
        for b in hardware_bodies {
            let Some((what, path)) = b.split_once(" (") else { continue };
            let cab = path.split(':').next().unwrap_or_default().to_string();
            *hw.entry((cab, what.to_string())).or_insert(0) += 1;
        }
        for ((cab, what), n) in hw {
            let Some(i) = l.cabinets.iter().position(|c| c.name == cab) else { continue };
            let mut r = Row::new();
            r.insert("cabinet".into(), Field::Count(l.numbers[i] as i64));
            r.insert("cabinet_name".into(), text(cab));
            r.insert("item".into(), text(what.trim_start_matches("HW ").to_uppercase()));
            r.insert("qty".into(), Field::Count(n));
            t.get_mut("hardware").unwrap().push(r);
        }
        Data { tables: t }
    }
}

/// One column of a report: a field, its heading, and how a group writes it.
#[derive(Debug, Clone, PartialEq)]
pub struct Column {
    pub field: String,
    pub title: String,
    /// In a grouped report: `sum`, `count`, `first` (the default) or `cabinets`, CV's
    /// Cabinet (QTY) list: "1 (2), 3".
    pub total: String,
    /// `decimal`: a length as a plain number in the shop's units (inches to 3 places, mm to
    /// 1), for a CSV an optimizer reads; `feet`: a length in feet and inches, for molding runs.
    pub format: String,
}

/// A value as a column writes it.
pub fn show_as(f: &Field, format: &str, shop: &Shop) -> String {
    match (f, format) {
        (Field::Length(mm), "decimal") => match shop.units.as_str() {
            "mm" => format!("{:.1}", mm),
            _ => format!("{:.3}", mm / 25.4),
        },
        (Field::Length(mm), "feet") if shop.units != "mm" => {
            let inches = (mm / 25.4 * 16.0).round() / 16.0;
            let feet = (inches / 12.0).floor();
            format!("{}'-{}\"", feet, fmt::inches(inches - feet * 12.0, shop.fraction))
        }
        _ => f.show(shop),
    }
}

/// A report definition, as `reports/<TAG>.json` holds it.
#[derive(Debug, Clone, PartialEq)]
pub struct Report {
    pub tag: String,
    pub title: String,
    pub description: String,
    pub table: String,
    pub columns: Vec<Column>,
    /// Sort keys, each a field, `-field` for descending.
    pub sort: Vec<String>,
    /// Rows alike in these fields are one row.
    pub group_by: Vec<String>,
    /// Only rows whose field has one of these values.
    pub filter: BTreeMap<String, Vec<String>>,
    /// A page (or a block) per value of this field: one material per page, one cabinet per page.
    pub page_by: Option<String>,
    /// letter, legal, 11x17 or 24x36.
    pub paper: String,
    pub outputs: Vec<String>,
}

pub const PAPERS: [&str; 4] = ["letter", "legal", "11x17", "24x36"];

impl Report {
    /// Reads a definition. Errors name the report's tag and the key that is wrong.
    pub fn parse(json: &str) -> Result<Report, String> {
        let v: Value = serde_json::from_str(json).map_err(|e| format!("a report is not valid JSON: {e}"))?;
        let tag = v["tag"].as_str().filter(|t| !t.is_empty()).ok_or("a report needs a tag")?.to_string();
        let bad = |key: &str, what: &str| format!("report {tag}: {key}: {what}");
        let table = v["table"].as_str().unwrap_or_default().to_string();
        if !TABLES.contains(&table.as_str()) {
            return Err(bad("table", &format!("one of {}", TABLES.join(", "))));
        }
        let mut columns = Vec::new();
        for (i, c) in v["columns"].as_array().into_iter().flatten().enumerate() {
            let (field, title) = match c {
                Value::String(f) => (f.clone(), f.to_uppercase()),
                _ => {
                    let f = c["field"].as_str().ok_or(bad(&format!("columns[{i}].field"), "the field to show"))?;
                    (f.to_string(), c["title"].as_str().map_or(f.to_uppercase(), String::from))
                }
            };
            let total = c["total"].as_str().unwrap_or("first").to_string();
            if !["first", "sum", "count", "cabinets"].contains(&total.as_str()) {
                return Err(bad(&format!("columns[{i}].total"), "first, sum, count or cabinets"));
            }
            let format = c["format"].as_str().unwrap_or("").to_string();
            if !["", "decimal", "feet"].contains(&format.as_str()) {
                return Err(bad(&format!("columns[{i}].format"), "decimal or feet"));
            }
            columns.push(Column { field, title, total, format });
        }
        if columns.is_empty() {
            return Err(bad("columns", "at least one column"));
        }
        let strings = |k: &str| -> Vec<String> {
            v[k].as_array().into_iter().flatten().filter_map(|s| s.as_str().map(String::from)).collect()
        };
        let mut filter = BTreeMap::new();
        for (k, vals) in v["filter"].as_object().into_iter().flatten() {
            let list: Vec<String> = match vals {
                Value::Array(a) => a.iter().map(|x| x.as_str().map_or(x.to_string(), String::from)).collect(),
                Value::String(s) => vec![s.clone()],
                other => vec![other.to_string()],
            };
            filter.insert(k.clone(), list);
        }
        let paper = v["paper"].as_str().unwrap_or("letter").to_lowercase();
        if !PAPERS.contains(&paper.as_str()) {
            return Err(bad("paper", "letter, legal, 11x17 or 24x36"));
        }
        let mut outputs = strings("outputs");
        if outputs.is_empty() {
            outputs.push("pdf".into());
        }
        if let Some(o) = outputs.iter().find(|o| !["pdf", "csv", "drawing"].contains(&o.as_str())) {
            return Err(bad("outputs", &format!("`{o}` is not pdf, csv or drawing")));
        }
        Ok(Report {
            title: v["title"].as_str().unwrap_or(&tag).to_string(),
            description: v["description"].as_str().unwrap_or_default().to_string(),
            tag,
            table,
            columns,
            sort: strings("sort"),
            group_by: strings("group_by"),
            filter,
            page_by: v["page_by"].as_str().map(String::from),
            paper,
            outputs,
        })
    }
}

/// A report run: its headings, and its rows in pages (one page with an empty key when the
/// report has no `page_by`).
#[derive(Debug, Clone, PartialEq)]
pub struct Output {
    pub headings: Vec<String>,
    pub pages: Vec<(String, Vec<Vec<String>>)>,
}

/// CV's Cabinet (QTY) list: "1 (2), 3".
pub fn cabinet_list(numbers: &[i64]) -> String {
    let mut counts: BTreeMap<i64, usize> = BTreeMap::new();
    for n in numbers {
        *counts.entry(*n).or_insert(0) += 1;
    }
    (counts.into_iter())
        .map(|(n, c)| if c > 1 { format!("{n} ({c})") } else { n.to_string() })
        .collect::<Vec<_>>()
        .join(", ")
}

/// Runs `r` over `data`. `cabinets` narrows every report to those plan numbers (the Report
/// Center's filter), none meaning all.
pub fn run(r: &Report, data: &Data, shop: &Shop, cabinets: Option<&[i64]>) -> Output {
    let empty = Vec::new();
    let rows = data.tables.get(r.table.as_str()).unwrap_or(&empty);
    let matches = |row: &Row| {
        let by_cab = cabinets.is_none_or(|cs| match row.get("cabinet") {
            Some(Field::Count(n)) => cs.contains(n),
            _ => true,
        });
        by_cab
            && r.filter.iter().all(|(k, vals)| {
                row.get(k).is_some_and(|f| vals.iter().any(|v| v.eq_ignore_ascii_case(&f.show(shop)) || v.eq_ignore_ascii_case(&f.key().1)))
            })
    };
    let mut rows: Vec<&Row> = rows.iter().filter(|row| matches(row)).collect();
    let cmp_key = |row: &Row, k: &str| row.get(k).map(Field::key).unwrap_or((0.0, String::new()));
    rows.sort_by(|a, b| {
        for s in &r.sort {
            let (desc, k) = match s.strip_prefix('-') {
                Some(k) => (true, k),
                None => (false, s.as_str()),
            };
            let (x, y) = (cmp_key(a, k), cmp_key(b, k));
            let o = x.0.total_cmp(&y.0).then_with(|| x.1.cmp(&y.1));
            let o = if desc { o.reverse() } else { o };
            if o.is_ne() {
                return o;
            }
        }
        std::cmp::Ordering::Equal
    });
    // groups, in the order their first row comes
    let mut groups: Vec<(Vec<String>, Vec<&Row>)> = Vec::new();
    for row in rows {
        let key: Vec<String> = match r.group_by.is_empty() {
            true => vec![groups.len().to_string()],
            false => r.group_by.iter().map(|k| row.get(k).map_or(String::new(), |f| f.show(shop))).collect(),
        };
        match groups.iter_mut().find(|(k, _)| *k == key) {
            Some((_, g)) => g.push(row),
            None => groups.push((key, vec![row])),
        }
    }
    let cell = |c: &Column, g: &[&Row]| -> String {
        let vals: Vec<&Field> = g.iter().filter_map(|row| row.get(&c.field)).collect();
        match c.total.as_str() {
            "count" => g.len().to_string(),
            "sum" => match vals.first() {
                Some(Field::Length(_)) => {
                    let mm: f64 = vals.iter().map(|f| if let Field::Length(l) = f { *l } else { 0.0 }).sum();
                    show_as(&Field::Length(mm), &c.format, shop)
                }
                Some(Field::Area(_)) => {
                    area(vals.iter().map(|f| if let Field::Area(a) = f { *a } else { 0.0 }).sum(), shop)
                }
                _ => {
                    let n: i64 = vals.iter().map(|f| if let Field::Count(n) = f { *n } else { 0 }).sum();
                    n.to_string()
                }
            },
            "cabinets" => {
                let ns: Vec<i64> = g.iter().filter_map(|row| match row.get("cabinet") {
                    Some(Field::Count(n)) => Some(*n),
                    _ => None,
                }).collect();
                cabinet_list(&ns)
            }
            _ => vals.first().map_or(String::new(), |f| show_as(f, &c.format, shop)),
        }
    };
    let mut pages: Vec<(String, Vec<Vec<String>>)> = Vec::new();
    for (_, g) in &groups {
        let page = (r.page_by.as_ref())
            .and_then(|k| g[0].get(k))
            .map_or(String::new(), |f| f.show(shop));
        let line: Vec<String> = r.columns.iter().map(|c| cell(c, g)).collect();
        match pages.iter_mut().find(|(p, _)| *p == page) {
            Some((_, lines)) => lines.push(line),
            None => pages.push((page, vec![line])),
        }
    }
    Output { headings: r.columns.iter().map(|c| c.title.clone()).collect(), pages }
}

/// An output as CSV: the headings, then every page's rows (with the page's value first when
/// the report has pages).
pub fn csv(out: &Output, page_by: Option<&str>) -> String {
    let q = |s: &str| match s.contains([',', '"', '\n']) {
        true => format!("\"{}\"", s.replace('"', "\"\"")),
        false => s.to_string(),
    };
    let mut lines = Vec::new();
    let mut head: Vec<String> = out.headings.clone();
    if let Some(p) = page_by {
        head.insert(0, p.to_uppercase());
    }
    lines.push(head.iter().map(|h| q(h)).collect::<Vec<_>>().join(","));
    for (page, rows) in &out.pages {
        for row in rows {
            let mut cells: Vec<String> = row.iter().map(|c| q(c)).collect();
            if page_by.is_some() {
                cells.insert(0, q(page));
            }
            lines.push(cells.join(","));
        }
    }
    lines.join("\n") + "\n"
}

/// The reports Shop Sheets ships, the System reports in CV's terms. A shop's own reports in
/// `reports/` with the same tag take their place.
pub fn system() -> Vec<Report> {
    [
        include_str!("../examples/reports/CL01.json"),
        include_str!("../examples/reports/DF01.json"),
        include_str!("../examples/reports/HW01.json"),
        include_str!("../examples/reports/AS01.json"),
        include_str!("../examples/reports/BS01.json"),
        include_str!("../examples/reports/BS02.json"),
        include_str!("../examples/reports/DC01.json"),
        include_str!("../examples/reports/PS01.json"),
        include_str!("../examples/reports/OPT1.json"),
        include_str!("../examples/reports/OPT2.json"),
        include_str!("../examples/reports/FF01.json"),
        include_str!("../examples/reports/MS01.json"),
        include_str!("../examples/reports/DB01.json"),
        include_str!("../examples/reports/DL01.json"),
        include_str!("../examples/reports/RO01.json"),
        include_str!("../examples/reports/DR01.json"),
    ]
    .iter()
    .map(|t| Report::parse(t).expect("a system report parses"))
    .collect()
}

/// The report list as `json!` for a panel or a reply: tag, title, table, paper, system.
pub fn listing(reports: &[Report], own: &[String]) -> Value {
    json!(reports.iter().map(|r| json!({"tag": r.tag, "title": r.title, "table": r.table,
        "paper": r.paper, "description": r.description, "user": own.contains(&r.tag)})).collect::<Vec<_>>())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plan::tests::kitchen_pub as kitchen;

    fn hardware() -> Vec<String> {
        let m: Value = serde_json::from_str(include_str!("../fixtures/measure.json")).unwrap();
        (m["bodies"].as_array().unwrap().iter())
            .filter_map(|b| b["name"].as_str())
            .filter(|n| n.starts_with("HW "))
            .map(String::from)
            .collect()
    }

    fn data() -> (Data, Shop) {
        let shop = Shop::parse("{}").unwrap();
        let d = Data::build(&kitchen(), &shop, &json!({"project": "1001", "description": "KITCHEN"}), &hardware());
        (d, shop)
    }

    #[test]
    fn builds_the_tables() {
        let (d, _) = data();
        assert_eq!(d.tables.len(), 9);
        assert_eq!(d.tables["assemblies"].len(), 7);
        assert_eq!(d.tables["job"][0]["job"], Field::Text("1001".into()));
        let fronts: Vec<String> = (d.tables["fronts"].iter())
            .filter(|r| r["cabinet_name"] == Field::Text("Return".into()))
            .map(|r| match &r["part"] { Field::Text(t) => t.clone(), _ => String::new() })
            .collect();
        assert_eq!(fronts, ["Door L", "Door R", "Drawer 1 Front"]);
        let boxes = &d.tables["drawer_boxes"];
        assert!(boxes.iter().any(|r| r["cabinet_name"] == Field::Text("Base 2".into()) && r["drawer"] == Field::Text("DRAWER 2".into())));
        let hinges = (d.tables["hardware"].iter())
            .find(|r| r["cabinet_name"] == Field::Text("Return".into()) && r["item"] == Field::Text("HINGE".into()))
            .unwrap();
        assert_eq!(hinges["qty"], Field::Count(4));
    }

    #[test]
    fn groups_a_cut_list_by_size() {
        let (d, shop) = data();
        let r = Report::parse(r#"{"tag": "T", "table": "parts", "group_by": ["thickness", "length", "width"],
            "sort": ["-length", "-width"], "columns": [{"field": "qty", "total": "count"}, "length", "width",
            "thickness", {"field": "cabinet", "title": "CABINETS", "total": "cabinets"}]}"#).unwrap();
        let out = run(&r, &d, &shop, None);
        let rows = &out.pages[0].1;
        assert_eq!(out.headings, ["QTY", "LENGTH", "WIDTH", "THICKNESS", "CABINETS"]);
        assert_eq!(rows[0][1], "84", "{rows:?}"); // the tall cabinet's sides first
        let sides = rows.iter().find(|r| r[1] == "34-1/2" && r[2] == "23-5/8").unwrap();
        assert_eq!(sides[4], "2 (2), 3 (2), 4 (3), 5 (2), 6 (2)", "{sides:?}"); // the sink's bottom is 34-1/2 x 23-5/8 too
        assert_eq!(sides[0], "11");
        // only cabinet 4
        let four = run(&r, &d, &shop, Some(&[4]));
        let only = |r: &Vec<String>| r[4] == "4" || r[4].starts_with("4 (");
        assert!(four.pages[0].1.iter().all(only), "{:?}", four.pages[0].1);
    }

    #[test]
    fn pages_and_filters() {
        let (d, shop) = data();
        let r = Report::parse(r#"{"tag": "H", "table": "hardware", "page_by": "item", "filter": {"item": ["HINGE"]},
            "columns": ["cabinet", "qty"]}"#).unwrap();
        let out = run(&r, &d, &shop, None);
        assert_eq!(out.pages.len(), 1);
        assert_eq!(out.pages[0].0, "HINGE");
        let text = csv(&out, Some("item"));
        assert!(text.starts_with("ITEM,CABINET,QTY\nHINGE,"), "{text}");
    }

    #[test]
    fn refuses_a_broken_report() {
        assert!(Report::parse(r#"{"table": "parts"}"#).unwrap_err().contains("tag"));
        let e = Report::parse(r#"{"tag": "X", "table": "doors", "columns": ["a"]}"#).unwrap_err();
        assert!(e.contains("report X: table"), "{e}");
        let e = Report::parse(r#"{"tag": "X", "table": "parts", "columns": [{"field": "a", "total": "avg"}]}"#).unwrap_err();
        assert!(e.contains("columns[0].total"), "{e}");
        let e = Report::parse(r#"{"tag": "X", "table": "parts", "columns": ["a"], "paper": "a4"}"#).unwrap_err();
        assert!(e.contains("paper"), "{e}");
    }

    #[test]
    fn sorts_stock_and_sizes_drawers() {
        let shop = Shop::parse("{}").unwrap();
        let mut l = kitchen();
        let i = l.cabinets.iter().position(|c| c.name == "Sink").unwrap();
        for (n, _) in l.cabinets[i].bodies.clone() {
            let m = if n.contains("Door") { "Hard Maple" } else { "3/4 Maple Plywood" };
            l.cabinets[i].materials.insert(n, m.into());
        }
        let d = Data::build(&l, &shop, &json!({}), &hardware());
        let get = |tag: &str| system().into_iter().find(|r| r.tag == tag).unwrap();
        let bs = run(&get("BS01"), &d, &shop, None);
        assert_eq!(bs.pages.len(), 1);
        assert_eq!(bs.pages[0].0, "Hard Maple");
        assert!(bs.pages[0].1.iter().all(|r| r[4] == "DOOR"), "{:?}", bs.pages);
        // the material summary adds up each material's area
        let ms = run(&get("MS01"), &d, &shop, None);
        let ply = ms.pages[0].1.iter().find(|r| r[0] == "3/4 MAPLE PLYWOOD").unwrap();
        assert_eq!(ply[1], "PANEL");
        assert!(ply[3].parse::<f64>().unwrap() > 10.0, "{ply:?}");
        // a drawer box's outside size, and the optimizer's decimals
        let dl = run(&get("DL01"), &d, &shop, None);
        assert!(dl.pages[0].1.iter().all(|r| !r[1].is_empty() && !r[2].is_empty() && !r[3].is_empty()), "{:?}", dl.pages);
        let opt = run(&get("OPT1"), &d, &shop, None);
        assert!(opt.pages[0].1.iter().all(|r| r[1].contains('.') && !r[1].contains('-')), "{:?}", opt.pages);
        let mut long = Row::new();
        long.insert("length".into(), Field::Length(25.4 * 30.0));
        assert_eq!(show_as(&long["length"], "feet", &shop), "2'-6\"");
        // every drawer's alike parts are one row
        assert_eq!(cut_name("Base 2", "Base 2 Drawer 3 Left", "Drawer 3 Left"), "DRAWER SIDE");
        assert_eq!(cut_name("Base 2", "Base 2 Drawer 1 Box back", "Drawer 1 Box back"), "DRAWER BOX BACK");
        assert_eq!(cut_name("Base 2", "Base 2 Drawer 1 Front", "Drawer 1 Front"), "DRAWER FRONT");
        let db = run(&get("DB01"), &d, &shop, None);
        let rows: usize = db.pages.iter().map(|(_, p)| p.len()).sum();
        assert!(rows < 12, "{:?}", db.pages);
    }

    #[test]
    fn the_system_reports_run() {
        let (d, shop) = data();
        let all = system();
        assert_eq!(all.len(), 16);
        // the test kitchen has no solid wood, face frames, moldings or rollouts
        let none_here = ["BS01", "BS02", "OPT2", "FF01", "RO01"];
        for r in &all {
            let out = run(r, &d, &shop, None);
            assert_eq!(out.pages.is_empty(), none_here.contains(&r.tag.as_str()), "{}: {:?}", r.tag, out.pages);
        }
        assert_eq!(cabinet_list(&[3, 1, 1, 2]), "1 (2), 2, 3");
        assert_eq!(listing(&all, &["HW01".into()])[2]["user"], true);
    }
}
