# Assembly sheet rules

The rules Shop Sheets' assembly sheets follow, and which of them it does not do yet.

## The sheet

| Rule | Done |
| --- | --- |
| One sheet for each different assembly. Matching cabinets share one, with their count as QTY. A different size, finished end, material, door layout or hardware makes a different assembly. | Yes |
| The toe kick is an assembly and gets its own sheet. | Yes, one per base run (TK1, TK2) |
| 8.5 x 11, portrait, one page per assembly. | Yes (`assembly.paper`) |
| Order on the page: header, views, parts list, hardware, notes. | Yes |
| Margins of at least 0.4 in. A full sheet shrinks its views, never its text. | Yes |
| Smallest text 3/32 in, measured on a capital. | Yes |

## Header

| Rule | Done |
| --- | --- |
| Left: the assembly mark, large, with a one-line description under it. | Yes: the plan numbers, or TK1 |
| Right: job name, overall size, QTY, sheet number of total. | Yes, plus wall and scale. No date yet. |
| The same mark on the model, labels, nest sheets and assembly sheet. | The marks match the plan. Labels and nest sheets come from Layflat Nest. |

## Views

| Rule | Done |
| --- | --- |
| Keep the diagram simple. | Yes |
| Cabinets: exploded view, front, side section. | Axo (not exploded) with width, depth and height, and the front. Sections are on the Sections sheets. |
| Toe kicks: exploded and top view, front at the bottom. | Axo and top view of the kick alone |
| Balloons with item numbers on the exploded view. | Not yet |
| Dimension lines end in tick marks. | Not yet: needs a SolidCraft with sheet line ends |
| Section views never smaller than 1-1/2 in = 1 ft. | Yes, on the Sections sheets (more sheets when they don't fit) |

## Parts list

One row per different part, case parts first and fronts last.

| Column | Done |
| --- | --- |
| Item | Yes |
| Qty in one assembly | Yes |
| Part, with left or right where it matters | Yes |
| Material: thickness and full name | Yes, from the model's materials |
| Size along the grain x across x thickness | Longest x next x thickness, because the model has no grain yet |
| Label no. and CNC sheet | Not here: Layflat Nest has them |

## Hardware and notes

| Rule | Done |
| --- | --- |
| Hardware table with quantity and item, counted from the model. | Yes, from Woodwork's hardware bodies |
| If the model has no fasteners, say so. Don't guess. | Yes |
| Notes only for what the views and tables can't show, five at most. | Yes |
