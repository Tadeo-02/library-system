---
name: Library System
description: Counter POS and inventory for a bookstore / comic shop, set like a distributor order catalog put to work.
colors:
  paper: '#ffffff'
  ink: '#141414'
  muted: '#4d4d4d'
  rule: '#d4d4d4'
  hover: '#f2f2f2'
  yellow: '#ffd400'
  yellow-tint: '#fff4b8'
  cyan: '#0072b0'
  danger: '#b3121b'
  danger-tint: '#fdecec'
  ok: '#1d6b2f'
  ok-tint: '#e8f3eb'
  disabled: '#e6e6e6'
typography:
  total:
    fontFamily: 'Archivo Narrow, Arial Narrow, sans-serif'
    fontSize: '64px'
    fontWeight: 700
    lineHeight: 1
    fontFeature: 'tnum'
  stage-price:
    fontFamily: 'Archivo Narrow, Arial Narrow, sans-serif'
    fontSize: '40px'
    fontWeight: 700
    fontFeature: 'tnum'
  stage-title:
    fontFamily: 'Archivo Narrow, Arial Narrow, sans-serif'
    fontSize: '34px'
    fontWeight: 700
    lineHeight: 1.05
  figure:
    fontFamily: 'Archivo Narrow, Arial Narrow, sans-serif'
    fontSize: '28px'
    fontWeight: 700
    lineHeight: 1.1
    fontFeature: 'tnum'
  headline:
    fontFamily: 'Archivo Narrow, Arial Narrow, sans-serif'
    fontSize: '22px'
    fontWeight: 700
    lineHeight: 1.1
    letterSpacing: '0.02em'
  title:
    fontFamily: 'Archivo Narrow, Arial Narrow, sans-serif'
    fontSize: '15px'
    fontWeight: 700
    letterSpacing: '0.02em'
  label:
    fontFamily: 'Archivo Narrow, Arial Narrow, sans-serif'
    fontSize: '13px'
    fontWeight: 700
    letterSpacing: '0.02em'
  column-head:
    fontFamily: 'Archivo Narrow, Arial Narrow, sans-serif'
    fontSize: '12px'
    fontWeight: 700
    letterSpacing: '0.02em'
  body:
    fontFamily: 'system-ui, Segoe UI, DejaVu Sans, sans-serif'
    fontSize: '14px'
    fontWeight: 400
    lineHeight: 1.4
    fontFeature: 'tnum'
  scan-input:
    fontFamily: 'system-ui, Segoe UI, DejaVu Sans, sans-serif'
    fontSize: '18px'
    fontWeight: 400
  code:
    fontFamily: 'ui-monospace, DejaVu Sans Mono, monospace'
    fontSize: '13px'
    fontWeight: 400
  key:
    fontFamily: 'system-ui, sans-serif'
    fontSize: '11px'
    fontWeight: 600
rounded:
  none: '0px'
spacing:
  xs: '4px'
  sm: '6px'
  cell: '8px'
  md: '12px'
  page-y: '16px'
  panel: '18px'
  page-x: '20px'
components:
  button:
    backgroundColor: '{colors.ink}'
    textColor: '{colors.paper}'
    typography: '{typography.title}'
    rounded: '{rounded.none}'
    padding: '5px 14px'
    height: '32px'
  button-secondary:
    backgroundColor: '{colors.paper}'
    textColor: '{colors.ink}'
    rounded: '{rounded.none}'
  button-secondary-hover:
    backgroundColor: '{colors.hover}'
  button-primary:
    backgroundColor: '{colors.yellow}'
    textColor: '{colors.ink}'
    rounded: '{rounded.none}'
  button-danger:
    backgroundColor: '{colors.danger}'
    textColor: '{colors.paper}'
    rounded: '{rounded.none}'
  button-disabled:
    backgroundColor: '{colors.disabled}'
    textColor: '#5e5e5e'
  button-small:
    typography: '{typography.label}'
    padding: '2px 8px'
    height: '26px'
  input:
    backgroundColor: '{colors.paper}'
    textColor: '{colors.ink}'
    typography: '{typography.body}'
    rounded: '{rounded.none}'
    padding: '5px 8px'
    height: '32px'
  nav-bar:
    backgroundColor: '{colors.ink}'
    textColor: '{colors.paper}'
    height: '44px'
  nav-tab:
    textColor: '{colors.paper}'
    padding: '0 18px'
  nav-tab-active:
    backgroundColor: '{colors.yellow}'
    textColor: '{colors.ink}'
  row-selected:
    backgroundColor: '{colors.yellow-tint}'
  segment-on:
    backgroundColor: '{colors.ink}'
    textColor: '{colors.yellow}'
  total-slab:
    backgroundColor: '{colors.ink}'
    textColor: '{colors.yellow}'
    typography: '{typography.total}'
    padding: '16px 18px 18px'
  charge-button:
    backgroundColor: '{colors.yellow}'
    textColor: '{colors.ink}'
    padding: '12px 16px'
  info-flag:
    backgroundColor: '{colors.cyan}'
    textColor: '{colors.paper}'
    typography: '{typography.label}'
    padding: '1px 8px'
