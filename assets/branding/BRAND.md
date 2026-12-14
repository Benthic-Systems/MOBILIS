# MOBILIS — brand identity proposal

> **Status:** brand revision 2.0, **Abyss & Bioluminescence**. Created
> 2026-12-14 and revised the same day after review: the palette was rebuilt
> around `#071016` and `#35d0c0`, and the violet from the first dashboard pass
> was retired as brand identity. `palette.json` and the three SVGs were updated
> by the parent during the proposal pass. Integration is tracked in §§9–10:
> the theme and microcopy are applied in `src/`, fonts and the icon are embedded
> in the binary, and the README header is live.
>
> **Working premise:** MOBILIS is a single self-contained native egui binary on
> Windows. The browser dashboard and HTTP server are gone. Brand assets must not
> require downloads at runtime, must not depend on the collected art (the app
> handles NSFW content), and must keep the four tag-category hues readable and
> distinct.

---

## 0. Directions explored, and the recommendation

Three directions were sketched before choosing one. Each was judged against the
same five criteria: fits "private, offline, precise, tag-first"; survives 16×16;
stays clear of the four semantic tag colors; NSFW-neutral; low maintenance in
egui (no textures, no external assets).

| # | Direction | Core idea | Strength | Main risk | Verdict |
|---|---|---|---|---|---|
| 1 | **Submarine instrument panel / Victorian brass** | Nemo's salon: brass bezel, engraved gauges, amber lamp, oxidized copper, serif labels | Richest story link to *Twenty Thousand Leagues*; warm/cool tension feels crafted | Steampunk is a cliché; ornament dies at 16×16; warm brass competes with the gold star and pink artist tags; reads as "machinery to operate", not "archive to browse" | **Reject as the system.** Keep one residue: gold as the beacon/lamp, no brass texture |
| 2 | **Abyss & bioluminescence** (the deep-sea direction) | Abyss-blue hull, one bioluminescent teal glow, porthole ring and nautilus spiral; no imagery | The chosen underwater, dark-first direction; teal is the only decorative hue that does not collide with the four locked tag hues; calm, precise, NSFW-safe, works at 16×16 | Can drift into generic "dark SaaS" — mitigated by the custom spiral, the teal glow, the fixed gold point and restrained use of the motto | **Chosen.** Palette rebuilt around `#071016` and `#35d0c0` |
| 3 | **Quiet archivist's cabinet** | Paper, index cards, drawer pulls, tab labels, warm neutral light theme | Strongest metaphor for tag-first taxonomy; friendly and human | Pastel tag colors lose contrast on paper; texture is awkward in egui; "Cabinet" is crowded in naming research ([name-clearance-index.md](../../DOCUMENTATION/name-clearance-index.md)); a drawer suggests hidden, not searchable | **Keep as the light theme** ("pearl-light") and as a secondary icon idea only |

**Chosen direction: 2, Abyss & bioluminescence.** Short history and reasoning:

1. Honest history: the violet `#8b6cff` came from the initial dashboard work,
   not a deliberate identity decision. After seeing three options, the user
   chose the underwater direction, dark-first, and the palette was rebuilt
   around an abyss-blue hull and a single glowing teal.
2. The teal accent `#35d0c0` is the only decorative hue that does not collide
   with the four locked tag hues (pink / purple / green / blue). Purple now
   appears only as the Copyright / Series tag; it is not a brand color.
3. The mark is abstract, not art-derived. A spiral in a ring is safe on every
   rating and on every background, including dark UI surfaces.
4. The Nemo reference stays subtext: the mark, the README name story and the
   internal vocabulary (chambers / log / specimens / surfacing / manifest). No
   "Aye, captain" in the UI.
5. It ages well. There are no textures, gradients or period props to date it.

**Uncertainty to flag:** this direction's main failure mode is indistinctiveness.
The spiral mark and the teal-on-abyss palette are the two things that keep it
from being a generic dark tool; if a later pass drops either, the identity
collapses into "another dark app".

---

## 1. Brand narrative

### Positioning statement

> For people who keep fan art on their own disks, **MOBILIS** is a private,
> local, tag-first archive that lets you rearrange tags and folders while the
> original files stay put. Unlike cloud galleries and booru browsers, the
> catalog lives on your machine: no account, no server, no identity on a network.

Short form for a one-line intro: **"A private, local, tag-first art archive."**
The plain subtitle remains **"a local art archive"** — the name does not say what
the product does, so the subtitle does.

### Tagline options (all one line, understated)

| Tagline | Best use |
|---|---|
| **A local art archive.** | Canonical subtitle; sidebar, README, About |
| **Your files stay. The catalog moves.** | Hero line, banner, release notes |
| **Tag it. Find it. Keep it local.** | Feature summaries, docs intros |
| **No account. No cloud. Just your archive.** | Privacy section, comparison tables |
| **Moving within the moving element.** | Name story and About only — never a UI label |
| **The catalog moves; the art stays put.** | Long-form explanation of folders and tags |
| **Privacy by default. Tags by design.** | Badges, footer, talks |
| **A quiet place for a large collection.** | About blurb, calm-toned marketing |

