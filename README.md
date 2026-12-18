# Shop Sheets

Shop drawing sheets for [SolidCraft](https://solidcraft.io), on your own title block. Model the cabinets with the [Woodwork](https://github.com/TomasDJo/solidcraft-woodwork) plugin, start a drawing from your template, and Shop Sheets fills it in: the job information, a numbered plan with run dimensions, a cabinet schedule, wall elevations, cabinet sections, and assembly sheets.

![A 24 x 36 sheet filled in by Shop Sheets](docs/sheet.png)

*A sample kitchen on the example Arch D (24 x 36 in) title block. The two commands below filled in or drew everything on it except the title block itself.*

## What it does

Shop Sheets adds five commands under **Plugins › Shop Sheets**, each with its own icon. On the ribbon they share one **Shop sheets** dropdown in the Plugins group. A command you pin keeps its own button.

### Job info

It fills in the open drawing:

- the job number and area, which the title block and the title along the bottom read;
- the client and contractor blocks (name, street, city);
- the sheet number.

By default it writes what you type in capitals.

![The title block's job cells after Job info](docs/title-block.png)

### Plan + schedule

It draws a top view of the Woodwork cabinets on the open drawing:

- **Numbers** each cabinet wall by wall, with uppers in brackets, and names it (TALL, BASE, DWR STACK 3, CORNER L...).
- **Dimensions** each run with chain and overall dimensions.
- **Writes the schedule:** number, name, W x H x D, and doors, drawers and shelves.

![The plan and cabinet schedule](docs/plan-schedule.png)

It works in inches with fractions to 1/16, as a US cabinet shop draws, or in mm.

### Elevations

A front view of each wall's cabinets, bases and uppers together, on a sheet of their own (**2.0 ELEVATIONS**) after the drawing's last sheet. Each has:

- the cabinets' plan numbers on their fronts;
- the base run's widths below it and the upper run's above, each a chain and an overall;
- the heights on its right: the base, the gap to the uppers, and the uppers;
- its name and scale under it ("BACK WALL ELEVATION").

They are drawn at the shop's elevation scale (3/4" = 1'-0" by default), or a smaller one if the walls don't fit on the sheet. A run that starts at a corner cabinet shows the corner too, so its first width reads from the corner's far side, as on the plan. An opening between cabinets (a range, a dishwasher) is a width of its own, on the elevations and the plan. To draw them again, delete the sheet first.

![Wall elevations](docs/elevations.png)

### Sections

Cabinet sections, cut through the walls, on a sheet of their own (**3.0 SECTIONS**) after the drawing's last sheet:

- **Key elevations** along the top: each wall's front view with a lettered section line (A, B, C...) through each cabinet that is cut.
- **The sections** in rows below, each lettered to match (A-A), the boards it cuts hatched, with the cabinets' plan numbers and the scale under it ("CAB 4, (7)").

Each cut stands a little in from the cabinet's left end, so it passes through a door rather than the gap between a pair, and looks to the right: the section shows the cabinet's side profile (plinth, bottom, shelves, drawer boxes, back). A cut through a base also cuts the upper hung above it, so the section shows the whole wall height. The rest of the wall is left out of each section.

Choose which cabinets to cut:

- **Each kind** (the default): one section of each different cabinet. Two cabinets of the same name, size and contents share one.
- **Selected**: the cabinets selected in the model (Ctrl for several).
- **All**: every cabinet.

Corner cabinets get no section. The sections are drawn at the shop's section scale (1-1/2" = 1'-0" by default) and never smaller than `sections.smallest` (also 1-1/2" = 1'-0"). When they don't fit one sheet, the rest go on more sheets (`3.0 SECTIONS 2`, ...), each with the key elevations of its own walls. The key elevations are drawn at the elevation scale or smaller. To draw them again, delete the sheets first.

![Cabinet sections](docs/sections.png)

### Assembly sheets

One letter-size (8.5 x 11, portrait) sheet for each different assembly, for the people who build it, laid out to the rules in [docs/assembly-sheet-rules.md](docs/assembly-sheet-rules.md). Choose **Selected** (the cabinets selected in the model, Ctrl for several) or **All**.

- **One sheet per assembly.** Cabinets that match (same name, size, contents, parts, materials and hardware) share a sheet. Its mark is their plan numbers (`1, 4, 6`) and QTY is how many there are in the job, even when only one is selected. A different finished end or material makes a different assembly.
- **Toe kicks.** Each base run's toe kick (its cabinets' plinth or kick boards) gets its own sheet, `TK1`, `TK2`, with its parts, an axo and a top view of the kick alone. A cabinet's sheet leaves its kick out of the parts list and points to the TK sheet.
- **Top to bottom:** the header (mark and one-line description on the left; job, size, `QTY 3    ASSEMBLY SHEET 2 OF 9`, wall and scale on the right), the views (an axo with width, depth and height, and the front), the parts list, the hardware, and notes.
- **Parts list:** item, qty, part, material, size. Material is the thickness and the full material name from the model (`3/4 MAHOGANY`; a name that already starts with its thickness is kept as it is). A part with no material says so. Case parts come first, drawer boxes next, fronts last. Two rows of the same part in different materials say LEFT or RIGHT.
- **Hardware:** counted from Woodwork's hardware bodies. If the model has none, the sheet says so.
- **Text** is never smaller than 3/32 in. A full sheet gets smaller views, not smaller text.

![A cabinet's assembly sheet](docs/assembly-sheet.png)

![A toe kick's assembly sheet](docs/toe-kick-sheet.png)

Not done yet, from the rules: exploded views with balloons, a side section on the sheet (use **Sections**), label and CNC sheet numbers (those live in Layflat Nest), sizes along the grain (no grain in the model yet), and tick marks on dimensions (needs a newer SolidCraft).

The first sheet is used if nothing is on it yet; the others are added after the last sheet. Each is set to letter portrait with no title block. Set `assembly.paper` to `"drawing"` to keep the drawing's own paper and title block instead. Running it again adds only the assemblies that have no sheet yet.

**Title block:** a new sheet takes the title block of the sheet before it when the title block is a SolidCraft title block. A title block imported as lines (an SVG) stays on the first sheet only.

**Part sizes** are read from each part's box, so a shaped part shows its overall size. Cut sizes, grain and banding come once Woodwork can give its cut list as rows.

The plan above is drawn from this model:

![The sample kitchen in SolidCraft](docs/kitchen-model.png)

**Why you start the drawing yourself:** SolidCraft 0.64 lets no plugin read a drawing template or an image file. So you start each drawing from your template by hand (and place your logo), and Shop Sheets fills it in.

### Reports

Report groups as Cabinet Vision's Report Center has them. Pick a group and **Reports** prints every report in it: each report goes on letter sheets of its own at the end of the drawing (no title block, print or save them as PDF from there), and a report with a CSV output is also written to your shop folder's `exports/`. *Only this report* takes one tag (`PS01`) to print it alone, and *Cabinets: Selected* narrows every report to the cabinets selected.

| Group | Reports |
| --- | --- |
| Board Stock | BS01 board stock cut list, BS02 molding report |
| Panel Stock | DC01 door cut list, OPT1 export to optimizer (CSV only), PS01 panel stock cut list |
| Hardware | HW01 hardware, MS01 material summary |
| Frame | OPT2 export to optimizer (CSV only), FF01 face frame cut list |
| Drawer | DB01 drawer cut list, DL01 drawer list, RO01 rollout list |
| Door | DF01 doors and drawer fronts, DR01 door list |
| Assembly | AS01 assembly list, CL01 cut list by thickness |

**Board or panel stock** goes by each part's material in the model: a name with ply, MDF, melamine, particle, TFL, LPL, HPL, laminate, hardboard or veneer core in it is panel stock, any other named material is board stock (solid wood), and a part with no material is panel stock. **Face frames** are parts named Stile, Mullion or Face Frame; **moldings** are Crown, Molding, Scribe, Shoe, Cove and Light Rail. The optimizer CSVs give sizes as decimals.

Your own reports and groups go in `shop.json` and the shop folder (see `examples/reports/` for every report's definition):

```json
"reports": {
  "panel_materials": ["Maple Veneer"],
  "board_materials": ["Poplar"],
  "groups": [
    {"name": "Door", "reports": ["DF01", "DR01", "VND1"]},
    {"name": "Vendor orders", "reports": ["VND1"]}
  ],
  "csv_folder": "exports"
}
```

A group of the same name as one of the plugin's takes its place; a new one is added after them: type its name in *Only this report*, since the dialog's list holds the plugin's groups. A tag that is not one of the plugin's is read from `reports/<TAG>.json` in your shop folder: copy one of the examples, give it your own tag, and change its title, columns, filter, sort and paper. That is how a door or drawer vendor's order form is made.

A report sheet already in the drawing is left alone, so to print a report again after the model changed, delete its sheets first. Reports writes CSVs, so the shop folder needs write access: SolidCraft asks again when you update.

## Your shop folder

The first time you install Shop Sheets, it asks for one folder, its **shop** folder. That folder holds your shop's own files, and the plugin reads nothing outside it. It writes nothing to it either.

| File | What it is |
|---|---|
| `shop.json` | Where things go on your sheet, the units, and the words the plan uses. Each key is optional. |
| `titleblock.svg` | Your title block as an SVG (optional): what you import when you make your drawing template. |
| `logo.png` | Your logo (optional), to place on each new drawing. |

To start, copy `examples/arch-d/` into your shop folder. It is a 24 x 36 in (Arch D) sheet with a title strip down the right edge. To use your own sheet, replace `titleblock.svg` and `logo.png`, then set the positions in `shop.json` to match.

### Your drawing template

Make the template once, by hand in SolidCraft:

1. Import your title block SVG (**Import Drawing Template**).
2. Add your client and contractor blocks as a symbol with the prompts Name, Street and City, placed where `shop.json`'s `parties` say.
3. Add a note for the sheet number at `sheet_number.at_mm`.
4. Add the title along the bottom: a note made of the fields `properties.project` and `properties.description`.
5. Save it with **Save as Drawing Template**.

`tools/make_titleblock.py` shows how to turn a title block into an SVG with single-stroke lettering. SolidCraft's importer skips turned text and ignores alignment.

### shop.json

Positions are in mm from the sheet's lower-left corner.

| Key | Default | What it does |
|---|---|---|
| `titleblock` | `titleblock.svg` | Your title block's file. |
| `units`, `fraction` | `in`, `16` | `in` writes fractions to 1/`fraction`; `mm` writes whole mm. |
| `uppercase` | `true` | Job info writes what you type in capitals. |
| `first_sheet` | `1.0 PLAN` | The first sheet's name. |
| `logo` | none | `{"file", "rect_mm": [x0, y0, x1, y1]}`. |
| `sheet_number` | `{"at_mm": [875.19, 21.17], "cap_mm": 9, "text": "1.0"}` | Where the sheet number goes, and the number a new drawing starts with. |
| `title` | `{"at_mm": [436.44, 13.93], "cap_mm": 7}` | Where the title goes ("JOB NO AREA", centred). Set it to `null` for no title. |
| `parties` | none | `[{"label": "Client", "at_mm", "angle": 90}, ...]`: the name/street/city blocks. |
| `plan` | `{"scale": "1:12", "at_mm": [300, 380], "schedule_at_mm": [560, 470]}` | The plan's scale and where it goes, and where the schedule goes. |
| `codes` | see `examples/arch-d/shop.json` | The words for base, tall, upper, drawer stack, door/drawer and corner cabinets, and the height (in inches) from which a cabinet counts as tall. |
| `elevations` | `{"sheet": "2.0 ELEVATIONS", "scale": "1:16"}` | The elevations' sheet name and the largest scale they're drawn at. |
| `sections` | `{"sheet": "3.0 SECTIONS", "scale": "1:8", "smallest": "1:8"}` | The sections' sheet name, the largest scale they're drawn at, and the smallest they may be drawn at before they go on more sheets. |
| `assembly` | `{"paper": "letter", "margin_mm": 12, "cap_mm": 2.5, "header_cap_mm": 7}` | Assembly sheets: `letter` (8.5 x 11 portrait, no title block) or `drawing` (keep the drawing's paper), the margin (at least 0.4 in), the text height (at least 3/32 in) and the mark's height. |

## Using it

1. Install the plugin, and pick your shop folder when SolidCraft asks for it.
2. Model the kitchen with Woodwork.
3. Start a drawing from your template, and place your logo.
4. Run **Plugins › Shop Sheets › Job info**: job number, area, client, contractor.
5. Run **Plan + schedule**. It draws on the open drawing, or on the design's last drawing if none is open.
6. Run **Elevations** for the walls, on a sheet of their own.
7. Run **Sections** for cabinet sections, on a sheet of their own.
8. For assembly sheets, start another drawing, select the cabinets you want (or choose All in the form), and run **Assembly sheets**. Each sheet is made letter size.

How the plan sorts cabinets into runs:

- **Walls:** cabinets that face the same way, with their backs within 150 mm of each other, form one run. A run is named for the wall it stands against, with the plan's back wall at the top.
- **Corner cabinets:** a corner cabinet joins the run of the cabinet it was placed against.
- **Corner dimensions:** the next run's dimensions start at the far side of the corner cabinet, so they include its leg.

The live preview in Job info's and Plan's forms uses the example settings, because SolidCraft gives a preview no access to your shop folder. The real run uses yours. Elevations, Sections and Assembly sheets have no preview: they make sheets.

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
5. Writes `dist\shop-sheets-<version>.zip` with the manifest, the component and `icons/`. It writes the zip entry by entry, because Windows PowerShell's `Compress-Archive` puts backslashes in the paths and SolidCraft refuses the zip.

To install it, open **Preferences › Plugins › Install plugin…** and pick the zip.

The icons in `icons/` are 64 x 64 SVGs named by `x-solidcraft-icon` in `package/plugin.json`. SolidCraft takes only absolute `M L C Q A Z` paths and its own icon colours, and leaves out an icon that breaks a rule without a message. The dropdown is `runtime.ribbon_groups` in the same file.

The pictures in `docs/` come from `package/tests/kitchen.sc` with the example title block.

## Licence

MIT. See `LICENSE`.
