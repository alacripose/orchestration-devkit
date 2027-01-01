# Settings window base

The page writer takes its base look from the family Settings window. Every part comes from sources read through the door.

```
popit-shell/settings_package.py
popit-shell/ui/toast.html
popit-shell/ui/toast.css
popit-shell/ui/contour-theme.css
popit-shell/ui/controls.css
popit-shell/ui/family-roster.json
```

## Frame

`toast.html` wraps the window in a contoured section. The section carries `data-contour="window"` and `data-window="popit-settings-package"`.

`contour-theme.css` draws the frame and its material. Four attributes pick the paint. They are `data-contour-frame`, `data-material`, `data-motion-profile` and `data-motion-preference`.

The frame uses one measured outline. It uses no rounded rectangle. `data-contour-frame` picks the keyline weight. `data-material` picks the wash.

## Title bar

The title bar is `header.bar`. It holds a mark, the title, a state chip and the window controls.

The mark is the family diamond. The title is uppercase and letter spaced. The state chip carries `data-state` with a live or waiting or refused tone. Each control carries the contour.

The Settings package window uses the same shape on its own sheet. The header has a square mark, a title block, a state line and action controls.

## Row and section layout

The Settings panel is a contoured card. Its layout parts are these.

```
.settings
.settings-head
.settings-pane
.settings-section-head
.settings-row
.setting-label
.settings-note
.settings-rule
```

`.settings-head` is the panel title row. `.settings-pane` holds one section. `.settings-section-head` names the section and shows one value.

`.settings-row` holds one control row or one reading row. `.setting-label` names a row and shows its value. `.settings-note` carries small explanatory text. `.settings-rule` separates groups.

The Settings package window uses the same reading order. It has an identity section with one row per field. It has blocks for carried settings and the device report. It has a footer row for status.

## Controls

Controls come from `controls.css`. The shared control class is `.popit-button`.

Rows and tabs use `.settings-row button`, `.settings-tabs button`, `.settings-source button` and `.theme-choice`. The shared sheet sets padding, height, background, border and motion.

A control lifts one pixel on hover. A pressed control takes the primary border and pressed ink. A focused control keeps a visible outline. Reduced motion removes the lift and the transition.

## Colours per theme

The Settings window paints from role variables. The roles are `surface`, `primary`, `tertiary`, `emphasis`, `ink`, `line`, `panel`, `card`, `meta` and `deep`.

`toast.css` adds the window roles `secondary`, `text`, `muted`, `title`, `on-bubble`, `bubble` and `raised`. The proof themes carry the same roles.

```
midnight  ground #0c0e11  secondary #131923  primary #6ea8ff  text #e8edf2
paper     ground #f6f1e7  secondary #fffaf0  primary #b25b2a  text #1c1a17
dawn      ground #1a1024  secondary #24152f  primary #f0a6ff  text #f3e8ff
```

Each theme also sets `tertiary`, `emphasis`, `title`, `muted`, `line` and `deep`. The page reads these roles as CSS variables.

## Motion

The Settings window uses two timings. `--t-fast` is 120ms and `--t-med` is 220ms.

The panel enters with `settings-in`. The curve is `cubic-bezier(0.22, 1.18, 0.36, 1)`.

`contour-theme.css` owns the motion types. They are `reveal`, `pop`, `fold`, `snap` and `sweep`. The page carries the chosen type in `data-motion-profile`. A reduced preference sets `data-motion-preference="reduced"` and stops the motion.

## Writer mapping

The writer now emits a Settings window for every themed page. The outer section carries `data-contour="window"` and `data-window="popit-settings-package"`.

The header emits `header.bar` with the mark, title, state chip and actions. The body emits `section.settings` with `settings-head`, `settings-pane`, `settings-section-head` and `settings-row`.

The theme row holds the theme switch. The switch cycles `midnight`, `paper` and `dawn`. It stores the choice in the browser and shows the current name.

The two machine notice is a Settings section. Its sentences are rows.

A page without a Settings document still uses the older header and main shape. That page is missing its Settings document.