Do not stack more than two of these in one place. Prefer the subtitle; use the
second line only where there is room for a sentence.

### About blurb (≈55 words, README/About-ready)

MOBILIS is a single native app for archiving fan art on your own disk. It borrows
Danbooru's tag categories — artist, series, character, general — and pairs them
with real folders, wiki pages and fast local search. No account, no cloud, no
server: the archive is yours, and the originals never move unless you say so.

### The name, in 2–3 sentences (README-ready)

**MOBILIS** is Latin for "movable" or "flexible", taken from the Nautilus motto
*Mobilis in Mobile* — "moving within the moving element" — in Captain Nemo's
*Twenty Thousand Leagues Under the Seas*: a catalog whose tags and folders can be
rearranged while the original files stay put. Its quiet second meaning is
*Nemo* / *Outis*, "no one" — the privacy case for a local app with no account,
no cloud tenant and no identity on a network. That is why the subtitle is plain:
**a local art archive**.

### Guardrails — what MOBILIS is not

- Not a viewer for a fandom, and not affiliated with any franchise. The Nautilus
  reference is literary, not a licensed-property signal.
- Not a cloud service, a social feed, or a sharing tool. "Upload" only ever
  refers to the explicit, opt-in SauceNAO confirmation.
- Not a booru clone in tone. The metadata model is inspired by Danbooru; the
  voice is a private catalog's voice, not a community's.
- Not dependent on images of the collection. All brand assets are abstract.

---

## 2. Voice and tone

### Principles

1. **Plain before clever.** Use the word a user would type: *folder*, *file*,
   *tag*, *save*. Avoid *chamber*, *specimen*, *manifest* and *surfacing* in
   user-facing text — those are documented internal terms only.
2. **Exact.** State what happened and what is on disk. "Metadata saved" is
   better than "All done!".
3. **Calm.** No exclamation marks in product copy, no urgency, no fear
   ("Your data is safe from Big Tech" is not our voice).
4. **Dry, not twee.** The Nemo reference never becomes a pun in the UI. No
   "captain", "深海", "ahoy", "matey", or fake nautical slang.
5. **On the user's side.** Errors name the cause where it is known and give one
   next action. Never blame the user, never say "you failed to".

### Register by surface

| Surface | Shape | Example |
|---|---|---|
| UI labels | Short nouns, sentence case, no punctuation | `Add media`, `Include subfolders`, `Content rating` |
| Buttons | Verb, specific, no exclamation | `Scan folder`, `Move files`, `Send image` |
| Status line | Past tense, factual, often with a count | `Archive saved · 147 items` |
| Errors | "Could not <verb> <object>: <cause>." Then one action if actionable | `Could not save the archive: another copy is open. Close it and try again.` |
| Empty states | One fact + at most one next step | `The archive is empty. Add media to begin.` |
| Confirmations | State the exact consequence, especially file movement and network sends | `Send this image to saucenao.com? Only this file is sent.` |
| Docs / README | Direct, second person, no marketing adjectives | "The app finds `config.json` from the executable's location." |
| About / name story | Slightly warmer, still restrained; the only place for the motto | "moving within the moving element" |

### Do / don't

| Situation | Don't | Do | Why |
|---|---|---|---|
| Save succeeds | `Successfully saved! Your collection is secure!` | `Archive saved · 147 items` | Status, not celebration |
| Save fails | `Oops! Something went wrong 😞` | `Could not save the archive: <cause>. Originals were not changed.` | Cause + reassurance about files |
| No results | `Nothing in the depths, captain!` | `Nothing matches this view. Clear the filters or try a different search.` | Plain, one next action |
| Fresh archive | `Your journey begins!` | `The archive is empty. Add media to begin.` | Fact before metaphor |
| SauceNAO | `We'll ask the internet where this came from — don't worry, we're privacy-first!` | `Send this image to saucenao.com? Only this file is sent; nothing else from your archive leaves this PC.` | Exact scope of the send |
| Import | `Beam in your treasures` | `Files are copied into the archive. Originals stay where they are.` | The actual guarantee |
| Delete | `DESTROY selected entries` | `Remove 3 entries? Files stay on disk.` | Consequence, not drama |
| NSFW rating | `Naughty art` / `Questionable™` | `Suggestive` / `Explicit` | Clinical, consistent with data values |
| Favorites | `★☆ Sparkle time!` | `Favorite` / `Not favorite` | The data field is a bool |
| Brand in copy | `Mobilis! The magical local archive!` | `MOBILIS is a local art archive.` | Brand is a proper noun, all caps, no hype |
| Nautical flavor | `Dive into your collection` | (omit, or use the name story) | Theme belongs in the mark, not every line |
| Docs | `Effortlessly organize your priceless hoard` | `Tags and folders can be rearranged without moving the originals.` | Precision over adjectives |

### Mechanics

- Sentence case everywhere except the all-caps brand **MOBILIS**, section
  headers that are already nouns ("SOURCE", "FILE" in the details panel), and
  the `key:value` search grammar.