---

# Design System: Library System

## Overview

**Creative North Star: "The Distributor Order Catalog"**

The app reads like a comics and book distributor's order catalog put to work at the counter: dense ruled listings with locked columns, a condensed all-caps voice for everything that names or commands, and solid process-color blocks for the one place your eye should be. White paper, near-black ink, process yellow for "here and now", process cyan for information. Nothing is rounded, shaded or animated, because the catalog is printed and because the shop PC is old.

The clerk's view is built around two things readable from a step away: the last scanned item, set as a featured listing under a heavy 6px black rule with its price large, and the total to charge, set in yellow numerals on a black slab pinned to the bottom of the payment rail. Everything else is listing: ruled rows, right-aligned tabular money, mono codes.

It refuses the generic SaaS POS (sidebar navigation, soft cards, one blue accent, rounded pills) and refuses theme-park "comic book" styling (halftones, speech bubbles, display fonts with personality). The world is the trade catalog, not the comics in it. Copy is Spanish (Argentina) and money is pesos, so allow for long labels and totals in every fixed column and in the rail.

**Key Characteristics:**

- Black top bar with F-key section tabs; the active section is a solid yellow block.
- Condensed caps (Archivo Narrow 700) for headers, tabs, labels, buttons and big figures; system sans for data.
- Tabular numerals everywhere; money right-aligned.
- Rules do the structuring: 1px gray row rules, 1px ink under column heads, 2px ink frames and section rules, one 6px ink rule over the featured listing.
- Flat, square, still: zero radius, zero shadows, zero transitions.
- Every framed white box is a control; nothing decorative is ever boxed that way.

## Colors

A two-ink print palette (ink on white) with two process spot colors, each assigned one job.

### Primary

