//! Job info: fills in the job on the drawing the user started from the shop's template (by
//! hand: SolidCraft 0.64 lets no plugin read a template or image file).

use crate::shop::Shop;
use crate::Run;
use serde_json::{json, Value};

fn text(params: &Value, key: &str) -> String {
    params[key].as_str().unwrap_or_default().trim().to_string()
}

/// The open drawing, else the design's last one (opened), as `drawing.inspect` answers. A failed
/// command ends the run, so it looks before it opens.
pub fn open_drawing(run: &mut Run) -> Result<Value, String> {
    let list = run("drawing.list", json!({}))?;
    let drawings = list["drawings"].as_array().cloned().unwrap_or_default();
    if drawings.iter().any(|d| d["open"] == true) {
        return run("drawing.inspect", json!({}));
    }
    let last = (drawings.last().and_then(|d| d["id"].as_str()))
        .ok_or("this design has no drawing yet: start one from your shop's template first")?
        .to_string();
    run("drawing.open", json!({"drawing": last}))?;
    run("drawing.inspect", json!({}))
}

/// Job info: the job number and area (the drawing's properties, which the title block and the
/// title along the bottom read), the client and contractor blocks, and the sheet number.
pub fn job_info(params: &Value, shop: &Shop, run: &mut Run) -> Result<Value, String> {
    let text = |params: &Value, key: &str| match shop.uppercase {
        true => text(params, key).to_uppercase(),
        false => text(params, key),
    };
    let (job, area) = (text(params, "job"), text(params, "area"));
    if job.is_empty() {
        return Err("job: the job number".into());
    }
    let drawing = open_drawing(run)?;
    run("drawing.properties.set", json!({"values": {"project": job, "description": area}}))?;
    let name = [job.as_str(), area.as_str()].join(" ").trim().to_string();
    run("drawing.set", json!({"name": name}))?;
    // each party block is the placement nearest where the shop's settings put it
    let placed = drawing["placed_symbols"].as_array().cloned().unwrap_or_default();
    let mut filled = Vec::new();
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
        filled.push(p.label.clone());
    }
    let number = text(params, "sheet_number");
    let sheet = &drawing["sheets"][0];
    let mut numbered = false;
    if !number.is_empty() {
        for n in sheet["notes"].as_array().into_iter().flatten().filter_map(Value::as_str) {
            let it = run("drawing.note.inspect", json!({"note": n}))?;
            let at = &it["record"]["at"];
            let (x, y) = (at[0].as_f64().unwrap_or(1e9), at[1].as_f64().unwrap_or(1e9));
            let near = (x - shop.sheet_number_at[0]).hypot(y - shop.sheet_number_at[1]) < 5.0;
            if near && it["record"]["anchor"]["sheet"].is_string() {
                run("drawing.note.edit", json!({"note": n, "set": {"content": number}}))?;
                numbered = true;
                break;
            }
        }
    }
    Ok(json!({"drawing": drawing["id"], "name": name, "sheet": sheet["id"], "parties_filled": filled, "sheet_number": numbered}))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn drawing(client_at: [f64; 2]) -> Value {
        json!({"id": "d", "sheets": [{"id": "s", "notes": ["n1"]}],
               "placed_symbols": [{"id": "far", "at": [0, 0]}, {"id": "near", "at": [client_at[0] + 0.01, client_at[1]]}]})
    }

    #[test]
    fn fills_the_open_drawing() {
        let shop = Shop::parse(include_str!("../examples/arch-d/shop.json")).unwrap();
        let client = shop.parties[0].at;
        let number_at = shop.sheet_number_at;
        let mut seen = Vec::new();
        let mut run = |cmd: &str, args: Value| -> Result<Value, String> {
            seen.push((cmd.to_string(), args.clone()));
            Ok(match cmd {
                "drawing.list" => json!({"drawings": [{"id": "d", "open": true}]}),
                "drawing.inspect" => drawing(client),
                "drawing.note.inspect" => json!({"record": {"at": number_at, "anchor": {"sheet": "s"}}}),
                _ => json!({}),
            })
        };
        let params = json!({"job": "1421-a", "area": "Kitchen", "client_name": "Smith", "sheet_number": "2.0"});
        let out = job_info(&params, &shop, &mut run).unwrap();
        assert_eq!(out["name"], "1421-A KITCHEN");
        assert_eq!(out["parties_filled"], json!(["Client"]));
        assert_eq!(out["sheet_number"], true);
        let edit = seen.iter().find(|(c, _)| c == "drawing.symbol.placed.edit").unwrap();
        assert_eq!(edit.1["placement"], "near");
        assert_eq!(edit.1["set"]["answers"]["Name"], "SMITH");
        assert!(!seen.iter().any(|(c, _)| c == "drawing.create" || c == "drawing.image.add"));
    }

    #[test]
    fn opens_the_last_drawing_when_none_is_open() {
        let mut seen = Vec::new();
        let mut run = |cmd: &str, args: Value| -> Result<Value, String> {
            seen.push((cmd.to_string(), args.clone()));
            Ok(match cmd {
                "drawing.list" => json!({"drawings": [{"id": "a", "open": false}, {"id": "b", "open": false}]}),
                _ => json!({"id": "b"}),
            })
        };
        open_drawing(&mut run).unwrap();
        assert_eq!(seen[1], ("drawing.open".to_string(), json!({"drawing": "b"})));
    }

    #[test]
    fn needs_a_job_and_a_drawing() {
        let shop = Shop::parse("{}").unwrap();
        let mut run = |_: &str, _: Value| -> Result<Value, String> { Ok(json!({"drawings": []})) };
        assert!(job_info(&json!({}), &shop, &mut run).is_err());
        let e = job_info(&json!({"job": "1"}), &shop, &mut run).unwrap_err();
        assert!(e.contains("template"), "{e}");
    }
}