- Counts: `1 file`, `2 files`; never `2 file(s)`.
- Use the middle dot `·` as a compact separator in status lines; use `:` before
  an error cause. Avoid `•` in new copy (it reads as decoration).
- Never promise "nothing ever leaves your PC": Link import, URL import and
  SauceNAO are explicit exceptions. Say "nothing from your collection is
  uploaded" or name the exact exception.
- Prefer "archive" for the data, "files" for the bytes, "items" for records.

---

## 3. Logo and symbol

Files: [logo.svg](logo.svg) (symbol), [wordmark.svg](wordmark.svg) (canonical
lockup), [banner.svg](banner.svg) (README header).

### Concept

A **nautilus spiral inside a porthole ring**, with one small **gold point at
the center**. The mapping is deliberately literal:

- **Ring** — the porthole / the app window: a bounded, private view onto a
  collection. The thin low-opacity stroke keeps it from looking like a target.
- **Spiral** — *mobilis*: tags, folders and wiki pages can be rearranged, layered
  and expanded without disturbing the files.
- **Gold center point** — the original file. It does not move. Gold is already
  the star/favorite color, so it carries "value, fixed reference" rather than a
  new semantic.
- **Teal** — bioluminescence: the mark's glowing line and the app's selection,
  link and active-control color (`#35d0c0`). It replaces the retired violet
  accent; gold remains the fixed beacon.

### Wordmark

`MOBILIS` in a hand-drawn monoline uppercase drawn as SVG paths — no font
dependency, so the lockup renders identically everywhere. Wide tracking, flat
stems, circular `O` (a quiet echo of the porthole). Subtitle in Inter:
**a local art archive**. The typeset companion in `banner.svg` uses Fraunces;
outline it with the embedded display font in a later pass if pixel-perfect
consistency across machines matters.

### Alternatives considered

| Motif | Why not canonical |
|---|---|
| Naturalistic nautilus shell | Too much fine detail; fails at 16×16; reads as wallpaper, not an app icon |
| Compass rose / eight-point star | Navigation cliché, visually close to a "favorite star", and implies discovery rather than cataloging |
| Index-card drawer | Excellent metaphor but illegible at 16×16; retained as a possible secondary/empty-state illustration only |
| Submarine silhouette | Too literal, risks "pirate / war" reading and franchise association |

### Sizing and export notes

- The SVG is drawn on a 32×32 viewBox with a 1 px inset rounded square. At
  16×16 the ring becomes a faint frame, the spiral stroke becomes ≈1.3 px and
  the gold point ≈1.7 px across — still legible. At 32×32 it reads as intended.
- The icon field is `#071016` with a `#1f3540` edge so it separates cleanly on
  the app's dark background. On a light page, add a 1 px `#c9d8d4` outer ring
  (the pearl-light border token).
- **Windows `.ico` is a follow-up step.** This pass delivers SVG only, as
  requested. A later asset pass should rasterize 16, 24, 32 and 48 px PNG frames
  (nearest-neighbour downsampling from the SVG, then manual cleanup of the
  spiral) and pack them into `mobilis.ico`. Do not ship a single 256 px image
  scaled down — the spiral will close up at 16 px.
- Clear space: at least ¼ of the icon height around the mark. Minimum size:
  16 px. Never tint the spiral to one of the four tag hues.

---

## 4. Color system

Revision 2.0 is dark-first: an abyss-blue hull with one bioluminescent teal
glow. Values below come from `palette.json` (revision 2.0); the code in
`src/desktop_ui.rs` still holds the older palette and is a follow-up pass (§6).

### Brand core

| Token | Hex | Role | Reasoning |
|---|---|---|---|
| Abyssal teal (primary) | `#35d0c0` | Spiral and porthole ring, selection, links, active controls | 9.99:1 on hull, 8.86:1 on panel; the only decorative hue that does not collide with the four locked tag hues |
| Deep teal fill | `#0d7f76` | Solid primary buttons with white text | White text reaches 4.87:1; the brighter `#35d0c0` is for lines and text, not white-on-color fills |
| Bioluminescent ink | `#9ff0e4` | Accent text on dark surfaces | 13.01:1 on panel; inverted hull text on teal is 9.99:1 |
| Beacon gold (secondary) | `#ffc857` | Stars, favorites, the fixed point in the mark, suggestive rating | 11.06:1 on panel; the warm, fixed counterweight to teal — no new semantic |
| Hull black | `#071016` | Base background and icon field | The abyss: a blue-black, not a neutral charcoal |

The violet accent (`#8b6cff`) that came from the first dashboard pass is
**retired** as brand identity. Purple now belongs only to the locked
Copyright / Series tag hue (`#ba9ce8`). The old `ACCENT_2` pink `#ff6b9d` is also
not a brand token; pink stays reserved for artist tags. Retiring both from new
UI is a small code follow-up, not a data change.

### Dark theme — "abyss-dark" (recommended default)

