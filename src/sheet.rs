//! Set up title block, and New sheet.

use crate::shop::{placeholders, Shop};
use crate::Run;
use serde_json::{json, Value};

/// The party block every template carries: three lines a placement answers.
pub const PARTY_SYMBOL: &str = "Shop Sheets party block";

fn party_symbol(shop: &Shop) -> Value {
    let line = |i: usize, key: &str| {
        json!({"text": {"at": [0.0, shop.party_lines[i]], "cap_mm": shop.party_caps[i], "align": "centre",
                        "content": [{"field": {"source": "prompt", "key": key}}]}})
    };
    json!([line(0, "Name"), line(1, "Street"), line(2, "City")])
}

/// Set up title block: imports the shop's SVG title block, adds what each sheet needs (the
/// party blocks, the sheet number, the title along the bottom from Job No. and Area) and saves
/// it all as the shop's drawing template.
pub fn setup(shop: &Shop, run: &mut Run) -> Result<Value, String> {
    let imported = run("drawing.template.import", json!({
        "file": format!("grant:{}/{}", crate::shop::GRANT, shop.titleblock),
        "path": shop.imported_path(),
    }))?;
    let create = json!({"name": "Shop Sheets setup", "template": shop.imported_path(),
                        "first_sheet_name": shop.first_sheet, "units": shop.units, "reply": "short"});
    let drawing = run("drawing.create", create)?;
    let id = drawing["id"].as_str().ok_or("drawing.create gave no id")?.to_string();
    let sheet = drawing["sheets"][0]["id"].as_str().ok_or("the new drawing has no sheet")?.to_string();
    if shop.units == "in" {
        run("drawing.set", json!({"length_format": "fractional_inch", "fraction_denominator": shop.fraction}))?;
    }
    if !shop.parties.is_empty() {
        let symbol = run("drawing.symbol.define", json!({"name": PARTY_SYMBOL, "pieces": party_symbol(shop)}))?;
        let symbol = symbol["symbol"].as_str().ok_or("drawing.symbol.define gave no id")?.to_string();
        for p in &shop.parties {
            let answers: serde_json::Map<String, Value> =
                placeholders(&p.label).into_iter().map(|(k, v)| (k, Value::String(v))).collect();
            run("drawing.symbol.place", json!({"symbol": symbol, "anchor": {"sheet": sheet},
                "at": p.at, "angle": p.angle, "answers": answers}))?;
        }
    }
    run("drawing.note.add", json!({"anchor": {"sheet": sheet}, "at": shop.sheet_number_at, "align": "centre",
        "cap_mm": shop.sheet_number_cap, "content": shop.sheet_number}))?;
    if let Some(at) = shop.title_at {
        run("drawing.note.add", json!({"anchor": {"sheet": sheet}, "at": at, "align": "centre", "cap_mm": shop.title_cap,
            "content": [{"field": {"source": "drawing", "key": "properties.project"}}, {"text": " "},
                        {"field": {"source": "drawing", "key": "properties.description"}}]}))?;
    }
    run("drawing.properties.set", json!({"values": {"project": "JOB NO", "description": "AREA"}}))?;
    let saved = run("drawing.template.save", json!({"path": shop.template_path()}))?;
    run("drawing.delete", json!({"drawing": id}))?;
    Ok(json!({"template": saved["path"], "parties": shop.parties.len(), "fields": imported["fields"]}))
}

fn text(params: &Value, key: &str) -> String {
    params[key].as_str().unwrap_or_default().trim().to_string()
}

