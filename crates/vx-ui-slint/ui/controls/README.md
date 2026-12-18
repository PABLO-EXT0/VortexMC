# Shared controls

Import each control from its file in this folder. Every control is a plain Slint component: pages set its properties and handle its callbacks. The visual-state inputs (`hovered`, `down`, `focused`, `disabled`) let galleries and hosts preview a state; real pointer and keyboard input sets the same states on its own.

Keyboard: every interactive control takes focus through Tab and shows a 2 px accent ring when focused. Hosts own the focus order; a control does not move focus on its own beyond its own `FocusScope`. Colours and timings come from `style.slint` (`ControlStyle`): 120 ms for fast changes, 160 ms for normal ones.

## buttons.slint
- `Button` — `label`, `kind` (`primary`/`secondary`/`ghost`), `disabled`, `focused`, `hovered`, `down`; callback `clicked()`.
- `IconButton` — `icon`, `disabled`, `focused`, `hovered`, `down`, `danger`; callback `clicked()`.
- `PillTabs` — `items: [string]`, `selected` (in-out), `hovered-index`, `pressed-index`, `disabled`, `focused`; callback `selected-changed(index)`. Left/Right/Home/End move the selection.
- `Segmented` — `items: [string]`, `selected` (in-out), `hovered-index`, `pressed-index`, `disabled`, `focused`; callback `selected-changed(index)`. Left/Right move the selection.

## inputs.slint
- `ToggleSwitch` — `checked` (in-out), `disabled`, `focused`; callback `changed(checked)`. Space and Return toggle.
- `ValueSlider` — `value` (in-out), `minimum`, `maximum`, `step`, `suffix`, `disabled`, `focused`; callback `changed(value)`. Arrows step, Home and End jump.
- `TextField` — `text` (in-out), `placeholder`, `disabled`, `focused`, `error`, `hovered`, `down`; callbacks `edited(text)`, `submitted()`, `cleared()`. Escape clears a non-empty field.
- `SearchField` — `text` (in-out), `placeholder`, `disabled`, `focused`, `hovered`; callbacks `edited(text)`, `cleared()`. Escape clears.
- `CheckBox` — `checked` (in-out), `label`, `disabled`, `focused`; callback `changed(checked)`.
- `RadioOption` — `selected` (in-out), `label`, `disabled`, `focused`; callback `selected-changed()`. The page clears the other options.

## menus.slint
- `Dropdown` — `value` (in-out), `options: [string]`, `selected-index` (in-out, set on choice), `open` (in-out), `highlight-index` (in-out), `disabled`, `focused`, `hovered`; callbacks `selected(value)`, `opened(open)`. Down/Up move, Return/Space choose, Escape closes.
- `Tooltip` — `text`, `shown` (fades in and out; named `shown` because `visible` is reserved), `focused`.
- `ContextMenu` — `items: [string]`, `disabled-index`, `selected-index` (in-out), `shown` (in-out, hides itself after a choice); callback `chosen(index)`. Takes focus on init; Down/Up move, Return chooses, Escape hides.

## surfaces.slint
- `DialogFrame` — `title`, `description`, `disabled`, `shown` (in-out); callback `close()`. Takes focus on init; Escape calls `close()`. Place body content as children.
- `Toast` — `message`, `tone` (`success`/`warning`/`error`/other = accent), `disabled`, `hovered`; callback `dismissed()`.
- `CardFrame` — `hovered`, `focused`, `disabled`, `down`; callback `clicked()` (click, or Return/Space when focused). Place content as children; buttons inside keep their own clicks.
- `ScrollArea` — `content-height`, `scroll-y` (in-out), `disabled`, `hovered`; callback `scrolled(position)`. Wheel scrolls; drag the right-hand rail. Place content as children.

## field.slint
- `FieldBox` — `text` (in-out), `placeholder`, `suffix`, `font-size`; a single-line text field.
- `DropdownBox` — `value`, `open` (in property); callback `toggle()`.
- `OptionList` — `options: [string]`, `current`; callback `picked(string)`.

## indicators.slint
- `Chip` — `label`, `selected`, `disabled`, `hovered`, `focused`; callbacks `clicked()`, `remove()`. Return/Space click, Delete removes.
- `Badge` — `label`, `tone` (`accent`/`success`/`warning`/`danger`).
- `ProgressBar` — `value` (0 to 1), `indeterminate` (sliding segment), `disabled`.
- `ProgressRing` — `value` (0 to 1), `diameter`; the arc is a stroked path and the percentage is shown inside.
- `Avatar` — `initials`, `image-source` (`image` type; drawn when set), `fill`, `size`.
- `Skeleton` — `radius`; set width and height on the instance. Shows a moving highlight.
- `EmptyState` — `title`, `description`, `icon`, `action-label` (button shows when set); callback `action()`.

## rows.slint
- `ListRow` — `title`, `detail`, `leading-icon`, `selected`, `disabled`, `focused`, `hovered`; callbacks `clicked()`, `trailing-action()`. Height 56 px.
- `SettingsRow` — `label`, `description`, `disabled`, `hovered`, `focused`; place the control as a child (right-hand 35 percent). Height 80 px.

## gallery.slint
- `ControlsGallery` — screenshot gallery of every control in its states; includes `ControlStates` from `gallery-states.slint` for rows, panels and menus. CI captures this component.
