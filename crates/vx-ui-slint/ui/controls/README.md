# Shared controls

Import controls from the matching file in `controls/`; bind `Tokens.accent` for wallpaper-derived accents. Interactive controls expose the callbacks listed here. Visual state inputs (`hovered`, `down`, `focused`, `disabled`) let galleries and host components show matching states.

- `Button` (`buttons.slint`) — `label`, `kind` (`primary`/`secondary`/`ghost`), `disabled`, `hovered`, `down`, `focused`; callback `clicked()`.
- `IconButton` (`buttons.slint`) — `icon`, `disabled`, `hovered`, `down`, `focused`; callback `clicked()`.
- `PillTabs` (`buttons.slint`) — `items: [string]`, `selected`, `disabled`; callback `selected-changed(index)`.
- `Segmented` (`buttons.slint`) — `items: [string]`, `selected`, `disabled`; callback `selected-changed(index)`.
- `ToggleSwitch` (`inputs.slint`) — `checked`, `disabled`, `focused`; callback `changed(checked)`.
- `ValueSlider` (`inputs.slint`) — `value`, `minimum`, `maximum`, `suffix`, `disabled`, `focused`; callback `changed(value)`.
- `TextField` (`inputs.slint`) — `text`, `placeholder`, `disabled`, `focused`; callbacks `edited(text)`, `submitted()`.
- `SearchField` (`inputs.slint`) — `text`, `placeholder`, `disabled`; callback `edited(text)`.
- `CheckBox` (`inputs.slint`) — `checked`, `label`, `disabled`, `focused`; callback `changed(checked)`.
- `RadioOption` (`inputs.slint`) — `selected`, `label`, `disabled`, `focused`; callback `selected-changed()`.
- `Dropdown` (`surfaces.slint`) — `value`, `options: [string]`, `open`, `disabled`, `focused`; callbacks `selected(value)`, `opened(open)`.
- `Tooltip` (`surfaces.slint`) — `text`.
- `ContextMenu` (`surfaces.slint`) — `items: [string]`, `disabled-index`; callback `chosen(index)`; inherited `visible` controls display.
- `DialogFrame` (`surfaces.slint`) — `title`, `description`; callback `close()`; inherited `visible` controls display; place dialog content as children.
- `Toast` (`surfaces.slint`) — `message`, `tone` (`success`/`warning`/`error`).
- `CardFrame` (`surfaces.slint`) — `hovered`, `focused`, `disabled`; place card content as children.
- `ScrollArea` (`surfaces.slint`) — `content-height`, `scroll-y`, `disabled`; callback `scrolled(position)`; place scrollable content as children.
- `Chip` (`indicators.slint`) — `label`, `selected`, `disabled`; callbacks `clicked()`, `remove()`.
- `Badge` (`indicators.slint`) — `label`, `tone` (`accent`/`success`/`warning`/`danger`).
- `ProgressBar` (`indicators.slint`) — `value` (0–1), `indeterminate`, `disabled`.
- `ProgressRing` (`indicators.slint`) — `value` (0–1), `diameter`.
- `Avatar` (`indicators.slint`) — `initials`, `image-source`, `fill`, `size`.
- `Skeleton` (`indicators.slint`) — `radius`; set width and height on the instance.
- `EmptyState` (`indicators.slint`) — `title`, `description`, `icon`, `action-label`; callback `action()`.
- `ListRow` (`rows.slint`) — `title`, `detail`, `leading-icon`, `selected`, `disabled`, `focused`, `hovered`; callbacks `clicked()`, `trailing-action()`.
- `SettingsRow` (`rows.slint`) — `label`, `description`, `disabled`, `hovered`, `focused`; add a right-aligned control as a child.
- `ControlsGallery` (`gallery.slint`) — standalone screenshot gallery displaying the full control set and representative visual states.

All component files are kept below 500 lines. Fonts use Inter for controls; the gallery title uses Space Grotesk Bold. Glass fills and borders are tuned to the supplied PNG references; small state treatments not pictured use the accepted UI spec conventions.
