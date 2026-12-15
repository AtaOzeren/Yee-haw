# Yee-haw design

Yee-haw looks like the American frontier: desert sand, worn leather, canyon rock and the
sunset. Warm, earthy and high in contrast. Every screen, icon and piece of artwork uses the
palette below and nothing else.

## Palette

The colors live as CSS variables in [`app/src/app.css`](../app/src/app.css). Use the variable,
not the hex value. A new color is added to this table and to `app.css` before it is used.

### Desert sand: paper and light text

| Variable | Hex | Use |
| --- | --- | --- |
| `--parchment` | `#F4E9D8` | Poster paper, light text on leather |
| `--sand` | `#E3CFA8` | Dusty sand: footer text, the poster's shaded edge, dust |
| `--dune` | `#C9A777` | Scorched poster edges |

### Worn leather: frames and ink

| Variable | Hex | Use |
| --- | --- | --- |
| `--leather-deep` | `#1A110C` | Deepest shadow |
| `--leather` | `#2B1B12` | Title bar, footer, menus; ink on paper (`--ink`) |
| `--leather-light` | `#3D2618` | Top of the title bar and footer gradients |
| `--saddle` | `#6B3E26` | Saddle brown: borders, the reward line |
| `--ink-faded` | `#6F5340` | Secondary text on paper |

### Canyon rock: the board

| Variable | Hex | Use |
| --- | --- | --- |
| `--canyon-shadow` | `#2A1A14` | Board, top |
| `--canyon-wall` | `#38211A` | Board, middle |
| `--canyon-red` | `#5A2A1C` | Board, bottom; the horizon on the app icon |
| `--mesa` | `#8A4A2C` | Distant buttes and mesas |
| `--orange-deep` | `#B9573A` | Rust: buttons, stamps, the hatband on the app icon |

### Sunset: accents

| Variable | Hex | Use |
| --- | --- | --- |
| `--orange` | `#D97757` | The accent: Claude-style orange for what matters |
| `--gold` | `#F6B46A` | Sun glow, warm rims, top of the app icon |
| `--brick` | `#9A3324` | Ember: "Wanted" headings, errors, bottom of the app icon |

### Account colors

Six tints for an account's poster icon, dark enough to read on parchment:
`--tint-orange` `#C8653F`, `--tint-turquoise` `#2F7F7A`, `--tint-brick` `#9A3324`,
`--tint-sage` `#5E7B40`, `--tint-denim` `#36506B`, `--tint-mustard` `#A8841F`.

The sun, in the board's corner scene and on the app icon, has its own lighter glow stops
(`#FFF6D8` to `#F4A660`) that appear nowhere else.

## Surfaces

- **Board** ("canyon dusk"): a plain vertical gradient, `--canyon-shadow` at the top,
  `--canyon-wall` at 48 %, `--canyon-red` at the bottom. No planks, no texture.
- **Title bar and footer**: leather, `--leather-light` to `--leather`, with a faint grain.
- **Posters and dialogs**: torn parchment.

## Icons

Sources are SVG files next to the PNGs in
[`app/src-tauri/icons/`](../app/src-tauri/icons/).

- **App icon** (`app-icon.svg`, "sunset silhouette"): a squircle with a sunset gradient
  (`--gold` → `--orange` → `--brick`), the sun behind a `--leather` cowboy hat with a
  `--orange-deep` hatband, mesas on a `--canyon-red` horizon and `--leather` ground.
- **Menu bar icon** (`tray.svg`): the hat's silhouette as a black template image, 44 × 44
  pixels, centered on both axes, filling 34 of the 44 pixels across.

To regenerate the PNGs after changing an SVG, render it on a transparent background (headless
Chrome with `--default-background-color=00000000` works): `app-icon.svg` at 1024 × 1024,
`tray.svg` at 440 × 440 and then scaled down with `sips -z 44 44`. Then run
`npx tauri icon <app-icon.png>` in `app/` and keep only the files already in the folder.

## Menu bar

The active account's name sits next to the hat, cut to 6 characters with "…" after it.
The tooltip and the menu show the full name.