| Token | Hex | Role / measured contrast |
|---|---|---|
| `app-bg` | `#071016` | Window / canvas; text on hull 16.33:1 |
| `sidebar-bg` | `#0a161d` | Left rail |
| `panel` | `#0f1e26` | Dialogs, cards, inactive controls; text 14.49:1, secondary 6.57:1 |
| `panel-raised` | `#152731` | Hover, raised rows |
| `border` | `#1f3540` | 1 px separators, icon edge |
| `text-primary` | `#e6eef2` | 16.33:1 on hull, 14.49:1 on panel |
| `text-secondary` | `#8fa4b0` | 6.57:1 on panel |
| `text-tertiary` | `#5f7684` | 3.57:1 on panel — large/bold or decorative only |
| `accent` | `#35d0c0` | Selection, links, active/hover stroke; 9.99:1 on hull, 8.86:1 on panel |
| `accent-fill` | `#0d7f76` | Solid primary button fill; white text 4.87:1 |
| `accent-ink` | `#9ff0e4` | Accent text and links on dark; 13.01:1 on panel |
| `accent-soft` | `rgba(53,208,192,0.25)` | Selected rows, tinted chips |
| `gold` | `#ffc857` | Stars/favorites, suggestive; 11.06:1 on panel |
| `star-off` | `#33454f` | Empty star glyph |
| `danger` | `#ff5c7a` | Explicit rating, destructive confirmations; 5.72:1 on panel |
| `safe` | `#4ecb8f` | Safe rating; 8.32:1 on panel |

### Light theme — "pearl-light" (proposed secondary; contrast-checked on white, not shipped)

| Token | Hex | Role |
|---|---|---|
| `app-bg` | `#f4f7f6` | Window / canvas |
| `sidebar-bg` | `#e9f0ee` | Left rail |
| `panel` | `#ffffff` | Dialogs, cards |
| `panel-raised` | `#e2ecea` | Hover, raised rows |
| `border` | `#c9d8d4` | Separators |
| `text-primary` | `#0a161d` | Primary text |
| `text-secondary` | `#3f565f` | Secondary text |
| `text-tertiary` | `#5f7680` | Captions only; check before use |
| `accent` / `accent-fill` | `#0d7f76` | Deep teal for light surfaces |
| `accent-ink` | `#0a5c55` | Teal text (not white) |
| `accent-soft` | `rgba(13,127,118,0.10)` | Selected rows |
| `gold` (as text/star) | `#8a5a00` | Suggestive / gold text; filled star `#c98a00` |
| `star-off` | `#bccbc7` | Empty star |
| `danger` | `#b62647` | Explicit / destructive |
| `safe` | `#187953` | Safe |

Measured contrast on white (WCAG 2.1, 2026-12-14): text 18.33:1, secondary
7.76:1, tertiary 4.78:1, accent 4.87:1, accent ink 7.85:1, tag hues 5.13-5.98:1,
gold 5.93:1, danger 6.26:1, safe 5.39:1. Only `star-off` (1.68:1) and `border`
(1.47:1) are below text contrast, and both are decorative by design. Still to do
before shipping: check the tag chips visually on real surfaces.

### Semantic lock — tag categories (must stay distinct)

These are the values in `src/desktop_ui.rs::category_color`, **unchanged** in
revision 2.0. **Do not recolor them.** Light variants are proposed and need a
visual contrast check before use.

| Category | Dark (locked) | Light (proposed) | Contrast on dark panel |
|---|---|---|---|
| Artist — pink | `#f48fb1` | `#b4386b` | 7.63:1 |
| Copyright / Series — purple | `#ba9ce8` | `#6d4fbe` | 7.30:1 |
| Character — green | `#8bd08d` | `#237d45` | 9.32:1 |
| General — blue | `#7fb8ef` | `#2c69a8` | 8.11:1 |

Why the lock: the hues are a reading aid, not decoration. **Teal is the only
decorative hue that does not collide with any of the four locked tag hues** —
it reads as "glow" rather than as a fifth category. Purple is no longer a brand
color; it appears only as the Copyright / Series tag. The four tag hues must
never be reused for statuses, links or buttons.

### Ratings, favorites and stars

| Signal | Dark | Light | Shape / rule |
|---|---|---|---|
| Safe | `#4ecb8f` | `#187953` | Pill with lowercase `s` |
| Suggestive | `#ffc857` | `#8a5a00` | Pill with lowercase `q` |
| Explicit | `#ff5c7a` | `#b62647` | Pill with lowercase `e` |
| Favorite on / star on | `#ffc857` | `#c98a00` | Filled star glyph |
| Star off | `#33454f` | `#bccbc7` | Outline star glyph |

**Known collision, handled by shape:** suggestive and favorites share gold.
Do not introduce a second amber to "fix" it — the distinction is carried by
glyph (pill vs star) and by location (content-rating row vs star rating row).
Adding a new hue would spend a color we do not need and risk looking like a fifth
tag category. Flag for visual QA after the theme is applied.

