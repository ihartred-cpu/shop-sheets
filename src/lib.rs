//! Shop Sheets: shop drawing sheets for SolidCraft on your own title block. The modules are plain
//! Rust that turn the dialog's values into app commands, so `cargo test` covers them; only
//! `guest` touches the wasm bindings.

pub mod fmt;
pub mod plan;
pub mod sheet;
pub mod shop;

use serde_json::Value;

/// Runs one app command (or `_read_shop`, the shop folder's `shop.json`) and returns its reply.
pub type Run<'a> = dyn FnMut(&str, Value) -> Result<Value, String> + 'a;

/// The shop's settings, read through the guest.
pub fn shop(run: &mut Run) -> Result<shop::Shop, String> {
    let reply = run("_read_shop", Value::Null).map_err(|e| {
        format!("could not read {} in your shop folder ({e}): copy one from the plugin's examples/ folder", shop::FILE)
    })?;
    shop::Shop::parse(reply.as_str().unwrap_or("{}"))
}

/// One entry of the manifest, by name.
pub fn execute(entry: &str, params: &Value, run: &mut Run) -> Result<Value, String> {
    let shop = shop(run)?;
    match entry {
        "setup" => sheet::setup(&shop, run),
        "new_sheet" => sheet::new_sheet(params, &shop, run),
        "plan" => plan::plan(params, &shop, run),
        other => Err(format!("no entry `{other}`")),
    }
}

#[cfg(target_arch = "wasm32")]
mod guest {
    wit_bindgen::generate!({ path: "wit", world: "shop-sheets" });

    use craft::plugin::types::{FieldFailure, PluginError};

    struct ShopSheets;

    fn invalid(reason: String) -> PluginError {
        PluginError::InvalidInput(FieldFailure { field: "params".into(), reason })
    }

    fn run(command: &str, args: serde_json::Value) -> Result<serde_json::Value, String> {
        if command == "_read_shop" {
            let bytes = craft::plugin::files::read_file(crate::shop::GRANT, crate::shop::FILE)
                .map_err(|e| format!("{e:?}"))?;
            let text = String::from_utf8(bytes).map_err(|_| "shop.json is not UTF-8".to_string())?;
            return Ok(serde_json::Value::String(text));
        }
        let reply = craft::plugin::commands::run(command, &args.to_string()).map_err(|e| match e {
            PluginError::CommandFailed(f) => format!("{}: {}", f.command, f.reason),
            other => format!("{command}: {other:?}"),
        })?;
        serde_json::from_str(&reply).map_err(|e| format!("{command}: bad reply: {e}"))
    }

    impl exports::craft::plugin::entry::Guest for ShopSheets {
        fn execute(entry: String, params: String) -> Result<String, PluginError> {
            let params = serde_json::from_str(&params).map_err(|e| invalid(e.to_string()))?;
            let result = crate::execute(&entry, &params, &mut run).map_err(invalid)?;
            Ok(result.to_string())
        }
    }

    export!(ShopSheets);
}