/// New sheet: a drawing of this design from the shop's template, its job, area, client and
/// contractor filled in, and the logo.
pub fn new_sheet(params: &Value, shop: &Shop, run: &mut Run) -> Result<Value, String> {
    let (job, area) = (text(params, "job"), text(params, "area"));
    if job.is_empty() {
        return Err("job: the job number".into());
    }
    let name = [job.as_str(), area.as_str()].join(" ").trim().to_string();
    let drawing = run("drawing.create", json!({"name": name, "template": shop.template_path(), "reply": "full"}))
        .map_err(|e| format!("{e} (run Set up title block once before New sheet)"))?;
    let sheet = drawing["sheets"][0]["id"].as_str().ok_or("the new drawing has no sheet")?.to_string();
    run("drawing.properties.set", json!({"values": {"project": job, "description": area}}))?;
    // each party block is the placement nearest where the shop's settings put it
    let placed = drawing["placed_symbols"].as_array().cloned().unwrap_or_default();
    let mut filled = 0;
    for p in &shop.parties {
        let key = p.label.to_lowercase();
        let answers = json!({
            "Name": text(params, &format!("{key}_name")),
            "Street": text(params, &format!("{key}_street")),
            "City": text(params, &format!("{key}_city")),
        });
        if answers.as_object().unwrap().values().all(|v| v == "") {
            continue;
        }
        let dist = |s: &Value| {
            let (x, y) = (s["at"][0].as_f64().unwrap_or(1e9), s["at"][1].as_f64().unwrap_or(1e9));
            (x - p.at[0]).hypot(y - p.at[1])
        };
        let Some(s) = placed.iter().min_by(|a, b| dist(a).total_cmp(&dist(b))) else { continue };
        if dist(s) > 5.0 {
            continue;
        }
        let id = s["id"].as_str().unwrap_or_default();
        run("drawing.symbol.placed.edit", json!({"placement": id, "set": {"answers": answers}}))?;
        filled += 1;
    }
    if let Some((file, rect)) = &shop.logo {
        run("drawing.image.add", json!({"sheet": sheet, "file": format!("grant:{}/{file}", crate::shop::GRANT), "rect_mm": rect}))?;
    }
    let number = text(params, "sheet_number");
    if !number.is_empty() && number != shop.sheet_number {
        let notes = drawing["sheets"][0]["notes"].as_array().cloned().unwrap_or_default();
        for n in notes.iter().filter_map(Value::as_str) {
            let it = run("drawing.note.inspect", json!({"note": n}))?;
            if it["text"] == shop.sheet_number.as_str() {
                run("drawing.note.edit", json!({"note": n, "set": {"content": number}}))?;
                break;
            }
        }
    }
    Ok(json!({"drawing": drawing["id"], "name": name, "sheet": sheet, "parties_filled": filled}))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(replies: Vec<(&'static str, Value)>) -> (Vec<(String, Value)>, impl FnMut(&str, Value) -> Result<Value, String>) {
        let log = Vec::new();
        let mut replies = replies.into_iter();
        let run = move |cmd: &str, args: Value| {
            let _ = &args;
            match replies.next() {
                Some((c, r)) if c == cmd => Ok(r),
                other => Err(format!("{cmd} ran, the test expected {other:?}")),
            }
        };
        (log, run)
    }

    #[test]
    fn setup_runs_in_order() {
        let shop = Shop::parse(include_str!("../examples/arch-d/shop.json")).unwrap();
        let (_, mut run) = record(vec![
            ("drawing.template.import", json!({"sheet": {"standard": "arch_d"}, "fields": []})),
            ("drawing.create", json!({"id": "d1", "sheets": [{"id": "s1"}]})),
            ("drawing.set", json!({})),
            ("drawing.symbol.define", json!({"symbol": "sym"})),
            ("drawing.symbol.place", json!({})),
            ("drawing.symbol.place", json!({})),
            ("drawing.note.add", json!({})),
            ("drawing.note.add", json!({})),
            ("drawing.properties.set", json!({})),
            ("drawing.template.save", json!({"path": "C:/shop/shop-sheets.scdwgt"})),
            ("drawing.delete", json!({})),
        ]);
        let out = setup(&shop, &mut run).unwrap();
        assert_eq!(out["parties"], 2);
    }

    #[test]
    fn new_sheet_fills_the_nearest_party() {
        let shop = Shop::parse(include_str!("../examples/arch-d/shop.json")).unwrap();
        let client = shop.parties[0].at;
        let mut seen = Vec::new();
        let mut run = |cmd: &str, args: Value| -> Result<Value, String> {
            seen.push((cmd.to_string(), args.clone()));
            Ok(match cmd {
                "drawing.create" => json!({"id": "d", "sheets": [{"id": "s", "notes": []}],
                    "placed_symbols": [{"id": "far", "at": [0, 0]}, {"id": "near", "at": [client[0] + 0.01, client[1]]}]}),
                _ => json!({}),
            })
        };
        let params = json!({"job": "1421-A", "area": "KITCHEN", "client_name": "SMITH"});
        let out = new_sheet(&params, &shop, &mut run).unwrap();
        assert_eq!(out["name"], "1421-A KITCHEN");
        let edit = seen.iter().find(|(c, _)| c == "drawing.symbol.placed.edit").unwrap();
        assert_eq!(edit.1["placement"], "near");
        assert_eq!(edit.1["set"]["answers"]["Name"], "SMITH");
        assert!(seen.iter().any(|(c, a)| c == "drawing.image.add" && a["file"] == "grant:shop/logo.png"));
    }

    #[test]
    fn new_sheet_needs_a_job() {
        let shop = Shop::parse("{}").unwrap();
        let mut run = |_: &str, _: Value| -> Result<Value, String> { Ok(json!({})) };
        assert!(new_sheet(&json!({}), &shop, &mut run).is_err());
    }
}