**Accessibility flag:** `#5f7684` (`text-tertiary`) is 3.57:1 on panel and fails
WCAG AA for body text. Keep it for separators, icons and large/bold hints only;
move any 11 px helper text to `#8fa4b0` (6.57:1). This is one of the few places
the proposed theme intentionally changes existing code.

Machine-readable tokens: [palette.json](palette.json).

---

## 5. Typography

| Role | Typeface | License | Files to embed | Why |
|---|---|---|---|---|
| UI | **Inter** | SIL Open Font License 1.1 | `Inter-Regular.ttf`, `Inter-Medium.ttf`, `Inter-SemiBold.ttf` | Neutral, highly legible at 11–14 px, good numerals and tabular figures for counts and file sizes; pairs with the calm instrument tone |
| Display | **Fraunces** | SIL Open Font License 1.1 | `Fraunces-SemiBold.ttf` (or the variable `Fraunces[opsz,wght].ttf` if size allows) | Literary warmth and a subtle "old chart" feel — the Nemo nod without a nautical cliché. Used sparingly: README banner, About, brand block |

**Embedding plan (future code pass, not done here):** place the font files under
`assets/fonts/` with their OFL license text, then load them in the egui
`FontDefinitions` with `include_bytes!` so the binary stays self-contained.
Map families: `Proportional` → Inter (Regular/Medium/SemiBold), `Monospace` →
the existing default; register Fraunces under a named family used only by the
brand block and headings. Keep the current CJK fallback chain (Yu Gothic,
Microsoft YaHei) read from the local Windows font directory — embedding full CJK
fonts would bloat the binary, and system fonts are local, not a download.

**Sizes:** Body 13.5 px, Button 13 px, Small 11–11.5 px, Heading 20 px (current
values are a good base). Wordmark: wide tracking, monoline, no font dependency.

**Uncertainty:** Fraunces is a display serif; using it inside the egui window
(when the app title/brand block is set) may clash with Inter at 16 px. The safe
default is to use Fraunces only in README/About and keep the in-app wordmark as
the monoline SVG-derived mark. Confirm with a screenshot before shipping.

---

## 6. UI application — egui theme proposal

> **Proposal only. No code was edited.** Apply after review. Values are for the
> dark theme; the light table in §4 can drive a later theme toggle.

### Theme values, current vs proposed

"Current" is the palette still in `src/desktop_ui.rs`; "proposed" is revision
2.0 from `palette.json`. "Proposed" is the target of the follow-up code pass.

| egui field / setting | Current | Proposed | Reason |
|---|---|---|---|
| `visuals.panel_fill` | `#0d0f14` | `#071016` | Abyss hull replaces charcoal |
| `visuals.window_fill` | `#171b24` | `#0f1e26` | Deep-water panel |
| `visuals.extreme_bg_color` | `#0d0f14` | `#071016` | Text fields sit on the hull |
| `visuals.faint_bg_color` | `#1d222d` | `#152731` | Raised rows in abyss-blue |
| `visuals.hyperlink_color` | `#8b6cff` | `#9ff0e4` | Bioluminescent ink, 13.01:1 on panel |
| `visuals.selection.bg_fill` | `accent_bg(90)` | `rgba(53,208,192,0.25)` | Teal selection; violet retired |
| `visuals.selection.stroke` | 1 px `#8b6cff` | 1 px `#35d0c0` | Accent stroke, now teal |
| `noninteractive.bg_fill` / `bg_stroke` | `#171b24` / `#262c39` | `#0f1e26` / `#1f3540` | Panel + border tokens |
| `inactive.fg_stroke` | `#8b93a7` | `#8fa4b0` | 6.57:1 on panel |
| `tertiary helper text` | `#626b7e` | `#5f7684` | 3.57:1 — decorative/large only |
| `hovered.bg_fill` / `stroke` | `#1d222d` / `#8b6cff` | `#152731` / `#35d0c0` | Raised fill + teal accent stroke |
| `active.bg_fill` | `accent_bg(120)` | `#0d7f76` (solid) | White active text reaches 4.87:1 |
| `active.fg_stroke` | `#c7b8ff` | `#ffffff` on the solid fill | Contrast fix |
| `widget.rounding` | 8 px | 6 px controls, 10 px cards | Slightly crisper, "instrument" feel; optional refinement |
| `spacing.item_spacing` | `(8, 7)` | `(8, 6)` | Tighter vertical rhythm |
| `spacing.button_padding` | `(10, 5)` | `(10, 6)` | Comfortable hit area |
| `spacing.interact_size.y` | 26 px | 28 px | Windows touch/click target |
| `TextStyle::Body` | 13.5 px | 13.5 px Inter | Unchanged size, new face |
| `TextStyle::Small` | 11 px | 11.5 px Inter | Helps helper text contrast |
| Primary button fill | `#8b6cff` + white text | `#0d7f76` + white text | 4.87:1; teal `#35d0c0` is for lines/text |

### Rust snippet (proposal, not applied)