- **Process Yellow** (#ffd400): the "now" color. Active nav tab, the charge/apply action (`button.primary`, Complete sale), total numerals on the black slab, the checkmark inside a checked box, and the text of a selected segment on ink.
- **Yellow Tint** (#fff4b8): selected listing row (picked products, the last-scanned cart line). The scan input uses a lighter focus tint (#fffbe0) on focus.

### Secondary

- **Process Cyan** (#0072b0): information. Comic kind tag, the "Last scanned" flag on the stage, and every focus ring (3px outline). Darkened from the contract's #0090d0 so small white text on it passes contrast.

### Neutral

- **Paper** (#ffffff): the only ground. Light, bright-shop friendly.
- **Ink** (#141414): text, frames, rules, default buttons, nav bar, total slab.
- **Muted Ink** (#4d4d4d): labels, column heads, codes, secondary text, "other" kind tag.
- **Row Rule** (#d4d4d4): 1px rule between listing rows and between rail blocks.
- **Hover Gray** (#f2f2f2): hover fill for rows, secondary buttons, segments.
- **Disabled Gray** (#e6e6e6): disabled button fill, with #9a9a9a border and #5e5e5e text.

### Status

- **Danger Red** (#b3121b) on **Danger Tint** (#fdecec): errors, stock warnings, void action, Voided stamp.
- **OK Green** (#1d6b2f) on **OK Tint** (#e8f3eb): success messages only.

### Named Rules

**The Yellow Is Spent Rule.** Yellow marks only the active section, the current selection, the single charge/apply action and the total numerals. If a new surface wants yellow for anything else, it is wrong; one screen never carries two yellow actions.

**The Cyan Informs Rule.** Cyan never asks for a click. It tags, flags and rings focus; actions are ink or yellow.

## Typography

**Display Font:** Archivo Narrow 700 (self-hosted woff2, latin and latin-ext subsets, about 11 KB each; fallback Arial Narrow, sans-serif). Condensed caps with 0.02em tracking: the catalog's voice for headers, tabs, labels, buttons, kind tags and big figures.
**Body Font:** system-ui (Segoe UI, DejaVu Sans fallback) at 14px/1.4 for all data, inputs and running text. Costs nothing to load.
**Code Font:** ui-monospace (DejaVu Sans Mono) 13px in muted ink for ISBNs and barcodes.

Tabular numerals are set on `:root`, so every figure in the app lines up.

### Hierarchy

- **Total** (700, 64px, line-height 1; 56px at 1180px and below): yellow total-to-charge numerals only.
- **Stage Price** (700, 40px; 32px at 1180px and below): price of the last scanned item.
- **Stage Title** (700, 34px, 1.05, caps, single line with ellipsis; 28px at 1180px and below): title of the last scanned item.
- **Figure** (700, 28px, 1.1): summary figures on the Sales day strip.
- **Headline** (700, 22px, 1.1, caps, 2px ink rule under): page `h1`.
- **Title** (700, 15px, caps, 2px ink rule under): section `h2`, and the button face. Section headers may carry a right-aligned count.
- **Label** (700, 13px, caps, muted): field and figure labels.
- **Column Head** (700, 12px, caps, muted, 1px ink rule under): table headers.
- **Body** (400, 14px/1.4): data and prose. Scan input is 18px.
- **Key** (600, 11px system, 1px frame in currentColor): `kbd` F-key chips inside tabs and buttons.

### Named Rules

**The Two Voices Rule.** Caps narrow names and commands; system sans carries data. Never set product data (titles in lists, authors, notes) in the display face, except the one stage title.

## Layout

Full-window desktop app, no page scroll on the shell: a 44px nav row and a `main` that scrolls inside itself. Screens are a work column plus a fixed right rail divided by a 2px ink rule.

- **Sale:** work column (16px / 20px padding) beside a 360px payment rail (320px at 1180px and below; the contract's 380px did not fit the longest total). Rail blocks are separated by 1px gray rules; the total slab is pushed to the bottom with `margin-top: auto`.
- **Catalog and Bulk prices:** listing beside a 420px edit/change panel (Catalog panel 360px at 1180px and below), panel padding 16px / 18px.
- **Sales:** single column with a 2px-framed summary strip whose total cell is pushed right.
- **Stage:** three locked columns (150px meta, title, auto price; 120px meta at 1180px and below), min-height 92px.
- **Rhythm:** tight. 6px gaps between controls and form rows, 8px cell padding, 10–12px between blocks, 16–20px page padding. One breakpoint: 1180px, except the navigation bar (1500px and 1279px).
- Forms are label/field grids (6em or 8em label column).

## Elevation & Depth

None. No `box-shadow` anywhere, no layered surfaces, no blur. Hierarchy comes from rule weight (1px gray, 1px ink, 2px ink, 6px ink) and from solid fills (ink bar, ink slab, yellow block).

**Shadow Vocabulary:** empty by rule.

### Named Rules

**The Printed Page Rule.** If it would not survive being printed in two inks plus two spot colors, it does not ship: no shadows, gradients, transparency effects or motion.

## Shapes

Square everywhere: `border-radius: 0` is enforced globally on every element, including checkboxes (custom drawn, 16px, ink fill with a yellow check). Borders are the form language:

- 1px ink frame: every control (input, select, button, checkbox, segmented control).
- 2px ink: scan bar frame, Sales summary frame, rail and panel dividers, `h1`/`h2` underlines.
- 6px ink top rule: the featured (last scanned) listing only.
- 1px dashed danger: the Voided stamp, the only dashed line.

### Named Rules

**The Framed Box Means Control Rule.** A white box with an ink frame is always something you can type in or press. Kind tags and labels are plain colored caps, never boxed; status marks use a tinted fill so they never read as a control.

## Components

**Buttons.** Solid blocks with a 1px ink frame, condensed caps 15px, 32px min height, 5px 14px padding.

- Default: ink fill, white text; hover #333.
- Secondary: white fill, ink text; hover Hover Gray.
- Primary (charge/apply only): yellow fill, ink text; hover #ffe14d.
- Danger: red fill and frame, white text.
- Small: 13px, 2px 8px, 26px tall (row actions such as Remove, Void).
- Disabled: Disabled Gray fill, #9a9a9a frame, #5e5e5e text, not-allowed cursor.
- Focus: 3px cyan outline, 1px offset (applies to every focusable element).

**Inputs.** White, 1px ink frame, inherit body type, 5px 8px, 32px tall; placeholder #6b6b6b; numeric inputs right-aligned, 7em wide. Ink caret and accent.

**Scan Bar (signature).** One 2px ink frame holding an ink "Scan" label block, an 18px frameless input that tints #fffbe0 on focus instead of drawing a ring, and an Add button separated by a 2px ink rule. Focus always returns here after a scan.

**Featured Listing / Stage (signature).** A fixed slot under a 6px ink top rule and 1px ink bottom rule: meta column (cyan "Last scanned" flag, mono code), caps title 34px with kind tag and authors beneath, price 40px at the right. Empty state keeps the slot and says what to do.

**Listings (tables).** Full width, collapsed borders, 12px caps muted column heads over a 1px ink rule, 6px 8px cells over 1px gray row rules. Money and counts in `.num` cells (right, nowrap); codes in mono. Clickable rows hover gray; selected rows fill Yellow Tint. Voided rows strike through and mute, keeping actions unstruck. Old prices are struck in muted ink beside the new price.

**Kind Tag.** Inline caps 12px, min-width 44px, no frame or fill: `book` in ink, `comic` in cyan, `other` in muted.

**Navigation.** 44px ink bar: brand caps 18px, then tabs (16px caps, 0 18px padding, 1px #3d3d3d separators, each with its F-key chip), date at the right in 13px system #c4c4c4. Eight tabs have to fit from 1024px: at 1500px and below the padding is 10px; at 1279px and below tabs are 14px with 5px padding, the brand 15px, and the date is hidden. Hover #2b2b2b; active tab is a solid yellow block with ink text; tab focus ring is yellow, inset 4px.

**Segmented Control (payment).** Three segments, two on top and one across the whole row, inside one 1px ink frame with ink inner rules; 15px caps centered; hover gray; selected segment ink fill with yellow text; focus draws a 3px cyan inset outline.

**Total Slab (signature).** Ink block pinned to the rail bottom: yellow label, 64px yellow right-aligned numerals, then a full-width yellow charge button (22px, 12px 16px, yellow frame, F12 chip with 2px frame). Disabled charge goes dark gray (#2e2e2e fill, #555 frame, #9a9a9a text) so it stays readable on the slab.

**Messages.** Full 1px frame plus tint: error in danger, ok in green, 7px 10px. Inline warnings are 600-weight danger text.

**Voided Stamp.** Caps danger text on danger tint inside a 1px dashed danger frame.

## Do's and Don'ts

### Do:

- **Do** keep `border-radius: 0` and no `box-shadow` on everything, including new controls.
- **Do** keep the app still: no `transition`, `animation` or animated scroll.
- **Do** load only the two Archivo Narrow 700 subsets; every other face is a system font.
- **Do** set money with tabular numerals, right-aligned in `.num` cells, from integer cents.
- **Do** give every main action an F-key and show it as a `kbd` chip (F1–F5 tabs, F12 Complete sale).
- **Do** frame every control in 1px ink so it reads as usable, and mark focus with the 3px cyan outline.
- **Do** spend yellow (#ffd400) only on the active tab, selection, the single charge/apply action and total numerals.
- **Do** structure with rules (1px #d4d4d4 rows, 2px ink sections) rather than cards or background panels.

### Don't:

- **Don't** box kind tags or labels in a white frame; a framed white box always means a control.
- **Don't** add a second yellow button to a screen, or use yellow for decoration or warnings.
- **Don't** use cyan for actions.
- **Don't** add a sidebar, soft cards, rounded pills or a single blue accent (the generic SaaS POS).
- **Don't** add comic-book theming: halftones, speech bubbles, novelty display faces, illustrations.
- **Don't** add images or extra webfonts; they cost load time on the shop PC.
- **Don't** set product data in the condensed caps face outside the stage title.
