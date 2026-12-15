# Shop Sheets

Shop drawing sheets for [SolidCraft](https://solidcraft.io) on your own title block. Shop Sheets has three functions:

- **Set up title block**: turns your shop's title block (an SVG) into a SolidCraft drawing template. The template carries client and contractor panels, the sheet number, and a title along the bottom made from the job number and area.
- **New sheet**: starts a drawing of the open design from that template. It fills in the job number, area, client and contractor, and places your logo.
- **Plan + schedule**: draws a top view of the cabinets made with the [Woodwork](https://github.com/TomasDJo/solidcraft-woodwork) plugin. It numbers them wall by wall (uppers in brackets) and names each one (TALL, BASE, DWR STACK 3, CORNER L...). It adds chain and overall dimensions along each run, and writes the cabinet schedule (number, name, W x H x D, doors, drawers, shelves).

It works in inches with fractions to 1/16, as a US cabinet shop draws, or in mm.

## Your shop folder

The first time you install Shop Sheets, it asks for one folder, its **shop** folder. That folder holds your shop's own files, and the plugin reads and writes nothing outside it:

| File | What it is |
|---|---|
| `shop.json` | Where things go on your sheet, the units, and the words the plan uses. Each key is optional. |
| `titleblock.svg` | Your title block: line work, with labels drawn as lines or set as horizontal text. |
| `logo.png` | Your logo, as it should stand in its panel. |
| `shop-sheets.scdwgt` | The template that Set up title block writes. |

To start, copy `examples/arch-d/` into your shop folder. It is a 24 x 36 in (Arch D) sheet with a title strip down the right edge. To use your own sheet, replace `titleblock.svg` and `logo.png`, then set the positions in `shop.json` to match.

### Drawing your title block

`drawing.template.import` brings in the SVG's line work and its horizontal text. It has these limits:

- **Turned text is skipped.** Draw turned text as line work instead. `tools/make_titleblock.py` shows how to do that with a single-stroke font.
- **Text is always left-aligned.** Alignment set in the SVG is ignored.
- **Job fields:** to have a text follow the job, mark it with `data-field`. Use `project` for the job number, `description` for the area, `date_of_issue` for the date, and `created_by` for the drafter.

### shop.json

Positions are in mm from the sheet's lower-left corner.

| Key | Default | What it does |
|---|---|---|
| `titleblock` | `titleblock.svg` | Your title block's file. |
| `template` | `shop-sheets.scdwgt` | The template file Set up title block writes. |
| `units`, `fraction` | `in`, `16` | `in` writes fractions to 1/`fraction`; `mm` writes whole mm. |
| `first_sheet` | `1.0 PLAN` | The first sheet's name. |
| `logo` | none | `{"file", "rect_mm": [x0, y0, x1, y1]}`. |
| `sheet_number` | `{"at_mm": [875.19, 21.17], "cap_mm": 9, "text": "1.0"}` | Where the sheet number goes, and the number a new drawing starts with. |
| `title` | `{"at_mm": [436.44, 13.93], "cap_mm": 7}` | Where the title goes ("JOB NO AREA", centred). Set it to `null` for no title. |
| `parties` | none | `[{"label": "Client", "at_mm", "angle": 90}, ...]`: the name/street/city blocks. |
| `plan` | `{"scale": "1:12", "at_mm": [300, 380], "schedule_at_mm": [560, 470]}` | The plan's scale and where it goes, and where the schedule goes. |
| `codes` | see `examples/arch-d/shop.json` | The words for base, tall, upper, drawer stack, door/drawer and corner cabinets, and the height (in inches) from which a cabinet counts as tall. |

## Using it

1. Install the plugin, and pick your shop folder when SolidCraft asks for it.
2. Run **Plugins › Shop Sheets › Set up title block** once. Run it again whenever you change your title block or `shop.json`.
3. Model the kitchen with Woodwork.
4. Run **New sheet** and fill in the job number, area, client and contractor.
5. Run **Plan + schedule**. It draws on the open drawing, or on the design's last drawing if none is open.

How the plan sorts cabinets into runs:

- **Walls:** cabinets that face the same way, with their backs within 150 mm of each other, form one run. A run is named for the wall it stands against, with the plan's back wall at the top.
- **Corner cabinets:** a corner cabinet joins the run of the cabinet it was placed against.
- **Corner dimensions:** the next run's dimensions start at the far side of the corner cabinet, so they include its leg.

## Building

You need:

- Rust, with `rustup target add wasm32-unknown-unknown`
- `cargo install wasm-tools`
- SolidCraft 0.64 or later (for `solidcraft-cli`)

```powershell
.\build.ps1
```

The script does these steps:

1. Runs the unit tests (`cargo test`).
2. Builds the component and assembles `dist\shop-sheets\`.
3. Runs `solidcraft-cli plugin check`.
4. Runs `solidcraft-cli plugin test` on the cases in `package/tests`.
5. Writes `dist\shop-sheets-<version>.zip`.

To install it, open **Preferences › Plugins › Install plugin…** and pick the zip.

## Licence

MIT. See `LICENSE`.