```rust
// In src/desktop_ui.rs — PROPOSAL ONLY. Do not apply until reviewed.
// Revision 2.0: "Abyss & bioluminescence"; violet is retired.
const BG: Color32 = Color32::from_rgb(0x07, 0x10, 0x16);
const SIDEBAR_BG: Color32 = Color32::from_rgb(0x0a, 0x16, 0x1d);
const PANEL: Color32 = Color32::from_rgb(0x0f, 0x1e, 0x26);
const PANEL_2: Color32 = Color32::from_rgb(0x15, 0x27, 0x31);
const BORDER: Color32 = Color32::from_rgb(0x1f, 0x35, 0x40);
const TEXT: Color32 = Color32::from_rgb(0xe6, 0xee, 0xf2);
const MUTED: Color32 = Color32::from_rgb(0x8f, 0xa4, 0xb0);
const MUTED_2: Color32 = Color32::from_rgb(0x5f, 0x76, 0x84); // decorative only
const ACCENT: Color32 = Color32::from_rgb(0x35, 0xd0, 0xc0);
const ACCENT_FILL: Color32 = Color32::from_rgb(0x0d, 0x7f, 0x76);
const ACCENT_TEXT: Color32 = Color32::from_rgb(0x9f, 0xf0, 0xe4);
const GOLD: Color32 = Color32::from_rgb(0xff, 0xc8, 0x57);
const DANGER: Color32 = Color32::from_rgb(0xff, 0x5c, 0x7a);
const GREEN: Color32 = Color32::from_rgb(0x4e, 0xcb, 0x8f);
const STAR_OFF: Color32 = Color32::from_rgb(0x33, 0x45, 0x4f);

fn install_theme(ctx: &egui::Context) {
    // Fonts: load Inter via include_bytes! here in a later pass (§5).
    let mut visuals = egui::Visuals::dark();
    visuals.override_text_color = Some(TEXT);
    visuals.panel_fill = BG;
    visuals.window_fill = PANEL;
    visuals.extreme_bg_color = BG;
    visuals.faint_bg_color = PANEL_2;
    visuals.hyperlink_color = ACCENT_TEXT;

    visuals.selection.bg_fill = Color32::from_rgba_unmultiplied(0x35, 0xd0, 0xc0, 64);
    visuals.selection.stroke = egui::Stroke::new(1.0, ACCENT);

    visuals.widgets.noninteractive.bg_fill = PANEL;
    visuals.widgets.noninteractive.bg_stroke = egui::Stroke::new(1.0, BORDER);
    visuals.widgets.noninteractive.fg_stroke = egui::Stroke::new(1.0, TEXT);

    visuals.widgets.inactive.bg_fill = PANEL;
    visuals.widgets.inactive.weak_bg_fill = PANEL;
    visuals.widgets.inactive.bg_stroke = egui::Stroke::new(1.0, BORDER);
    visuals.widgets.inactive.fg_stroke = egui::Stroke::new(1.0, MUTED);

    visuals.widgets.hovered.bg_fill = PANEL_2;
    visuals.widgets.hovered.weak_bg_fill = PANEL_2;
    visuals.widgets.hovered.bg_stroke = egui::Stroke::new(1.0, ACCENT);
    visuals.widgets.hovered.fg_stroke = egui::Stroke::new(1.0, TEXT);

    visuals.widgets.active.bg_fill = ACCENT_FILL;
    visuals.widgets.active.weak_bg_fill = ACCENT_FILL;
    visuals.widgets.active.bg_stroke = egui::Stroke::new(1.0, ACCENT_FILL);
    visuals.widgets.active.fg_stroke = egui::Stroke::new(1.0, Color32::WHITE);

    for w in [
        &mut visuals.widgets.noninteractive,
        &mut visuals.widgets.inactive,
        &mut visuals.widgets.hovered,
        &mut visuals.widgets.active,
        &mut visuals.widgets.open,
    ] {
        w.rounding = egui::Rounding::same(6.0); // cards keep their own 10 px
    }
    ctx.set_visuals(visuals);

    let mut style = (*ctx.style()).clone();
    style.spacing.item_spacing = vec2(8.0, 6.0);
    style.spacing.button_padding = vec2(10.0, 6.0);
    style.spacing.interact_size.y = 28.0;
    style.text_styles.insert(
        egui::TextStyle::Small,
        egui::FontId::new(11.5, egui::FontFamily::Proportional),
    );
    ctx.set_style(style);
}

// LOCKED — keep exactly as shipped (see §4). Do not brand-tint these.
// Purple here is the Copyright / Series tag, not a brand color.
fn category_color(category: &str) -> egui::Color32 {
    match category {
        "artist" => egui::Color32::from_rgb(0xF4, 0x8F, 0xB1),     // pink
        "copyright" => egui::Color32::from_rgb(0xBA, 0x9C, 0xE8),  // purple
        "character" => egui::Color32::from_rgb(0x8B, 0xD0, 0x8D),  // green
        _ => egui::Color32::from_rgb(0x7F, 0xB8, 0xEF),             // blue
    }
}
```

Uncertainty: `visuals.widgets.open` may not need the same fill as active in
every egui version; verify against the pinned `egui` version before applying.
The snippet follows the field names used in the current `desktop_ui.rs`.

---

## 7. Microcopy pass

Current strings were read from `src/desktop_ui.rs` on 2026-12-14. Proposed text
is documentation only; placeholders such as `{n}` mirror the existing format
strings.

| Location | Current | Proposed | Note |
|---|---|---|---|
| Window title | `MOBILIS` | `MOBILIS — a local art archive` | If the Windows taskbar truncates it, keep `MOBILIS` and put the subtitle in the sidebar only |
| Sidebar brand subtitle | `tag-first, local-only` | `a local art archive` | Canonical plain subtitle; "tag-first" is already visible in the UI |
| Startup status | `Loaded {n} items` | `Archive ready · {n} items` | Status, not narration |
| Empty grid | `No matching items` / `Try a different search or clear the filters.` | `Nothing matches this view.` / `Clear the filters or try a different search.` | Calmer, one next action |
| Empty list view | `No matching items` | `Nothing matches this view.` | Same copy in both layouts (currently list shows only the heading) |
| Truly empty archive | *(no distinct state found)* | `The archive is empty.` / `Add media to begin.` | **Needs a code pass** — distinguish "empty archive" from "no results" |
| Sidebar facets | `No collections yet`, `No series yet`, `No character tags yet`, `No artists yet`, `No general tags yet` | Drop "yet": `No collections`, `No series`, `No character tags`, `No artists`, `No general tags` | "Yet" implies a countdown |
| Card fallback | `unknown artist` / `no series` | `artist not set` / `series not set` | Precise, not a claim about knowledge |
| Drop zone | `Drag & drop images or videos here` / `dropping a folder scans it recursively` | `Drop images or videos here` / `A folder is scanned, including subfolders.` | States the actual behavior |
| Queue count | `{n} file(s) queued` | `{n} file queued` / `{n} files queued` | Needs plural selection in code |
| Drop status | `{n} file(s) ready to import` | `{n} file ready to import` / `{n} files ready to import` | Same plural rule |
| Import footnote | `Files are copied into the archive; originals stay put.` | `Files are copied into the archive. Originals stay where they are.` | Plain guarantee; avoids idiom |
| Add media button | `+ Add media` | `Add media` | Drop decorative `+`; needs a code pass if kept minimal |
| Link: fetch | `Fetch` | `Fetch preview` | Names the result; uncertainty — confirm the button does not import |
| URL import status | `URL import: {n} imported • {n} duplicates • {n} errors` | `URL import · {n} added · {n} duplicates · {n} errors` | Middle dot, "added" matches archive vocabulary |
| Bulk delete confirm | `Confirm delete (files kept)` | `Remove {n} entries? Files stay on disk.` | Consequence first; count needs a code pass |
| Reorganize confirm | `Yes, move the files` | `Move files to the new layout` | Verb + destination |
| Save status | `Saved {n} items` | `Archive saved · {n} items` | Consistency with startup line |
| Save error | `Could not save archive: {err}` | `Could not save the archive: {err}` | Article reads naturally |
| Save-lock error | `Another save is in progress; try again` | `A save is already in progress. Try again.` | Less clipped, one action |
| Save failure reassurance | *(none)* | `Originals were not changed.` | Optional second line; save writes metadata only |
| Rescan status | `Rescanned: {n} items` | `Archive reloaded · {n} items` | "Rescan" stays as the button label; status says what happened |
| Rescan warning | *(none)* | `Unsaved edits were discarded.` | Only when edits existed; needs a code pass |
| SauceNAO window title | `Send to SauceNAO?` | `Send this image to SauceNAO?` | Names the object |
| SauceNAO body | `MOBILIS will ask saucenao.com - a third-party reverse-image service - where this file came from.` | `This image will be sent to saucenao.com, a third-party reverse-image service, to look for its source.` | No anthropomorphism, no dashes-as-asides |
| SauceNAO file line | `File: {filename}` | `File: {filename}` | Unchanged |
| SauceNAO scope | `Only this image is uploaded; nothing else from your archive leaves your PC.` | `Only this file is sent. Nothing else from your archive leaves this PC.` | Exact and calm; keep this promise prominent |
| SauceNAO buttons | `Send` / `Cancel` | `Send image` / `Cancel` | Specific affirmative |
| Backup empty | `No automatic backups yet.` | `No backups yet. One is written when you save.` | Explains the mechanism |
| Backup copied | `Backup copied to {path}` | `Backup copied to {path}.` | Sentence punctuation |
| Backup restore button | `Restore` / `Confirm restore` | `Restore` / `Confirm restore` | Unchanged; add the warning below |
| Restore warning | *(none)* | `Restoring replaces the current archive in memory. Files on disk are untouched.` | **Uncertainty:** verify what `restore_backup` actually does before adding |
| Restore status | `Restored backup {name}` | `Backup restored: {name}. Save to write it to disk.` | Only if a save is still required — verify |
| Restore error | `Could not restore backup: {err}` | `Could not restore the backup: {err}` | Article reads naturally |
| Export statuses | `JSON exported` / `CSV exported` | `JSON exported.` / `CSV exported.` | Punctuation only |
| Metadata import | `Metadata imported: {n} items` | `Imported metadata for {n} items.` | Plain verb order |

Do not change: search-token grammar (`char:`, `rating:s`, `fav:yes`, …), the
four category labels, `safe` / `suggestive` / `explicit`, file paths, or the
exact counts shown in status lines. Those are functional vocabulary.

---

## 8. README header proposal

Replace the current `# MOBILIS` opening with this block. `banner.svg` is a local
asset committed to this repo — no runtime download. Badges are GitHub-rendered
shields; a text-only alternative is included for readers who prefer no remote
badge requests.

````markdown
<div align="center">

![MOBILIS — a local art archive](assets/branding/banner.svg)

**A local art archive.** Your files stay. The catalog moves.

[![Windows](https://img.shields.io/badge/Windows-native-0078D6?style=flat-square)](https://github.com/redivonaut/mobilis)
[![License: MIT](https://img.shields.io/badge/license-MIT-0d7f76?style=flat-square)](LICENSE)
[![Offline-first](https://img.shields.io/badge/offline-first-4ecb8f?style=flat-square)](#how-it-works)
[![No account](https://img.shields.io/badge/no%20account-ffc857?style=flat-square)](#name)

</div>

A private, local, tag-first app for archiving fan art on your HDD. Inspired by
Danbooru's metadata model, but single-user, offline, and with real folder
organization.

> Badge-free alternative, if remote shields are unwanted:
> `Windows · native · MIT · offline-first · no account`
````

Layout notes: banner first, tagline second, badges third, existing intro last.
Keep the banner at its native 960×200 aspect ratio; do not crop the spiral. Badge
colors reuse the brand tokens (deep teal fill, safe green, gold) with a Windows
blue as the single platform accent; the tagline in `banner.svg` uses the
bioluminescent ink. The existing `## Name` section can keep its current text or
adopt the 2–3 sentence version in §1.

---

## 9. Files created

| File | Purpose | Status |
|---|---|---|
| [BRAND.md](BRAND.md) | This document — the identity guide | Revision 2.0; §§9–10 refreshed for the integration pass |
| [logo.svg](logo.svg) | 32×32 symbol (spiral + porthole + gold point) | Revision 2.0; rasterized PNGs and `mobilis.ico` now exist under `icon/` |
| [wordmark.svg](wordmark.svg) | Canonical monoline lockup with subtitle | Revision 2.0 |
| [banner.svg](banner.svg) | README header banner | Revision 2.0; used live in the README header. Outlining Fraunces is still a later pass |
| [palette.json](palette.json) | Machine-readable tokens, contrast checks, semantic lock | Revision 2.0; the dark values are applied in `src/desktop_ui.rs` |
| [MICROCOPY.md](MICROCOPY.md) | Proposed UI strings behind §7 | Merged with the asset pack; applied by the code pass in `src/` |
| [fonts/](fonts/) | Inter (UI) and Fraunces (display) TTFs with OFL licenses | Embedded with `include_bytes!` in `src/desktop_ui.rs` |
| [icon/](icon/) | Rasterized PNGs and `mobilis.ico` | Embedded in the exe via `build.rs` / `winres` |

The brand proposal pass touched only `assets/branding/`. Since the identity was
merged, a separate code pass has applied the theme values in `src/desktop_ui.rs`,
is embedding the fonts and icon, and has applied the §7 microcopy proposal; the
README header is live. No git commands or builds were run for this update.

## 10. Readiness summary

**Ready now:** brand narrative and taglines; name story; voice/tone guide; logo,
wordmark and banner SVGs; the abyss-dark color system with measured contrast;
typography recommendation; the microcopy table in §7; and the README header,
which is live with the banner and tagline. The theme values in §6 are applied in
`src/desktop_ui.rs` (hull `#071016`, teal accent `#35d0c0`), retiring violet from
the UI without data-format changes. The §7 microcopy was a proposal; the code
pass applied it, including the plural and empty-state strings where noted.

**In progress in the code pass:** embedding the Inter and Fraunces TTFs in egui
via `include_bytes!` and setting the Windows executable icon from
`assets/branding/icon/` (`mobilis.ico`), so the binary stays self-contained.

**Still open:**

1. Confirm the embedded fonts and icon render in a screenshot of the running
   window; this document does not claim the final visual result is verified.
2. Check the pearl-light theme in §4 on real chips. Its contrast is now
   measured on white (all text and tag colors are at least 4.5:1; `star-off` and
   `border` are decorative), but it is still not shipped.
3. Resolve the smaller uncertainties: Windows taskbar title truncation,
   `restore_backup` semantics, `visuals.widgets.open` on the pinned egui version,
   and link-button behavior.
4. Decide whether to retire the legacy `ACCENT_2` token from new UI so accents
   stay clear of the four locked tag hues (Unverified: its current value in
   `src/desktop_ui.rs` is a light teal, not the old pink).
