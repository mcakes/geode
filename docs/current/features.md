# Feature modules

Features expose tiles, pages, or row-menu actions. Each owns its domain state,
commands, presentation, and tests. Features do not depend on one another;
they meet through shared vocabulary, the shell contract, and the data service.

## Common lifecycle

This lifecycle applies to tiles. Diagnostics uses the shell's
[page lifecycle](shell.md#pages); Nemo and Move LHU use its
[row-menu action contract](shell.md#row-menu).

`geode-app` registers a `ModuleFactory` for each available tile kind. The shell
creates an occupant for a `TileId`, sends its initial visibility and stack
state, and later routes actions, find events, local commands, and asynchronous
deliveries through `TileContent`.

A module owns its domain state. It observes the shared `Frame`, requests data
through `DataHandle`, and prepares the immutable or retained model used by its
renderer. Hidden tiles may release subscriptions. A hidden following tile
(blotter, market data, timeseries, vol slice, scenario tiles) keeps its in-flight query, whose reply
applies when it lands unless a counter the tile follows moved since it asked;
such a reply is dropped, not applied. On becoming visible these tiles compare
followed versions and request anything stale. A closed following tile cancels
its query and answers any flip barrier still waiting on it. The pricer's own
hide rule is described with the pricer.

`park` comes once, before `closed`, when the shell is about to serialise a
tile's record and drop its occupant because the tile's workspace is moving
to another window or its window is closing: a module entity renders only
in the window that created it, so the record rebuilds the tile there. It
is called with a live context so a module queues the unsaved work a later
timer or close would have saved; the pricer queues its dirty sheet's save.
It is never called for a workspace switch within the window, a dock toggle
or a stack cycle, which only hide, nor for an ordinary close, which
rebuilds nothing. The default does nothing. The rebuilt tile starts from
its record as a restored tile does: staged results and in-flight answers
do not survive a move, and the module requeries when it is shown.

Every module follows these interaction rules:

- `:` changes only the focused tile; global changes use actions and palette
  flows.
- `/` routes find input to the tile when it supports local search.
- Pointer commands have keyboard equivalents.
- Insert-mode inputs own focus only while editing and blur before they close.
- Stack state is visible through the shared marker in the module header.
- Delivery matches are exhaustive so a new outcome cannot be ignored silently.

## User guide

`geode-guide` provides the `guide` tile, registered even when data setup fails.
It embeds `docs/user-guide.md` at build time and renders one heading's section
at a time with the component Markdown reader. The tile owns its selected
section, retained text state, contents menu, and section-find state; it performs
no I/O and answers frame flip barriers immediately. It neither follows nor
emits a link group.

The palette's **Guide: Split** and the tile picker's **guide** entry use the
ordinary module factory. **Contents** (`c`) lists chapters; `[`/`]` and
Previous/Next step through every heading, including subsections. Contents uses
the shared tile menu's navigation and Escape dismissal. The header's **⋯**
and `.` open the ordinary tile actions menu, including scrolling, navigation,
copy, and search clearing. Controls, the footer, tooltips, and menu rows show
live shortcut hints; keymap reloads update them, including unbound actions.
`j`/`k` and the arrows
scroll, Page Up/Down and Ctrl-B/F/U/D move by 80% of the viewport, `g g`/Home
and `G`/End reach its ends. Counts multiply moves. `y` copies the section as
Markdown. `:section <heading-anchor>` opens a section with completion;
`:section` returns to the introduction. Guide actions are remappable.

`/` previews the first case-insensitive matching section across the whole
guide. Enter keeps it; Escape restores the entry section and scroll position.
`n`/`N` cycle the matching sections. Matching text is highlighted in prose,
headings, tables, and code, and each section opens at its first matching block.
The footer gives the occurrence count and position among matching sections.
Escape outside the find prompt clears the search and its highlights.
Search reads displayed text, including phrases across inline formatting;
hidden link destinations and Markdown syntax do not match. Fragment links navigate directly to
their heading. Links to other repository documents display their label and
path as text; those documents are not bundled destinations.

Session state stores the selected heading anchor. Unknown or invalid anchors
fall back to the introduction. Scroll offsets, text selections, menus, and
searches are transient; restoring starts at the top of the saved section.
The content describes this build's default keys, not a user's remapped keys;
guide edits require rebuilding.

## Shared tile interaction

Modules build their popups, `.` action menus, in-tile y/n confirms and
notice lines from `geode-tile`, so each rule below holds in every tile that
has the surface. The pricer and market-data use all four, timeseries the
popups, menus and notice line, the vol slice viewer the popups and notice
line, the scenario tiles the menus and notice line, and the blotter the
notice line. Diagnostics has none of them.

- Grid motions and menu steps are the shared motion vocabulary; see
  [Motion](#motion).
- A popup is deferred above the tile's clip and snaps inside the window with
  an 8-pixel margin. An action menu occludes what it covers, so its hover and
  presses do not reach the tile beneath.
- A menu opens on its first enabled action (timeseries' range and frequency
  menus on the enabled value in force). Key hints resolve from the live
  keymap when the menu opens, when its rows rebuild, and when the keymap is
  republished, so an open menu follows a reload. An action the keymap binds
  nowhere shows an empty lane, or its `:` verb on a row that has one
  (`:price`, `:upload`, `:rebase`, `:revert`, `:auto hold`).
- Keyboard stepping lands only on enabled actions, clamped at either end
  without wrapping; from a row that is not an action it lands on the first
  enabled action. A pointer can light a disabled row, which takes no
  highlight fill. Enter or a click on a disabled row shows its reason and
  keeps the menu open; an enabled pick closes the menu before it dispatches.
  Rows rebuilt under an open menu keep the highlight on its row, or snap it
  to the nearest action.
- A confirm holds the keyboard: bare `y` or the prompt's Yes button
  confirms; any other key, chords included, cancels and is consumed, as does
  its No button; a pointer press anywhere else on the tile (the gap between
  the buttons included) or focus leaving also cancels. A press on a button
  moves no focus and does not cancel first, so the question stands until the
  click lands. A change that moves what the question is about
  withdraws it unanswered: neither the confirm nor the cancel action runs,
  and the prompt's blur is not heard as an `n`. Market-data withdraws on a
  delivery that moves the painted document or the draft and says so in its
  notice (`upload cancelled: a new document arrived`); the pricer withdraws
  on a `:` command with no notice of its own. Each answer blurs the prompt before it
  drops, and the shell's focus restoration path returns the keyboard to the
  tile. The question asks on a full-width bar under the tile header, not in
  it: it wraps onto as many lines as the tile's width needs and is never
  cut, and its Yes and No buttons never shrink, so a narrow tile still shows
  the whole question before it is answered.
- A notice is a status (muted), warning or danger line in the theme's text
  tones; which of a tile's notices shows is the tile's own precedence.
- A warning or danger notice can be dismissed: a click on it (the press
  stops there — no tile focus, no drag), or `escape` in normal mode once
  every other thing escape does in that tile (ending a selection, clearing
  a find or a `/` result, closing a popup, menu or field, answering an armed
  question from the palette) had nothing to do, which dismisses every
  warning and danger notice the tile shows. A count typed before `escape`
  changes nothing: each press peels one layer. A click and `escape` do the
  same thing to the same notice, and what that is depends on the notice:
  - A transient notice — what a module's transient slot holds, which the
    next verb or delivery replaces — is cleared, as escape always cleared
    it. Whatever it masked shows (the pricer's view fallback or scope
    refusal, the notices a vol slice refusal led), and repeating the key
    that set it says it again. Anything a key sets is transient. Each
    module's transient set:
    - the pricer's `notice`: a key's refusal or advisory (a dropped sort,
      deleted rows, a refused selection) and a load's advisory (`sheet
      'x' was not found; opened empty`, a sheet not removed);
    - market-data's `notice`: a verb's refusal or advisory, a document
      query failure, an unbuildable document, and the delivery-policy
      notices (a republish that moved the edits onto it, an upload
      cancelled by a new document);
    - the timeseries notice line: a verb's refusal or advisory, a series
      request refusal and a series query failure;
    - the vol slice's refusal, which leads the footer;
    - a scenario tile's refusal, which leads the footer;
    - classifications: a verb's outcome, `g c`'s `no classifications to
      switch to`, and the keys the session restore dropped;
    - the blotter: a dropped sort or selection and the restored view's
      refusal (cleared before the fallback view's first delivery, it is
      not raised again).
  - A standing notice — one the tile would report again: an error, a
    standing refusal, a derived or model notice, the upload error, the save
    notice — is hidden, not cleared: the tile keeps reporting it and nothing
    it reports changes. Identity is the notice's text and tone; when the
    tile stops reporting it (or its text changes) and it later comes back,
    it shows again. So a derived notice that every rebuild recomputes (the
    vol slice's `no CVI document for X`, a blotter query error repeated by
    each requery) stays hidden while it stands and returns only as news.
    The hiding is the tile's own (`geode_tile::notice::Dismissals`): render
    only filters, and each module forgets a dismissal at the seam where it
    prepares its notices.

  A status notice (`loading…`) is never dismissed and takes no press. With
  nothing to dismiss, escape in the blotter, pricer and market-data does
  what it did before. Classifications, timeseries and the vol slice had no
  normal-mode `escape` before; it now runs their `cancel`, which with
  nothing to dismiss does nothing, except that in classifications any
  dispatched verb, this one included, counts as the trader's first action
  and clears the session-restore notices. A dismissable notice takes the
  control door's hover and pressed states, and its tooltip shows the whole
  text and "click or ⎋ dismisses". The header's notices, the timeseries
  notice line under its header and the vol slice's footer notice line all go
  through this door; header notices are keyed by their own text and tone,
  never their position, so dismissing one hands no hover or pressed state
  to its neighbour.
- Every tile header is `geode_tile::header::frame`: 22 px at the design rem,
  the stack marker first, the module's own left side, then a right cluster in
  a fixed order — the mode icon, status items, notices, source times, the
  link chips, the health chip, `⋯`, and last the shell's close button (×),
  which closes that tile.
  Status items and notices shrink: each is one line, cut with an ellipsis
  when it does not fit, and together they take at most half the header
  (`TEXT_SHARE`); a cut notice shows its whole text in its tooltip. Source
  times, the link chips, the health chip, `⋯` and × never shrink. The left
  side takes what remains and clips, so neither a long left side nor a long
  notice pushes that fixed tail off the tile — it leaves only when the tile
  is narrower than the tail alone.
  A stale source time takes the warning text tone. It turns stale while the
  tile is idle, too: market-data arms a wake-up at its source time plus
  `stale_after`, and the blotter one per dataset time, each firing in turn so
  every time run turns stale at its own deadline. They are re-armed by each
  delivery, on show and on a frame flip, and dropped while hidden. A
  reload that changes `stale_after` sets the shared threshold before the
  frame flips, so that flip re-arms an idle tile against the new value. A newer delivery
  clears the wake-up's verdict, so it paints fresh. The health chip appears
  only while a source the tile reads is PendingTooLong (`pending`), Degraded
  (`degraded`) or Failed (`failed`); its tooltip names the worst source and
  its reason, with `+N more` for other unhealthy sources. Clicking it opens
  the diagnostics page and never closes it; it has no key of its own — the
  page's own binding (`mod+d`) is the keyboard route.
- The mode icon is a bare glyph, no fill, at the header's text size: a
  pencil in the floored warning text tone while the tile is in edit mode, a
  dashed selection square in the floored info text tone while it is in
  visual mode, nothing in normal mode or while the action menu is up. Each
  module reads it from the same `mode` its key context publishes (`insert`
  is edit), so the icon and the keys cannot disagree: the pricer and market
  data show both, the blotter only visual (it has no field), the timeseries
  tile only edit (while its add, expression, dates or color popup holds the
  keys; it has no selection). Its tooltip names the mode (`Editing`,
  `Visual selection`) and that `escape` leaves it. The tooltip names the
  default leaving key, `escape`, not a rebound one. Both colors clear 4.5:1
  against the background on every bundled theme.

### Motion

The motion keys are one shared vocabulary: the shell's `motion::*` actions
(palette category "Motion"), bound once in the builtin keymap and applied by
`geode_tile::motion` (see [shared motions](keymaps.md#shared-motions)). A tile
whose grid cursor takes motions publishes `grid`, and every grid motion is
bound under the one context `grid && (mode == normal || mode == visual)`, so
remapping a motion in the keybindings dialog changes it in every grid tile at
once. The blotter, the market-data panel, the line pricer and the vol
watchlist move on them, and so does the diagnostics page's cursor (rows
only). The rules:

- A bare `j`/`k` (`down`/`up`) wraps at the ends, except while a selection is
  live, where it clamps: wrapping past the anchor would invert the selection.
- Every counted move clamps, `1j` included.
- A bare `g g`/`G` goes to the first/last row; a counted one goes to that
  1-based row, clamped to the last (`5G` and `5gg` both land on row 5).
- `ctrl+d`/`ctrl+u` move 5 rows and `ctrl+f`/`ctrl+b` (and
  `pagedown`/`pageup`) 10, times the count.
- `h`/`l` clamp at the first and last column; `^`/`home` and `$`/`end` go to
  the first and last column.
- The arrow keys are bound beside the vim keys, so they move every grid tile.
- A grid with no rows or columns ignores every motion.

Each tile's own behaviour around the shared result:

- Market-data: any upward row motion from row 0 (`k`/`up`, `ctrl+u`,
  `ctrl+b`, `pageup`), bare or counted, enters the header attribute strip
  instead of wrapping when the kind has attributes (see
  [market-data](#market-data-documents)).
- Pricer: a motion dispatched from the palette while the entry bar, the cell
  editor or the action menu is open closes it first, then moves.
- Diagnostics: a bare `G` in the Log section resumes following the tail; any
  other row motion, a counted `G` included, stops following.
- Blotter: the column motions move its column cursor.
- VolMonitor: the column motions move its column cursor, which never
  rests on the pinned Underlying column (`^` lands on the first measure).
- Timeseries has no grid cursor and never publishes `grid`, so its own `h`/`l`
  pan the view and `g`/`shift+g` jump it to the start and end.

Menu and popup-list steps are the shared `motion::menu_down`/`menu_up`
(`j`/`down`, `k`/`up`), bound once under `tilelist`, which a tile publishes
while its `.` menu, or timeseries' series list or range/frequency menu, is
open. An open menu over a grid takes those keys and the grid stays put; a
count steps that many rows. What a step means stays the list's own: a menu
clamps over its enabled rows, the series list wraps like the chips.

### Autosized columns

The blotter, market-data, and pricer tiles fit their columns to their content
on `:autosize` or the palette's "Autosize columns" (`tile::autosize_columns`,
the focused tile only); `:autosize reset` returns to the configured or
default widths. Each tile runs one method for both doors.

- **Measure.** `geode_shell::colfit` counts the characters of the header and
  each cell and multiplies by JetBrains Mono's advance (0.6 em) at `text_sm`
  (0.875 rem). It adds the `XSmall` table cell's padding, read from
  gpui-component, and the 2 px cursor border. The rem is the window's when the
  command runs. Modules add their own cell chrome: the blotter's `px_1` and
  sort icon, and the tree columns' indent and chevron slot. Widths are clamped
  to 2.5–40 rem: at least about three characters, and never so wide that one
  long cell pushes the other columns off-screen. The fit runs once on the UI
  thread and never in render.
- **What is measured.** The blotter measures only the header and the rows in
  its window cache, which holds the window the table last asked to see.
  Formatting a whole snapshot would break the UI budget, so a wider value in a
  row that was never on screen does not widen its column. Market data measures
  and the pricer measure the rows in their windows, as the blotter does: the
  rows the table last asked to see. A wider value in a row that was never on
  screen, or in a collapsed package's legs, does not widen its column.
- **One-row tiles.** All three grids paint only the rows their window holds,
  and the table never reports a visible range of one row. A tile squeezed to
  exactly one row's height and scrolled away from its last window can paint
  that row blank until a scroll or a data change refills it.
- **Nothing to fit.** When there are no rows to measure, `:autosize` refuses
  with "nothing loaded to fit" and keeps the widths it already has. This
  covers a blotter with no snapshot or an empty result, a panel with no
  document or no rows, and a sheet that is still loading or empty. The
  palette action shows the same refusal as a notice. `:autosize reset` always
  runs.
- **Storage.** The delegate holds fitted widths in pixels, keyed by a stable
  column key: the blotter's column name (empty for the tree column), the
  market-data column label (`__row_axis` for row labels), or the pricer's
  vocabulary name (`__tree` for the tree). `column()` prefers a fitted width
  to the default, so every refresh keeps it. A key the current model lacks is
  ignored, and a new column gets its default width. The widths persist in the
  session record's `column_widths` table. A missing or malformed table
  restores as no fitted widths. A restored width is clamped to 25–560 px,
  the range a fit can produce at any font scale (2.5 rem at the 10 px rem to
  40 rem at the 14 px rem).
- **Blotter specifics.** Switching the blotter's view clears its fitted widths.
  A restored record whose view no longer exists opens the fallback view
  without them. A view over a computed dataset, such as the pricer's, is
  neither offered by `:view` completion nor opened by `:view`, which refuses
  with `view '<name>' is over computed dataset '<dataset>', which a module
  answers for; the blotter cannot show it`; a record naming one opens the
  fallback view with that refusal as its notice, which outlives the fallback
  view's first snapshot. The fallback (the explicit default, else the first
  configured view) skips computed views too, so a fresh tile never opens on
  one that sorts first. A grouping change drops the tree column's fitted
  width, because its labels and depths belong to the grouping, and keeps the
  other columns' widths.
- **Fitted beats configured.** A fitted width overrides the configured one,
  including a `presentation.width` or pricer view width changed later, until
  `:autosize reset` or a refit.
- **Limits.** Widths are pixels because `TableDelegate::column` has no window
  from which to rescale rem. After a font-size change, fitted widths behave
  like configured ones: run `:autosize` again. The blotter's header is painted
  in the UI font but measured with the mono advance, which usually
  overestimates it slightly. Market data keeps `col_resizable(false)`; the
  pricer's columns resize and reorder by pointer, on the open tile only, as
  its known gaps under "Pricing and the line pricer" describe. A blotter
  column dragged wider still returns to its fitted or configured width on
  the next refresh.

### Link groups

A tile may follow one of the shell's four link groups and emit into one (see
[link groups](shell.md#link-groups)). The shell owns membership and the
chooser (`mod+u`); a module stores no group. Every module tile paints the
shared header's link chips from its frame handle. What a module contributes
is two capabilities, `TileContent::follows()` and `emits()`, which decide
the rows the chooser offers its tiles, and its emission, which the shell
pulls:

| Module | Follows | Scope it posts | Board it posts | Posts nothing when |
|---|---|---|---|---|
| Blotter | Yes | Its base, its `:filter` layer while `[links] include_tile_filter` is on, then the cursor row's grouping path (plus a leaf row's own single values) | None | No snapshot has arrived, or the path passes through a NULL or empty grouping value (the tile header says so) |
| Pricer | Yes | Its base, then the grouping path of the cursor's group row (a line, leg or package adds its sole `underlying_ref`) | None | The sheet has no cursor row, or the path passes through a NULL or empty grouping value (the tile header says so) |
| Market data | Yes, by underlying | Its base, then its underlying as a one-value `underlying_ref` path | Its draft document, while the draft is not clean | The panel has no underlying, or it follows the group it emits into (its board still posts) |
| Timeseries | No | Does not emit | | |
| Vol slice | Yes | Does not emit | | |
| Scenario tiles | Yes | Does not emit | | |
| Watchlist | No | Its base, then the cursor row's name as a one-value `underlying_ref` path | None | No row is under the cursor: nothing shown, an empty list, or a filter keeping nothing |

The shell composes each posting as `base ∧ layer ∧ path`
([composition](shell.md#link-groups)): the base is the emitter's lane
scope, or the scope of a different group it follows (a tile emitting into
the group it follows composes over its lane); the layer is the tile's
`:filter` layer while `[links] include_tile_filter` is on; the path is
last. The "Scope it posts" column above is that composition. A total row
has an empty path and posts the base (and layer) alone, so resting the
cursor on it widens the group back to the emitter's whole view. A path
through a NULL or empty grouping value posts nothing: a scope cannot say
`IS NULL`, and dropping the level would widen every follower to all its
values. The group keeps its scope and the emitter's header shows `group A
not updated · book is NULL` until a pull that is not refused, until it
leaves or switches group, or until it closes. A module can emit before it has data:
the capability does not depend on loaded state, so a restored membership
survives a tile whose first answer has not arrived.

Following replaces the frame scope a tile reads with the group's. The
blotter, the pricer and the scenario tiles query under that scope. The market-data panel and
the vol slice viewer take their underlying from it: the scope's one
`underlying_ref` value (`geode_core::link::underlying_of`), or none when it
names zero or several. Because the composed scope carries the emitter's
base as well as its path, a group names one underlying only when the path
or the base fixes one: a total row over a lane naming several underlyings
names none, and a path value the base excludes gives an impossible scope,
which names none either. A timeseries tile never reads the frame's scope:
it neither follows nor emits and has no chooser at all. A blotter or pricer
set `:unscoped` ignores the scope of a group it follows, as it ignores the
workspace's, while its header still shows the chip.

A path level on a non-text column (the pricer's `strike`, `qty`, `barrier`
or a shift column, when the sheet is grouped by one) is emitted like any
other level. A pricer following the group refuses that scope explicitly
(`scope refused: 'strike' is not a text column, so it cannot be
selected by value`), while a blotter follower's SQL honours it.

The vol slice viewer follows without querying under the scope: it reads
the group's one `underlying_ref` value (`underlying_of`) as its underlying,
and reads the group's board for that underlying's `cvi_params` draft. The
board entry's `DraftMark` is what its draft chip shows (`cvi draft`,
`cvi draft · behind`, `cvi draft · sent`), since the rows cannot tell a live
edit from a held or sent one. See [Vol slice](#vol-slice).

## Blotter

`geode-blotter` renders any configured view as a collapsible hierarchy. The
data service returns grouped rows and attribution metadata in a `Snapshot`;
the pure blotter core resolves columns, builds visible rows, retains expansion by path, formats
the visible window, and handles cursor, find, and yank behavior.

Attribution metadata decides whether a measure is meaningful at each depth. A
non-attributable cell is shown as NULL rather than a plausible but incorrect
sum. The selected view, pinned grouping, unscoped mode, local as-of, and
filtering survive through the module's session record. Named colors come from
shared configuration; cursor, selection, expansion, and sort state are not
persisted by the tile.

The tile's grouping is, in order of precedence: a `:group <columns>` pin; a
`:group slot <n>` pin (the view's own grouping while that slot is empty);
the frame's grouping (its active slot or ad hoc chain); the view's own
`grouping`. The blotter always groups: an empty grouping would be one
grand-total row, so `:group none` (the pricer's flat-sheet pin), and
`none` anywhere in a column list, is refused with
`the blotter always groups: :group takes columns or \`slot
N\``. A bare `:group` refuses with `group needs columns or \`slot N\``.
`:group` completes the groupable dimensions and `slot`. While a pin holds,
a frame grouping change or slot switch does not regroup the tile; `:unpin`
follows the frame again at once. The pin is saved as `pinned` or
`pinned_slot`.

The `DataTable` delegate paints a prepared row model. Rendering does not
recompile columns or format the whole dataset. Each delivered snapshot builds
a candidate column plan so presentation changes are recognized even when the
column names and indices are unchanged. The shared window cache holds the
visible window; named colors reuse resolved base and sign variants until their
definitions or theme inputs change.

Publication watches are scoped to the datasets the view reads. Global frame
changes use the flip barrier: promotion requires the staged snapshot's followed
counters to match, including watched data and configuration. Local pins exempt
the corresponding frame changes; tile-local requeries clear any staged result.
Hiding a blotter keeps its view query in flight and applies the reply while
hidden, unless a followed counter moved since the query was asked: that reply
is dropped and the tile asks again when shown. Closing it cancels the query
and answers the barrier. A view the configuration no longer defines is shown
as `view '<name>' is not configured` and answers the barrier at once rather
than holding the other tiles to the deadline; a late outcome for the old view
is dropped, and the reload that defines the view again is the retry.
Restored filters are parsed for syntax, with malformed expressions dropped and
logged. Interactive `:filter` commands also validate column names against the
current schema and derived dimensions.

An ungrouped dimension column (a `dimension` column the grouping does not
contain, such as `strike` beside a position tree) shows its value where every
row beneath agrees, a muted `mixed` where they disagree, and blank where none
has a value. Sorting on it puts values first, then `mixed`, then blanks, in both
directions; `y` yanks `mixed` as the word; the selection footer never totals a
dimension column. See [ungrouped dimension
columns](data-path.md#ungrouped-dimension-columns). A numeric dimension such as
`strike` sorts by number and paints its exact value, never rounded by the text
format.

A dimension value that `value_colors` maps paints in that value's color (a
named color, or an inline hue or token). A tree label is a value of the
grouping dimension at its depth, so `L1` under `lhu` takes `lhu`'s mapping
for `L1`, never another level's; the gutter number, indent and chevron keep
their own paint. A `dimension`
column's unanimous value takes its color too. `mixed`, blanks, the grand
total, measures, headers and the selection footer are never value-colored.
Muted states (`mixed`, non-attributable, determined non-additive, the `/`
table's context rows) win; otherwise the value's color wins over the column's
own `color` (`sign` or named), which wins over the foreground. A value has no
sign, so a `tint_sign` color paints its base. The name is looked up when the
visible window is prepared, not in render; a mapping or definitions reload
re-prepares the window, and the `/` table drops its held cells when it is
installed under a different mapping.

`g m` opens a panel on the cursor row's `underlying_ref`, the column every
panel kind accepts. The blotter reads it from the grouping path, a shown
column, or the hidden context column the data service adds; a row above the
column's grouping level, a mixed value, or a NULL value leaves it absent, and
a row holding no registered context column (an `lhu` subtotal, say) opens the
plain tile picker.

Emitting into a [link group](#link-groups), the blotter reports the cursor
row's path, its `:filter` layer and its `:unscoped` flag, and the shell
composes them over the tile's base. The path is one value per grouping level
down to the cursor row; a leaf row (the deepest grouping level) adds its own
single-valued columns after it, omitting a NULL or mixed one, while a group
row adds nothing beyond its levels. The total row's path is empty, so it
posts the base and layer alone. A NULL or empty grouping value on the path
refuses: the group keeps its scope and the tile header names the column. A
tile with no snapshot yet posts no scope. Only the cursor row is read, never
the selection. Every cursor move, tree change, delivery, `:filter` and
`:unscoped` tells the shell to pull, and so does the promotion of a snapshot
held behind a flip barrier, which no delivery paints; a pull that finds the
same scope writes nothing. The blotter posts no documents.
Following a group, it queries under the group's scope in place of the
workspace's, composed with its own `:filter` layer.

`g .` opens the shell's [row menu](shell.md#row-menu) on the cursor row,
hung just under it: a section per value that some panel or action takes
(`underlying_ref · SPX`) listing the panels and actions that open on it. When the cursor row has
scrolled out of view the menu hangs at the tile's top-left instead. A
right-click on a row's cell, or on the row beside its cells, opens the same
menu at the pointer, the clicked column's section first when that column is
a dimension the row carries (a click beside the cells counts as the
cursor's column). Blank space below the data opens nothing. A right-click
inside a `V` row selection keeps the cursor and the selection; anywhere
else it clears any selection and moves the cursor to the clicked row first.
A row with nothing to offer shows `no actions for
this row` instead. The menu's [`Color…`](shell.md#color) row sets the
color a value paints in (named colors, presets, a custom hue, or a new named
color): the clicked column's value when that column is a
text dimension (a `utf8` dimension or key column, or a derived dimension),
else the row's own value, the grouping column's at the row's depth (`L1`
on an `lhu` subtotal, `lhu` being a `utf8` dimension). The grand total
stands for no value of its own.

A row carrying a single `position_ref` or `instrument_ref` (from the grouping
path, a shown column, or the hidden context column) gets an "Open in Nemo" row in that column's section.
Picking it opens `nemo://position/<id>` or `nemo://instrument/<id>` (the id
percent-encoded) through the OS and shows `opened <url>` in the status bar;
it opens the row the menu was opened on, never the rest of a selection. A
subtotal whose rows hold several positions has no single `position_ref`, so
it offers no Nemo row.

The header is the shared 22 px strip. The view, grouping, state chips
(`pinned`, `unscoped`, `filtered`, a tile as-of), the frame's `AS OF` warning
and the in-flight `…` sit on the left and clip when the tile is too narrow.
The grouping reads as its levels joined by ` / `, or a muted `ungrouped` for
no levels (a view without `grouping`); the tile's title reads `view ·
ungrouped` likewise, never a dangling `view · `.
Dataset times sit in the header's right cluster with the health chip,
which covers the datasets of the tile's current snapshot; the notice sits
before them. The chip's question moves with each delivered snapshot: a view
over other datasets drops a chip for the old ones at once. The blotter has no
`⋯` menu.

"Edit column in view…" and "Edit column in schema…" list the blotter's
planned non-tree columns with the cursor's column highlighted
(`TileContent::tile_columns`). Hidden columns and dimensions folded into the
tree are not in the plan and are not offered; reach them through the dialogs.

Motions follow the [shared rules](#motion); the column motions (`h`/`l`,
the arrows, `^`/`$`, `home`/`end`) move the blotter's column cursor.

### Selection

`V` (`blotter::visual_rows`) selects whole rows from the cursor; `v`
(`blotter::visual_block`) selects a rectangular block of cells. Pressing the
other key while a selection is live switches its kind at the same anchor;
pressing the same key again clears it. Every motion extends the selection to
the new cursor position instead of moving alone, and a bare `j`/`k` that
would otherwise wrap clamps at the grid's ends instead — wrapping past the
anchor would silently invert the selection. `y` yanks the selection as TSV: a
row selection copies every column with its header row, and a cell block
copies only its own columns, still with their header.

The anchor is a tree path plus a column name. Sorting, column moves, and
live redelivery preserve that identity and recompute the range to the current
cursor in display order; the intermediate rows or columns can change.
The anchor is the end the selection started from, which may be the range's
last row. If the anchor's row is no longer shown — collapsed, filtered out,
narrowed away — the selection clears and the tile reports "selection cleared:
anchor row no longer shown"; if a block's anchor column is hidden or removed
from the view, it reports "selection cleared: anchor column no longer shown".
No neighbouring row or column is guessed. A row selection never depends on a
column, so hiding one leaves it in place.

While a selection is live, the footer leads with its extent (`12 rows × 3
cols`) and then shows each selected measure column's label and total, parted
by hairlines. The label takes the column's own color, as its header does; the
total is painted the way that column's cells paint the same number (bullish or
bearish for a `sign` column, the sign variant of a sign-tinted named color), in
the grid's monospace face. The footer shows the total only — no count, mean,
or extremes. The total is computed over the selection's top-most rows only: a
group row already carries its children's total, so counting a child as well
would double it. NULL and NaN values do not contribute. A contributing
`DeterminedNonAdditive` value produces a muted `—†`; a summable column with
no contributing values shows `—`.

Whether a column adds up at all is a separate fact, decided by the query
compiler and carried on the snapshot's column metadata (`ColumnMeta::summable`):
only a plain measure whose schema aggregate is `sum` is summable. A `min`,
`max`, or `any` measure, a derived expression (a ratio of sums is not a sum),
a joined column, and anything unmarked are not. Such a column shows a muted
`—‡`, and the footer adds "‡ this column does not add up". This refusal takes
precedence over `†`. Attribution alone
cannot decide this: a `max` measure's values belong to their rows, yet the
total of two maxima is meaningless.

The mouse reaches the same states the keyboard does. A plain click anywhere
on a row, including the empty space beside its cells, clears any selection
and moves the cursor; shift+click extends one, starting a block
from the cursor or, from the line-number gutter, rows. A drag selects
continuously, and whether it selects rows or a block is decided by where the
press that started it landed — the gutter starts rows, a cell starts a
block — so a drag that did not begin with a press on a cell or the gutter
selects nothing. The first `escape` clears the selection alone; a second
clears the `/` narrowing and the find; only with none of those does escape
dismiss the header's error notice.

Limitations: a selection is always one contiguous row range or rectangle —
there is no multi-range selection — and there is no paste; `y` is yank-only.

### Move LHU

A row carrying a single `position_ref` also gets "Move LHU…"
(`positions::move_lhu`, from `geode-positions`) in that column's
[row menu](shell.md#row-menu) section, after "Open in Nemo". It moves
positions to another LHU in the position system named by
[`positions.toml`](configuration.md#position-service-configuration); without
one the row is disabled with `no position service configured`.

When the row the menu opened on is inside a `V` row selection, the move takes
every selected top-most row, in display order; otherwise it takes that row
alone. A `v` block selection never rides along. Every acting row must name
exactly one `position_ref`: a selection holding a subtotal over several
positions disables the row with `{n} selected rows hold several positions`,
`n` counting the rows that name none.

Picking it opens a choice dialog, "Move to LHU", over the live `lhu` values,
unscoped, reading `loading…` until they arrive. When every moving position
already shares one LHU (the row's own `lhu` without a selection, or the
`lhu` every selected row names), that LHU is left out. No values left closes
the dialog with `no LHU values to move to`. A pick asks `Move {n}
position|positions to LHU {x}?`: `y` or `enter` sends one command and `n`
or `escape` sends nothing.

The move is request-then-wait: nothing on screen changes when it is sent.
The status bar reads `moving {n} position|positions to LHU {x} · sent`, then
the position system's answer replaces it: `… · accepted`, or `move to LHU
{x} refused: {reason}`. A refusal before the command reaches the position
service reads the same way, with the data service's or the position
worker's reason (`position service busy`, say). The grid regroups only
when a later snapshot carries the move; in the demo that is the next poll
of the rewritten risk files, and a cross-book move keeps the old `Book`
(see [the demo position system](data-path.md#the-demo-position-system)).

## Market-data documents

`geode-documents` owns typed wire-format parsers and writers. A parser produces
`DocumentRows`, the shared struct-of-arrays representation, without opening a
file or socket. `geode-data` knows only the `DocumentKind` trait; `geode-app`
registers the concrete CVI and dividend document kinds, the kind actions, and
one panel factory per accepted panel.

`geode-marketdata` renders a document as either a matrix or a flat typed table.
Panels are configuration (`panels.toml`, see
[configuration](configuration.md#market-data-panels)): a `PanelSpec` names
the dataset, document kind, axes, value columns, header attributes, slices,
formats, and offered kind actions. CVI and dividend ship as builtin panels; a
desk or user panel over a declared document dataset and a registered document
kind becomes a new tile kind after a restart. Kind actions are registered
code: CVI's two, reanchor and recalc forward, are not built, so their menu
rows are disabled and the tile answers "not built yet". A refused panel is
not a tile kind; a saved tile of that kind restores as a placeholder and its
session record is kept for a later restart. `MatrixIndex` (labels, row states
and row sources, no cell text) is rebuilt on a delivery, structural edit or
selection bulk step. The delegate's window holds the rows the table last
reported, refilled over that range on every install. A one-cell commit refills
that one window cell; editing a
Sent draft rebuilds to clear sent styling throughout the grid. Yank, a
selection's TSV and find format through `MatrixIndex::format_cell` on demand,
so they include rows off screen. A fuzzy `/` result table formats only the
rows it shows, through `MatrixIndex::md_cell`, as the table reports them.

Edits live in a `Draft` whose `DocumentBase` contains source time and an
optional store generation. Different source times indicate different data;
equal times also differ when both generations are known and unequal. If
either generation is unknown, comparison falls back to source time and
cannot detect a same-time republish. When a document exists at the selected
as-of, production queries report its generation for live and historical reads.

The default Hold policy retains the base snapshot when available after a
differing delivery. `:auto` selects how unsent edits handle the transition:

| Policy | Effect on unsent edits |
|---|---|
| Hold | Enter Behind and retain the base when available until explicit rebase or revert |
| Rebase | Move edits by row and column labels, reporting labels that cannot be resolved |
| Replace | Discard edits and report how much unsent work was replaced |

A Behind draft whose base is retained stays editable: cell, attribute, row,
step and bump edits land against the painted base, the draft stays Behind,
and `:rebase` later carries every edit onto the delivered generation by label.
Upload stays available with a warning; see [uploads](#uploads).

Changing policy does not retroactively apply it to a held delivery. Redelivery
of the same generation does not trigger it, and the first usable delivery
after session restoration uses Hold. If the saved base is unavailable, a
restored Behind draft paints the delivered grid while withholding unresolved
cell edits, and every edit route refuses (`the draft's base is gone — :rebase
or :revert first`) because the painted grid is not the one those edits were
keyed to. Automatic rebase also holds when the
incoming document has no rows. Sent drafts follow the separate echo rules
below. A snapshot that cannot build a valid grid leaves the last usable model
and draft unchanged and reports the error.

An older historical generation can put a draft Behind just as a newer live
generation can. Returning to the base restores Editing. A same-time republish
that changes the draft's state produces a notice because its timestamp alone
cannot show the change: Hold offers `:rebase` and `:revert`; automatic rebase
reports that the edits moved. Replacement and dropped-edit notices take
precedence. Redelivery of the same generation and returning to the base do
not produce a republish notice.

The document request follows the frame's as-of and publications of the
panel's own document, through the flip barrier. Hiding a panel keeps its
request in flight: the reply applies while hidden, answers any barrier the
panel was enrolled in, and showing it again asks only if the as-of or the
document moved meanwhile. A reply asked under an as-of or document the panel
has since moved past is dropped rather than applied, so no update policy runs
against it. Closing the panel cancels the request and answers any open
barrier still waiting on it.

Base-snapshot retention and same-day group-guard capture require exact
equality of the source-time/generation pair. They do not use the weaker
unknown-generation fallback: a snapshot with a known generation cannot be
assumed to be a saved base whose generation is unknown.

The module supports numeric, date, text, and closed-choice cells, row
insertion/deletion, and kind-specific actions. Integer cells parse directly
to `i64` and retain that type through drafts and upload assembly, preserving
values above 2^53. Bumps on integer cells use checked integer addition and
refuse fractional deltas or integer overflow; all candidate results are
validated before any edit is written. Bump deltas themselves are parsed as
`f64`, so their precision is limited by that representation. See the
[crate guide](../../crates/geode-marketdata/README.md) for grid, popup, and
command-parser contracts. The `.` action list follows the
[shared menu rules](#shared-tile-interaction): its key hints are the live
keymap's and follow a keymap reload while it is open, the update-policy and
kind-action rows included; `Upload`, `Rebase`, `Revert edits` and the three
policy rows (`:auto hold`, `:auto rebase`, `:auto replace`) fall back to their
`:` verbs when unbound, and the other rows to an empty lane. A disabled row's
reason becomes the notice.

The header is the [shared frame](#shared-tile-interaction): kind badge,
underlying and attributes on the left; then the state, incomplete rows, echo,
the upload error and the notice (both header notices,
dismissable), the source time (`HH:MM:SS
stale` in the warning text tone once stale), the health chip, `⋯` and ×. The
header's health chip covers the panel's dataset. Escape ends a selection,
then a find, and only then clears the notice and dismisses the upload
error.

A panel opened through an add (palette, tile picker, `open_with`, duplicate)
with no underlying opens the underlying picker at once; a restored panel does
not. Every panel kind accepts `underlying_ref` from the cursor's dimension
context.

The panel moves on the [shared motions](#motion). The header attribute
strip sits outside the wrap cycle: `k` (or `up`) on row 0, bare or counted,
enters the strip when the kind has attributes. From the strip, a downward
motion returns to row 0 at the column the cursor left from; `g g`/`G` return
to the grid at that column, uncounted to the first or last row and counted to
row N. A live selection's motions clamp and never enter the strip.

`i` and Enter open a cell or header attribute editor with the caret at the
end of its text. `I` (`shift+i`) opens it with the whole text selected, so
typing replaces it and one backspace clears it. Both routes also work over a selection and use the same edit guards;
date fields and choice pickers open as usual.

`[ui] line_numbers` adds a gutter beside the grid's pinned column: the row
label when shown, otherwise the first value column. The column widens for the
gutter while cursor borders, draft fills, and deletion marks stay on the data
cell. Numbering includes inserted and deleted rows in painted order. Relative
mode uses absolute numbers while the cursor is in the header attribute strip.
Numeric and date editors retain the displayed value's alignment and text origin
inside the cell. Opening a header attribute editor preserves the value box's
top and height. Date fields retain its width; text fields may grow. The
attribute strip supplies the frame, so neither editor adds input chrome.

Dividend row labels use the ex date and a same-date ordinal (`<date>#n`).
Rebase drops cell edits and deletions in a same-date group whose row count
changed, because the old ordinal may identify a different dividend. The draft
captures group sizes from its painted base before rebase or session save.
Restored drafts without these saved sizes cannot apply this guard. A reorder
within an unchanged-size group remains undetectable and can move an edit to
the wrong dividend.

Session drafts store cell edits with row and column labels, allowing restore
to resolve them against a delivered grid. `base` stores source time and
`base_generation` stores the generation when known. Parked drafts use the
same encoding, preserving identity across underlying switches. A missing
`base_generation` restores as unknown and uses the source-time comparison
fallback. Attribute serialization has a separate type ambiguity: a text
attribute that looks like an ISO date restores as a Date.

### Selection

The panel's grid selection follows the [blotter's](#selection): `V`
(`marketdata::visual_rows`) selects whole rows and `v`
(`marketdata::visual_block`) a rectangle of cells; the other key switches
kind at the same anchor and the same key again clears. While a selection is
live the tile reports `mode == visual` (see [context
predicates](keymaps.md#context-predicates)); motions extend it and clamp at the
grid's edges, never wrapping and never entering the header attribute strip.
The strip and the row-label column are never members. The first `escape`
clears the selection alone.

The anchor is the row's label and the column's name, so a redelivery, an
inserted row, or a rebase keeps the same cells selected. An anchor no longer
painted clears the selection with "selection cleared: anchor row no longer
shown" (or "anchor column", for a block); no neighbour is guessed. Switching
underlying clears the selection, because the next document's terms can carry
the same labels and a selection must never carry over to another document. A
click on a header attribute leaves the grid and clears it without a notice.

The selection tint, the theme's selection color, overlays each cell's own
edited, sent, or deleted fill (it never replaces it) and sits under the text;
the cursor keeps its border inside the tint. A row selection tints its labels
and every column. The footer shows the extent alone (`2 rows × 3 cols`), with
no totals: a vol or forward ladder does not add up.

In visual mode the verbs are single keys; the doubled normal-mode forms
(`y y`, `y c`, `d d`) are not bound there.

- `y` copies the selection as TSV and ends it. A row selection copies a
  header line (the row-axis name where labels are shown, then every column)
  and each row as `y y` would; a block copies its own columns' header and
  cells, with no label.
- `d` deletes every row of a row selection and ends the selection. When
  every selected row is already deleted it refuses and keeps the selection.
  Over a block it refuses with `d deletes rows — use V` and keeps
  the selection, rather than deleting whole rows the block only partly covers.
- `:bump <delta>` with no axis moves every selected number by `delta` and
  keeps the selection; `:bump <delta> row|col` keeps its cursor-relative
  meaning and ignores the selection. It notices `bumped N cells`. Like a live
  step it is all-or-nothing: a fractional delta over a selection that
  includes an integer column writes nothing.
- `i`, `I` or `enter` opens the editor on the cursor cell, and refuses exactly when
  that cell refuses (a deleted row, a document with nothing to edit) or is
  not a member of the selection (below); it does not look for another member.

On a pivot panel, a row selection's edits skip each term's leading slice
values (forward, atm, skew), which is `:bump row`'s rule: a term's ladder
moves without its forward. A flat panel has no slice values, and a block is
exactly its rectangle. The copy and the tint still cover the slice values.
Because they are not members, `i` on a slice value inside a row selection
opens no editor and says `slice values are not in a row selection — use v`:
the typed value or the steps would otherwise land in the ladder while the
cell the editor showed stayed as it was. A block over the slice columns
edits them.

While the selection editor is open, its members are the edit's operand. The
verbs that would move or end the selection under it — a motion, `V`/`v`, the
`escape` action and `y`, each reachable from the palette in insert mode —
refuse with `finish the edit first — enter or escape`. A delivery that no
longer paints the anchor still clears the selection; the editor then acts on
its own cell, and its arrows nudge the text.

**One typed value.** With a selection live, committing the editor — typed
text, a date field, or a choice picked from the popup — writes the value to
every selected cell that accepts it. A number cell parses it by its column's
declared type, a date cell as a date, a text cell as trimmed text (blank is
refused where the column is required), and a choice cell only when it names an
option exactly: a bulk write has no popup to rank a near miss. Deleted rows
and cells that refuse are skipped and counted, `set 5 cells, skipped 3 (2
deleted, 1 wrong type)`. Every member is judged before any write, so when
nothing accepts, the commit is refused with the editor still open and the
draft untouched. An untouched `enter` writes nothing and closes the editor,
so a no-op gesture never copies one cell's value across the selection:
text still equal to what the editor opened on, a date field no digit was
typed into whose date is unchanged, or `enter` on the option the cell
already holds. Stepping a date or moving the choice highlight is a change;
a click on a choice row is always a pick. A commit that settles (written,
or an untouched `enter`) ends the selection, as `escape` would; a refused
commit keeps it with the editor open.

**Live steps.** On a number cursor cell with its text untouched, the editor's
arrows (`up`/`down`, `shift+` for ten) step every selected number in the
draft at once, so the grid shows the block as it moves; the header reads
`stepped N cells +S` with the running total. Each cell moves from its exact
current value by one unit of its column's displayed places, or by 1 on an
integer column, and is never rounded to the painted grid: snapping would
silently rewrite each cell's unpainted decimals. Empty, deleted, and
non-number cells are skipped and counted. Each press is all-or-nothing: if
any cell refuses (an overflow), nothing is written. A step refuses while the
draft is Behind with its base gone or its upload echo differs, as every edit
does.

- `enter` on the untouched text keeps the steps and ends the selection.
- `escape` restores the draft exactly as `i` found it, provided the steps are
  still its last change and the painted document has not moved; a delivery
  held Behind meanwhile stays reported, and a draft that was Sent comes back
  Sent with its echo check. A click elsewhere, a row verb, or a
  switch of underlying closes the editor the same way. If an automatic rebase
  moved the painted document, the steps are kept and the header says `steps
  kept: the document moved`, because the pre-edit draft is keyed to a grid
  no longer shown. If anything else changed the draft meanwhile (a revert, an
  automatic replace, `:set`), the editor closes silently and leaves the draft
  as it is.
- Typing makes the edit absolute. The typed value replaces the steps; a cell
  that refuses it returns to its pre-`i` value rather than keeping a
  half-step. The exception is a painted document that moved while the editor
  was open: then the steps stay, the typed value is written over them, and
  the notice reads `set N cells; steps kept: the document moved`. From then
  on the arrows nudge the editor's text alone.

**Mouse.** A shift+click makes a block from the cursor as it was before the
press to the clicked cell, or a row selection when it lands on a row label
or the line-number gutter. A drag selects
continuously from the cell it started on; where the press landed decides the
kind, and a drag that did not start on a cell, label, or gutter selects
nothing. With a selection live, shift+click extends it. A plain click anywhere
on a row, including beside its cells, clears the selection and moves the
cursor, so a double-click with a selection live opens a single-cell editor. A
press inside the open editor's own cell belongs to the editor (caret
placement, text selection, a date segment or separator): it neither cancels
the edit nor starts a selection; `escape` cancels.

Limitations: a selection is one contiguous row range or rectangle; there is
no paste; `space` is not bound in visual mode, and the choice step reached
from the palette acts on the cursor cell alone; the footer shows no totals.

### Uploads

`:upload [target]` and the action list's `Upload` row send the edited document
to a configured egress target. Upload requires a complete Editing or Behind
draft, an eligible target, and no other upload in flight from the tile. Both the frame
and the painted generation must be live. A live frame can still show a
historical generation while a requery is pending or after it fails; uploading
that document would overwrite untouched rows with old values.

Arming confirmation assembles the rows and snapshots the draft. The confirm
bar shows the target and counts of changed cells, attributes, added rows, and
removed rows. Bare unmodified `y`, or the prompt's Yes button, submits that
snapshot after rechecking the live frame, live painted generation, and full
draft equality. Every other key cancels and is consumed, including chords; so
does No. A pointer press anywhere else on the tile or loss of focus also
cancels. A delivery that changes the draft or painted generation,
or a switch of underlying, withdraws the prompt unanswered. The prompt is the
shared `geode_tile::confirm` door.

A Behind draft uploads its held base with its edits, which replaces the newer
delivered document upstream: the deliberate route for restoring an older fit
with changes after a bad newer one. The prompt opens with `overrides update
HH:MM —` naming the generation it replaces, and `y` is the override.

Transport success marks the draft `sent HH:MM` only if the current draft is
still Editing or Behind and equals the submitted draft, including its base. Failure
keeps the draft editable and shows `upload failed: <e>`. Service admission,
transport success, and a stored echo are separate stages; see
[document uploads](request-delivery.md#document-uploads) for delivery limits.

Upload state belongs to the submitting underlying. Switching underlying gives
up that draft's echo check and parks it as Editing, even if its upload is
still in flight. A later outcome for an underlying no longer shown produces a
notice naming it and leaves the visible draft alone. Session restoration also
restores nonempty drafts as Editing; upload status and echo tracking are not
saved.

A Sent draft checks a delivery against the submitted document once its base
differs by the source-time/generation rule above. Reusing a cached differing
echo requires exact pair equality, including whether the generation is
known. Content comparison ignores row order and minted row labels, compares
attributes, and allows one ULP for floating-point values. Matching contents
clear the draft and show `sent HH:MM, confirmed HH:MM` until the next edit.
This is a content match, without an upstream correlation id.

Different contents retain the draft over its base and show `echo differs
(N rows)`; an attribute mismatch counts as one additional row. An uncomparable
document shows `echo not comparable: <why>` and is held too. Edits remain
refused until `:rebase` makes an unsent draft on the held generation or
`:revert` discards the draft. The ordinary update policy does not apply while
Sent. Rebase is refused while awaiting an echo with no differing generation
held.

Uploads replace the whole document with no concurrency check: the last writer
wins. A generation that arrives upstream after the panel's last delivery can
be overwritten. An echo delivered before transport success follows the
ordinary Editing update policy. If that changes the draft, the later success
cannot mark it Sent.

### Link groups

A panel emitting into a [link group](#link-groups) posts where it is and,
while its draft is not clean, the draft document it paints.

Its path is the panel's underlying (the first part of its document key) as
a one-value `underlying_ref` path, which the shell composes over the
panel's base like any emitter's: the panel has no `:filter` layer, so a
panel following nothing posts its lane's scope ∧ its underlying. A panel
with no underlying posts nothing, which leaves the group's scope as it was.

The board entry is the panel's draft document: its dataset, its document
key, and the rows the upload builder assembles from the painted base, the
installed index and the draft, whole, as `:upload` would send them. It is
posted while the draft is not clean, so an `Editing`, a `Behind` and a
`Sent` draft are all on the board: the board shows exactly what the panel
paints. The entry carries that state as its `DraftMark`, since a follower
cannot tell the three apart from the rows. A clean panel posts no document,
since a reader has the delivered one. `:revert` takes the document off the
board. A draft the builder
refuses (an inserted dividend row with no amount, say) posts no document;
the scope is still posted.

The assembled rows are cached on the document key, the painted base
snapshot (by allocation) and the draft. A pull with none of the three moved hands
back the same allocation, which the frame reads as no change: no document
walk and no board write. A republish at the same source time is a different
snapshot under an unchanged draft and is reassembled. A refusal is cached
the same way, so a draft that cannot be assembled is not re-walked on every
pull. No edit route touches the cache; an edit costs nothing here until the
shell pulls.

Every route that moves the underlying, the draft or the painted document
notifies the tile, which is what tells the shell to pull. That includes a
one-cell commit, which refills its cell through the table entity, and a
refused `:upload` that cancels an open selection editor and takes its live
steps back out of the draft.

A panel also follows, by underlying only. While it follows a group its
underlying is the group scope's one `underlying_ref` value; the rest of the
scope is ignored. Only the first part of the panel's key is compared, and a
switch sets a one-part key. A scope naming zero or several underlyings
leaves the panel on none, the empty state, rather than on an underlying the
group no longer selects. Every frame notification compares the two, and a
change goes through the ordinary key switch, so a dirty draft is parked
under its underlying as on any switch; the switch's request answers the
flip barrier on delivery, and a move that keeps the underlying, or leaves
none, answers it at once.

While following, the group owns the underlying. `u`, `:underlying` and
`:key` refuse with `following A — set the underlying there`; a picker
opened before the panel joined the group refuses its pick the same way;
the `⋯` menu's `Load underlying…` row is disabled with the reason
`following A`; and a panel added while following does not prompt for an
underlying. Unfollowing keeps the underlying the group last gave. The
session still saves the panel's underlying; a restored follower opens on
its group's restored underlying instead, read when the panel is built,
since session restore records the follow before any tile exists and
notifies nothing.

A panel that follows and emits into one group posts no scope there, only
its board: its underlying is the group's own, and composed over its lane,
as any such emitter is, `lane ∧ underlying` would replace a co-emitter's
narrower path (a blotter's book and grouping levels) and widen every
follower of the group. Following one group and emitting into another, it
posts its underlying over the followed group's scope as before.

The vol slice viewer reads a group's `cvi_params` draft from the board (see
[Vol slice](#vol-slice)); no other tile reads the board, so a posted
dividend schedule is not displayed anywhere else.

## Timeseries

`geode-timeseries` owns a chart tile composed from source series and arithmetic
expressions. Its pure model tracks slots, range, frequency, axis mode,
statistics settings, cursor, and viewport. Mutations return a `Changed` bitset
so the retained tile can distinguish fetch, query, chart, chrome, and session
work. Popup state belongs to the retained tile, separately from the model.

Runtime responsibilities are split by module:

| Module | Responsibility |
|---|---|
| [`tile`](../../crates/geode-timeseries/src/tile/mod.rs) | Entity state, frame observation, actions and local commands, header preparation, chart cache, and rendering |
| [`tile::data`](../../crates/geode-timeseries/src/tile/data.rs) | Fetch and query submission, delivery freshness, and last-good results over `geode_tile::following` (the barrier staging and promotion rules), with the post-step `release_view` after each promotion and delivery |
| [`tile::pointer`](../../crates/geode-timeseries/src/tile/pointer.rs) | Chart hit testing, wheel navigation, pan and split drags |
| [`tile::popups`](../../crates/geode-timeseries/src/tile/popups.rs) | Popup transitions, keyboard handling, commits, cancellation, and focus |
| [`popup`](../../crates/geode-timeseries/src/popup.rs) | Popup state types and rendering over `geode-tile`'s row shell, anchoring, menus and notice |

Settings and tiles obtain configured fetch sources from the shell-published
`SeriesSettings` global. A configured source is not proof that its adapter
started successfully. Fetch requests ask for the selected range; the data tier
subtracts covered spans. Completion is broadcast by `(identity, source)` and
updates affected slots. Visible affected tiles requery on every successful
completion, including zero new rows. Failed requests retain the last good
chart and report a notice or failed slot.

A series is named by its chip label: its identity, with `@source` only when
the source is not the configured default. Slot numbers stay internal (session
keys, request tags, element IDs) and never appear on screen or in anything the
trader types. `:rule`, `:color`, `:yaxis`, and `:remove` act on the selected
series, or on a series named first (`:color VIX 2`, `:remove
SPX.close@demo_rest`); the word count tells the two apart, so `:color spx`
sets the selected series' color. A bare identity also names a series when it is
unambiguous; otherwise the command is refused with the matching labels, and
with no selection and no name it is refused outright. An expression has no
name, so it is reached only by selection. Completion offers the names where
one may go.

Expressions reference source series by the same names, and only source
series: an expression cannot reference another expression, so there is no
expression ordering and no cycle to refuse. A name that fits more than one
series, including a pair loaded twice under two rules, is refused rather than
resolved to either. A long expression's chip label is cut to 24 characters
ending in `…`.

Beyond `+ - * /` and parentheses, an expression may call functions and read
one value of a series with `[k]`. Every node has a shape, series or scalar,
checked before anything is sent: a number is a scalar, a name is a series,
arithmetic with any series operand is a series, a fold of a series is a
scalar, and `x[k]` of a series is a scalar (`A[0]` is its first value,
`A[-1]` its last, past either end NULL). A fold or an index of a scalar is
refused by name (`mean needs a series`, `[k] needs a series`), as is a wrong
argument count or a count outside 1..=10,000; a `k` beyond 1,000,000 either
way is refused as the literal is parsed. A word followed immediately by `(`
is a call and must name a function; any other word is a series name.

| Functions | Kind | Meaning |
|---|---|---|
| `first last min max mean median std sum count` | fold | one number over the queried range, NULL skipped; `std` is the sample deviation |
| `abs log exp sqrt` | pointwise | per bucket; `log` of a non-positive, `sqrt` of a negative and `exp` of an argument above 709 are NULL |
| `min(x, y, …)`, `max(x, y, …)` | pointwise | least and greatest per bucket; NULL where any operand is |
| `diff pct cum lag(A, n)` | along | change from the previous point, that change over the previous value (NULL when it is zero), running sum, the value n points back |
| `sma rmin rmax rstd z ema`, each `(A, n)` | rolling | over the last n points; NULL until the last n points are non-null, never a partial-window figure. `z` is `(A - sma) / rstd`; `ema` is the adjusted span-n exponentially weighted mean over the last 5n points, under the same last-n guard, and a NULL earlier in the 5n span is skipped |

Scalars fold over the queried range, not the visible window, so a pan never
reshapes a series and `A / A[0]` is "rebased at the range start". A series is
its bucketed points: a bucket with no point is not a row, so "previous" skips
gaps and a daily series' Monday `lag(A, 1)` is Friday. An along or rolling
function runs over the points of the series its argument reads, so
`sma(A, 5) / B` is a five-point mean of A even where B is sparser; only the
final expression is narrowed to the join. A series-shaped expression paints
on the inner join of the buckets of the series it reads as series; a folded
operand does not narrow it (`A / mean(B)` keeps every bucket of A). A
scalar-shaped expression (`mean(A)`, `A[-1] - A[0]`) paints as a flat line
over the union of the buckets of the series it folds. Every function lowers
to SQL inside the one read transaction; a window over a window and a fold
over a derived series each take an intermediate CTE of the slot's own, so
the statistics statements repeat the expression unchanged. An expression
whose lowered SQL would exceed 64 KiB (deep nests of guarded operators
repeat their operand text) is refused as too large to compile rather than
built.

The expression field (`x`, or `e` on an expression) completes loaded series
names and the function names, each written with its `(` so the caret lands
inside the call; a series is the only thing an expression may reference. The
name at the caret is the run the expression tokenizer reads as one reference
(an identity with an optional `@source`), so `SPX.close/VI` completes `VI`; a
caret just before a name's first character is in that name, and a caret in a
number offers nothing. Loaded names that name exactly one series are ranked
against it with the `:` line's matcher; an empty name (an empty field, or
after an operator, a parenthesis or a space) offers every one. The list hangs
under the field over the chart, showing at most eight rows that scroll with
the lit row.
When no unambiguous source names are available, it shows the add-series hint;
this also happens when duplicate loaded pairs leave no usable name.
Tab writes the lit name over the
name at the caret and repeated Tab cycles the same list; Shift+Tab cycles
back, and a first Shift+Tab writes the last. The lit row is the name last
written. A row click writes that name the same way and leaves the keyboard in
the field. Enter first writes in a typed name that is not exact but matches
exactly one loaded name, then commits; with several matches it commits the
text as typed and the resolver names the unknown reference, and the list is
re-ranked against the expanded text. Each completion is one edit in the
field's undo history. A caret moved without typing, including after a Tab,
re-ranks on the next Tab, not before; the list itself shows the ranking from
the last edit. A change of the desk's default source relabels an open list.

One help line sits under the field, in the slot the inline error uses. While
a name is being typed it describes the lit row: a function row shows its
signature, result shape and one-line meaning (`sma(series, n) · series · mean
of the last n points; blank unless all n have a value`), a series row its name and
`series`. Otherwise it describes the innermost call the caret is inside, with
the argument the caret is in marked (`sma(series, n)` with `n` marked after
`sma(VIX, `), or `A[k]` inside index brackets; a bare parenthesis inside an
argument is transparent (`sma((A + B), 3)` still shows `sma`), and at top
level the line is blank. The error line takes the slot while it stands, and
typing, which clears the error, gives the line back. The line follows typing,
arrow keys and a click that moves the caret; the signature spells a series
argument `series`, a count `n`, a pointwise argument `x`, and `min`/`max`
their variadic `…`. Each meaning is a claim about the lowering in
`geode-data`, including when a value is blank.

A tile's session table is written with `version = 2`. A table with a missing
version or one below 2 may name series in expression text by slot handle (`s3`), and restore
rewrites each handle: a source slot's handle becomes its full
`identity@source`, never the bare identity, so a later change of the default
source cannot retarget it; another expression's handle becomes that
expression's text in parentheses, recursively. A text with no handle is read
as current text. An expression that cannot be rewritten (a cycle, a handle to
a slot the session no longer holds, or a series no name can pick out) keeps
its slot and saved text, shows as failed with the reason, is never queried,
and is saved back marked so a later restore tries again; editing it with `e`
replaces it. Slot numbering continues past every number such a text names, so
a retry can never pick up a newer series that happened to take that number.

Series queries return aligned points, percentiles, bins, and coverage.
Expression slots may narrow results to buckets shared by their operands.
Delivery tags reject superseded queries. Results requested under a pending
frame flip are staged until promotion is allowed. This coordinates ready
results, but the barrier timeout can release them while lagging tiles still
show older data. The tile follows frame as-of changes and ignores grouping
and scope. Hiding keeps a series query in flight, and its answer applies
while hidden unless the followed as-of moved since it was asked, in which case
it is dropped. Returning a hidden tile to visibility refetches its source pairs
(hidden tiles hear no fetch completions), and the refetch's completion
requeries; the show itself queries only if the as-of moved while hidden.
Closing the tile cancels its series query and answers any open flip barrier;
fetches run on. A zoom or pan queued behind an in-flight query is dropped if
the tile is hidden before that query lands; the reshow's refetch completion
requeries the current view, and if that fetch fails nothing asks again until
the next change.
The tile's `/` handler does not implement local find.

The series list, add picker, expression editor, custom dates editor, the three
menus (action list, range, frequency), and color picker share one `Popup`
owner. The list has no text field; input popups
own their fields and key routing. Closing uses one cleanup path and blurs a focused input before
releasing it. Series and add-picker rows share geometry, theme treatment,
identity, and pointer handling, while supplying their own labels, controls,
and activation behavior. The dates editor uses separate date-field rows;
the expression editor renders inline below the header in the tile body.

`geode-chart` is independent of series and shell concepts. It is a kit and
one element per chart type. The kit's window-free core owns scales, axes,
layout, the view window, time and linear x ticks, mark geometry, hit-testing,
decimation, and palette derivation; its paint half owns the pane frame, the
axis painters and the stroke builders the elements share.
`timeseries::ChartElement` paints an immutable `ChartModel`: polylines over a
session or continuous time axis, with percentile rules and density bars.
`xy::XyElement` paints an immutable `XyModel`: lines, solid or dashed and
optionally shaded down to zero, and point marks with a range bar over a
linear x axis that can run reversed, with a crosshair that snaps to a quoted
point. Both paint through gpui-component's plot surface in up to two panes.
Paths and chrome are cached by the values that affect them; cursor movement
does not rebuild the data model. The timeseries tile hosts the time chart and
the vol slice viewer the xy element. `spark::Spark` is the grid-cell glyph: a
sparkline or term glyph with an optional end dot and marked point, on its own
or a column's shared y-range, with no axes, grid or tooltip; the
[VolMonitor tile](#volmonitor) paints its spark columns and the band's
sparklines with it.

The header's `⋯` button, a chip's right-click, and `.` open the action menu.
It offers popup openers, actions for the selected slot, `Frequency…`, toggles,
and view reset. It opens on its first enabled action, and keyboard stepping
skips disabled rows, separators, and headings. A pointer can rest on a
disabled row, which has no highlight fill; choosing it shows its reason and
leaves the menu open. Enabled actions close the menu before dispatch. Key
hints are the live keymap's and are re-resolved when the menu opens, when its
chrome rebuilds, and when the keymap is republished; an action the keymap
binds nowhere shows an empty lane.

The header is the shared 22 px strip; its health chip is the worst health
over the series' sources. The header shows the range and the frequency as two
triggers, `1y ▾` and `1d ▾`; an absolute range shows its dates,
`2025-09-26 – 2026-09-26 ▾`. Each trigger opens its own menu under it and
stays filled while that menu (or, for the range, the dates editor) is up; a
second click closes it. `r` and the range
trigger open the range menu: the seven presets written out with their short
labels, then `Custom dates…` (`c`). `f` and the frequency trigger open the
frequency menu: the six frequencies with their short labels. Short labels are
text, not keys; `c` paints as a key. Both menus tick the value in force and
open with the highlight on it (on `Custom dates…` while the range is absolute).
The shared menu keys (`j`/`k` or the arrows) move, Enter or a click applies
and closes, and Escape closes; a second `r` or `f` closes its own menu. A
frequency the 500,000-point cap refuses over the current range, as resolved
under the frame's as-of, is a disabled row reading `over cap`; choosing it
shows the full cap message as the notice. The
rows follow range, frequency, and as-of changes while the menu is open. A
preset the cap refuses at the current frequency is refused when chosen, with
the reason as the notice and the menu left open. `:range` and `:freq` remain
the typed routes; no key steps the frequency.

`Custom dates…` opens a two-field date editor under the range trigger. It
opens on From's day segment and a digit types into the date at once. Tab
switches fields; Enter applies both dates, and a backwards range or an
unfinished segment is refused inline with the editor left open. Escape returns
to the range menu with the highlight on `Custom dates…`; a second Escape closes
the menu. The editor holds the keyboard, so the tile reports insert mode while
it is open.

An outside press closes a popup only if it is still the one up, so pressing a
trigger or `⋯` over another popup swaps popups rather than closing both.

Pointer controls and keyboard actions use the same model operations and
change processing:

| Pointer action | Effect |
|---|---|
| Click a series chip / its swatch | Select the slot / toggle its visibility |
| Right-click a series chip | Select the slot and open the action menu |
| Click the range / frequency trigger | Toggle the range menu (or close the dates editor) / toggle the frequency menu |
| Click a range or frequency menu row | Apply it and close, or show a disabled row's reason |
| Wheel over a plot | Dominant vertical motion zooms about the pointer; dominant horizontal motion pans; ties zoom |
| Drag a plot / the band between panes | Pan / adjust the split |
| Click Add or Compose in an empty tile | Open the corresponding editor |

Chart drags end on release, including a release outside the chart, or on a
move with no button held. Movement outside the chart surface is not tracked.
Modified presses and subsequent presses in a multi-click do not start chart
drags, leaving those gestures available to the shell. Right presses focus the
tile before its context menu handles keys.

A slot's color is a palette index (`1`–`5`), a `[colors]` name, or an absolute
`#rrggbb`. Palette and named colors follow the theme. Absolute colors receive
no theme or contrast adjustment. Sessions store them as lowercase six-digit
hex; malformed hex restores the slot's default color. The slot record's key is
`color`; a record saved under the old `colour` key still restores, without a
notice, and the next save rewrites it. Color names beginning
with `#` are reserved. `c` cycles the palette, starting at color 1 from a named
or absolute color. `:color [series] <1..5|name|#rrggbb>` sets the color
directly; an explicit hex remains absolute even if it matches a palette color.

The action menu's `Color…` row opens a picker at the selected slot's chip.
Its featured swatches capture the five palette colors and all named colors
as resolved when the picker opens. Picks are quantized to opaque 8-bit RGB:

- A pick within one step per channel of the slot's currently painted color
  leaves its color setting unchanged.
- Otherwise, a pick within that tolerance of a featured swatch retains its
  palette or name identity. The nearest swatch wins, with the first on a tie.
- Other picks become absolute colors, with alpha discarded.

The tolerance preserves palette and named choices through the component's hex
field conversion. Swatches and entered hex commit and close; sliders apply
live and stay open. Escape or an outside click closes without undoing slider
changes. Picks target the slot that opened the picker even if the cursor moves;
removing that slot closes it. Picker focus puts the tile in insert mode so hex
input does not invoke single-key tile commands.

Each slider change rebuilds the chart model and clears its path cache. Measured
daily and hourly fixtures fit the frame budget; the 500,000-point fixture does
not. See the [measurement log](../perf.md) for conditions and timings.

`geode-widgets` contains the shared segmented `DateTimeField`. Its pure state
and key routing are separate from a painter that receives presentation values,
allowing the market-data panel, pricer expiry editor, timeseries date editor,
and as-of dialog to share behavior without depending on each other. Hosts own
commit, cancellation, focus, and timezone conversion. A valid stored date can
still have incomplete pending digits: hosts call `complete_pending` before
committing and report its segment error. Segment display text is allocated by
`segments()` and cached by the host for painting. See the
[widget integration contract](../../crates/geode-widgets/README.md#host-integration).

`geode-widgets::cell` holds four stateless glyphs for dense grids, each a pure
core that decides the numbers and a painter that draws them from the host's
preformatted text and a paint struct of theme colors the host builds. The
change chip paints the signed number in its sign's color on a tint of that
color, alpha by the move's size over the column's largest finite move, up to a
ceiling the host sets (the VolMonitor's is a quarter: the number carries
the sign, the tint only says how big). The percentile slider fills a track to
the rank with quartile ticks; its marker takes the warning color at or beyond
0.10 and 0.90. The bar from zero
grows from a center axis on the value's sign side, its length the value's
share of the column's largest magnitude. The heat tint puts one hue behind the
number, alpha by its position in the grid's range, and no tint at all when the
range is flat. Every glyph keeps its number; a missing or non-finite value
paints the number alone. The chip and the bar take the sign the host displays,
which follows the rounded value, so a change shown as `0.0` is neither tinted
nor barred; the host passes the slider's rank at display precision. Slider
tracks and bar axes start at the cell's leading edge, so they line up down a
column whatever the width of each number. The [VolMonitor tile](#volmonitor)
tile paints its companion chips, the tint behind a single view's level and
the band's heat range with them, and a view's `level = "heat"`,
`companion = "bar"` and `companion = "slider"` columns with the heat tint
(over the column's present levels, group means included; the book vega
column always heats, by the magnitude of the vega so a large short book
is as hot as a large long one, and against the rows at its own depth, so
members scale against members and groups against their peer groups, a
group's vega being its members' sum), the bar (a rank
barred by its side of the median) and the slider (under the percentile
metric; a chip under z or moves, with the readout noting `slider needs the
percentile metric`). A tab with no columns paints its strip and an empty
state and asks the board for nothing.

## Vol slice

`geode-volslice` paints one underlying's volatility smiles: a curve per
active expiry for each loaded kind, over an x coordinate the trader picks.
It computes no vol, coordinate or density. Every curve, chain x and density
comes out of the data tier's vol door (`DataHandle::vol_slices`) as a
`VolResult`; subtracting two delivered vols for the difference pane is the
only arithmetic the module does.

**Kinds.** Three, fixed, in header order with the digit that toggles each:
`cvi` (`1`), the published CVI document as of the frame; `cvi draft` (`2`),
the followed group's board draft for the underlying, read now whatever the
as-of; and `chain` (`3`), the option chain's mid vols as hollow diamonds,
the plot's ground inside them, over the bid-ask range as a thin bar at
half the color's alpha painted under every curve, so the quotes read as
beads on the smile rather than a picket beside it. A one-sided quote (an
absent side is NaN) paints as a half bar. The published curve is solid and
the draft dashed, both in the expiry's color; the chain takes the expiry's
companion, a lighter-weight shade of the same hue (less chroma, a step of
lightness away), so the published curve and the quotes are told apart at a
glance. The step goes
toward the background (paler) on a theme where every one of the first 24
expiries can keep its contrast that way, and toward the foreground for
every expiry otherwise (darker on most light themes, lighter on dark
ones): one chart never mixes the two. Both curves are the vol model's
slices at the expiry, whether or not the document has params there: the
model interpolates between terms and extrapolates past them, so every
strip expiry has a curve (the strip's kind digits still mark where each
document has its own terms). A chip per
loaded kind sits in the header, its digit named in the tooltip rather than
painted beside it; a hidden kind's chip is muted and its own jobs leave
the batch. The underlying and the coordinate before the chips are
triggers with a `▾`: the first opens the underlying picker under itself
(a second press closes it; following refuses it as `u` is refused), the
second a menu of the four coordinates under itself, the shown one ticked,
where a pick sets that coordinate as `:x` does. An unset diff chip reads
`+ diff`; while densities show, a `density` chip names the right axis and
its click turns them off. Source identity is absent from the chain's rows, so
there is one chain kind however many sources publish chains.

**Strip.** A column beside the chart lists the sorted union of every loaded
kind's expiries, none before today, each with the digits of the kinds that
have it and a dot in its color, filled when the expiry is active.
`j`/`k` move the cursor; `space` (or `enter`) solos the cursor's row, and
`ctrl+space` or `shift+space` adds it to the shown set or takes it out; the
last active expiry cannot be taken out, and the refused key asks nothing.
On a focused tile a click solos a row and a ctrl+click, shift+click or
right-click adds or removes it. On macOS the platform delivers ctrl+click as
a right press with control cleared, so the right press is what makes
ctrl+click work there; the tile offers no row menu, so the shell's
right-press route only focuses. A left press holding alt or cmd is left to
the shell (its `mod` drags tiles), and the click that merely focuses the
tile changes nothing else (`TileContent::set_focused`). The first strip, and a restored set
naming no listed expiry, front the first row. The cursor rests on the first
active row of a first or restored strip, so the lit row and the filled dots
agree; a strip rebuilt under it keeps the cursor on its expiry wherever that
row moved, and falls back to the first active row only when the expiry
left. The column takes the width its rows need, so the three mark lanes
are never cut off. A tile reading no underlying of its own shows `no
underlying` with an `Underlying…` button on `u`'s path; a follower shows
`no underlying in A` and no button.

**Expiry colors.** An expiry's color comes from its strip position, so it
keeps its color as others are toggled. Neighbouring expiries, the ones that
look most alike as curves, are made to look least alike in color: position
`p` takes the OKLCH hue of the theme's first chart color plus `p` golden
angles (about 137.5°), at the mean lightness and the median chroma of the
theme's five chart colors (chroma floored at 0.10), each passed through the
readable
floor against the background (`geode_chart::core::palette::HuePalette`).
Adjacent expiries are about 137.5° apart and no hue repeats; positions 8, 13
and 21 apart come closest (about 20°, 12° and 8°).

**Coordinates.** `x` cycles moneyness, log-moneyness, delta and strike, and
`:x` names one. Delta runs reversed, puts on the left; pans and zooms go
through the axis's scale, so a reversed axis moves the way it reads. A
coordinate change resets the view to the new extent, padded to that
coordinate's narrowest span (a chain strike gap for strike).

**Curves.** Each curve is evaluated at 1,000 strikes, packed toward the
forward by the model, spanning the CVI's node ladder, widened to the listed
chain's lowest and highest strike wherever a chain is loaded at that expiry,
shown or hidden, so a curve is drawn at least as wide as the quotes and hiding
the chain does not move its extent. Past the node ladder the demo model
continues the smile's end slope, floored at its minimum vol; a steep wing that
reaches the floor kinks there, and its density shows the kink.

**Densities.** `shift+d` (the tile's binding beats the workspace's
duplicate) asks each visible curve's density, painted on the right axis in
the curve's color at a fixed lower opacity, with the region between it and
zero shaded at a small fraction of that (the chart's fill opacity, a tint
the smiles stay legible over). A negative lobe (a butterfly violation)
shades up to zero from beneath. The density is per unit of the shown
coordinate, so its area is about one in each; where delta saturates the
point is NaN and paints as a gap in both line and shading. The demo model
packs a curve's points toward the forward on the scale of σ√t, so a
short-dated density keeps dozens of points across its width however wide
the chain, and reads as a smooth hump.

**Difference.** Several ordered pairs of loaded kinds can be shown at once,
in a lower pane under the vol pane, its split stepped with
`[`/`]` or the divider. A pair and its reverse are never both on: turning
one on turns the other off. `d` opens a ticked chooser of every ordered
pair, following the shell's dimension picker: it opens with the shown pairs
ticked, `space` or a row click ticks or unticks the highlighted pair,
`ctrl+x` unticks every pair, `enter` or the Apply row applies the ticks,
and `escape` or a click outside discards them. An untouched, empty tick set
applies the highlighted pair alone; `ctrl+x` counts as a touch, so
`ctrl+x enter` shows none. The header chip names one or two pairs and reads
`diff · N pairs` past two. `:diff <kind> - <kind>` toggles one pair and `:diff off` turns every
pair off (`none` is read as `off`). Pairs paint, and list in the legend and
tooltip, expiry by expiry in the order they were turned on, each labelled
`<pair> <expiry>`.

The differences axis autoscales to what the view shows, so a pan or a zoom
rescales it. Its zero is ruled as a solid line in the label ink, apart from
the dashed grid, whenever the domain crosses zero, so a difference's sign
reads at a glance. Fixed, it keeps one y domain whatever the view: `:ylim <lo>
<hi>` sets it in the axis's own units (`-0.02 0.02` is ±2 vol points) or
with a `%` suffix per value (`-2% 2%`), refusing a range whose lower end is
not below its upper or a value that is not a finite number, and `:ylim off`
(or `auto`) frees it. The action menu's `Fix difference y-axis` row
(`volslice::fix_diff_y`, also in the palette) freezes the domain the axis
shows at that moment, widened outward to the axis's tick step so the frozen
axis holds everything shown and ends on tick values, or frees a fixed one;
with no difference shown it refuses `no differences shown`. While fixed,
the header shows a chip such as `y −2%…2%`, the stored ends to four
significant digits, whose click frees it. Values past the domain are clipped to
the pane and still read in the tooltip. `0` resets the x view only. The
density axes always autoscale.

- Curve minus curve is at equal strike: the minuend is evaluated dense and
  the subtrahend at the minuend's strikes through `Grid::Job`, so the two
  never interpolate; it is a line at the minuend's x.
- Curve minus chain is at the chain's strikes: the curve is evaluated `At`
  them and the difference sits at the chain's x as points with whiskers.
  `curve − chain` is `curve − mid` with a bar from `curve − ask` to
  `curve − bid`; `chain − curve` is `mid − curve`, from `bid − curve` to
  `ask − curve`. A one-sided quote's missing side leaves a half bar.
- Jobs two pairs share are asked once per expiry: the dense curves, the
  chain's map, and a curve's evaluation at the chain's strikes.
- Every difference keeps its expiry's hue. Pairs at one expiry are told
  apart by mark first (two curves are a line, a pair with the chain is
  points with whiskers); of the two pairs with the chain, `cvi`'s takes the
  expiry's color and the draft's the companion.
- A pair keeps its jobs when one of its kinds is hidden.

**Underlying and following.** The tile reads its own underlying (`u` opens
a picker over the diagnostics catalog's `cvi_params` and `option_chain`
underlyings; `:underlying` sets one) unless it follows a link group, when
it reads the group's single `underlying_ref` value and `u` and
`:underlying` are refused naming the group. A group naming none or several
underlyings paints `no underlying in A`. A group's scope is its emitter's
base composed with its path (see [link groups](#link-groups)), so it names
one underlying less often than the cursor row alone would: a blotter total
row over a lane naming several underlyings, or a path value the lane
excludes, names none. A tile added with no underlying
and no group prompts with the picker at once. Following is compared through
`FrameView::following()` on every frame notification, since following a
group whose scope was never written moves no version; while following, the
group's scope generation counts as a change. A scope change that still names
the underlying whose documents are loaded asks nothing when no read is out,
nothing is held for a flip, and neither the as-of nor a watched publication
moved since the loaded documents were read (both reads succeeded, under the
same as-of and publications): the documents depend on nothing else, so the
tile answers the flip at once, from a show too, rather than holding it
behind two reads of what is on screen. Documents kept on screen beside a
failed or refused read do not qualify, so the scope change is their retry.
A change of the underlying, or of anything else it follows, refetches. A
change of group, joining or leaving, clears the painted curves and moves the
vol tag before asking again, on show if the tile was hidden: the old group's
draft, painted or still in flight, would otherwise sit dashed under no draft
chip, and stay there if the requery failed.

**Data flow.** The CVI document (full key) and the chain (one-part prefix,
every expiry) are read in sequence under one `FollowingQuery` tag, both
keyed by the tile: the query pool keeps one request per key and the flip
barrier one entry per key, so two concurrent reads would supersede each
other. The pair is one barrier arrival. When both have landed the tile
plans one vol batch for the active expiries and swaps the painted model
when its answer lands, reading results by position against the plan. A
board change (a new draft, or the same draft under a new mark) is never
staged behind a flip: it submits a batch at once, and a draft joins only
beside its own underlying's documents. Hiding keeps the reads in flight;
closing cancels by key, the vol batch included.

**Failures.** The footer shows the first notice and a count of the rest,
in the danger tone. A refusal (`u` while following, a fix with no
difference shown, a disabled menu row) leads, in one slot that the next
verb acting on the tile clears; `no underlying` and `no underlying in A` alone are an
empty state, painted muted. A failed job is one notice (`no cvi curve at
<date>: <why>`) and the rest of the batch paints; one cause behind every
job is said once, in the outcome's words, and a difference failing only
because its source curve failed adds none. Each pair naming a kind that is
not loaded is the notice `diff <pair>: <kind> is not loaded` rather than an
empty lower pane.

The header names the underlying whose documents are on screen, not one
still being asked about, so a document read in flight or failed never puts
a new name over another underlying's strip and curves. The exception is
the vol round trip after new documents install (see the limitations). A
refused read or batch is worded `document request refused: …` or `vol
request refused: …`, and the next change retries. What stays depends on
whose picture is on screen:

- A refused or failed read (a refused chain read fails the fetch, which
  still answers the barrier) for the underlying on screen keeps its last
  good picture. One for another underlying clears the documents, the strip
  and the curves; the header then names the underlying asked for.
- A refused batch keeps the painted curves only when they were built from
  exactly the documents now loaded: the same underlying, CVI document,
  chain, and draft under the same mark. Curves built from anything else (a
  new underlying's install, a draft that left or changed mark, a
  publication that reinstalled the documents) clear; the strip, chips and
  header stay, so the next change still has a batch to ask.

**Action menu.** `.` (in the diff chooser too, which it replaces), the
header's `⋯` button, or a right press on the chart's plot of a focused tile
opens the shared tile menu (a right press
that only focuses the tile does nothing else; the strip's right press keeps
adding or removing a row). Its rows, each naming the key that reaches its
action in normal mode: `Underlying…` (disabled while following, naming the
group), `Coordinate: <current>`, the three kinds as ticked toggles (a kind
with nothing loaded reads `(not loaded)` and still toggles, as its digit
does), `Densities`, `Difference…`, `Fix difference y-axis` (ticked while
fixed) and `Reset view`. While the menu is up those keys are inert: the
menu holds the keys, and a row's key acts once it is closed. The shared `j`/`k` and arrows step its enabled rows, `enter`
or a click picks, and `escape` or `.` closes it; a pick closes the menu and
dispatches the row's action through the path its key takes, and a disabled
row's pick shows its reason as the refusal notice while the menu stays. The strip's keys stay out while
it is up.

**Session.** The tile saves its coordinate, hidden kinds, densities, split,
and while set its underlying, active expiries, shown pairs (`diffs`, in
order), view and fixed differences domain (`ylim = [lo, hi]`); the cursor
is not saved. An unreadable value drops its key
with a notice. A session saved with a single `diff` pair restores it as the
one pair shown.

**Limitations.**

- Expiries before today are dropped by the viewer only; the dataset
  headline can still pin to an expired document.
- The flip barrier covers the two documents. The vol batch follows them, so
  the curves swap one vol round trip after the flip releases; for that
  round trip the header, chips and strip already name the new underlying
  over the old curves.
- An expiry's color is its strip position's, not its place among the
  active expiries. A draft that adds a term shifts every row after it, so
  those expiries change color while the draft is loaded. Positions 21 apart
  sit about 8° apart in hue and can look alike if both are shown.
- On macOS, `ctrl+space` may be taken by the system's input-source
  shortcut and never reach the tile; `shift+space` is the same verb.
- Keyboard zoom anchors at the view's centre, the wheel at the pointer.
- A standing `vol request refused` notice is retried by the next state
  change (a key, a draft edit, a publication), not by a group scope change
  that keeps the underlying.

See the [crate guide](../../crates/geode-volslice/README.md) for the key
table, session keys and module map.

## Scenario tiles

`geode-scenario` paints aggregated scenario risk for whatever the frame or a
followed link group selects: a matrix of one measure over axes, or a ladder
of measures down one axis. It sums nothing itself. Every cell and every Σ
comes from the data tier's grouped query.

**Kinds.** One tile kind per accepted shape in `scenarios.toml` (see
[Scenario shapes](configuration.md#scenario-shapes)). The builtin five are
`vega_kt` (Vega K/T), `vega_spot` (Vega by maturity), `spot_ladder`,
`by_maturity` and `rho`. A builtin shape over a dataset the schema does not
declare (every one, when the demo layer is absent) is withheld with an
info-level log line, not a configuration error, and its kind does not
appear. A desk or user shape over an undeclared dataset is an Error. A tile
keeps its shape for life. The palette rows (`Vega K/T: Split`), the tile
picker and the row menu (`Open Vega K/T`) use the shape's title. `g m` and
the row menu open any kind on the cursor row's underlying. The launch writes
the tile's filter layer as a dimension selection
(`[filter.dimensions] underlying_ref = ["SPX"]`), the layer `:filter clear`
removes, and the header shows `filtered`.

**Query.** The tile queries the derived view `scenario:<kind>`, which the
app registers with the data service for each accepted shape. Each answer is
a chain of up to three reads under one `FollowingQuery` tag and the tile's
key, so the flip barrier sees one arrival:

1. The axis domains: one distinct read per axis, unscoped and restricted to
   the dataset. They are read again only when the dataset's data counter or
   the effective as-of has moved.
2. The main query at full depth, with the subtotal and total rows.
3. For a matrix with a Σ row, the totals query.

A refusal at any step is a danger notice, and the next frame notification
asks again. Hiding the tile keeps the chain in flight; closing it cancels by
key. See [the data path](data-path.md#queries-and-time-travel). The tile
follows:

- the scope, unless `:unscoped`;
- the as-of, unless pinned by `:asof`;
- its dataset's publications;
- the config revision.

It never follows the frame's grouping. A followed-group change drops the
picture and asks again.

**Grid.** The label column is pinned left. Columns run in axis order (an
axis `columns`) or measure order (a ladder); rows run in axis order. The
domain is the dataset's, so the matrix holds still as the scope moves. A
label the scope lacks shows blank cells. The Σ row and the Σ column exist
only along bucket axes, never along a scenario axis. They are read from the
snapshot's subtotal and total rows and from the totals query, never summed
from cells. While the main and totals generations disagree, the Σ row is
blank until a delivery where they agree. A diffed column has no Σ. The
`rho` matrix has two columns axes, which add a group header row (the outer
axis) above the column heads. A ladder whose measures carry units puts each
measure's name in a header row above its unit: the table gives every header
row one row's height, so a name and unit stacked in one head would clip. A
column's default width holds its widest text, Σ included, so a total longer
than the cells keeps its sign; a fitted `:autosize` width replaces it.

**Paint.** Heat is a diverging fill by magnitude. The domain is per column
for a ladder (each column its own unit) and matrix-wide for an axis
`columns`. The fill runs from a floor of 0.06 to a cap of 0.55 of the
bullish or bearish token, mixed in OKLCH. The text over a fill is moved
until it is readable. Zero cells, blank cells, Σ cells and the base row's
diffed cells take no fill. `p` toggles between heat and plain. Text takes
the sign colors from the bullish and bearish tokens, or a named color
through the measure's `format.color`. A reloaded `colors.toml` reaches an
open tile with its next picture, which the reload's requery brings.

**Currency.** A tile starts in USD when any painted measure has a `_usd`
twin. `c` toggles between USD and native without a requery. A shape with no
twin starts native, and `c` refuses with `no USD twin for <measure>`. When
the last picture lacks the column the other mode reads, `c` (or `m`) is
refused with that column (`snapshot lacks 'vega'`) and the tile keeps its
mode and picture, so the chip never names a mode the cells are not in. Native
over a scope that mixes currencies puts the chip in the warning tone with
the tooltip `native sums across currencies`. A dataset without a `currency`
dimension never warns.

**Diff.** On a shape with `diff`, the base row is highlighted and stays
absolute. Every other row shows value minus base for the configured
measures. `m` toggles diff. When the scope has no base row, the tile shows
absolutes and the standing notice
`diff: no base row (<axis> = <base>) in scope`. A diff measure whose base
value is NULL also stays absolute and reports the same notice.

**Keys.** These are the default bindings in normal and visual mode:

| Key | Action |
|---|---|
| `h` `j` `k` `l`, arrows, `^` `$` `home` `end`, `g g` / `G` | The shared grid motions; counts multiply |
| `shift+v` / `v` | Row selection / block selection |
| `y`, `ctrl+c` | Yank the cursor cell or the selection as TSV, header line included, Σ excluded |
| `c` | USD / native |
| `p` | Heat / plain |
| `m` | Diff on / off |
| `escape` | Clear the selection and a live refusal; with neither, dismiss the standing notices |
| `.` | Open the action menu (also the header's `⋯`) |

The menu lists the verbs, each with its live chord. Currency, heat and diff
are ticked while on, and a verb the shape cannot take is disabled with its
key's refusal. Below the verbs come the parameterless `:` lines
(`:unscoped`, `:scale k|m|1`, `:filter clear`).

The commands are `:filter <expr>`, `:filter text <words>` and
`:filter clear`; `:unscoped` (a toggle); `:asof <time>`, `:asof live` and
`:asof clear`; and `:scale k|m|1`, where `1` restores each column's own
scale. `:filter <expr>` compiles against the shape's dataset in the schema
the service started with: an unknown column is refused, and every expression
is refused while the dataset is undeclared (an edited `datasets` waits for
a restart). `:filter` completes over the dataset's groupable columns, the
derived dimensions and the shape's measures. Frame-wide verbs (`:scope`,
`:live`, `:asof undo`) are refused, and the refusal names the palette entry that
owns them.

A click on a data cell moves the cursor and focuses the tile, a shift-click
or a drag extends a block, and a right press only focuses. The currency and
diff chips are clickable and run `c` and `m`. `:autosize` fits the columns.

**Header and footer.** The header shows the title, `·`, and the scope
readout. The readout is the selections' values joined with ` / ` with the
layers appended; `all` is muted, and `nothing` (an impossible scope) is in
the danger tone. Then come the chips in order: `USD`/`native`, the scale,
`filtered` (its tooltip spells the filter), `diff`, `unscoped` (warning
tone), and the as-of pin. The right cluster is the shared one: mode, `…`
while a chain is out, dataset times (warning tone past `stale_after`), link
chips, the dataset source's health chip, `⋯` and ×. The footer shows the
notice line on the left. On the right is the cursor readout (row, column and
value, e.g. `1Y × 100 · 254.5`) or, while a selection holds, the aggregates
strip. Its totals are unsummable down a scenario rows axis.

**Several reports.** A dataset fed by several reports is one dataset to
the tile. By maturity's `term_sensitivities` has five, one per column:
repo, atm vol, skew, curvature and diva. Each report's partitions are
separate, so each column sums its own report's rows. The dataset time is
the oldest of each book's newest time per batch, so the tile shows the
oldest of the five reports' times and turns stale when any report lags.
Any report's publish moves the dataset's generation and requeries. The
health chip is the worst of the dataset's sources. Each source lists the
measures its files carry, so a report file missing its own measure
degrades its source while the other reports' measures read as NULL with
no signal. A book that has never had a file from one report has
no partition from it: that report's columns leave the book out of every
sum, Σ included, and nothing turns stale for it.

**Session.** The tile saves:

- `currency`, `paint` and `scale`;
- `diff`, on shapes that have one;
- `unscoped` and `as_of`;
- `[filter]` (`expr`, `text`, `dimensions`);
- `column_widths`.

An unreadable key is dropped with a notice naming it. A record whose kind
the configuration no longer accepts restores as a placeholder that keeps
the record.

**Failures.**

- A query error, or a scope the dataset cannot honour, is a standing danger
  notice. The last picture stays. The notice can be dismissed and returns
  as news.
- A snapshot that does not fit the shape is `picture: …` and keeps the last
  picture.
- An impossible scope is an empty grid with the readout `nothing`.
- No published data for the dataset (no generation and no source time) is
  the status notice `no <dataset> data yet`. An empty scope over published
  data, including a historical read, is an empty grid with the domains
  painted and no notice.
- A refused shape is an Error in the configuration's diagnostics, and its
  kind is absent.

**Limitations.**

- No emission: a scenario tile follows a group but posts no scope.
- The dataset time does not say which report is old: any of the five
  reports lagging reads the same.
- When one report lags another by a business date, a position carries two
  `business_date` values across the live table, and every load of any of
  the reports records a cross-file attribute conflict (diagnostic only, no
  health effect).
- No `/` find and no sort.
- `:filter <expr>` and `:asof <time>` have no menu rows.
- The `…` in-flight mark has no delay threshold, unlike the blotter's.

See the [crate guide](../../crates/geode-scenario/README.md) for the module
map.

## Classifications

`geode-classifications` edits one classification per tile: a derived
dimension in `dimensions.toml` that maps a source column's values to labels
(`region` over `underlying_ref`, say). The tile lists every source value
with its label and writes the whole object back through the shell's
[config door](shell.md#the-config-door); the editing model itself is
`geode_core::classification`. It opens from the add-tile picker; a new tile
opens its switcher at once.

**Header.** `Classification: <name> ▾` is the switch control (a press, or
`g c`): the switcher lists every classification alphabetically with the
shown one ticked. Beside it the source column, `<n> values`, `<k>
unclassified`, and the winning layer's badge, then the shared cluster with
`⋯` and ×. A tile showing nothing says why in its empty state; with no
classification defined it names `Classification: New…`. A reload that
removes the shown classification leaves an empty state naming it and opens
the switcher.

**Grid.** Three columns: the source value, its label (`—`, muted, when
unclassified; `not in data` beside a mapped value the data does not hold)
and the row count. The values come from one `DataHandle::distinct` read
keyed by the tile, sent when a classification is shown, when a reload
changes its source column, and on `shift+r`; an answer another read has
overtaken is dropped. A refused or failed read keeps the map's own rows on
screen with a header notice (`values not loaded: … — shift+r retries`);
while a read is on its way the header says `loading values…` beside the
count. The default order is unclassified rows first, then by label. A label
blank after trimming is unclassified everywhere: in the counts, the sort and
the paint, including a hand-written `''`. `:sort <source|label|rows>
[asc|desc]` orders the grid and bare `:sort` restores the default; a header
sort control cycles desc → asc → default as every grid tile's does, and `s`
cycles the label column's sort as its header control does. Unclassified
labels and values not in the data sort last either way. `/` finds as the
pricer's and market data's do, by `[ui] find_style`: under vim style each
keystroke moves the cursor to the first row at or after where the search
began whose source or label contains the query (ignoring case, wrapping);
`enter` keeps the query for `n`/`shift+n` (counted, wrapping), `escape`
returns the cursor to where it was. Under fzf style a ranked results table
in the grid's columns opens; only the source cell highlights the matched
characters (the label cell paints plain), and a pick puts the cursor on its
row and keeps the query for `n`. Every row stays on screen: nothing narrows.
`escape` ends a selection first, then a kept find query, then dismisses
the header's notices.

The shell's grid motions move a cursor held by source value, so a rebuild
keeps it on its row; `v`/`shift+v` start a row selection, `escape` ends it.
A label verb is the exception: after one the cursor keeps its visible
index, so labelling the top unclassified row leaves the cursor on the next
one. A rebuild that removes the cursor's row ends a live selection rather
than let its span re-resolve to rows nobody chose. A right press on a row
moves the cursor there (a row inside a live selection keeps the selection)
and opens the `⋯` menu at the pointer, as `.` opens it from the header.

**Labels.** The verbs act on the selection, else the cursor's row. `i`,
`enter` (or a double-click) open the label editor in the label cell with the
caret at the end of the label, `I` (`shift+i`) with it selected so typing
replaces it; it is prefilled only when every target shares one label, and
`up`/`down` move the typeahead's highlight over the labels in use. Enter
writes the highlighted label when the highlight was moved or equals the
typed text ignoring case (Unicode lowercasing), else the typed text trimmed
and never re-cased, so `tech` typed over an existing `Tech` takes `Tech`;
blank clears. `x` (`d` on a selection, `d d` on the cursor's row) clears — a
value only the map holds then leaves the grid, and the notice says `removed
<value>` (`cleared 2 labels, removed 1 value` for a mix). `y y` copies the
cursor row's label, `p` pastes it, `u` undoes and `ctrl+r` redoes. Every
write first checks the classification's source column: a hand-written
definition over a column no classification may map is never written (`not
saved: …`), since the door writes even when the reload then rejects the
object. A written edit shows at once as a pending object, and every verb
builds on it, so two edits before the reload compose; a reload carrying an
earlier write of the tile's own keeps the later ones, and any other change
to the object is the truth and drops them. Undo and redo replay row by row
over what is current: a row another surface changed since is left as it is,
and the notice says how many; a row the tile's own refused write touched is
reported as not saved rather than changed elsewhere. Opening the editor puts
the cursor on its row, so a reload or a values answer that reorders the rows
keeps the field on the row it writes. A verb that changes nothing (`x` on
unclassified rows, `u` with nothing to undo, a replay that skips every row)
keeps the selection and a waiting cursor.

**Adding a value.** `o` (`shift+o` is the same verb: the grid's order is the
sort's), or `Add value…` in the `⋯` menu and the palette, opens a field
under the header, `Add <from> value`. It offers the keys of every reference
table keyed by the source column alone that are not already rows
(`underlyings` for `underlying_ref`); for another column it takes free text.
`enter` takes the highlighted key when the highlight was moved or equals the
typed text ignoring case, else the text trimmed; blank is refused under the
field (`type a value`). A value that already has a row (exact match: `dax`
is not `DAX`) moves the cursor there and opens its label editor. Any other
value becomes a draft row after the unclassified values the data holds, `not
in data`, with the label editor open on it; it counts in neither `<n>
values` nor `<k> unclassified`. Committing a label writes it as an ordinary
map entry, one write and one undo step; as after any label verb the cursor
keeps the draft's index rather than following the new row to its sorted
place. `escape`, a blank label or any other verb drops the draft and writes
nothing, since `dimensions.toml` holds only labelled values; a press
elsewhere closes the editor and lands on the row pressed, and a right press
on the draft row itself only closes the editor. A values answer that brings
the draft's value keeps the editor on the real row. `o` is refused at once
while a revert is on its way or over a source column no classification may
map. Once the data carries the value its count shows and `not in data` goes.

**New, rename, delete, revert.** Registered actions, reached from the
palette and the `⋯` menu, never `:` commands and with no default chord. New
asks a name, then a source column from a closed choice, and writes an empty
classification; rename asks the new name. Each answer is validated before
anything is written, and a refusal stays under the field. Rename, delete and
revert then ask y/n on the confirm bar, naming how many groupings, views,
saved scopes and named expressions still name the classification; revert's
question names the lower layer it restores instead, since the name stays
defined. A rename writes the new object and removes the old in one batch;
delete and revert remove the user definition. Until the revert's reload
lands, the label verbs on that classification are refused with `reverting
<name>…`: an edit built on the user copy would replace the removal in the
shell's batch and undo the revert. Rename and delete act only on a
classification the user layer owns outright: a desk or builtin one is
refused (`<name> is defined in desk config; Geode cannot …`), as is a user
copy over a lower one (Revert… removes that) and one whose layer is unknown.
The `⋯` menu shows each refusal in its row's lane and in full when picked,
and lists Revert… only over a shadowed user copy.

**Notices.** The tile hears the door's outcome on its frame notification. A
fork (`copied '<name>' to your config — Revert… restores the <layer> copy`,
naming the layer it shadows) shows as status: editing a desk or builtin
classification copies it whole into the user layer. A refusal shows as
danger and drops the pending edit, whether the door refused it, the write
failed (`config not saved — reverted: …`) or the merge rejected it (`saved
to disk · rejected by the merge — showing the configuration in force`); a
create, rename or delete that was refused shows what was shown before. A
verb's notices last until the next verb or another classification is shown;
the session restore's until the trader's first key or press in the tile.

**Export CSV.** `Classification: Export CSV…` and `Classification: Export
CSV with unclassified…` are registered actions, in the palette and at the
foot of the `⋯` menu, with no default chord. Each opens the platform's save
dialog on `<name>.csv` in the folder of the last file this tile exported or
imported (the home folder before that); a cancelled dialog does nothing.
The file is `<from>,<name>` then one row per mapped source, sorted by
source, written as the tile shows the classification when the dialog is
answered, so a label edit not yet reloaded is in it. With unclassified, every
observed value the classification does not map gets a row with a blank
label: the "fill this in and send it back" file. That variant is refused
(`values not loaded yet` / `values not current — shift+r reloads them`)
until the values are loaded and current, since stale or missing values
would leave rows out of a file that looks complete. The dialog is modeless,
so the export is bound to the classification it was asked for: another
classification shown by the time it is answered writes nothing (`<name> is
no longer shown — nothing exported`). The write goes through the data
service's file worker ([text files](data-path.md#text-files)), atomically;
success says `exported <n> rows to <file>`, a failure `export failed: …`,
and a busy service `… — try again`.

**Import CSV.** `Classification: Import CSV…` (palette and `⋯`, no chord)
opens the platform's open dialog for one file and reads it through the file
worker with a 10 MiB limit (`MAX_IMPORT_BYTES`); more than 100,000 data rows
is refused too. The file must be UTF-8: Excel's plain "CSV" is not, and is
refused as `import failed: <file> is not UTF-8 text` — save as "CSV UTF-8"
instead (a leading BOM is fine). The header must be exactly `<from>,<name>`
after trimming, case-sensitive, else the whole file is refused naming both
(`import refused: file is underlying_ref,sector; this classification is
underlying_ref,region`); a quoted header field is taken as written, so a
quoted padded header is refused. Unquoted fields are trimmed; a quoted
source keeps its spaces, so a padded source export quoted lands back on its
own key. The file merges: each row sets its source's label, a blank label
clears it, and sources the file does not name keep theirs. Bare-comma rows
are skipped; a row without two fields, with an empty source, or naming a
source twice with different labels (every such line) is rejected and the
rest still plan. Planning runs off the UI thread over the object shown when
the file was read, then the confirm bar asks `import <file>: <a> changed,
<b> new, <c> cleared, <d> rejected — y applies` (the rejected count only
when there are any). Rejected rows show beside it as one warning, `rejected:
line <n>: <reason>; …`, listing the first 20 then `and <k> more`. A file
that changes nothing says `import: nothing to change` and asks nothing.
`n` says `<file> not imported`.

`y` applies the plan over the object shown then, as one write through the
config door and one undo step (`u` reverts the whole import), and says
`imported <n> rows into <name>`. Only the rows the plan counted are
applied: a label written meanwhile on a row the file does not name stays,
a row the plan found already equal is not re-asserted, and a counted row
that now already says what the file says is skipped, so `<n>` can differ
from the question's counts. The import passes the label verbs' gates: a
classification over a column no classification may map is never written
(`not saved: …`), and one being reverted is refused. Each step is bound to
the classification the import began on: a dialog, read, plan or `y` that
arrives after another classification is shown applies nothing (`import of
<file> was for <name> — not applied`), as does `y` after a reload changed
the source column (`… was for <from> values — not applied`), since the
plan's sources are the old column's values. Only the latest file operation
is answered, so a newer import or export supersedes an older one at any
step (its read, its plan, or a held plan) and says `import of <file>
replaced by a newer file operation`. The question takes the keyboard, so a
plan is asked about only while the tile is the focused tile and nothing
holds the keys: not while another tile is focused, a `/` search, the label
editor, a name prompt or another question is open, or a shell input (the
palette, the command line) has focus. Otherwise it waits, saying `import of
<file> ready — focus this tile to answer`, and is asked when the tile is
next focused or its own search, field or question closes, after the same
classification and source-column checks; a stray `y` typed elsewhere never
applies it. One plan waits at a time: a newer import replaces it.

**Session.** The table saves the classification's name, the sort and the
cursor's source value. An unreadable key is dropped with a notice and the
rest kept; a restored cursor waits for the values that hold its row.

Known limitations:

- The values come from `distinct`, which skips computed datasets: a column
  only a computed dataset carries shows its mapped values alone.
- Rename and delete do not rewrite references; the confirm only counts
  them. The count misses ad hoc lane chains, pricer views and view sort
  keys.
- A desk or builtin classification cannot be deleted from the tile, and
  classifications do not chain.
- The import's open dialog starts where the platform puts it; only the save
  dialog opens in the last-used folder.
- A plan waiting for the keyboard is not asked about when a palette or
  command line closes over the focused tile; focusing the tile again asks.
- Applying an import at `y` runs on the UI thread (see
  [performance](performance.md#known-gaps)); planning does not.
- An added value needs a label; there is no unlabelled placeholder row.

See the [crate guide](../../crates/geode-classifications/README.md) for the
module map.

## Diagnostics

`geode-diagnostics` is the first [page](shell.md#pages): a surface in place
of the tile surface presenting shell-owned operational state in six sections, with
sources, stored data, reference data, configuration, logs, and performance. The shell's
`Diagnostics` entity, the shared log ring, the loaded configuration, and the
frame's requery statistics supply the state. `page::toggle_diagnostics`,
bound to `mod+d` by default, opens and closes it from the keymap, the
sidebar button, the palette row "Diagnostics: Open page", or the status
bar's diagnostics summary; Escape with nothing above the page closes it, as
does any workspace switch. A tile's health chip only opens it, and lands on
Sources with the cursor on the chip's source (the tile's worst), whichever
section was last shown; a Sources filter hiding that row is cleared. The page is retained while the window lives, so
filters, cursors, expansion, and the log tail survive a close and reopen;
the session saves only the selected section. The toolbar stays above the
page with every frame control live, so the as-of the Data section's
resolved markers follow is the one the toolbar shows and can change
(subject to the pinned-workspace limit below).

The header carries a Back control, the current section beside the page title,
and state chips derived from the same inputs as
the status summary (worst source health with its count, config errors, data
errors, and the catalog's arrival time or "catalog pending"). Back dispatches
`page::close`. A rail on the left lists the
sections with native selected buttons and counts: the source count, the
dataset count, the row count of the selected reference dataset's answer at the frame's as-of (none while it is outstanding), config error and warning counts, the error count in the
retained log tail, and the frame p95. A click or the bracket keys select a
section. The content pane is the section's toolbar, its table, and a detail
strip: table rows stay compact while the full details wrap and scroll below.
Copy and `y` copy those details without truncation. Empty views explain
whether there is no data or the filters match nothing. A footer shows the
current keyboard workflow using the shell's keycaps.

Every section's text filter is fuzzy and keeps the table's order: rows drop
out, nothing is ranked. Each whitespace-separated word must match as a
case-insensitive subsequence inside a single column; words may land in
different columns but are never stitched across one. Matched characters paint
bold in the table accent over the cell's tone, from ranges prepared with the
table. A word that lands only in text the table does not show (an issue's
full text) keeps its row without a mark; a configuration leaf matches its
document's name, path, and value as three columns, so no word aligns across
the dot between them. The placement is greedy, longest word first, so a row
only another assignment would fit is dropped. The Log narrows off the UI
thread: after a keystroke its table keeps the previous answer until the pass
lands (every row, unfiltered, when there was no query before), and records
arriving under a query appear after their own pass. A clock change drops the
held answer, since it matched the old time text, and narrows again. See the
crate README for each section's columns.

| Section | Table and toolbar |
|---|---|
| Sources | Source, Health (title-case label with the reason), Since (clock time and age), Shape, Last poll, Next poll, Ready (blank for a snapshot source, which reads a table rather than ready files), Loading. Worst reported health first by variant then name; unreported sources last, and a source known only from an ingest load gets a "no report yet" row with its loading text. Toolbar: a filter over every column (Since by its clock text). Detail: the spec lines by shape (a snapshot source names only its adapter: it has no priority) and the health history. |
| Data | One expandable row per dataset with Partitions, Latest gen, Published, Rows, Resolved, Live, and Loaded; a dataset expands to its generations, the one resolved under a historical frame as-of marked. Toolbar: a filter over dataset names and generation fields (partition/book, generation ID, times, row count, live/archive status), a chip reading `Catalog up to date` or `Refreshing catalog`, Refresh catalog, Expand all, Collapse all. A dataset-name match includes all its generations; leaf-only matches retain the dataset heading and hide unmatched siblings. Filtering temporarily reveals collapsed results; clearing it restores stored expansion. Catalog totals are not narrowed by filtering. |
| Reference | One row per row of the selected reference dataset's generation at the frame's as-of, with the dataset's declared columns; NULL cells read `—`. Toolbar: a filter over every cell (a NULL's `—` never matches); a status chip reading `gen N · <dated source time> · N rows`, `Loading`, `No generation published yet`, `No generation at <dated time>`, a read error, or a refused read or poll (warning-toned); when a source filling the dataset is Degraded or Failed, its reason follows the generation text (` · <reason>`) or, with no table, stands alone, warning-toned; Poll now (`r`); and, when more than one reference dataset is declared, one button per dataset (Tab / Shift+Tab step them). While a new as-of's answer is outstanding the previous rows for the same dataset stay, under `Loading`. The result strip reads "{visible} of {total} rows" (`row` for a total of one, as in the chip and the empty state), both counted from the answer the table shows. The empty state names the status, "No reference datasets declared", or "Filter matches nothing (N rows)". Detail and `y`: one `column: value` line per column, NULL as `—`. |
| Config | Three full-width views: Current issues (config and data lanes), History (prior batches newest first), and Effective values (expandable documents and their leaves, with Key, Value, and Layer from `Config::explain`). The active view owns row navigation and Copy. Search filters issue cells and full text, or a leaf's document name, path, and value; unmatched documents disappear and matches inside collapsed documents are revealed. Open config directory remains available. |
| Log | Time with milliseconds, Lvl, Target, and Message over the retained tail. Toolbar: level toggles, a target select over the targets seen in the tail plus `All targets`, a text filter over time, level, target, and message, Follow, Clear log, and Log levels. Detail: the full record with a Copy button that puts it on the clipboard. |
| Performance | Aligned median, p95, maximum, and sample-count readouts for frame intervals, query→snapshot, and snapshot→paint, with explanations of each stage. A labeled logarithmic frame-interval histogram shows bucket ranges and counts on hover, with a separate overflow count above 100 ms. Frame cadence is not pure UI work and is not classified against the 8 ms UI budget. UI and requery targets remain explanatory guidance. A Memory section shows process memory (macOS physical footprint, Windows private bytes) with its peak and the time the peak was first seen, then DuckDB memory in use against its limit, temporary files spilled to disk, and the largest DuckDB memory tags, the last three labelled as coming from the last catalog snapshot. Storage, dropped events, refused requests (both warning-toned when non-zero), and the Performance overlay switch share the scrolling region. Missing samples show dashes and zero counts; memory rows read "Not available" until the first sample or catalog snapshot, and on a platform the sampler cannot read. |

Keys in the page's own context: `j`/`k` move the cursor, `g g`/`G` jump,
`ctrl+d`/`ctrl+u` move five rows and `ctrl+f`/`ctrl+b` ten, all with count
prefixes; `[`/`]` cycle sections; `z o`/`z c`, Enter, and Space expand or
collapse the cursor row where it expands (Data datasets, Config documents;
a double-click does the same, a single click only selects); `/` focuses the
section's filter input, which puts the page in insert mode, where Space and
every other bare key type into the filter, and Escape there restores the
entry filter and returns to normal mode. Enter keeps the filter and returns
to navigation; clicking a row does the same. On Performance, which paints
no input, `/` does nothing. `g s` / `g d` / `g r` / `g c` / `g l` / `g p` jump
directly to sections. Tab and Shift+Tab step the section's views, wrapping
(Config: Current issues, History, Effective values; Reference: the declared
reference datasets), as do `ctrl+tab` and `ctrl+shift+tab`; the other
sections have no views, so there Tab is consumed and does nothing rather
than moving focus into the chrome. `y` copies details, `r` refreshes the
catalog (on Reference it polls the dataset's snapshot sources and reads the
table again), `z shift+r` / `z shift+m`
expand/collapse all datasets, and `o` (Config) opens the config directory.
In Log, `-` and `=` show one fewer or one more level as a minimum severity
(ERROR always stays; a hand-picked set steps from its most verbose level
shown and becomes contiguous), `t` / `shift+t` step the target filter
through All targets and the tail's targets, `f` toggles Follow, `ctrl+l`
clears the log, and `shift+l` opens the shell's Set log level… chooser,
the keyboard route to what the Levels popover sets, since the popover's
buttons take no keyboard focus. Escape over an open Levels popover closes
the popover and keeps the page. `alt+backspace` or Reset filters clears only
the visible section’s filters and returns focus to navigation; in Log it
also enables every level and restores All targets. Selection remains on the
same record through refreshes and filtering while it remains visible. The
performance overlay switch's keyboard route is the context-free
`perf::toggle_overlay` (`mod+shift+p`). Every toolbar control's tooltip
names its key, and the footer names the current section's main keys.

Each table has a result strip showing visible and total item counts. Data
counts datasets independently of expanded generation rows; Log excludes loss
notices from record counts and shows its retention limit and follow state.
Effective values reports the documents and leaves actually shown. The detail
header identifies the current row’s position. These strings and Performance
readouts are prepared when their inputs change, outside paint.

Controls that change application state go through a request channel or the
shell-actions handle, never a direct call. A Levels pick queues
`request_level` and the overlay switch `request_overlay_toggle`; the shell
drains, applies, persists, and mirrors them, so the switch shows the shell's
value. Refresh catalog queues an explicit catalog request the bridge serves;
Open config directory dispatches `config::open_directory`. The Levels
popover lists the default level, read-only, then the known targets, then
any target a hand-edited `[log]` names outside that list, each with five
level buttons. It offers no way to add a target: `[log]` keeps only the
known targets across a reload, so an added one could not persist. A section
change blurs a focused filter and closes the popover first, because the next
section may paint neither.

The page rebuilds only the selected section, and only when that section's
inputs changed: its `DiagVersions` counter, plus the frame as-of for Data,
the config version for Config, or new ring records for Log. Clock changes
and local section, filter, or expansion changes also rebuild. Badges and
header chips refresh on any counter change or new record whatever section
is shown, and that refresh is where the log tail is drained, so the Log
badge counts errors in the whole tail. A hidden page drains nothing: a wrap
while it is closed is reported by the drain that shows it again.

The cursor moves on the [shared motions](#motion), rows only (the page
publishes `grid` beside its mode, so the motions reach it in normal mode and
stay out while the filter holds focus). Any motion stops following; a bare
`G` resumes it, and a counted `G` jumps to that row without following. On an
empty section a motion changes nothing, so a following empty log keeps
following through `g g`.

Visibility drives watched demand: opening calls `watch` and closing
`unwatch`, so a closed page holds no catalog demand while explicit
consumers keep theirs. An as-of change requests a fresh catalog while the
page is visible; until the catalog's as-of matches the frame, the resolved
markers are hidden and the Data chip reads pending. On Reference the page
asks for the selected dataset's table only on edges: the section shown, the
page shown, an as-of change, a dataset change, `r` or Poll now, and a
publication of a reference dataset. A stored answer for another as-of or a
refusal reads in the chip but never asks again, so a refused read cannot
loop. The page submits no
view query, and no flip barrier waits on it: the tiles beneath are hidden
while it is open.

The tail retains at most 4,096 records, starts at the ring's sequence when
the page is first created, and reuses its drain buffer. If the ring
overwrites unread records, the next drain leads the table with a loss row
naming the gap measured at that drain, not a cumulative total; Clear
forgets the retained records without moving the drain point. Following
keeps the cursor on the last row; moving the cursor stops it, and `G` or
the Follow switch resumes it.

Source ages tick once a second while the page is visible and Sources is
selected, rewriting the Since cells in place without a rebuild; on any
other section, or a hidden page, the timer is dropped. Every other
timestamp comes from the last rebuild.

Limits: every table row has one height, so full details live in the scrollable
strip. Clear log, level toggles, and target selection use native keyboard
focus without dedicated page shortcuts. Columns resize but do not move or sort, since no
section defines a sort order yet; the config explainer shows at most 2,000
leaves per document with an omitted-count row but still traverses every
leaf; stopped data threads show on the status bar, not in Sources. The page
reads the frame of the workspace that was active when it was first opened:
reopened over a different pinned workspace, its Data section follows that
first workspace's as-of and its catalog chip can stay at "catalog pending"
until the page is opened again from that workspace; the bridge reads
reference tables at the active frame's as-of, so the Reference chip can
likewise stay at `Loading`. A rebind on open is the planned fix. A
reference dataset whose first key column repeats shares cursor identity
between those rows. Poll now polls the dataset's snapshot source; configuration
allows at most one per reference dataset. Two visible diagnostics pages on the
Reference section share one pending request and one stored answer on the
shell's `Diagnostics`: a request replaces one not yet drained, and when they
show different datasets or as-ofs each answer replaces the other's, so one page
can read `Loading` until its next ask (show, as-of or dataset change, `r`, or
a publish of its dataset).

See the [crate guide](../../crates/geode-diagnostics/README.md) for the
module map and the observer, notification, and allocation contracts.

## Pricing and the line pricer

`geode_core::pricing` defines the request, instrument, override, result, and
`Pricer` vocabulary. `geode-pricing` contains implementations of that trait.
The current `MockPricer` is deterministic test and demo behavior, not a
financial model. It prices in the request's payout currency with no quanto
adjustment, so a line moved from USD to EUR keeps its local figures and its
`_usd` columns scale by the EUR rate (1.08); it refuses a currency outside its
rate table with `no USD rate for <code>`. The pricing worker applies one override set per batch,
contains panics, and returns values or an error for each completed line.
Cancellation can drop a queued batch or stop a running batch between lines,
so cancelled requests need not return an outcome for every submitted line.

`geode-pricer` is the line-pricer module: a pure core (a struct-of-arrays
sheet, edits and undo, shorthand parsing and rendering, package folding, column
planning, and document storage conversion) and the `pricer` tile registered in
the application roster.

### The tile

The tile (titled `Pricer · <sheet>`) shows one named sheet under a single
dense header: the sheet name (a control: see [sheets by pointer](#sheets-by-pointer)) with `view <name>` (a control: a
click, or the unbound palette action `Pick a view…` (`pricer::view_menu`), toggles a menu of the loaded views
hung under it, the sheet's own ticked; a pick takes `:view`'s route, and the
menu shares menu mode's keys with the `.` action menu, which replaces it and
which it replaces), any sheet-wide shift chips
(`spot +2.0%`, `vol -1.0`, spelled as the shift cells spell them), `N pricing…`
while lines are stale, `N failed` in danger text while any line's last answer
was a failure, `pricer <name>`, the last priced time, which reads `stale` once
it is older than the shell's `stale_after` — re-evaluated on each repaint: the
reprice timer's ticks repaint it, and with `refresh = "off"` an idle pricer's
`stale` waits for its next repaint (known limitation) — and a `⋯` button
that opens and closes the action menu (the pointer's `.`). The header is the
[shared frame](#shared-tile-interaction): notices paint after the status
items, the health chip sits between the time and `⋯`, and the × is last, at
the trailing edge. The health chip covers `pricer_sheets` only (see the
pricer README's limits). A pending load paints `loading…` muted in the
header and `Loading sheet…` in the empty table; an empty loaded sheet says
`No lines — press o to add one`. A pricer this
binary lacks is named in danger text with its recovery (`set [pricing]
adapter and restart`).

The sheet moves on the [shared motions](#motion). Column 0 of the cursor
is the first plan column; the tree column is never a target. An empty sheet
takes no motion. A motion dispatched from the palette while the entry bar, the
cell editor or the action menu is open closes it first, then moves.

Column headers are words carrying their unit (`spot %`, `vol pt`, `barrier
type`, `priced at`), and default widths are checked against labels (beside the
header's sort icon) and representative large
values (`-1,234,567.8900` for a greek, `-1,234,567.89` for npv) at the
largest supported font size. These examples do not bound every possible
value. A view's `label` and `width` override the defaults. Columns are
managed as any view's: the Views dialog's column stage (order, hidden, label,
width, format, color) applies to a pricer view, and `hidden` columns leave
the plan. `Edit column in view…` from the palette opens the Views dialog on
the pricer's view at the cursor's column, as it does for a blotter. A view
column's `color` applies as in the blotter: `sign` paints a negative measure
in the theme's bearish color and a positive one bullish, a named color from
`colors.toml` tints the column and its header; a stale cell stays muted and a
failed one danger whatever the column's color. Measures default to `sign`;
a column says `color = "none"` to opt out.
A dimension value that `value_colors` maps paints in that value's color (a
named color, or an inline hue or token): a text dimension's cell showing an
own value (`underlying_ref` on a line or leg, and a package or group row's
agreed value), and a group row's label when the sheet is grouped by that
dimension. Label and cell both match
the raw value grouping and scope read, not the painted spelling: an `expiry`
mapping names `2026-12-18`, which paints `Z26`, and a package or group cell
matches only the value every leg beneath it shares. Stale, failed,
inherited, `mixed` and blank cells keep their state paint; otherwise the
value's color wins over the column's own `color`, which wins over the
foreground. A value has no sign, so a `tint_sign` color paints its base; on
a leg's or a group row's ground it is floored as a named column color is.
Measures, the line shorthand in column 0, headers and the selection footer
are never value-colored. The name is looked up when the index is built and
the window filled, not in render; a mapping or definitions reload rebuilds
the index and refills the window under the new mapping.
Result columns
carry risk_snapshot's names — `npv`, `delta01`, `gamma01`, `vega01`,
`rho010`, `clean_theta_business_day` and the rest — each with a `_usd` twin
the pricer converts itself; a column means the same thing in a blotter and a
pricer sheet. A package whose legs priced in different currencies, or a
selection total over such lines, paints `—` in its local-currency measure
columns; the `_usd` columns still sum, and are the comparable ones across
currencies. Both bundled views end in a `status` column, which says
`pricing…` on a stale line, a failed line's reason, and `needs currency`
on a line with no payout currency, so no state is shown by color alone. The
`currency` column is the line's payout currency, the one it asks the
pricer to report in: it edits (three letters, any case; empty clears) and
reprices the line, and a blank line is never priced. A result reported in
another currency fails the line (`priced in EUR, asked for USD`). Until a
line moved to another currency reprices, or while its currency is blank, its
local measures paint `—` (its old answer is in another currency) and its
`_usd` columns still read; a selection total counts a blank line as failed.
A line takes its currency from reference data: a typed or put line whose
currency is blank looks up its own underlying (each leg of a package its
own) in the `[pricing] payout_currency` column, `underlyings.currency` by
default, and a put line keeps the currency it was yanked with. An underlying
the table does not list, a cell that is not a code (read trimmed and in any
case, so ` usd ` is USD), or no payout source leaves the line blank, reading
`needs currency`, rather than pricing it in a guessed currency. Blank lines
fill again whenever any reference dataset's live data changes (not only the
payout source's), a sheet loads, or a reload names a different payout source;
a reload of anything else refills nothing. A cleared currency therefore stays
cleared only until the next of those or an edit moving that line to another
underlying. In the demo, `demo_refdb` revises a row about every 90 seconds, so
a cleared currency comes back within about 90 seconds. The store keeps a blank
as `""`, which cannot tell a cleared currency from one never set, so a load
refills both. A refresh, load or reload fill never overwrites a currency
already set, and it is not an undo step (`u` does not unfill), but the sheet
saves it. Editing a blank line's underlying looks the new one up as part of
that edit: `u` restores the old underlying and the blank currency together,
and redo replays both. Because a refresh fill is not an undo step, an undo
across one can pair an old underlying with the refreshed currency: a line
moved to an underlying the table does not list stays blank, and when a refresh
then lists it and fills the line, `u` restores the old underlying under that
currency (known limitation). A line whose currency is set keeps it when its
underlying changes. Column 0 is a connector tree. A package row shows its
chevron, its template (`CS`, `CUSTOM`) as a neutral chip, a summary of its
legs' distinct expiries and strikes (`Z26 4800/5200`) and a muted leg count
(`· 2 legs`). Each leg hangs from a drawn connector under the package's
chevron: a hairline through the full row height, joining the next leg's
without a gap, and a stub at mid-height toward its text. A package's legs read
as one block: a leg that is not its package's last drops the row separator
below it, so there is no separator between sibling legs, while the last leg,
the package row, bare lines and group rows keep theirs; on the package's last
leg the line stops at its stub. The lines take the `border` token floored to
3:1 non-text contrast on the leg's own, hover and selected grounds. The leg's
full shorthand paints in muted text; a bare line shows its full shorthand.
Every row reserves the slot, so roots share one leading edge. A leg's
connector sits one and a half depth steps right of its package's chevron,
under the chip's leading glyph, and its text starts as far right of the chip,
so the legs read as nested inside the package. Every leg of a package, the
last included, sits on a faint tint that marks it as inside its package; bare
lines and package rows keep the table's ground. The tint is the theme's stripe
token (`table_even`) where it reads at least 1.04:1 from the table ground,
from hover, from the selected-row ground and from the grouping row's ground
while staying fainter than hover; otherwise it is the faintest blend of the
table ground, toward the foreground or away from it, that does. A leg's text,
state colors, `sign` colors, named colors and gutter are floored on the tint
as well as on hover and selected. On Aurora Light, Default Light and Modus
Operandi the selected-row and hover grounds sit too near the table ground for
any such tint, so the tint is held apart from hover and the group ground only,
and selecting a leg changes its ground only slightly; the cursor cell's border
still marks the cursor row, as does the gutter's own paint when line numbers
are on. A grouping row (see [grouping](#grouping)) carries a ground of its own
too; the table's hover and selected-row fills replace either ground. Column 0
is fixed at a width that fits a two-leg call spread's package row (`▾ CS Z26
4800/5200 · 2 legs`) at the largest font; a longer summary ends in `…` and the
leg count stays whole. Find (`/`, `n`, `N`) matches the shorthand column 0
paints on a line or leg; a package's find key is still its template form (`SPX
Z26 4800/5200 CS`), and a custom package's is its template token, underlyings
and the summary it paints (`CUSTOM SPX Z26 5000/4000`). A long text cell ends
in `…`; a number never truncates. Cell text is floored to the readable ratio
on its row's own ground (the table's base, a leg's tint or a group row's) and
the hover and selected-row grounds.

The entry bar sits between the header and the column headers. A muted label
names where `enter` lands (`after <row>`, `into <TEMPLATE>`, `at top`,
`at end`). A parse error or a refused insert keeps the text and shows the
reason under the field in danger text; any edit clears it. "Add lines
below…" or "Add lines above…" from the palette while the bar is open keeps
its text and place and focuses its field again.

As you type, the bar suggests the part of the line under the caret and a
hint line names what goes there: underlyings from `[pricing] underlyings`,
the next eight monthly expiries and common tenors, `C`, `P` and every
template with how many strikes and expiries it takes, and the four barrier
kinds after a single leg. Tab writes the lit suggestion over the token (only
the `/`-separated part for expiries and strikes) and repeated Tab cycles;
Shift+Tab cycles back; a click writes a suggestion and keeps typing in the
field. `enter` adds the line exactly as typed. `up`/`down` still walk
history.

The list hangs from the bar over the table's top rows, at most eight rows at
a time, and scrolls with the lit row. Each write is one edit in the field's
undo history. With no underlyings configured, the underlying slot's list
says `no underlyings configured ([pricing] underlyings)`. The list covers
the rows under it: a press there never reaches the table, so a click that
closes the bar has to land on a row the list does not cover.

`[ui] line_numbers` adds a gutter beside the tree column, before the depth
indent, so numbers share one lane; the tree column widens by the gutter.
Numbers are muted on every row kind, a package's included, and take the
normal text color on the cursor row. Lines, packages, and an open package's
legs are numbered in painted order — the index `NG` jumps to. Relative mode shows distance
from the cursor row, with its absolute number on that row, and numbers
absolutely when there is no cursor row.

Lines and packages are rows of one table; a package row sums its legs and opens and closes like a tree node
(`space`/`z a`, `z o`, `z c`, `z shift+r`, `z shift+m`, its chevron, or a
double-click on its name in the tree column; a double-click on its value
cells edits them, and one on a leg's name changes nothing). A
package created in the session opens so its legs show; a restored tile opens
the packages its session record names. A package row's text columns show
its legs' distinct values in leg order joined with `/` (a call spread reads
`SPX`, `Z26`, `7400/7800`, `C`); barrier columns read only its barrier legs.
Shift columns group legs by the shift as the cell spells it, show a leg with
no shift as `—` beside set ones (`+2.0/—`), and paint muted only when every
leg inherits the sheet's. Its
qty is the package quantity while the legs fit the template, otherwise the
list of distinct leg quantities. These cells edit (`i`, `enter`,
double-click open a plain text editor, even for expiry and type): one
value goes to every leg; a `/` list with one part per shown value replaces
each where it appears (`7500/7900` moves a spread's two strikes; a fly's
body moves once); a package quantity rescales every leg by its weight. A
list with the wrong part count is refused naming the count and the cell
(`2 values: 7400/7800`) and the editor stays open. Every part is checked
first, and the whole edit is one undo step and one reprice. The editor
groups a cell as the view paints it, so a precision override counts the
same parts on screen, in the editor and in a refusal. If a template reload
under an open package editor changes the text the cell would open on (the
legs now fit the template, or no longer do), `enter` refuses with the
editor's `the cell moved` message rather than read the typed quantity
another way. Result columns stay read-only.
A package row's pricing timestamp is the oldest present leg-attempt timestamp,
including failed attempts; it does not establish that every leg priced successfully.

The shorthand's package types come from the `pricer_templates` configuration
document: the seven built-ins (`CS`, `PS`, `STRD`, `STRG`, `RR`, `FLY`,
`CAL`) plus any the desk or user layer defines, such as a `CONDOR` (see
[configuration](configuration.md#pricing)). A layer's entry of a built-in's
name redefines it. `C` and `P` are single lines, not templates. A type the
set does not know is a parse error that lists what is accepted, `C` and `P`
first and then the templates in document order (`unknown type 'X': C P CS PS
…`). A reload reaches every open tile: the entry bar parses against the new
set at once.

A package's template chip follows its legs. An edit that changes, adds,
removes or moves a leg renames the package to the table its legs now fit —
the current name while it still fits, otherwise the first fitting table in
document order — or `CUSTOM` when none fits. A risk reversal whose put leg
becomes a call is a (short) `CS`; a call spread given a third leg is
`CUSTOM`; grouping two lines that form a risk reversal (`g p`) makes an `RR`.
Legs are read in sheet order, as the shorthand prints them, so a risk
reversal moved to call-first fits no table. Undo restores the previous name.
A typed package keeps the type it was typed as.

A stored package keeps its template's name whatever the configuration later
says, until one of its legs is edited. When that template is removed, or
redefined so the package's legs no longer fit its table, the package still
loads with its name as its tag, and its shorthand (for `y y` and find)
prints its legs one per line instead of the template form. Its legs,
quantities, and prices are unchanged; only a package typed after the change
uses the new table.

Normal-mode keys:

| Keys | Effect |
|---|---|
| `o` | Open the entry bar under the header; `enter` adds the line below the cursor row (on a leg, the next leg; on a package, its first leg; with no cursor row, at the end; a package typed inside a package lands just after that package) and keeps the bar open for the next; `up`/`down` walk the sheet's own lines as history; `tab`/`shift+tab` complete the token at the caret; `escape` closes it |
| `shift+o` | The same bar, but the first line lands above the cursor row (on a leg, before that leg in its package; on a package or a top-level line, before it; on the first row, `at top`; on a grouping row, `at end`); each further line lands after the one just added, so a typed run reads top to bottom |
| `i`, `enter`, double-click | Edit the cell in place (a double-click on a package's or group row's tree cell opens or closes it instead; on a group row's value cell the edit writes the group's lines, see [grouping](#grouping)) with the caret at the end of text; `up`/`down` (`shift`: ten) step a number by the precision its text carries, or the expiry date field's active segment |
| `I` (`shift+i`) | Edit the cell with its whole text selected: typing replaces it, one backspace clears it; date fields and choice pickers open as usual |
| `d d` | Delete the row (a package with its legs) |
| `u` / `ctrl+r` | Undo / redo; 100 entries, strictly last-in first-out. A step that brings rows back puts the cursor on the first of them, and a package that was open comes back open |
| `y y` / `y c` | Copy the shorthand of what the row shows (and remember it for `p`): a line or package its own, a grouping row its lines, a split package row its legs under that group / the column's cells |
| `p` / `shift+p` | Put the remembered rows below / above as one undo entry, the cursor on the first landed row; when any of them is a package the whole run lands at a root boundary. On a grouping row both put at the end of the sheet and say so |
| `shift+j` / `shift+k` | Move the row within its parent, and under a value grouping within its group (refused under a sort); a row's grip drags it (see [Moving rows by pointer](#moving-rows-by-pointer)) |
| `s` / `shift+s` | Sort by the cursor column: asc → desc → off / abs desc → abs asc → off (see [Sorting](#sorting)) |
| `g p` / `g u` | Package the cursor row and the next `count − 1` roots into a custom package / unpackage it (`:package [n]` / `:unpackage`; a counted one refused under a value grouping or a sort) |
| `g m` | Open a panel on the cursor row's underlying |
| `g .` | Open the row menu on the cursor row |
| `.` | Open the action menu |
| `shift+v` / `v` | Select rows / a block of cells from the cursor (see [Selection](#selection-2)) |

`g m` opens a panel on the cursor row's underlying, as the `underlying_ref`
context column the market-data panels accept: a line's or leg's own, a
package's when its legs share one; otherwise the plain tile picker. `g .`
opens the shell's [row menu](shell.md#row-menu) on the same context, hung
just under the cursor row (at the tile's top-left while that row is scrolled
out of view); a row with no single underlying shows `no actions for this
row`. A right-click on a row's cell, its tree cell, or the row beside its
cells opens the same menu at the pointer, on the clicked row's underlying.
A right-click inside a `V` row selection keeps the cursor and the
selection, closing an open editor (a bulk edit's live steps roll back);
anywhere else it clears any selection, closes an open editor or entry bar,
and moves the cursor to the clicked row, keeping its column. A
right-click inside the open editor's own cell is the editor's and opens no
row menu; blank space below the lines opens nothing. The menu's
[`Color…`](shell.md#color) row (named colors, presets, a custom hue, or a
new named color) is for `underlying_ref` on line, leg and
package rows (a package's when its legs share one); a grouping row's context
is empty, so it offers none.

Emitting into a [link group](#link-groups), the pricer reports the cursor
row's path and its `:unscoped` flag, and the shell composes the path over
the tile's base; the pricer has no `:filter` layer. A grouping row's path is
one value per kept grouping level, root first. A line, a leg or a package
posts the path of the grouping row enclosing it (a leg's parent is a
grouping row, not its package), then its sole underlying as
`underlying_ref`, the same underlying `g m` opens on, so the two never name
different underlyings for one row: a line's or a leg's own, a package's
when its legs share one. A package across underlyings adds none and posts
the enclosing path alone; under an `underlying_ref` grouping level the
underlying is already on the path and is not added twice. The pricer's row
context names nothing beyond the underlying, so a line adds no other
column. A NULL or empty grouping value on the path refuses: the group keeps
its scope and the tile header names the column. A sheet with no cursor row
posts no scope. Every cursor move, edit and load tells the shell to pull.
The pricer posts no documents.

The action menu offers repricing, packaging, unpackaging, undo, redo, deletion,
the sheet verbs (Open sheet…, Rename sheet…, New sheet, Remove sheet…; see
[sheets by pointer](#sheets-by-pointer)), and view selection. Key hints are
the actions' live chords (`:price` and the sheet rows' `:e`, `:name`, `:new`,
`:rm` when the keymap binds none; an empty lane for the other actions) and
follow a keymap reload while the menu is open. The menu opens on its first
enabled action, and keyboard stepping skips disabled rows, separators, and
headings. A pointer, or rows rebuilt under the highlight, can still leave a
disabled row selected. It has no highlight fill; choosing it shows its reason
in the footer and leaves the menu open. The shared rules are in
[Shared tile interaction](#shared-tile-interaction).

`y` alone is unbound: the key matcher dispatches an exact match at once, so a
binding on `y` would make `y y` and `y c` unreachable. `g` alone is unbound for
the same reason.

The underlying, type, and barrier-type cells edit through a typeahead. The
underlying list offers the sheet's own underlyings and also takes free text.
Ranking is the shared fuzzy match (see
[input and dialogs](input-and-dialogs.md#filtering-choice-and-movement)), so
the top-ranked option is only a guess: `enter` commits the highlighted underlying only when the query
equals it (in any case) or the highlight was moved with `up`/`down` or a row
click since the query last changed. Otherwise the typed text is committed
(upper-cased): typing `HSI` with `HSCEI` on the sheet commits `HSI`, and
typing `hscei` commits `HSCEI`. `enter` on an untouched, empty query keeps the
cell's value. Type and barrier type accept only their vocabulary, and `enter`
commits the highlighted option. An open editor tracks its line id and column kind through model and view
changes, moving the cursor with it. If either target disappears, it closes
without committing and shows `the cell moved; edit refused`. Deferred blur
uses the editor's opening window and checks current focus before blurring.

The expiry cell always edits in a segmented date field (year, month, day), the
same pure field the market-data grid uses: `left`/`right` move between
segments, `up`/`down` (`shift`: ten) step the active one, digits type into it,
`backspace` clears what was typed, `enter` commits and `escape` cancels. A
click on a segment selects it. A date expiry opens on its own date. A tenor
has no date in the pricer (the library's calendar resolves it), so the field
opens on today by the app clock and the footer says so; committing replaces the
tenor with that date, and `escape` leaves the tenor untouched. The footer's
tenor note stays until the field commits or cancels. A half-typed segment
refuses the commit and names itself (`finish the day or backspace`).

A cell commit is one undoable edit. A commit that parses to the value the
cell already holds applies nothing in any cell (no undo entry, no reprice, no
save): values are compared, not text, so `5000.0` on a `5000` strike is no
edit, and an empty shift on an inherited shift stays inherited. An explicit
shift is a change from inherited to own even when it equals the inherited
value.

Open editors paint no field chrome: no background, border,
radius, or horizontal padding. Their text sits where the cell's text sat
(numbers right-aligned, text left) at the row's height, and the cell's cursor
border is the only frame. The date field's segments are flush.

A grid click closes an open editor or the entry bar, then acts on the row it
hit. Closing the bar moves the table up on screen, so a double-click whose
first press closed it edits the line that press hit, not the row that slid
under the pointer; the hand-off lasts for the next press only. A chevron
press that closes the bar hands off the same way, so the cursor stays on the
package it toggled, and the double-click's second press does not toggle it
back.
Commands and search close open fields and menus. A text editor remains open
after a click outside the grid; a typeahead closes on an outside click.

#### Moving rows by pointer

A row `shift+j`/`shift+k` could move shows a grip (⋮⋮) at the left edge of
its tree cell while the pointer is on the row. It is painted over the
column's padding and the cell's edge, so nothing reflows, and sits clear of
a package's chevron. Hover and pressed take the chevron's control paint, and
the cursor is the grab hand. No grip paints on a grouping row, under a sort,
on a package the grouping splits or the scope partly hides, or on a leg of a
split package: each would refuse the keys, so a grip there would only
promise a refusal.

Dragging the grip moves its row; a grip on a row inside a live `V`
selection moves the whole selection, under `move_plan`'s rule (one parent,
one group), and a selection that would refuse the keys refuses at the press
with the keys' footer. A drag of any other row while a selection is live
(a row outside the `V` selection, or any row under a `v` block) ends the
selection as the drag starts, with `selection cleared: a row moved`: the
selection spans painted rows, so a row moved into or out of them would
widen or shift it onto lines nobody picked (a following `d` would delete
the dragged line). A grip click with no drag keeps it, and so does a refused drag (the press refused, or a rebuild mid-drag made the move one the keys refuse): it keeps its refusal in the footer and moves nothing. On a package row the grip overlaps the chevron's slot; a press there is the grip's, never a chevron press. While the button is held a 2 px line in the theme's
drag-border color (the header's column-drop line) marks the nearest legal
gap: between rows of the same sibling set (the roots, or the package's legs)
and, under a value grouping, of the same group. Over a package's open legs
the line snaps to the package's edge, and the empty body below the last
row is the gap after it. No line shows at a gap that would change nothing
(the dragged rows' own edges), over another group's rows or another
package, or off the table, and a release there moves nothing. A rebuild
mid-drag re-prepares the drop against the new rows; one that makes the
move one the keys refuse (a sort turned on, the package split or partly
hidden) refuses the drop, so the line goes and the release moves nothing.
Held within a row of the body's top or bottom edge, the table scrolls on
its own and the line follows the rows passing under the still pointer.
`escape` (any verb, in fact) ends the drag with nothing moved.

The release lands the rows as one undo entry: one `Edit::Move` for a single
row, one per selected row for a block. Rows of other groups, and lines the
scope hides, keep their order. The cursor lands on the dragged row, unless a
selection is live, whose cursor is its moving end and stays. An open editor
or entry bar closes as for any grid click. The grip's own press, click and
double-click never start, extend or clear a selection, move the cursor or
open an editor; every other press and drag selects exactly as before.

Known limitations: the drag paints no ghost of the dragged rows, only the
drop line; the gap is read from the table's uniform row height and scroll
offset, not from painted row bounds; and the line is a row child painted
under the row's cells, so a selection or cursor tint lies over it.

An open action menu recomputes availability and views when tile chrome
rebuilds, retaining its highlighted action or view when still present. Both
entry and cell editors, the date field included, put the tile in insert mode:
bare and shifted letters and digits are typed into the field (the date field
ignores what it cannot use). Insert bindings leave shell chords such
as `ctrl+k` available.

The `:` verbs change only this tile: `view <name>`, `shift spot|vol <n>|clear`,
`spot <underlying> <level>|clear`, `price`, `refresh <duration>|off|default`,
`package [n]`, `unpackage`, `group <columns>`, `group slot <n>`,
`group none`, `unpin`, `e <sheet>`, `new`, `name <sheet>`, and `rm <sheet>`.
`view`, `refresh`, `shift`, `spot`, `package`, `unpackage`, and `name` (and
the menu's view rows) are refused while the sheet is still loading, because
the loaded document would replace what they set. `group` and `unpin` are
not: the grouping belongs to the tile, not the document. `:ungroup` is not
a verb, and a `:group` whose every level the tile would drop (`:group 2`,
`:group nosuchcol`) refuses with `no groupable column in <columns>; :package N
packages lines` and pins nothing — it never packages rows. `:group none`
names no level, so it is not refused: it pins the flat sheet.

The sheet verbs work on this tile's own sheet, or, for `rm`, on a sheet no
tile holds:

- `:e <sheet>` saves the current sheet first when it has unsaved changes
  (a refused save keeps the tile where it is), gives its name back, and loads
  the other sheet (`loading…` until it answers). If that sheet has a save
  still queued, the read waits for the save's answer before it is sent:
  reads and saves run on different lanes, so an earlier read could return
  the generation before the save. A restored tile waits the same way. Switching
  sheets clears undo history, package expansion, cursor, and per-sheet save
  state, and cancels pricing in flight for the outgoing sheet. A sheet open in
  another tile is not switched to at once: two tiles never write one sheet,
  so the confirm bar asks `sheet 'x' is open in another tile: open it here and
  close it there? (y/n)` with the `:rm` confirm's keys, buttons and cancels
  (any answer but `y` leaves `sheet not opened`). `y` decides again: this
  tile's own unsaved changes are saved first, then the holding tile's. A
  refused save on either side stops the take there (`sheet 'x' not opened
  here: …`); the holder keeps its sheet and any open field, though this
  tile's own save may already have gone. Otherwise the holder cancels any
  open cell edit, entry bar, sheet field or menu and moves to the next
  `untitled-N` (its footer says `sheet 'x' was opened in another tile;
  opened untitled-N`, adding `(an unfinished edit was dropped)` when a
  cell edit or entry line was open), and the sheet loads here, waiting for
  the holder's save. If that save then fails, this tile's save slot says
  so (`sheet 'x' was not saved: …; its last edits were not stored`): what
  loaded is older than what the holder showed, and this tile's next save
  replaces it. The tile's own name does nothing,
  unless its load failed (`did not load`): then `:e` of it asks again,
  which is the way to retry a refused or failed load in place. Retrying
  discards edits made in the unsaved fallback sheet.
- `:new [sheet]` does the same into an empty sheet with no load: under the
  given name, else the next free `untitled-N`. A name that already exists
  (open in any tile, this one included, a known document, a queued save, or
  a sheet being removed) is refused with `sheet 'x' already exists; :e x
  opens it`, and the tile stays where it is.
- `:name <sheet>` is refused if the name is open, is a known document, or has
  a save still queued (`sheet 'x' already exists`), and while the sheet is
  loading or after its load failed. Otherwise the tile takes the new name at
  once and saves under it; the old name's document is removed only after a
  save under the new name is confirmed. If that save fails, the tile keeps the
  new name, the save slot shows the reason, and the old document stays until a
  later save under the new name is confirmed. An empty sheet saves nothing, so
  its old document stays. From the rename until that removal is answered, the
  old name is reserved: `:e`, `:name` and `:rm` refuse it (`sheet 'x' is
  being removed`) and `untitled-N` skips it; a restored tile naming it opens
  the next `untitled-N` instead (`sheet 'x' is being removed; opened
  untitled-N`). If a tile nevertheless holds the old name when the save is
  confirmed, nothing is removed. `:e`, `:new` or closing the tile before the
  save under the new name is confirmed gives up the removal, so both
  documents remain.
- `:rm <sheet>` is refused for any open sheet (this tile's own: close it or
  `:e` another sheet first) and for a name that is not a document. Otherwise
  the confirm bar asks `remove sheet 'x' and all its history? (y/n)` beside Yes
  and No buttons and holds the keyboard (the tile is in insert mode). Bare `y`
  or Yes removes the document and its whole history; any other key, No, a
  pointer press anywhere but the two buttons, or focus leaving it answers no
  (`sheet not removed` in the footer). `y` checks the name
  again: if a tile opened it, or a `:name` began retiring it, while the
  question stood, nothing is removed (`sheet 'x' not removed: it is open in
  another tile` / `…: it is being removed`). A removal the data service
  refuses says so in the footer (`sheet 'x' not removed: the data service is
  busy` / `sheet 'x' not removed: the data service has stopped`); one that fails after admission says so in the
  header. When `:name` retires the old name and the service refuses that
  removal, the header reads `old sheet 'x' not removed: …` with the same
  reason, and the old document stays. The name is reserved, as for `:name`, until the removal
  is answered.

A sheet name may not hold a control character: the store joins document key
parts with `U+001F`.

#### Sheets by pointer

Each sheet verb has a pointer and palette form that takes the command's own
route, so every refusal above applies unchanged. The palette actions
(`Open sheet…`, `Rename sheet…`, `New sheet`, `Remove sheet…`) have no
default key.

- A click on the header's sheet name (tooltip `Sheets`) opens the sheet
  picker under it: a filter field over every known sheet, every sheet a tile
  holds, and this tile's own, opened on the current sheet (ticked). A sheet
  another tile holds says `open`. Typing filters (the shared fuzzy match),
  `up`/`down` step, `tab` completes the field to the highlighted name, a
  hover moves the highlight, and `enter` or a row click picks through `:e`.
  A refusal shows in the footer and keeps the picker open; a sheet another
  tile holds closes the picker for `:e`'s take-over question; `enter` with
  nothing matching says `no sheet matches`. `escape`, a second click on the
  name, or a press outside closes it. The rows are prepared when the picker
  opens and do not follow later catalog changes; the pick itself decides.
- A double-click on the name replaces it with a rename field holding the
  name, all selected. `enter` renames through `:name`'s parse and route; a
  refusal shows in the footer and keeps the field; `escape` or a press
  outside cancels without renaming; `tab` keeps the keyboard in the field.
  A double-click renames only when both presses reached the name: one whose
  first press landed anywhere else (the open picker, another surface painted
  over the tile) is a single click. A press on the name with a modifier held
  is the shell's (a tile drag, a fullscreen double-click) and opens nothing.
  A rename refused whatever the
  name (loading, a failed load, an unconfirmed rename) never opens the
  field; the footer says why, and the menu's row is greyed with the reason.
- The menu's `Remove sheet…` opens the same picker to remove: a pick arms
  `:rm`'s confirm, and the current sheet is refused with `:rm`'s words.
  `New sheet` is `:new` without a name.
- The picker's filter and the rename field put the tile in insert mode, so
  letters typed into them never reach shell bindings. A command, a search,
  or any other verb closes them, as it closes the other fields.

A save's outcome goes to the tile that queued it, not to whichever tile holds
the name now. A tile that has moved on (`:e`, `:new`) and hears its old
sheet's save failed says `sheet 'x' was not saved: …; its last edits were not
stored`; if it is waiting to load that sheet again, the text goes in the save
slot, and a failure of the load that follows keeps it beside the
`did not load` notice. After `:name`, a failed save of the old name is not
reported: the edits travel under the new name, whose own save reports its
outcome. A closed tile's failed save is recorded only by the data tier's error
diagnostic.

`:e` and `:rm` complete from the known sheet names: the diagnostics catalog's
`pricer_sheets` documents (the factory asks for a catalog when it is created
without one), plus this session's confirmed saves, less its confirmed
removals. A later catalog adds names and never drops one, and never brings
back a name this session removed, until a save under that name is
confirmed: the catalog the diagnostics entity holds is refreshed only while
the diagnostics page is visible, so it can predate the removal. A name whose save is
queued but not yet confirmed counts as taken: a new tile's `untitled-N` and
`:name` skip it.

### The frame's scope

The tile follows its frame's scope. The sheet is not stored data, so the
scope is evaluated in process, by `geode_core::scope::eval`, over each sheet
line as a row of the `pricer` dataset; that evaluator is pinned to the SQL a
blotter's query runs (see [the parity contract](data-path.md#queries-and-time-travel)),
so a scope means the same thing on both. The scope is the frame's effective
scope with its named expressions resolved; the pricer has no tile scope
layer (`:filter`). A pricer following a [link group](#link-groups) reads
that group's scope in place of its workspace's.

A line's values are the ones its cells paint. Text columns read the painted
text; `strike` and `barrier` read the number as typed (a percent strike reads
its percent); a shift reads the shift its cell paints, the sheet's when the
line has none; `qty` reads the integer. Two text columns read a scope value
their cell does not paint, so a desk scope matches: `status` reads `fresh`
for a fresh line (whose cell is blank), beside `pricing…` and a failure's
text; `expiry` reads the ISO date `2026-12-18` for a dated expiry, whose cell
paints `Z26` or `20DEC26`, and a tenor's text (`3m`) otherwise. The text
filter therefore finds a dated expiry by `2026-12`, not by `z26`. A measure reads result ×
qty, the position value `risk_snapshot` means by the same name, although the
line's cell paints the per-unit result: `npv < 0` keeps a short line whose
per-unit npv is positive. A leg's `template` is its package's token, because
`template` is a position-grain column and a leg's position is its package; a
bare line has none. A blank cell, a measure on an unpriced or failed line,
and a blank currency are NULL. NULL follows SQL: only TRUE keeps a line,
so `npv > 0` hides an unpriced line and `not (currency = 'USD')` hides a
line with no currency. The text filter searches the nine textual
dimensions (see [configuration](configuration.md)).

The scope is re-applied on every model rebuild: an edit, a price delivery, a
load or reload, a clock change and a frame change. A scope over a measure or
`status` moves lines in and out as prices arrive. The tile answers the
frame's flip barrier on every frame change, whether the scope applied, was
refused, or is ignored under `:unscoped`.

What the pricer drops and what it refuses:

- A dimension selection on a column `pricer` lacks (a desk-wide `book`
  selection) is dropped, as any dataset drops a selection it cannot answer.
  It does not blank the pricer.
- `position_ref` and `instrument_ref` count as columns the pricer lacks,
  directly or through a derived dimension. The sheet declares them for
  grouping, but their values are its own `p<id>` / `i<id>`, never a desk
  reference, so a desk scope on them could only hide every line.
- An expression naming a column `pricer` lacks refuses the whole scope, with
  `scope refused: 'book' is not a pricer column`. The pricer never evaluates
  the half of `underlying_ref = 'SPX' and book = 'X'` it knows.
- An unresolved named expression refuses with
  `scope refused: named expression '<name>' is missing` (or `is invalid`).
- A comparison DuckDB would reject refuses the whole scope with
  `scope refused: <reason>`, even when only one line's value fails
  (`underlying_ref = 5` casts every underlying to a number). A refusal that
  depends on no line (`strike like '5%'`) is checked once before any line,
  so an empty sheet refuses it too.
- A refused scope hides nothing. The refusal stands in the header as a
  danger notice while it holds, through deliveries and edits, and goes when
  the frame's scope becomes one the pricer can honour. A transient notice
  covers it while that notice lasts. While a view fallback notice also
  holds, the header shows both: the refusal, ` · `, then the view notice.

Hidden lines stay in the sheet: they keep pricing, saving and repricing on
the refresh timer. The header counts them in muted text as `N hidden`, absent
at zero. A package shows when any of its legs does. A package whose legs
are partly hidden paints only its shown legs: its leg count reads
`· N of M legs`, and its summary, aggregating columns, results, status,
priced time and find key cover only those legs. A selection total counts the
shown legs too. Painting the whole package's fold under a row whose legs are
partly hidden would be a plausible wrong total.

A partly hidden package's row is read-only. These refuse with
`package partly hidden by the scope: edit its legs` and change nothing: `i`,
`enter` or a double-click on its cells without a selection; and the
structural verbs `d`, `shift+j`/`shift+k`, `g p` and `g u`, from keys, the
`.` menu, `:package` or `:unpackage`, because each would act on the hidden
legs too. A selection containing one refuses those verbs whole. A typed
commit or a live step over a selection containing it writes the legs its row
paints and never the hidden ones, which the notice counts; a quantity skips
the package as refused, since through its weights it would rescale the
hidden legs. Yank, put, fold and find still work, and a shown leg edits and
deletes as usual. A counted `g p` takes the next sheet rows, hidden ones
included, so it refuses with `a line in that range is hidden by the scope`
when any of them is hidden. `:unscoped` shows the whole package to edit it.

When the scope hides the cursor's line, the cursor moves to the nearest
shown line above it in sheet order, else the nearest below, not to whatever
row slid into its index. A cursor restored from the session onto a hidden
line recovers the same way. An open editor whose line the scope hides is
dropped with `the line is hidden by the scope; edit dropped`.

A line the trader adds can land hidden: an entry-bar insert, a put, or an
undo or redo that restores a line the scope does not match. The line is in
the sheet and prices, but the cursor cannot rest on it, so the footer says
`added line is hidden by the scope (:unscoped shows it)` rather than letting
it vanish without a word.

`:unscoped` makes the tile ignore the frame's scope and show every line; the
header paints a warning `unscoped` chip whose tooltip says it ignores the
shared scope and that `:unscoped` re-attaches it. The flag rides the tile's
session record, as the blotter's does. `:unscoped` again re-applies the
frame's current scope at once.

`shift+j`/`shift+k` (and a `V` block move) step past siblings the scope
hides: one step moves the row past the next shown sibling, so a move always
changes what is painted. Swapping with a hidden sibling would change sheet
order with nothing visible.

Known limitations: the `.`
menu keeps `delete` and `ungroup` enabled on a partly hidden package and
refuses on pick rather than showing them disabled; the scope is re-evaluated
synchronously over every line on every rebuild, so its cost grows linearly
with the sheet (1,000 lines are measured in [performance](performance.md)).

### Grouping

The tile arranges its shown lines under a grouping chain, as a blotter
arranges positions, and follows the frame's grouping the way a blotter
does. The chain is, in order of precedence: a `:group <columns>` pin; a
`:group slot <n>` pin, which reads frame slot `n` (the view's own grouping
while that slot is empty); the frame's grouping (its active slot or ad hoc
chain); the planned view's own `grouping`. `:group none` pins the empty
chain: the flat sheet, whatever the frame's grouping, with moves and a
counted `g p` as in any flat sheet.
`none` is reserved beside `slot` — never read as a column, and `:group none
<anything>` is refused with `usage: group none`. `:unpin` drops any pin and
the tile follows the frame again at once. `:group` takes columns separated
by spaces or commas and completes the groupable ones, `none` and `slot`; a
bare `:group` refuses with `group needs columns, \`slot N\` or \`none\``,
and `:group slot <n>` on an empty slot with `slot n is empty`. The pin is
saved as `pinned` (an empty array for `none`) or `pinned_slot`. The frame
observer regroups before the tile answers the frame's flip barrier, so a
grouping change paints in step with the other tiles.

The chain's levels are the `pricer` dataset's groupable columns and the
derived dimensions over them (see
[configuration](configuration.md#validation-boundaries)). The tile drops a level it
cannot group by and keeps the rest:

- a column `pricer` lacks (a desk `lhu`), a measure, and a derived
  dimension over either, or over `position_ref` / `instrument_ref`, whose
  values are the sheet's own ids and could only map to NULL;
- a level after `position_ref` or `instrument_ref`, since a line is the
  finest node the tree has and nothing groups inside a package;
- a level already in the chain. The blotter keeps a repeated level (only
  its Groupings dialog refuses one), so a hand-written `[u, u]` groups once
  in the pricer and twice in a blotter.

The header shows the chain as written, kept levels in normal text joined by
a muted `›` and dropped ones muted and struck through, followed by a
neutral `pinned` chip while a pin holds. Nothing is shown for an empty
chain, except under `:group none`, where a muted `ungrouped` stands in the
chain's place beside the `pinned` chip. A `:group` whose every level would
be dropped is refused rather than pinned (see the `:` verbs above), so a
column pin always groups by something; only `none` pins the flat sheet.

`position_ref` and `instrument_ref` are structural levels: `position_ref`
is the package row itself (packages over their legs, bare lines alone) and
`instrument_ref` makes every leg a line of its own with no package row.
Either ends the tree. A chain of structural levels alone paints lines in
sheet order.

Every other level is a value level. A line is grouped by the value it reads
as a scope value (see [the frame's scope](#the-frames-scope)), so a group
and a scope mean the same value: an `expiry` group holds the ISO date
`2026-12-18`, a `status` group `fresh`, a leg's `template` is its
package's. NULL is a group of its own, apart from an empty value. Groups
order numbers by number, text by byte order (`NDX` before `SPX`), and NULL
last; inside a group, lines keep sheet order. The tree label reads the
value as the grouped column's cells spell it (an expiry group `Z26`, a
strike as the strike column formats it), NULL as `—`; a derived dimension
reads its label. An empty package (every leg removed) sits under the values
its own row reads, so under an instrument column it forms a lone NULL
group.

**Group rows.** A group row has a chevron and its label at medium weight,
and a ground of its own (`secondary` over the table ground); hover and
selection replace it as they replace a line's. Its text, and a view's named
column color, are floored to the readable ratio on that ground as well as
the hover and selected ones. Its cells:

- measures: the fold of every leg beneath, qty-weighted, as a package row
  folds its legs. Unlike local currencies paint `—` in the local columns
  while the `_usd` twins still sum; a failed leg makes the sum a danger `—`;
- `status` and `priced at`: the legs' fold, as a package row reads them
  (`pricing…` while any leg reprices, a failure's reason, the oldest
  attempt);
- `qty`: the number of legs beneath;
- the grouped column and every ancestor level's column: the group's value,
  blank for a NULL group;
- every other dimension: its value where every leg agrees, a muted `mixed`
  where two differ or a blank sits beside a value, blank where none has one
  (the blotter's rule).

Groups open and close like packages (`space`/`z a`, `z o`, `z c`, the
chevron). `z c` on a line whose parent is a group (a bare line, or a leg standing
alone under `instrument_ref`) closes the group and lands on it; on a leg
under a package row it closes that package, as without a grouping.
`z shift+r` / `z shift+m` open or close every group and package. Groups
start closed.

Find (`/`, `n`, `shift+n`) searches every row the tile would paint with
every group open, in that order — a group row by its label, a line by its
shorthand, a package by its key, which covers its legs whether or not it is
open. A match inside closed groups opens them (vim's `foldopen`) and the
cursor rests on it; the groups stay open after `escape`. A line that an
entry-bar insert, a put, or an undo or redo lands inside a closed group
opens that group too, so the line paints and the cursor rests on it (a line
the scope hides still reads `added line is hidden by the scope`).

The cursor follows its line across a regroup, landing on the nearest
painted group row when the line's group is closed. When an edit or a
delivery changes the value a line is grouped by, the line moves to its new
group and the cursor (and a `V` selection anchored on it) follows it there;
only a split package, painted once per group, falls back to a group row on
its old path. An open editor whose line a regroup puts inside a closed group
is dropped with `the line moved to another group; edit dropped`. A regroup
to a shorter chain forgets the open state of groups deeper than it.

**Split packages.** A package whose legs fall under different groups
appears under each, with only that group's legs: a calendar under `expiry`
sits under both dates. Its leg count reads `· n of M legs`, and its summary,
cells and find key cover only those legs, as for a package the scope partly
hides. A selection total counts each split row's own legs, so the two rows
of a calendar add up to the whole package.

**What is read-only.** A group row has no line behind it for a structural
verb; a split package row would reach legs another group paints. The
structural verbs `d`, `shift+j`/`shift+k`, `g p` and `g u` (keys, the `.`
menu, `:package`, `:unpackage`) refuse on either, with `a grouping row: edit
its lines` and `split package: edit its legs` in the footer, and a
selection containing either refuses them whole. A split package row also
refuses its own cell edits without a selection; a package both split and
partly hidden reads the split reason. Under a selection it stands for the
legs it paints under its own node, as a group row stands for its lines: a
selection's typed commit or live step writes those legs, each line once,
and `i` with the cursor on it opens the editor over the selection. A
quantity sets the package through its weights only when the selection
reaches every leg (both its split rows, say, or a row and a group holding
the rest); reaching part of it, the quantity skips it as refused. A split
package's legs edit as usual.

**Editing a grouping row.** A group row stands for its shown lines: every
line beneath it, through nested and closed subgroups. `i`, `enter` or a
double-click on one of its value cells opens the editor there (a
double-click on its label opens or closes it, as on a package's name), on
the value its lines share and empty where the cell paints `mixed` or blank;
the editor's kind is the column's (a typeahead for a type, a date field for
an expiry). The column must edit on at least one of its lines, or the
editor refuses with that line's reason (a group holding only an empty
package refuses `read-only`). The lines are fixed when the editor opens:
the commit and every live step write those lines, even after a step has
moved them out of the group or a delivery has brought other lines into it.
`enter` writes the value to every
line, as one undo entry, and the header counts what it set and skipped
(`set 3 cells, skipped 2 (1 n/a, 1 hidden)`); an untouched `enter` writes
nothing (an empty field on a `mixed` cell is untouched), and when no line
accepts the value the editor stays open with `no grouped cell accepts
'<text>'`. A quantity sets each root to the number: a bare line, or a package
the group holds whole, as a package quantity through its template's weights;
a package the group holds only part of (a calendar split across expiry
groups, or one with a leg the scope hides) and a package in list form are
skipped and counted `refused` once each. Selecting a package's leg rows
writes the number to each leg, while a group, or a group plus a selected
leg, that holds the whole package sets its package quantity through the
weights. Any
other column writes the one value to each line; a barrier on a vanilla line
counts `n/a`. Lines the scope hides are never written; the ones the group
would hold were they shown count as `hidden`. On a qty, strike, barrier or
shift cell the arrows step every line live, as over a selection: `escape`
takes the steps back and `enter` keeps them as one undo entry.

The editor follows a lead line, never the group's path: the first line the
group row paints when the editor opens. After every rebuild while it is
open (its own step, a delivery, a rollback) the editor and the cursor sit
on the group row that holds the lead line at the editor's original depth.
So editing the group's own
grouped column, or an enclosing group's shown on a nested row, carries
them to the group the lines moved into, one they merged with or one they
then left again, press by press, and under a `status` grouping (where any
step sends the lines to `pricing…`) a delivery that turns them fresh again
moves the editor with them. `escape` takes the steps back and the same rule
puts the cursor home with the lines. A typed commit closes the editor with
no footer and puts the cursor on the lead line's row by the same rule, or
the nearest painted row above it when that is inside a closed group.
Undoing a re-tag moves the lines back but leaves the cursor where it is.
A change of the grouping chain itself (a frame slot switch, a pin) closes
the editor, since the row it would follow onto stands for other lines than
it writes: `edit closed: the grouping changed`, or `edit closed: the
grouping changed; steps kept` with the steps kept as one undo entry. A line
editor is unaffected. Otherwise the editor closes only when the lead line
cannot paint at all: deleted, the
sheet replaced, hidden by the scope, or inside a closed group. With no step
taken the footer reads `the cell moved; edit refused`, `the line is hidden
by the scope; edit dropped` or `the line moved to another group; edit
dropped`; after steps they stand as one undo entry and the footer says so
(`edit closed: the line is hidden by the scope; steps kept`, `…the line is
in a closed group; steps kept`, `…the line went away; steps kept`).

A selection's typed commit and live step treat each selected group row the
same way: the targets are the selected line rows and every selected group's
lines, each line written once. `i` on a group row under a selection opens
the editor there and commits over the selection's targets and columns (a
`v` block's columns stay the block's for every press), fixed when it opens
as on a group alone; the lead line is the first line of the group row the
cursor is on. A step or a rollback that moves the group the selection is
anchored on does not clear the selection: the anchor follows the first
line that group painted, so the selection stays painted through the steps
and is whole again after `escape`. Losing the anchor any other way (a
regroup, another write) clears it as below.
`y y` on a group row copies the shorthand of its lines, and a `V` selection
over a group row totals and yanks its lines once, whether or not their rows
are selected too. `y y` or `V y` on a split package row yanks that row's
legs, as its cells show them, not the whole package. A selection can start
on a group row as on a line: it anchors on the group's path, and clears with
`selection cleared: anchor row no longer shown` once that path stops
painting (a regroup, its last line leaving it, a closed ancestor). `o`,
`shift+o` and `p` / `shift+p` with the cursor on a group row have no line to
land beside: the bar's label reads `at end`, and a put lands at the end of the sheet with `put at
the end of the sheet` in the footer. `g m` on a group row opens the plain
tile picker.

**Moving and packaging under a grouping.** Under a chain with a value level
the painted order is sheet order only inside each group, so
`shift+j`/`shift+k` (counted, and a `V` block) move a row among the siblings
painted in its own group: a step hops the sheet lines of other groups and
hidden lines between them and lands beside the next sibling of the same
group, so the group's painted order changes as the key says and no other
group's does. A root at its group's end refuses with `cannot move past the
end of the group`; a leg moves among its package's legs and stops at the
package's end (`cannot move past the end`). A split package and a leg of
one refuse with the split reason, since their siblings paint under several
groups. Undo restores a move in one step; the cursor and a selection
follow the moved lines. A grip drag holds to the same group (see
[Moving rows by pointer](#moving-rows-by-pointer)). A counted `g p` (or
`:package n`) refuses with `a counted g p packages in the flat sheet: clear
the grouping first`: it takes the next rows in sheet order, which may be
painted under other groups. A plain `g p` still packages its one line, and
`g p` under `V` still packages a contiguous selection. A chain of
structural levels alone moves and packages as the flat sheet does.

Known limitations: the `.` menu keeps `ungroup` enabled on a split package
row and refuses on pick; a group the scope hides entirely loses its open
state, so it comes back closed; a group's label is spelt from its first
leg, so two legs whose values group together but spell differently (an
absolute and a percent strike of the same number) label by the first; a
cursor on a group row is not saved (a restored tile starts on row 0).
Blotter group rows have no ground of their own, so the two tiles' group
rows look different.

### Sorting

The pricer sorts as the blotter does, on the same surface: `s` walks the
cursor column through asc → desc → off and `shift+s` through abs desc → abs
asc → off (either key, pressed while the other's order shows, starts its own
cycle); a header's sort icon walks desc → asc → abs desc → abs asc → off, a
column with no magnitude skipping the absolute pair; `:sort <column> [asc |
desc | abs [asc | desc]]` and `:sort clear` complete the planned columns and
the order words. Only the result measures (`npv`, the greeks and their `_usd`
twins) have a magnitude: `shift+s` on any other column does nothing, and
`:sort <column> abs` on one is its signed direction. The tree column never
sorts and has no icon. The sorted column's header shows the direction's
arrow, and an absolute order adds `|x|` to its label (`npv |x|`).

A sort is display order alone. The sheet's own order, the order lines were
entered and moved into, never changes, and `:sort clear` restores it exactly.
The sort is not saved with the session or the sheet and is not an undoable
edit. It names its column, so a column move keeps it; a view switch or
reload whose plan lacks the column drops it, the rows go back to sheet order,
and the header warns `sort on '<column>' dropped: the column is no longer in
this view`.

Every sibling set ranks on its own, at every level of the tree: grouping rows
among their siblings by their own value in the sorted column (a measure's
fold, a dimension's unanimous value or `mixed`), packages and lines among
theirs by their row's value. A package moves with its legs, which keep sheet
order beneath it. A package split by the grouping or partly hidden by the
scope ranks by the value its row paints, over the legs its node holds. Keys
are typed, never the formatted text: numbers compare as numbers, an expiry
as a date (a tenor, which the pricer never resolves, after every date by its
nominal length), a strike by number (percent strikes after absolute ones),
text by byte order. A package whose legs disagree compares by its distinct
values in leg order, the parts its cell joins with `/`; a shift cell's parts
are its painted ones, legs that spell alike as one part and an unset group's
`—` at its place, after any value. Values come first, then cells with no
single value (`mixed`, a failed line's `—`, a local figure over unlike
currencies, a `NaN` result), then blanks such as an unpriced line, in both
directions; ties keep sheet order.

Prices re-rank a measure sort live: a delivery that changes the order moves
the rows, the cursor staying on its line, and one that leaves the order
alone refills only the window. With no sort, a price delivery does no
ranking work. While a `V` or `v` selection is live the order freezes
instead: a selection spans the painted rows between its ends, so a line
re-ranked into that range would join it unasked (and `d` would delete it).
Values refill in place, and the order the ticks earned applies when the
selection ends (`escape`, a verb that consumes it, a click that clears it).
A sort change (`s`, `shift+s`, a header click, `:sort`, or a view switch or
reload that drops the sort) with a live selection ends the selection first,
with `selection cleared: the sort reordered its rows` in the footer. A
selection verb that refuses (`d`, `g p`, `g u` over a selection) puts the
selection back with the order it held.

The verbs that read sheet adjacency refuse while a sort applies:
`shift+j`/`shift+k` (and a `V` move) with `lines move in sheet order: :sort
clear first`, and a counted `g p` (or `:package n`) with `a counted g p
packages in sheet order: :sort clear first`. A plain `g p` still packages
its line, and `g p` under `V` packages rows that are contiguous in the
sheet; rows adjacent only on screen refuse with `the selected lines are
apart in sheet order: :sort clear first`. `o`, `shift+o`, `p` and `shift+p` still insert
beside the cursor's line in sheet order; the new line paints where it sorts,
and the cursor follows it there. Find (`/`, `n`, `N`), line numbers and
selections follow the painted order, and `y y` and `V y` copy and remember
rows in the order the screen shows them.

Known limitations: the sort icon's arrow is the component's own, and is
re-read from the tile after every click, but has not been checked on a real
display; the `/` result header paints no sort icon (it reserves the icon's
width so labels keep their places); an absolute sort's ` |x|` suffix is not
counted in the default widths, so a long measure label can ellipsize under
one until `:autosize`, which measures it.

### Selection

The sheet's grid selection follows the [blotter's](#selection): `V`
(`pricer::visual_rows`) selects whole rows and `v` (`pricer::visual_block`) a
rectangle of cells; the other key switches kind at the same anchor and the
same key again clears. With no row under the cursor (an empty sheet) both
refuse with `select from a line or package row`. While a selection is live
the tile reports `mode == visual` with a `select == rows|block` pair (see
[context predicates](keymaps.md#context-predicates)); motions extend it and
the first `escape` clears it alone. Escape then closes, in turn, whatever
the pricer has open (the entry bar, a cell editor, the sheet picker or
rename field, a menu, an armed question), then the find, and only then
clears the transient notice (never `loading…`) and dismisses the save and
standing notices.

The anchor is the row's line id and the column's name, so a repricing, an
edit elsewhere, a move or a view reload keeps the same cells selected. An
anchor no longer painted — its package collapsed, its column dropped from the
view — clears the selection with `selection cleared: anchor row no longer
shown` (or `anchor column`); no neighbour is guessed. `:e` and `:new` clear
it without a notice, because line ids restart per sheet and the anchor would
name an unrelated line of the next one. `:name` keeps it: a rename changes no
line id.

The tint, the theme's selection color, overlays each cell under its text, so
a stale or failed cell's text color still shows;
the cursor keeps its border over it. A row selection also tints the tree
column as each row's handle.

**Verbs.** In visual mode the verbs are single keys; the doubled normal-mode
forms (`y y`, `y c`, `d d`) are not bound there, nor are `p`, `shift+p`,
`u`, `ctrl+r`, `o`, `shift+o`, `n`, `shift+n`, `space`, the `z` folds, `g m`,
`g .` and `.` (the palette still reaches them). A verb that refuses keeps the
selection and says why in the footer; a success notice goes to the header.

- `y` ends the selection. Under `V` it copies the shorthand of the top-most
  selected rows (a package, not also its selected legs, since the package's
  shorthand already carries them), one per line, and remembers their rows, so
  a following `p` or `shift+p` puts them all back at once, as one undo entry
  with the cursor on the first landed row. When any of them is a package,
  the whole run lands at a root boundary, since packages cannot nest. Under
  `v` it copies the block as TSV under its column labels and leaves the
  remembered row as it was: a block is not rows.
- `d` under `V` deletes the top-most selected rows as one undo entry,
  remembers them for `p`, ends the selection, and notices `deleted N rows`. A
  leg selected without its package is deleted as a leg.
- `shift+j`/`shift+k` under `V` slide the selected rows one sibling step as a
  unit — one move of the neighbouring row across the block — and keep the
  selection on the moved lines. Under a value grouping the step is within
  the block's group, as for one row. Rows under different parents refuse
  (`can't move: selection spans packages`), as does the end of the parent
  (`cannot move past the end`) or of the group (`cannot move past the end of
  the group`).
- `g p` under `V` packages the selected root lines into one custom package,
  opens it and puts the cursor on it, ending the selection. It refuses a
  selection that includes a package, lines inside a package, or lines that
  are not contiguous — `Group` takes a run, so a gap would sweep an unselected
  line into the package.
- `g u` under `V` dissolves every top-most selected package as one undo
  entry and ends the selection; with no package selected it refuses with `no
  package selected`.
- Under `v` the row verbs refuse and name `V` (`d deletes rows — use V`,
  `shift+j/k move rows — use V`, `g p packages rows — use V`, `g u
  unpackages rows — use V`): a block's cells are not a set of rows, and acting on its
  rows would edit rows never picked as rows.

A count on `d`, `shift+j`/`shift+k`, `g p` or `g u` is ignored while a
selection is live: the selection names the rows. Motions still take a count.
Every row verb refuses while the sheet is loading.

**Edits act on lines.** `i`, `I` or `enter` opens the editor on the cursor cell,
which must itself be editable: a read-only cursor cell refuses with its own
reason. An edit then reaches each selected line; a selected package stands for
its legs whether it is open or not, and a package selected with one of its
own legs writes that leg once. A double-click is not a bulk edit: its first
press clears the selection, so it opens a single-cell editor.

**One typed value.** Committing typed text, a choice picked from a list, or a
date writes it to the cursor's column on every selected line — under `v`
too, however many columns the block spans: one text parsed into several
column grammars (qty `5` and strike `5`, a type in the underlying) would be a
plausible wrong value. Each line is judged on its own instrument. A package
quantity goes through the package's template weights, as its own cell's edit
does, so a `-5/+5` spread typed `3` becomes `3/-3` rather than `3/3`; a
package whose legs no longer fit its template (the list form) is refused and
none of its legs written. The writes are one undo entry and one reprice; a
cell already holding the value counts as set with no edit, and a commit that
changes nothing records no entry. The header notices `set 5 cells, skipped 3
(2 read-only, 1 n/a)`, counting read-only cells, barrier cells on a vanilla
line (`n/a`), and refused values.
When no selected cell accepts the value, nothing is written and the editor
stays open with `no selected cell accepts '<text>'` in the footer and the
selection kept. A commit that settles (written, or an untouched `enter`)
ends the selection, as `escape` would. Because the cursor's column is what a commit
writes, `enter` re-checks that the cursor still sits on the editor's cell;
if it does not, nothing is written and the editor closes with `the cell
moved; edit refused`.

**Live steps.** On a qty, strike, barrier, spot shift or vol shift cursor
cell with its text untouched, the editor's `up`/`down` (`shift`: ten) step
every target cell in the sheet at once: the cursor's column under `V`, every
block column under `v`. Each cell steps by the precision its own text
carries. A shift cell that inherits the sheet's shift steps from the value it
paints, so under `:shift spot 2` an `up` makes its own `+3.0`; a line with its
own shift steps from that. A selected package's quantity steps as the package
quantity through the template weights, even when the cursor sits on one of
its legs: that leg moves by its template weight, so a leg weighted negative
goes down on `up`. Each press reprices through the ordinary path,
so the grid shows the block and its prices as they move; the editor follows
its own cell and the header reads `stepped N cells +S` with the running
total. Cells that cannot step (read-only, not a number, a barrier on a
vanilla, a list-form package quantity) are skipped and counted. A press is
all-or-nothing: if the sheet refuses any stepped value (a quantity stepping
to zero), the press writes nothing and the footer says why.

- `enter` on the untouched text keeps the steps as one undo entry; steps that
  net to nothing leave no entry. With no step taken, it writes nothing.
- `escape` takes the steps back out of the sheet, provided they are still its
  last change: no other recorded edit since and every stepped line as the
  last step left it. Otherwise the steps are kept as one undo entry, since
  replaying their inverses would undo the other write. A click elsewhere, a
  verb, the menu, `:` and `/` cancel the same way. The palette's `undo` is
  such a verb: mid-step it takes the steps back, then undoes the entry
  before them. The rollback re-arms the save, replacing any save taken
  mid-step.
- Closing the tile or quitting mid-step takes the steps back by `escape`'s
  rule before the final save and closes the editor, so the save never stores
  steps that were not kept. When the steps are no longer the sheet's last
  change they are recorded as one undo entry instead, and saved with it.
- Typing makes the edit absolute: on `enter` the steps come out, by
  `escape`'s rule, and the typed value replaces them as one entry. From then
  on the arrows nudge the editor's text alone.

A cursor cell that does not step has no live step. An untouched `enter` there
writes nothing either: the editor closes with no notice and no undo entry,
since the cursor cell's own value filled across the selection would be a
plausible wrong block from a no-op gesture. Untouched means a choice list
whose highlight never moved and whose query is empty or the option it opened
on, a date field on the date it opened on (a tenor's today) with no digit
typed, or a text field (a package's expiry or type cell) on its opening text.
A moved or clicked option, a typed option, a changed date, a typed segment,
or edited text commits to the cursor's column as above.

**Footer totals.** While a selection is live the footer shows its extent
(`3 rows × 12 cols`) at the left and, at the right under the risk columns,
one position total for each measure column the view shows (`npv`, `delta01`,
and every other measure, local or `_usd`), painted as that column paints its
numbers. A line counts
`qty × value`; a package counts its own folded sum, which is already weighted
by its legs' quantities. Totals are over the
top-most selected rows, so an open package selected with its legs is not
counted twice. A column with any selected row unpriced or failed shows a muted
`—` rather than a partial sum — a failed line keeps its old result, so the
state is checked, not only the value. A stale line still showing a result
counts. A footer refusal or a line failure takes the footer while it stands.

**Mouse.** A plain press anywhere on a row, including beside its cells,
clears the selection and moves the cursor. A shift press starts a selection
at the cursor as it was before the press — a block from a value cell, rows
from the tree cell or the line-number gutter — and extends it to the pressed
cell; with a selection live, shift+press extends it. A drag selects
continuously from the cell it started on, its kind decided where the press
landed; a drag whose press no cell caught (the header, a scrollbar, a
divider) selects nothing. A chevron press is a plain press: it toggles its
package and clears a live selection, and never starts one, even with shift.
A press inside the open editor's own cell (caret, text selection, a date
segment or separator) belongs to the editor: it neither cancels the edit nor
takes a live step back. Any other gesture closes an open editor first, as a
cancel. A shift press with the entry bar open closes the bar on the click and
leaves the selection live, the keyboard back with the tile.

Limitations: a selection is one contiguous row range or rectangle; `p` puts
only rows a `V` yank remembered, so a copied TSV block cannot be pasted; a
count is ignored on `d`, `shift+j`/`shift+k`, `g p` and `g u` while selecting; a
package quantity in list form cannot be bulk-set or stepped, and its skip
reads only `refused`; a typed value under `v` fills one column, not the
block.

### Repricing

Every edit that changes a line's request bumps that line's revision and marks
it stale. The tile submits when some stale line is not already in flight at its
current revision, and each submission carries every stale line in one batch.
An outcome tagged older than the latest submission is dropped whole. A result
for an older revision is ignored, and the line, still stale, is resubmitted.
Hiding a tile requests cancellation by key and defers further pricing until
shown, keeping its stale marks. Cancellation is best effort and cannot retract
emitted outcomes; matching deliveries can still apply while hidden.

A submission refused because the request queue is full paints `pricing
request refused: the data service is busy; retrying` over the header notice
without replacing it, and retries: after one second, then doubling per
consecutive refusal up to thirty seconds. The first refusal of a streak logs a warning on
`geode::pricing` with the tile id; the rest of the streak logs nothing. The
streak ends when a submission is admitted or when nothing is left to ask for
(its lines were answered or deleted); the notice it covered then shows again,
and the next refusal starts over at one second. `escape` does not clear it.

A submission refused because the data service has stopped arms no retry: the
service is declared stopped and never restarted, so every retry would repeat
the refusal. The header shows `pricing request refused: the data service has
stopped` for the rest of the tile's life, over any other notice, and the tile
submits nothing further: no refresh tick, edit, or `:price` asks the service
again. It logs one warning on `geode::pricing`.

The refresh timer marks every line stale and resubmits while the tile is
visible and the sheet has a line. `[pricing] refresh` sets the default
interval (see [configuration](configuration.md)), and `:refresh` overrides it
per sheet. `:price` reprices at once. The tile answers frame flip barriers
itself because it submits no view query, so a scope change never waits on it.

### Persistence

Sheets are stored in DuckDB as documents of the `pricer_sheets` dataset, one
document per sheet, keyed by the sheet name, with a row per line (the `line`
axis) and the sheet's view, shifts, overrides, and refresh as attributes. The
app declares the dataset in its builtin configuration layer as `local`: only
the app writes it, no source feeds it, and its publications do not advance the
frame's data revision. `sheet` is not categorical, so sheet names never appear
in the frame picker or the groupings. The declaration is frozen: its tables
are created once and written positionally, so a changed column list would put
values into the wrong columns of an existing database. A layer redeclaring it
differently is ignored with an error diagnostic (see
[configuration](configuration.md)); changing it needs a migration, which does
not exist. Each line's payout currency is stored in `currency`, the last value
column (`""` when blank; an unreadable code loads blank). A database whose
`pricer_sheets` tables lack that column is refused by the drift check, with
no migration. Every database created before the column existed is refused,
whether or not it holds a saved sheet, because every startup creates the
`pricer_sheets` tables, empty, in a database that lacks them. Clear it (delete its `pricer_sheets` tables,
or the database; for the demo, delete `$TMPDIR/geode-demo/<rows>-42/`).

Every save is a new generation. A sheet keeps its live generation and the 200
before it; older ones are swept on the writer after a save that crosses the
bound. Loads read the live generation (as-of browsing is not offered). A
removal (`:rm`, or `:name` retiring the old name) deletes the document and its
whole history.

A sheet is saved as a whole document one idle second after its last change.
Closing the tile saves any change not yet saved, whether it was still waiting
on the idle timer, was refused by the store, or was queued and then reported
failed. A save the store accepts is only queued; its outcome arrives later by
sheet name. A refused save (`sheet not saved: the data service is busy; the
next edit retries`) or a failed one (`sheet not saved: <the writer's reason>;
the next edit retries`) paints a notice in the header's own save slot,
separate from pricing notices: a refused pricing request cannot overwrite it,
a later successful request cannot clear it, and `escape` does not clear it. A
confirmed save clears its failure notice unless a newer submission refusal
still needs attention. Outcomes carry no link to the save that produced them;
every one is delivered, in the writer's order, so the last to arrive is the
latest queued save's. The next change and the close both retry. A close with
a save queued but unconfirmed writes nothing extra: the write is already
queued. An empty sheet publishes nothing.

A save refused because the data service has stopped reads `sheet not saved:
the data service has stopped`, and the tile stops asking for the rest of its
life, across `:e`: later edits, the idle timer, `:name`, and the close do not
call the store again, and each keeps that notice showing. The stopped save state and the stopped pricing state are
separate; each is set by its own first `Stopped` refusal.

Closing the window or quitting the app attempts to queue every unsaved sheet
before stopping the data service. The writer drains queued local saves and removals, subject to the
request-capacity and quit-time limits below.

If a sheet's document fails to load (its rows do not decode, or the store
answers with an error), the tile shows an empty fallback and the save slot
reads `sheet 'NAME' did not load (…); edits are not saved`. Nothing is
published from that tile, so the fallback cannot become the document's latest
generation. A name with no document is not a failure: it opens empty and saves
normally.

While a load is pending the header reads `loading…`; `escape` does not clear
it (it is the only sign the load has not answered), and the answer does. Only
the latest load's answer installs. Hiding the tile cancels a pending load with
its pricing, so the next show asks again. A load that could not be submitted
at all is a failed load (saves blocked), not a pending one. A load starting
ends a standing pricing-refusal streak, so `loading…` is never covered by
`REFUSED`.

The session record keeps the sheet name, view, refresh setting, cursor line,
and open packages (only those still on the sheet: a deleted or unpackaged
package's id stays in the tile's open set until a load or `z shift+r` /
`z shift+m` replaces the set, so an undo reinstates it open, but it is never
saved). It also keeps the grouping pin (`pinned`, the pinned columns, or
`pinned_slot`, a slot 1–9; any other slot is ignored) and the open groups
as `expanded_paths`: one array per open group, a string per value from the
root, `{ null = true }` for a NULL value so it stays apart from an empty
string; a path holding anything else is dropped whole. An open group nested
under a closed one is saved too. A load pending at restore holds the saved
paths until the sheet arrives, and `:e` carries them to the next sheet. A
cursor on a group row is not saved; a line cursor is. A new tile takes the next free `untitled-N` name, skipping names open
in another tile, known documents, and names with a save still queued.
**Known limitation:** before the first catalog arrives a new tile can pick an
`untitled-N` that already has a document this session has not seen; its first
save adds a generation to that document, replacing its live contents. Previous
generations remain available only within the retention limit.

**Known limitations** of storage:

- Known names come from the diagnostics catalog. Until the first catalog
  arrives, `:e` and `:rm` do not complete a sheet this session has not
  saved, and `:rm` refuses it as unknown; `:e` still opens it by name.
- The quit flush publishes through the bounded 64-entry request channel. With
  a very large number of unsaved tiles at quit, some saves can be refused;
  the app is exiting, so nothing retries them.
- gpui waits for quit hooks only 200 ms. A save still running or queued when
  the process exits is lost; the database stays consistent at the previous
  generation.
- If the data service fails to open, requests admitted before that never
  answer (for every request kind, not only sheets): a tile shows `loading…`
  until it switches sheet, and a sheet with a save queued stays taken. Later
  submissions are refused `Stopped`, and the status bar shows `data service
  stopped — restart Geode`.

Other known gaps: the underlying typeahead does not yet offer catalogue
underlyings. Columns can be dragged to
reorder and resized with the pointer; both act on the open tile only. A view
change or reload restores the view's order; a dragged width is kept the way
an `:autosize` fit is (by vocabulary name in the session record, over the
view's width) until `:autosize reset` or the next `:autosize`, which
replaces every kept width. The tree column is pinned and neither moves nor
resizes. Persistent order and width belong to the Views dialog.

In-process pricing remains an upstream leaf. A feature submits definitions
through the data-service request path and receives outcomes through shell
delivery; it does not call a pricing implementation directly.

## Watchlists

`geode-watchlist` shows and edits one watchlist per tile: a named list of
underlyings in `watchlists.toml` (see
[watchlists](typed-documents.md#watchlists)) built from manual names,
exclusions and rules over a dataset. The data service resolves each list
live (see [queries and time travel](data-path.md#queries-and-time-travel))
and the app's bridge keeps the resolved snapshot in `WatchlistGlobal` (see
[state ownership](shell.md#state-ownership)). The tile reads and observes
that global and `ReferenceGlobal`, issues no data request of its own, and
writes the whole object back through the shell's
[config door](shell.md#the-config-door); the list model itself is
`geode_core::watchlist`. It opens from the add-tile picker; a new tile
opens its switcher at once. The demo defines `us_core` (three names by
hand) and `europe_risk` (every underlying the risk snapshot puts in the
`region` classification's Europe, plus SMI and EU50X, minus UKX) in
`examples/demo-config/watchlists.toml`; each resolution logs one
`geode::watchlist` debug line with the list's name, its time and its live
member count.

**Header.** `Watchlist: <name> ▾` is the switch control (a press, or
`g w`): the switcher lists every list alphabetically with the shown one
ticked. Beside it `<n> names` (the live members, whatever a filter shows),
`<k> rules` (in the warning tone while any rule is bad; a press opens the
rules popup), the resolution state (`resolving…`; `as of <time>` on the
display clock; `failed` with the last good time after a failed
resolution), the winning layer's badge, then the shared cluster with the
link chips, `⋯` and ×. A tile showing nothing says why in its empty state
and names the switch chord as the keymap binds it; with no list defined it
names `Watchlist: New…` instead. A reload that removes the shown list
leaves an empty state naming it, opens the switcher, forgets the history
and writes nothing.

**Grid.** Three columns: the name (with a muted `not in reference` beside
one the `underlyings` reference table does not hold), the table's name for
it (blank when absent or NULL) and its origin: `manual`, `rule 1`, `rules
1, 3`, `manual + rule 2`, or `excluded (rule 1)`, `excluded (manual)` and
bare `excluded` for an exclusion nothing supplies; rules are numbered from
1. Excluded rows paint in the muted tone. The default order is by name
with excluded rows last; `:sort <name|origin|reference> [asc|desc]` orders the grid
(`origin` by its text as shown) and bare `:sort` restores the default; a
header sort control cycles desc → asc → default as every grid tile's does.
A missing reference name sorts last either way. `/` narrows over the name
and the reference name as the query is typed, keeping the order; `enter`
keeps the filter, `escape` restores the one in force when the search
began, and the header counts ignore it.

The shell's grid motions move a cursor held by name (the shared
`geode_tile::rows::RowModel`), so a snapshot or reference change keeps it
on its row; `v`/`shift+v` start a row selection
and `escape` ends it. After a member verb the cursor keeps its visible
index, so removing the top row leaves the cursor on the next one. A row
press moves the cursor and shift-press extends a selection to it; a right
press moves the cursor there (a row of a live selection keeps the
selection) and opens the `⋯` menu at the pointer, as `.` opens it from the
header. The menu lists every verb with its live chord; a row that cannot
act says why in its lane and in full when picked.

**Members.** The verbs act on the selection, else the cursor's row.

| Key | Verb | What it does |
|---|---|---|
| `o`, `enter` | Add name | Opens the add field under the header, a typeahead over the reference table's keys and every list's names. `enter` writes the highlighted name when the highlight was moved or equals the typed text ignoring case, else the text as typed; a name a rule already supplies is refused under the field, naming the rule (`DAX is already here from rule 1`); an excluded name is restored. `escape`, a press on the grid or any other verb closes the field unwritten. |
| `x` | Remove name | By origin: a manual name leaves `include`; a rule-supplied one is excluded (`excluded DAX — rule 1 still supplies it; x again restores`); one that is both does both in one write; an excluded one is restored. A selection is counted (`removed 2 names, excluded 1 name`); nothing to change says so and writes nothing. |
| `u`, `ctrl+r` | Undo, Redo | Replay one step over the current object (`undid 1 change`). A name another surface changed since is skipped (`— 1 changed elsewhere`); one the tile's own refused write left is `— 1 not saved`; a replay that skips everything writes nothing. |
| `shift+r` | Resolve now | Asks the bridge to resolve the shown list again; the header reads `resolving…` with the next snapshot. |
| `r` | Rules… | Opens the rules popup (below). |
| `g w` | Switch | Opens the switcher on the shown list. |
| `.` | Menu | The `⋯` menu, with New…, Clone…, Rename…, Delete… and Revert… at its foot. |

Every edit is the whole object written through the config door and shown
at once as a pending object (`manual · pending` in the origin column, a
pending exclusion muted), so two edits before the reload compose; a reload
carrying an earlier write of the tile's own keeps the later ones, and any
other change to the object is the truth and drops them. A members answer
under the same definition keeps the pending object, so a manual add
survives the resolution that follows it. The shell's refusal drops the
pending object and replaces the verb's word. Undo puts a name back by hand,
at the end of `include`: the object is restored, not the file's order.

**Rules.** `r`, the `<k> rules` item and the menu's Rules… open the rules
popup hung from the header: one row per rule, `rule <i> · <dataset> ·
<scope>` (`whole dataset`, `scope <name>` or the expression as written),
with the fold's reason in the warning tone beneath a rule the startup
schema refuses, and `no rules — o adds one` with none. While it is open
`j`/`k` move its cursor, `o` adds a rule, `enter` edits the cursor rule's
scope, `x` removes it (`removed rule 2`), and `escape` or `r` closes it; a
press outside it or any verb that is not the popup's closes it first. A
rule is asked in steps in the prompt field with the popup painted beneath:
the dataset (those carrying `underlying_ref`, in schema order; `no dataset
carries underlying_ref` refuses `o` when there is none), then the scope:
`whole dataset`, each saved scope that folds clean over that dataset, or
`expression…`, which opens an expression field completing over that
dataset's columns and the derived dimensions, then operators, values for
bool and derived columns, and connectives, with the completion's hint or
warning on a line under the field; `enter` on a moved highlight writes the
row over the word at the caret and keeps the field open, on an unmoved one
it is the answer. Every answer is folded over a one-rule list against the
startup schema, dimensions, saved scopes and named expressions before it is
written and refused under the field with the fold's reason (`scope
references unknown column 'pair'`), so a rule the popup lists is one the
data layer will run. Editing replaces the rule in place (`changed rule
2`), adding appends (`added rule 3`), the same rule again writes nothing;
a rules write is one whole-object write and one undo step, and the
snapshot's rule errors apply only while the rules are the snapshot's.

**New, clone, rename, delete, revert.** Registered actions, reached from
the palette and the `⋯` menu, never `:` commands and with no default
chord. Each name is asked in the prompt field (`New watchlist`, `clone
<from> as`, `rename <from> to`, the rename's seeded with the current name
and selected) and validated before anything is written: an identifier, no
reserved word of the scope grammar, no clash with another list ignoring
case (`'Europe' already exists ('europe')`); a refusal stays under the
field. The action ids are namespaced (`watchlist::new`), so a list's name
can never collide with one. New writes an empty list and shows it. Clone
writes the shown list as the tile has it, pending edits included, under
the new name and never touches the source, so a desk list is not forked by
its clone. Rename, Delete and Revert then ask y/n on the confirm bar under
the header (`rename <from> → <to> — y renames`): `y` or the Yes button
confirms; `n`, any other key, the No button, a press elsewhere in the tile
or focus leaving cancels (`<name> not renamed`), and the key that answered
does nothing else. A rename writes the new object and removes the old in
one batch, so the shell writes both or neither; nothing names a watchlist
yet, so there is no reference count to ask about. Delete removes the user
definition and leaves the empty state with the switcher open. Revert is
offered only over a user copy with a lower copy beneath it and names the
layer it restores; until its reload lands, the member and rules verbs on
that list are refused with `reverting <name>…`, since an edit built on the
user copy would replace the removal in the shell's batch. Rename and delete
act only on a list the user layer owns outright: a desk or builtin one is
refused (`<name> is defined in desk config; Geode cannot …`), as is a user
copy over a lower one (Revert… removes that) and one whose layer is
unknown; the menu shows each refusal in its row's lane. The tile shows a
written list ahead of the reload that carries it (the title, `saving
<name>…` in the body, the old name left out of the switcher); a refusal
puts back what was shown before.

**Notices.** The tile hears the door's outcome on its frame notification:
a fork (`copied '<name>' to your config — Revert… restores the <layer>
copy`) shows as status, a refusal as danger, dropping the pending edit or
restoring what a refused create, clone, rename or delete replaced. Beneath
the verb's own word stand the resolution notices from the snapshot: `not
resolved: <error> — shift+r retries` (danger) after a failed resolution and
`rule <i> failed: <reason> — shift+r retries` (warning) per bad rule, until
the next resolution changes them; dismissed, they hide until their text
changes. A verb's notices last until the next verb or another list is
shown; the session restore's until the trader's first key or press in the
tile. `escape` peels one layer at a time: the confirm bar, an open field, a
menu, the rules popup, a live selection, then the warning and danger
notices showing.

**Link groups.** The tile emits into a [link group](#link-groups) and never
follows one: the name under the cursor is posted as a one-value
`underlying_ref` path, so a market-data panel or a vol slice following the
group shows that name. Only the cursor row is read, never the selection,
and an excluded row is still the name the cursor rests on. With no row
under the cursor (nothing shown, an empty list, a filter keeping nothing)
it posts nothing and the group keeps its scope. The tile has no `:filter`
layer, no `:unscoped` flag and no board.

**Session.** The table saves the list's name, the sort and the cursor's
name. An unreadable key is dropped with a notice and the rest kept; a
restored cursor waits for the snapshot that holds its row.

Known limitations:

- The expression field's completion offers no categorical values: the tile
  issues no distinct query, so at a value position for such a column the
  hint reads `values not suggested here`.
- Rename does not rewrite references, and none exist: nothing names a
  watchlist yet.
- The add field is a bar under the header, not a popup; its typeahead rows
  do not close on a press outside them, only on a press on the grid or a
  verb.
- `shift+r` needs the bridge's refresh hook on the factory; a tile hosted
  without it says `resolve now is not wired`.
- While the rules popup is open only its own keys are bound: `u`,
  `ctrl+r`, `shift+r` and the member verbs act once it is closed, or from
  the palette, which closes it first.
- `geode::watchlist` is not a `[log]` target: its lines follow `default`.

See the [crate guide](../../crates/geode-watchlist/README.md) for the
module map.

## VolMonitor

`geode-volwatch` shows one watchlist's members as rows of a vol board:
surface levels, skews, varswap strikes and any precomputed per-underlying
series, each beside the companion number the lens picks (its move over a
lookback, or its z-score or percentile against its own history), with book
vega beside them. It computes almost no number of its own. Every level,
change, rank, window statistic and sparkline is a cell of the
[board request](data-path.md#board-requests); the arithmetic in the tile is
display (a z from the board's mean and sd, a rank times a hundred, the
scales the chips are measured against).

**Kinds.** One kind, `volwatch`, titled `VolMonitor` (`VolMonitor: Split` in the palette
and the tile picker). It opens from the add-tile picker and never from a
dimension: a new tile opens the watchlist switcher at once and asks
nothing until a list is picked. The header reads `VolMonitor · <list>`, the list's
name before its members arrive. The members come from `WatchlistGlobal`
(see [Watchlists](#watchlists)); a snapshot that leaves the shown list's
members unchanged asks nothing. A list that fails to resolve keeps its last
members with the warning `<list> not resolved: <error>`; a list removed
from `watchlists.toml` drops the board, abandons anything in flight, shows
`<list> no longer exists — g w switches` and opens the switcher. The demo
lists `EU50X` in `europe_risk`, a name the demo surface does not carry, so
the tile shows a member `not in surface`.

**Tabs.** Tabs come from `vol_views.toml`
([configuration](configuration.md#volmonitor)): named column lists in
document order, on `g 1`–`g 9` (a bare digit is a motion count), `tab`
and `shift+tab` stepping with wrap, and
`:view <name>` with completion over the names (an unknown name refuses
with `no view '<name>'`). The strip under the header names each tab
behind its live chord as key chips, the shown one lit; a tenth and later
tab has no chord and is reached by `tab`, a press, the `.` menu or
`:view`. The builtin layer ships
`vol` (ATFM at `1W 1M 3M 6M 1Y 2Y 3Y 5Y`, a 30-day ATFM 3M sparkline, book
vega), `skew` (25Δ skew at the same tenors and the 3M 10Δ wing), `varswap`
(strikes at the same tenors) and `surface` (the `0.05 0.25 0.5 0.75 0.95`
call deltas at `1M 3M 6M 1Y 2Y`, one number per cell). A column names a
measure by text (`atfm 3M`, `skew 3M`, `point 3M 0.25`, `iv-rv 3M/20D`, …)
or any `history` dataset keyed by `underlying_ref` (`ssr 3M`); a tenor the
surface lacks keeps a blank column rather than shifting the grid. A reload
that changes the document replaces the tabs, keeps the shown one by name,
and otherwise opens the default with the standing notice `view <name> is
gone`, which the next view pick clears. An empty or wholly refused document
shows the builtin tabs with a configuration warning, never an empty tile. A
tab with no columns (a tab the dialog has just made, or one whose every
column was refused) is a tab all the same: it paints the strip and the
empty state `<name> has no columns — e adds one` (naming the key bound to
`config::vol_views`, else the palette entry `Edit VolMonitor views…`), asks the
service for nothing — a board with no measure would only be refused — and
shows no grid until a column arrives. A second tab whose name differs from
an earlier one only in case is skipped by the reader, so the digits never
hold two tabs `:view` cannot tell apart.

**Tabs and the VolMonitor views dialog.** `e` on a VolMonitor tile opens the VolMonitor views
dialog on the shown tab (`Edit VolMonitor views…` in the palette,
`config::vol_views`, opens it on the first tab when no VolMonitor tile is
focused): the object dialog over `vol_views.toml`, described in
[configuration dialogs](configuration-dialogs.md#the-vol-views-dialog).
Its browse list is the tabs in document order — the order `g N` picks
— each summarised `pair · 10 columns`, with ` · default` on the opening
tab. `shift+j` and `shift+k` move the selected tab and write the user layer
in the new order; a move that crosses a shipped tab copies it into the
user's file first (one notice, `copied N tabs to your config — r restores
each`; a move among the user's own tabs copies nothing). Only a move
changes the order: a copy an edit makes lands in the user's file at the
tab's merged position, and a new tab follows the rest. `n` names a new
tab, which opens empty; a name another tab holds in any case is refused
with `'<name>' already exists — open it instead`, and `default` and
`config_version` are reserved. `d y` deletes a tab, clearing `default`
when it named it. A tab's stage shows its name (display-only: a rename is
a delete and a create), `Cells`, `Default` (the document's `default` key,
written at the top of the file without copying the tab; turning it off on
the tab the shipped `default` names is refused, `<tab> is the shipped
default — make another tab the default instead`, since the user's file has
no key to remove, while a default the user's file holds is cleared) and
its columns: the
members in order over a catalogue of families — ATFM, Forward, 25Δ skew,
Wing skew, Slope, Realized, IV − RV, Varswap, VS spread, Surface point,
Sparkline, Book vega, then every `history` dataset keyed by
`underlying_ref` with one value column, by its upper-cased name, the moment
a reload declares it. `space` on a catalogue row copies it into the tab
under its head (`ATFM 1W`; a second copy is `ATFM 1W ·2`), `x` drops a
member, `shift+j`/`shift+k` reorder, and `enter` opens the column's stage:
the family, then only the parts it takes (a tenor over `1W 1M 2M 3M 6M 1Y
18M 2Y 3Y 5Y`, a slope's long and short, a realized window `5D 20D 60D`, a
call delta `0.10 0.25 0.50 0.75 0.90`, a sparkline span `7d 30d 90d 1y`),
then on a measure family the two glyphs (`Level`: default, plain, heat or
tint; `Companion`: default, chip, bar or slider) and the label and group,
prefilled with what the tile shows so the rows never read blank. A family
change starts the column at the new family's firsts, keeping the tenor when
the new family takes one and the glyphs unless it is a sparkline or book
vega, and prefills the label and group again. The catalogue's names are
the families' (`Forward`, `Wing skew`, `Realized`, `Varswap`, `VS
spread`); a label or group left at its prefill is not written, so the tile
keeps its own heads (`fwd`, `10Δ skew`, `rlz`, `vs`). A column the pickers
cannot express (a dataset with two key words after the underlying, a
sparkline over anything but ATFM), or one the reader refuses (listed under
its measure or spark text, `column <n>` without one), is kept as written,
movable and deletable, not editable. Every edit writes the user layer after
the dialog's quiet period, rewriting each column from the pickers: a default
label or group is never written, `point <t> 0.5` is respelled `atfm <t>`
on the first save, and a key inside a `[[columns]]` table the pickers do
not know, or a comment on one, drops on the next write, while a comment on
the tab's table, a column the reader refuses and any other top-level key
stay. A column over a dataset
the schema gained since launch is accepted with the warning `<dataset>
needs a restart to paint` — the schema is restart-required, so the column
is right but early — and the warning survives a failed write's revert; a
dataset the live schema lacks is refused by the resolver instead. The
tile's `:` commands do not edit tabs.

**Lens.** Every measure cell is a level and a companion. `r` flips the lens
between moves (the Δ over the lookback; `d` cycles `1d 1w 1m`) and
rich/cheap (the level against its own history over the window; `q`
toggles z-score and percentile, `w` cycles `6M 1Y 2Y`). The z is
`(level − mean) / sd` over the window's daily observations and is blank
for a flat or short history (an sd that is not positive, or fewer than 60
observations); the percentile is the rank the board returns and paints
muted under 60 observations. Lens, lookback, metric, window and the shown
number are one set per tile, shared by every tab and saved in the session.
The strip's right side reads the lens (`moves · Δ 1d`, `rich/cheap · z ·
1Y`) and then hints only the keys that matter from there: `r`, then `d`
under moves or `q` and `w` under rich/cheap, then `m` in a single view,
then `tab` for the next view; an unbound key hints nothing and the others
stay. A pair view (`cells = "pair"`, the default) paints the level and the
companion as two columns under one group head (`ATFM 3M` over `vol` and
`Δ`, `z` or `pctl`); a single view (`cells = "single"`) paints one number
per cell, the level over the companion's tint, and `m` swaps in the
companion itself, the group head then saying `1M · Δ` and the strip
`… · showing Δ`; `m` on a pair view changes nothing visible. The header's
chip row shows the three lookbacks under moves and the three windows under
rich/cheap, the one in force lit with its head (`Δ 1d`, `z · 1Y`); a press
sets it as the key would. A lens, metric or swap change never requeries
(the board carries the change, the rank and the statistics under either
lens); a lookback or window change does, and until the new board lands a
pair's companion cells paint muted and a single view's tint goes, the
level keeping its text and tone.

**Request.** One board request per ask, under the tile's key, covering
every member: the union of the measures the shown tab's columns read, the
lookback in force, the window in force whenever a measure column exists,
the `history` datasets the open-form columns name, and each spark column's
measure (the longest span wins when the band also asks it). While the band
is open its measures join the ask. An ask is sent only when it asks
something the board answering it lacks: a different lookback or window, a
measure or a longer sparkline. A narrower ask (closing the band, switching
to a tab that reads less) never requeries; the board already held answers
it. `shift+r`, the refresh timer and a membership change always ask again.
Only the latest admitted tag's board lands: a board for a superseded ask
(`d` pressed twice) is dropped, never painted over the newer ask's
lookback. The tag advances only when the service admits the request, so a
refused ask does not orphan the one already out. On opening a list the
tile asks the history key listing for the surface's tenor column, once per
list, beside the first board (which does not wait for it); the band lays
out the tenors it lists (ordered by `tenor_days`, unparsable labels last),
and a tenor the last ask lacked asks again. A source that cannot enumerate
leaves the conventional tenors `1W 1M 2M 3M 6M 1Y 18M 2Y 3Y 5Y`.

**Grid.** Rows are the members in the list's order, members the board
answered first and those it lacks at the foot, muted and blank (`not in
surface` in the readout). A measure column's level and companion cells
paint as its `level` and `companion` keys say (plain, heat or tint; chip,
bar or slider — see Glyphs below), the view's defaults where the file
names none. The Underlying column is pinned left; the
reference name is in the readout. `[ui] line_numbers` adds a gutter
beside the Underlying cells, before the depth indent and the chevron, so
numbers share one lane whatever the depth; the column widens by the
gutter (a fitted or dragged width is the cell's own, so it survives the
setting), and off paints nothing and widens nothing. Rows are numbered in
painted order, members and group rows alike, after grouping, folds and
`/` (a hidden member has no number) — the index `N shift+g` lands on.
Relative mode shows the distance from the cursor row, which keeps its
absolute number so `3j` and `3 shift+g` both read off the gutter, and
numbers absolutely with no cursor row. Numbers are muted; the cursor
row's takes the text color. Column heads group under a shared header
row (`ATFM 3M` over `vol` and `Δ`; in a single surface view the tenor over
`5Δ … 95Δ`) painted at the heads' text size, so a view with groups is no
larger than one without. A column's width is its glyph's minimum plus the
widest text, head included, the sort mark on a sortable head and the
table's cell padding; at prepared widths a group label wider than its
columns widens them, the deficit shared across the run (`:autosize` does
not share it); a column narrower than its text ends it in an ellipsis,
never cutting a number's leading digits, and no column, dragged or
restored, goes narrower than its glyph's own width plus the padding, so a
chip keeps its sign. Widths belong to a view: `:autosize` (the shell's
verb, also in the palette) fits the shown view's columns in the real mono
metrics and refuses before a board lands, `:autosize reset` returns that
view to its prepared widths, and a header drag sets one column's width in
that view; all persist in the session under `column_widths` as
`<view name>:<column id>`, so a width fitted under one tab never lands on
another tab's column of the same id, whose head may be wider. Column ids
are the measure text with dashes and a suffix (`atfm-3M-level`,
`atfm-3M-companion`, `atfm-3M-single`, `spark-atfm-3M`, `vega`), so a
width survives a relabel. `shift+h`/`shift+l` move the cursor's column
within the view, a count moving that many places and a move past an end
stopping there (a column already at that end refuses with `that is as
far as this column goes`): the unit is the measure, so a pair's level and
companion move together and a sparkline or the vega column alone, and
nothing moves past the pinned Underlying. The cursor follows its column;
widths, sort and the band key by column id, so they follow too. The
order is tile presentation, saved in the session per view as
`column_order` (the measure stems, `atfm-3M`, `spark-atfm-3M`, `vega`,
one per unit); a reorder never writes `vol_views.toml`, never forks the
tab, and never requeries. A unit the saved order does not name takes its
file position after the named ones, and a saved stem the tab no longer
has is ignored and dropped on the next move. The motions are the shared grid
motions (the tile publishes `grid` with `counts`; see [motion](#motion)): `j
k` move rows, `h l` columns, `g g`/`shift+g` the ends (`N shift+g` the
row the gutter numbers N), `ctrl+d`/`ctrl+u` and
`ctrl+f`/`ctrl+b` the half and full pages, `^`/`$` the first and last
column, each times its count; the column cursor never rests on Underlying.
`v`/`shift+v` start a row selection, `y` yanks the cursor cell
(or the cursor column over a selection, one row per line). `/` narrows by
name and reference, keeping order. Every column but Underlying and a
sparkline sorts: `s` cycles the cursor column's sort ascending →
descending → member order, `shift+s` by magnitude, |descending| →
|ascending| → member order, each key starting its own cycle afresh over
the other's order as in the blotter, a head press walks the shared click cycle, and
`:sort <column> [asc|desc|abs [asc|desc]]` names a column by id or
one-word head, bare `:sort` clearing. A pair's level and companion sort
separately; a single column sorts by the number it shows. Blanks sort last
in both directions. The Underlying and spark columns refuse with `<head>
is not sortable`, in `:sort` with the same text. `:group <dims> | slot N |
none` and `:unpin` set the grouping (below); `:group` completes the
applicable dimensions, then `none` and `slot`. The cursor row is emitted
into the link group as its path: the applicable group values in chain
order, then `underlying_ref` on a member, so a follower narrows to the
group on a group row and to the member on a leaf; the flat list posts
`underlying_ref` alone. A member always posts a scope exact for its row:
under the `—` group, whose path has no value a scope can say, it posts
`underlying_ref` alone. The `—` group row itself names its dimension as
NULL and posts nothing (the group keeps its scope, as for the blotter).
The tile never follows a group. The header's sort chip names the column
and the direction (`vol 3M ↑`, `|Δ 3M| ↓`) and follows a relabel.

**Grouping.** The grid groups its members as the blotter groups positions.
The chain is, in order of precedence, a `:group <dims>` pin; a `:group
slot N` pin (re-read when the slot changes; an empty slot refuses `slot N
is empty`); a `:group none` pin (flat); else the frame's active grouping,
read from the `Frame` the tile already observes, so a frame grouping
change regroups an unpinned tile and never asks the board again. `:unpin`
releases. Only `underlying_ref` (the leaf, which closes the chain) and
classifications whose `from` is `underlying_ref` apply; the rest is
skipped and the header's grouping chip says so (`region`, `region ·
sector`, `region · lhu skipped`, `ungrouped · lhu, position_ref not
applicable`, `pinned region`, `pinned ungrouped`; muted while nothing
groups). A `:group` naming nothing applicable refuses and keeps the
grouping (`nothing in lhu applies to a VolMonitor tile: it groups by
underlying_ref or a classification over it`); `:group underlying_ref`
alone pins the flat list; bare `:group` and `:group ,` refuse with `group
needs dimensions, slot N or none`, a dimension named twice with `group
names a dimension twice: <dim>`, and `:group save` points at the Grouping
dialog. The tree is built when the rows are rebuilt: after a
board lands and whenever the grouping or the classifications (pushed by
the app at startup and on every dimensions reload) change; a lens change
re-prepares the stored means and rebuilds nothing. One group row per
classification label in the order the classification lists them,
members under it in list order, a member the classification does not map
under `—` last. A group row's name cell reads `Banks · 6` behind a
chevron; its measure cells are the arithmetic mean over the members
beneath it that have a value, for the level and for each companion
separately (the mean of the members' Δ, of their z, of their percentile
ranks — never the z of the mean level), so nesting changes no top-level
number; vega sums over every member that has one; the sparkline is blank;
a group with no child value is blank. Its companion mutes only on a
lookback or window mismatch: a member's short history already blanks the
z it would contribute. The readout on a group row reads `Core · 2 members
· ATFM 1M mean 15.5 (2 of 2) · Δ1d mean +0.8 · z 1Y mean +0.5 · pctl 1Y
mean 70`, the parenthesis counting the members with a board row. `space`
(and `z a`) toggles the cursor's group row and folds nothing on a member;
`z o` and `z c` open and close the cursor's group (a member's being its
parent; closing puts the cursor on the group); `z shift+r` and `z
shift+m` open and close every group; a click on the chevron toggles its
group without moving the cursor (a mouse-down alone folds nothing, and
the press is let through, so an unfocused tile takes focus too: the
shell's click-to-focus sees the same press); the `.` menu lists the three
fold verbs. The collapsed set is saved by group path
and survives a rebuild; a regroup drops paths deeper than the new chain
and keeps the rest, so a label the classifications no longer hold stays
in the session, harmless, until a flatter chain prunes it (`:group none`
drops every fold). A sort applies at each depth: sibling groups by their
aggregate, members within their group, blanks last; `/` matches members
and keeps a group while a member under it matches. `enter` on a group row
refuses `inspect needs an underlying`, `t` refuses `timeseries needs an
underlying`, and `y` yanks the group's member names one per line.

**Glyphs.** The cells paint through the shared
[cell glyphs](#cell-glyphs). A companion is a chip: sign-colored text over
a tint whose strength is the magnitude against a ceiling, capped at a
quarter so the chip stays a tint under a colored number rather than a
filled pill. A Δ measures against the column's largest displayed magnitude,
a z against 2.0, and a percentile by its distance from the median (above
or below it is the sign; a rank at the median takes no tint). In a single
view the same tint sits behind the level, and after `m` behind the
companion's own text. The chip tints what the eye reads: a change shown as
`0.0` takes no fill, a rank shown as `90` tints as 90. A column's
`level` key chooses the level cell's paint: `plain` (a pair view's
default), `heat` (one hue behind the number, alpha by the level's position
in the column's range of displayed levels, members and group means alike,
up to the band's ceiling of 0.40, so one scale serves the column and a
flat column tints nothing; in a single view it replaces the sign tint) or
`tint` (the companion's sign tint, a single view's default). Its
`companion` key chooses the companion cell's: `chip` (the default), `bar`
(a bar from a centre axis on the value's sign side, a Δ or a z against the
column's largest displayed magnitude, a rank by its side of the median
against the half-track, as the chip tints it) or `slider` (a track filled
to the rank at display precision, with quartile ticks and a marker in
the warning color at or beyond 0.10 and 0.90). Only the percentile
metric has a rank to place, so under z or moves a slider column shows
the chip and the readout ends ` · slider needs the percentile metric` (a
single column with its level shown asks for no slider and gets no note);
a slider that would paint muted (a short history, another window) is its
number alone. The spark
column is a 30-day sparkline with an end dot. Sign colors are the theme's
bullish and bearish chart tokens. A companion from a board asked under another
lookback or window than the one shown paints muted (after `d` or `w`,
until the new board lands), as does a rank over fewer than 60
observations, with its count in the readout; a single view drops the tint
instead, since a wrong color under a right number misleads. A row older
than `[volwatch] stale_after` (a day) shows its name in the muted tone, in
the grid and in the band, and its numbers as they are, since they are
still that row's numbers; the header's surface time turns stale with the
oldest row. `p` drops every chip and tint and keeps the numbers, without a
requery. A theme change rebuilds the paints.

**Band.** `enter` opens the inspection band for the cursor row, docked
between the grid and the footer; `enter` again or `escape` closes it. It
paints at the grid's text size (the view strip and footer are chrome, a
size smaller). It follows the cursor (empty on a group row, which has no
surface of its own) and shows the row's surface at fixed deltas (`10p 25p atm 25c 10c` as call deltas `0.90 0.75 0.50 0.25 0.10`,
every listed tenor, the 25Δ skew and its Δ, one heat range over the
table), three sparklines over the window in force (ATFM 3M, 25Δ skew 3M,
realized 20D) captioned with their rank and range and IV−RV's rank, and
context pairs (the 3M varswap strike, its spread to ATM, book vega, and
the surface, realized and varswap times). Opening grows the ask; closing
never requeries. A member the board lacks refuses with `<name> is not in
the surface`. Before a board lands the band opens on dashes.

**Vega.** With `[volwatch] vega` set (see
[configuration](configuration.md#volmonitor)), book vega is one
ordinary grouped query over the named view, scoped to the frame scope
narrowed to the members, under the tile's key but never with the board.
Its depth-1 rows join by `underlying_ref` into the `vega k` column
(thousands) of a tab whose document lists `kind = "vega"`; the depth-0
total is never read. A frame scope or as-of change asks vega alone. A
query that is refused, or a view that fails or lacks the column, drops the
column with a standing warning `[volwatch] vega: <reason>` and the board
keeps painting; the next answer restores it.

**Keys.** Normal mode: `g 1`–`g 9`, `tab` and `shift+tab` tabs, `r` the lens,
`d` the lookback (`1d → 1w → 1m`), `q` the metric, `w` the window
(`6M → 1Y → 2Y`), `m` the shown number in a single view, `p` paint, `s`
sort, `shift+h`/`shift+l` move the cursor's column (counted), `enter`
the band, `t` the timeseries refusal (below), `y` yank,
`shift+r` refresh now, `g w` the switcher, `e` the VolMonitor views dialog on the
shown tab, `.` the action menu,
`space`/`z a` toggle the cursor's group, `z o`/`z c` open and close it,
`z shift+r`/`z shift+m` every group, `v`/`shift+v` a row selection,
the shared motions with their counts (a bare digit is a count, never a
tab) and `escape`. A right press on a
row moves the cursor there (unless inside a selection) and opens the
action menu at the pointer; `⋯` opens it under the header. The menu lists
the switcher, every tab with its chord and the shown one ticked, then the
lens, lookback, metric, window and swap verbs (the pointer's route to
`r`, `d`, `q`, `w` and `m`; the swap is disabled in a pair view with the
reason `a pair view shows both`), then paint, sort, the three fold verbs
(Toggle group on a group row, Expand all groups and Collapse all groups
while grouped), inspect (disabled on a group row with `inspect needs an
underlying`), timeseries, yank and refresh, each with its chord, the
paint tick, and a disabled row's reason in place of its chord. `escape` peels one layer at a time:
the menu, the band, a selection, a `/` narrowing, then the notices.

**Header and footer.** The header carries the switch control
(`VolMonitor · <list> ▾`), the member count, the grouping chip (above), the lens
chips (the lookbacks under
moves, the one in force lit as `Δ 1d`; the windows under rich/cheap, lit
as `z · 1Y` or `pctl · 6M`; a press sets it), the sort chip, `<n> not in
surface` in the warning tone, a danger chip per failed dataset, then the
shared cluster: `…` while a board is in flight, one time per dataset
(`surface` from the stalest present row, `realized` and `varswap` when
the tab reads them), each in the stale tone once past `[volwatch]
stale_after`, link chips, the health of the three history datasets, `⋯`
and ×. The footer shows the first notice and the cursor readout, which
carries everything the lens hides, read from the ask the board answered:
`SX5E · ATFM 3M 19.6 · Δ1d +0.8 from 18.8 on 2026-10-22 · z 1Y +1.4 ·
pctl 1Y 91 of 251 · mean 16.9 · sd 1.9`. A z blank for a short history
says so (`z 1Y — (12 of 60)`). A cell with a level but no change reads
`Δ1d —` followed, when the board carries one, by its note for the
measure's dataset (`SX5E · ATFM 3M 15.9 · Δ1d — · history starts
2026-09-01`, or `no observation at or before <date>`).

**Session.** The table saves the list, the view name, the lens keys
(`lens`, `lookback`, `metric`, `window`, `shown`, each a word), the sort
by column id, the grouping pin (`pinned`, a list of dimensions, empty for
`:group none`; or `pinned_slot`), the collapsed group paths (`collapsed`,
written only while a group is folded), the cursor's name, whether the
band is open, column widths per view (`column_widths`, keyed `<view name>:<column id>`; an
entry without a view prefix is dropped) and each reordered view's column
order (`column_order`, a table of `<view name> = [<stem>, …]`, written
only for a view a column move touched). An unreadable key is dropped with
its own notice and the rest kept. A view name the document no longer
declares (a record from before the configured tabs naming `changes`,
`levels`, `richcheap` or `term`) opens the default with `view <name> is
gone`; `skew` survives because the builtin ships a `skew` tab. A record
without the lens keys reads the default lens. A restored cursor rests on
its row at once (the members are blank rows before any board); a restored
open band puts its measures into the first ask.

**Failures.** A refused submission is a warning (`the data service is busy
— shift+r retries`) and nothing retries by itself, except that a refused
timer refresh asks again at the next interval. A surface failure keeps the
last board, marks every present row stale (its name in the muted tone, its
numbers as they are) and stands `surface: <error> — shift+r retries`; the
next good board clears it. A failed realized, varswap or table dataset
blanks its columns and shows its danger chip while the rest of the board
paints. The refresh timer (`[volwatch] refresh`, never below 10 s) runs
only while the tile is shown, and a timer that fires while a board is in
flight asks nothing. A `[volwatch] stale_after` reload re-arms the rows'
stale wake-ups at the new threshold.

The tile asks for the history datasets `vol_surface`, `realized_vol` and
`varswap` by name, and for any dataset an open-form column names. The
three fixed ones must be declared as history datasets of the right shape:
if any is undeclared or misshaped, the data service refuses every board (a
configuration gap, not a runtime one) and the tile stands `surface:
<error> — shift+r retries`. An open-form column whose dataset is not a
`history` dataset keyed by `underlying_ref` first with exactly one value
column is dropped where the document is validated, so the tile never asks
it (see [typed documents](typed-documents.md#vol-views)). Only a declared
dataset that has drifted or has no source blanks its own columns while
the rest paints.

In `--demo` the Hanweck simulator serves the surface at `1W 1M 2M 3M 6M 1Y
18M 2Y 3Y 5Y` and the call deltas `0.05 0.10 0.25 0.50 0.75 0.90 0.95`,
and precomputed `ssr` and `spotvol_cov` tables keyed by underlying and
tenor, so a user `vol_views.toml` naming `ssr 3M` or `spotvol_cov 1Y` —
or the dialog's `SSR` and `SPOTVOL_COV` catalogue rows — paints in the
demo without new code (see [real sources](real-sources.md)). A demo store
written before those keys
existed needs no deletion: the adapter enumerates its keys and coverage
fetches a new tuple on demand.

Known limitations:

- A column the pickers cannot express (two key words after the
  underlying, a sparkline over anything but ATFM) is edited by file; the
  dialog keeps, moves and deletes it only.
- A column over a dataset declared since launch paints only after a
  restart; the dialog warns and writes it anyway.
- A tab whose columns are all sparklines asks the board for nothing, as an
  empty tab does, and says nothing about it: the sparklines stay blank.
- The `.` menu has no row for the VolMonitor views dialog; `e` and the palette
  are its routes.
- A measure over two tables (`a − b` between open-form datasets) is not
  expressible; the open form reads one tuple of one dataset.
- The surface tab at the eight laddered tenors is wider than a screen, so
  the builtin ships five; a user view may name more.
- The header's dataset times and health chips cover the three fixed
  datasets; a table dataset shows a danger chip on failure but no time.
- The band is a region docked under the grid, not a taller row in place:
  gpui-component's `DataTable` lays rows out at one row height.
- The band's book vega is the column's; a vega bucket (by expiry) needs a
  second grouping dimension `[volwatch] vega` does not name.
- `t` is refused with a notice naming the series
  (`timeseries cannot open a history series yet: vol_surface [SX5E, 3M, 0.5] vol`):
  the timeseries tile has no history-series slot.
- The request carries only the lookback and the window in force, so `d`
  and `w` requery; the companions paint muted (or a single view's tint
  goes) from the last board until the new one lands.
- Rows are prepared whole, not windowed: a list of tens of members
  prepares in well under a millisecond. Past about 256 members the grid
  should move to `WindowCache`.
- A hovered row's sparkline ring is the row's resting fill, not
  `DataTable`'s hover fill.
- Sized widths (fitted or dragged) do not rescale with the rem until the
  next `:autosize` or drag.
- `stale_after` is wall-clock: under the day default every name is muted
  on a Monday morning and after a holiday, until the next publish.
- In a narrow tile the band's three blocks clip rather than wrap.
- A same-members reorder of the list requeries.
- A spark column cuts its tail from the board's sparkline by proportion of
  the board's span, assuming one value a day across it. Under the band's
  window-long ask a member with about 40 days of history draws about 4 in
  the 30-day column until the next ask narrows the span.
- The three fixed dataset names (`vol_surface`, `realized_vol`,
  `varswap`) cannot be renamed; only a table dataset is named by the
  document.
- A group row's z is the mean of its members' z, not a z of the group's
  mean level against a pooled history; the two differ, and the readout
  says `mean`.
- A group's vega sums every member's vega including members the surface
  lacks; its means exclude them, so a group's vega and its level may
  count different names (the readout's `(n of m)` names the difference).
- The chevron and the `.` menu's Toggle group row are the pointer routes
  to a single fold; `z o` and `z c` have none (expand-all and
  collapse-all are in the menu).
- A column move has no pointer route (no header drag-to-reorder and no
  `.` menu row); `shift+h`/`shift+l` are its keys. Two columns over the
  same measure in one tab share a stem and move as one.

See the [crate guide](../../crates/geode-volwatch/README.md) for the
module map.

## Calibration

`geode-calibration` shows one pipeline of the `calibration` document
([configuration](configuration.md#calibration),
[typed documents](typed-documents.md#calibration)) over one underlying as a
graph of stages: the source documents on the left, the fits, checks and
rasters they feed, the publish on the right. The tile computes no fit
itself. Every run goes through the data tier's calibration door
(`DataHandle::calibrate`, [the calibration worker](data-path.md#the-calibration-worker))
and comes back as a `Delivery::Calibration` whose per-stage results the
cards show; the engine behind the door is `[calibration] engine` in
`app.toml` (restart-required).

**Kinds.** One kind, `calibration`, titled `Calibration`. It opens from the
tile picker and from an `underlying_ref` row through the launch context
(`tile::open_with`; the launch table `{ underlying = "<u>" }` is read as a
session record is), and it follows a link group: the followed group's single underlying
is the tile's, else its own. The header reads `Calibration · <underlying>`
and, while a pipeline is shown, a muted `<n> stages · <k> fits`, then the
shared cluster (the mode icon, the config's findings as notices, the newest
source publication time among the documents in hand as `<dataset> HH:MM`,
cleared with the documents on a flip and in the warning tone once that
source is older than `[blotter] stale_after`,
link chips, the health chip for the source stages' datasets, `⋯` and ×). A
source card whose publication is older than the threshold paints its status
time italic in the stale tone, the rest of the card in its own; the tile
arms the shared stale timer at each source time plus the threshold, so an
idle tile turns stale on time, a republished source arrives fresh, and a
reload that changes the threshold re-arms every open tile. The pipeline
shown is the session's `pipeline`, else the document's first; `:pipeline
<name>` switches (`unknown pipeline '<name>'` otherwise), dropping the old
pipeline's results, documents and watches and a cursor the new one lacks.

**Graph.** The body is a clipped surface the tile scrolls by its own offset.
Stages are laid out as a layered DAG computed once per change, never per
frame: a stage's layer is the longest path from a source, a layer orders
its stages by the barycentre of their inputs' rows then their consumers'
(ties by document order), and columns and rows spread evenly to the
viewport down to a minimum gap, past which the content exceeds the
viewport and scrolls. A caption names each layer above its column
(`inputs`, `stage 1 · fit`, `derive`, `check`, `publish`, joined with ` · `
when a layer mixes kinds). Each card shows the stage name, `<kind> ·
<detail>` (the dataset of a source, the series of a fit, the check, the
grid, the publish target) and a status line: `HH:MM:SS · <summary>` from
the stage's last result (`not run` with none, `waiting` for a source whose
document has not arrived), cut to twenty characters with the whole line in
a tooltip. The tone colors the border and the status: a `Failed` stage
danger, a `Held` publish warning, a waiting source info, a `Stale` result
muted and italic. The cursor's card takes the ring and the active fill, and
a card failing the `/` filter paints at reduced opacity. A canvas under the
cards strokes every edge as a cubic Bézier from the input's right middle to
the reader's left middle, ending in a disc: edges into the cursor's stage
take the foreground, edges out of it the ring, the check into a held
publish the warning color dashed (the gate that explains the hold), a
proposed edge the ring dashed. A strip down a card's right edge, with a dot
at its middle, is the port a connect drag starts from. The footer names
every source still waiting (`waiting for chain, rates`, document order)
before the cursor's `<stage> · <status>` — a restored cursor must not hide
what blocks the pipeline — or shows the filter field while `/` has it up,
and hints the keys that matter (`h j k l`, `/`, `r`, `shift+r`, `p`, `c`,
`x`, `a`, `d`, `.`; `enter` and `escape` while a field is up), each
resolved against the live keymap and omitted while unbound.

**Following the underlying.** Every source stage's dataset is read by the
underlying's key prefix, so a two-part-key dataset (a chain per expiry, a
curve per series) answers every document of the underlying in one
snapshot. The reads go out in sequence under one tag — the query pool keeps
one request per key — and the set is the tile's one arrival under the flip
barrier. Each source is watched for publications under the underlying: a
publish asks that source again and no other, and the run goes out again
once the set is complete. A followed group's scope naming another
underlying clears the results and the documents at once, before the new
underlying's arrive, so no card shows one underlying's fit under another's
name; a question armed over the old underlying is withdrawn, never
answered. A read that fails, or a dataset with no document for the
underlying (the query seam answers zero rows for "never published" and
"published empty" alike), leaves its source waiting with a notice naming
it, and no run goes out while any source waits: a run with a source missing
would fit whatever the engine made of the gap.

**Running.** A pipeline with `run = "on_input"` runs when every source is
in and after each publication re-read; `run = "manual"` waits for the verb.
`r` runs from the cursor's stage (`Run { from }`: the stage and everything
downstream), `shift+r` and `:run` the whole pipeline, `:run <stage>` from a
named stage (`unknown stage '<s>'` otherwise). Runs go on the worker's
background lane, where a newer run replaces one still waiting; `p`'s
publish goes on the user lane, which queues and never replaces, so a second
publish is refused while one is in flight rather than run twice. A run is
refused with a warning notice while no underlying is loaded (`no
underlying`, or `no underlying in A` when following), while a source is owed
(`waiting for a, b`), with no cursor for `r` (`no stage under the cursor`)
and, on the publish route (`y`, `:publish`), when the data handle's queue is
full (`calibration queue full`); on the run route (`r`, `shift+r`, `:run`,
an on-input run) the same refusal is a status notice, since nothing was
asked of the trader. Either way the documents stay, so the next change
retries. Only the latest request of
each lane is listened for: a `Run` outcome must carry the last run's tag, a
publish the last user action's, so a late run is never read as a publish
answer, and another tile's outcome is dropped. The stages an outcome
delivers replace their results; every other card stands. The engine's
statuses: `Ok`; `Failed(reason)`, the card in the danger tone with the
reason and every stage downstream of it in the same action `Skipped`
(`skipped` on the card); `Held(reason)`, a publish whose check refused its
gate, the card in the warning tone with the gate edge dashed and `p`
refused `publish is held: <reason>`; `Stale`, a result the current
definition did not produce (below). A refused or failed request comes back
as the synthetic `request` stage and is a header notice, never a card.

**Publishing.** `p` (and `:publish`, and the menu's `Publish`) is refused
when the pipeline has no publish stage (`no publish stage in <pipeline>`),
when its last result is held, while a publish is in flight, and for the
run's reasons above; otherwise the y/n bar under the header asks `Publish
<series> for <underlying> to <target>? y/n`, the series being those of the
fits behind the publish stage's rasters in port order (`repo, box` for the
builtin). `y` checks again and submits `Publish { from: Filter }`; the
outcome merges its stages as a run's does and sends its rows on, one upload
per document to the stage's target through the egress door
([market-data egress](#market-data-documents)). Each upload answers as a
notice (`uploaded <document> <key> to <target> HH:MM:SS`, the key's parts
joined with `/`, or `upload … failed: <reason>` in the danger tone); once every document has landed the
publish card's status ends `· uploaded HH:MM:SS`. An upload never rewrites
the stage's result — only an outcome does — so a publish the engine has
since held stays held. The question is armed over one underlying, document
and target, all three checked again at `y`, and a change of underlying or
pipeline withdraws it.

**Reload.** The app pushes the document whole to the tile's factory at
startup and on every reload (`CalibrationConfig`: the pipelines the reader
accepted, the schema, the egress targets, every finding, each stage's
merged table and which stages a lower layer defines); the tile never reads
`Config` itself, so it never sees a half-updated document. A push compares
the shown pipeline, stage by stage, with the definition the results in
hand were computed over: a stage whose table, kind or inputs changed, and
every stage downstream of it, keeps its result marked `Stale` (its time and
summary still shown, muted and italic) until its next outcome; a stage the
new pipeline lacks loses its result; a new stage has none. The cursor, the
filter, the scroll and the documents in hand stand — a cursor on a stage
that is gone moves to the first card in layout order — and the sources are
asked again only when a source stage's dataset or series changed or a
source was added, at once when shown and on the next show when hidden,
the changed source waiting meanwhile. The push itself submits no run; the
next publication or `r` does, and so does the completion of the re-read a
source change caused, which runs the pipeline as any arrival does under
`on_input`. A run still out when a stage went stale is forgotten, so its
late answer cannot repaint the stale card as current. A push that drops the shown pipeline (a stage
the reader refused) keeps the last valid graph and its results on screen
under the finding's notice, the cursor still walking it, while the runs, the
publish and the edits read the live pipeline alone and so refuse (`no
pipeline`) until the document is fixed; a pipeline absent for any other
reason (renamed, never declared) shows `no pipeline`. An open connect,
disconnect or kind list closes on a push, since its rows were about the old
pipeline; the name field stays and is checked at `enter`.

**Keys.** Normal mode: `h`/`left` and `l`/`right` move the cursor to the
first input (port order) or the first consumer (document order), else the
nearest card of the adjacent layer; `k`/`up` and `j`/`down` move among the
stages of one depth without wrapping; `g 1`–`g 9` jump to the Nth card in
layout order (the tile's key context takes no counts, so a bare digit is
nothing); the shared `motion::*` steps move the cursor as `h j k l` do,
and with no cursor the first move lands on the first card. `/` filters
stages by fuzzy match as it is typed, `enter` keeping the filter and
landing the cursor on the first lit card, `escape` restoring the filter in
force when `/` was pressed (the shell's dialog-filter rule). `shift+l` (and
`:layout`) places the graph again from the home scroll. `r`, `shift+r` and
`p` are above. `c` opens the connect list under the cursor's card (`Connect
<stage> from`, the stages that may feed its open port, the highlighted one
previewed as a dashed edge), `x` the disconnect list (`Disconnect from
<stage>`, its inputs in port order), `a` the kind list (`Add stage`) then a
name field (`Name the <kind>`), `d` asks `Delete <stage> and its <n> edges?
y/n` on the bar, `.` opens the action menu (`Run from here`, `Run all`,
`Publish`, `Seed…`, `Open stage`, `Connect…`, `Disconnect…`, `Add stage…`,
`Delete stage`, each carrying the reason it cannot be picked now; `⋯`
opens the same one) and `enter` is the shell's own `config::calibration`,
which the shell offers to the focused tile before it opens anything: on a
`kalman_fit` of the live pipeline the tile takes it and opens the fit view
(see Fit view); on any other stage the shell opens the Calibration stages
dialog at the cursor's stage's Edit screen (see Editing). `escape` peels: a live port drag, an armed question (answered
no), a picker, the filter field, the menu, then the header's notices. While
a field or an armed question holds the keys (`mode == insert`) `enter`
commits, `escape` cancels and `up`/`down` step a list; while the menu or a
list is up (`mode == menu`) `enter` picks, `escape` closes, the shared
`tilelist` steps move and `.` toggles the menu. Every verb reaching the tile
past an armed question answers it no; a verb other than a popup's own
closes the popup first. The `:` line reads `run [stage]`, `publish`,
`pipeline <name>` and `layout`, with completion over the verbs, the
pipeline's stages after `run` and the document's pipelines after
`pipeline`; a refusal the key would show as a notice is the line's answer.

**Pointer.** Every pointer action is a key's twin and goes through the
key's own function, so the two cannot disagree. A left press on a card is
the cursor; a double press is `enter` (over a `kalman_fit` of the live
pipeline the fit view opens there and then; over any other stage the
shell is asked for `config::calibration` through the frame and runs it
for the focused tile, which the press focused); a right press on a card
is the cursor then `.`,
the menu hung from the pointer rather than the header (on the empty body,
`.` for the cursor as it stands); a press on a menu or list row picks it, a
press outside closes the popup, and a press anywhere answers an armed
question no. The wheel scrolls the tile's own offset, clamped to the
content on each axis (a horizontal delta, or a vertical one with shift,
scrolls x). Dragging a card's port onto another card is `c` + `enter` with
the pick made by hand: when the drag passes gpui's threshold the cards it
may land on are computed once (every stage the connect picker would offer
for the dragged stage) and an eligible card previews the dashed edge; the
drop runs the same validated connect, so a drop the reader would refuse
shows the reader's notice and queues nothing, and an ineligible card never
takes the drop. A drop anywhere, a release off the tile or `escape` ends
the drag. A left press on a header notice dismisses it and, when the notice
names a stage of the painted graph, lands the cursor on its card. A plain
left press propagates so the shell's tile-focus press still arrives; a
modified press is the shell's. There is no add by pointer.

**Editing.** The graph's edits are whole-object edits of the `calibration`
document through the shell's config path (`FrameRef::queue_config_edits`,
drained on the shell's frame observer into the object dialogs' pending
batch: one debounce, one user-layer write, one reload, which pushes the new
graph). The tile holds no draft: until the reload the graph is the old one.
Every batch is read before it is written (the document rebuilt from the
pushed tables with the edits applied, read by `from_doc` and
`check_against`), and an edit that would drop the pipeline is refused as a
danger notice in the reader's own words with nothing queued — a written
refusal would come back a reload later as a dropped graph the tile could no
longer edit. So a connect writes the stage's table with `inputs` extended
at its open port (the first unfilled fixed port, or a variadic kind's slot;
candidates are stages of the same pipeline, not an input already, emitting
what the port takes or a gate the kind accepts, and not downstream of the
stage, which would close a cycle), refused `<stage> has no open input` or
`nothing left to connect to <stage>`; a disconnect strikes only an input
whose loss still reads (a publish's second raster or its gate) and refuses,
in the reader's words, one that leaves a fixed-arity stage short, which is
changed in the dialog instead; a delete queues the stage's removal and
every reader's table without it in one batch (`Delete <stage> and its <n>
edges?`, `n` the edges into its readers), the cursor going to the stage's
first input, else its first consumer, else the first other card. A delete
is refused for a stage a lower layer defines (`<stage> comes from the
builtin layer — there is nothing of yours to delete`): a user-layer removal
would leave it in force with its readers stripped. An add writes nothing:
the kind and name picked (`[a-z0-9_]+`, not `request`, not a name the
document holds) seed a table — `pipeline`, `kind`, the kind's required
fields at the builtin's values, no `inputs` — which the tile proposes
through `config_object` while asking the shell for `config::calibration`,
so the Calibration stages dialog opens at the new stage's Edit screen on a
draft from the seed, where the inputs are ticked and the save is the one
write ([configuration dialogs](configuration-dialogs.md#the-calibration-stages-dialog)).
`enter` on any stage but a `kalman_fit` of the live pipeline opens the
same dialog at that stage's Edit screen; with no stage under the cursor
(none, one the pipeline lacks, a held dropped pipeline) it opens on
Browse. A fit stage's fields (its knots, noises and series) are reached
from its fit view, where the menu's `Open stage` is the same action and,
with the view holding the keys, falls through to the shell and opens the
dialog at the stage. Changing a stage's kind is refused in the dialog on
every route: delete and re-add.
The shell answers an edit on the frame: a fork of an inherited stage is a
status notice in the shell's words (`copied 'publish' to your config — r
restores …`), a refusal (no writable user directory) a danger notice
`escape` dismisses.

**Fit view.** A `kalman_fit` stage of the live pipeline opens as a chart
and a parameter pane that take the tile over below the header: by
`enter` on its card (the shell's `config::calibration`, offered to the
focused tile before the dialog opens; the tile takes it exactly when the
graph's cursor is on a fit stage of the live pipeline), by a double press
on the card, by the menu's `Open stage` over it (the same action through
the shell's offer), by `:fit <stage>` and by the palette's `Open fit view`
on the cursor's stage. Any other stage is refused by name (`<stage> is not
a fit stage`, `unknown stage '<stage>'`, `no pipeline`). The header reads
`Calibration · <underlying> › <stage>`, the footer `<stage> · <series> ·
<n> knots` with the view's own hints, the graph cursor sits on the stage
so `escape` lands on its card, and the key context says `view == fit`,
under which alone the view's tables resolve, so `l` steps a parameter
here and walks to a consumer on the graph. `]` and `[` move to the next
and previous fit stage of the pipeline, wrapping; `escape` returns to the
graph. The tile computes nothing of the curve itself: every draft goes to
the engine and comes back as its answer.

The body is a row: the chart at the left, the parameter pane (18 rem,
behind a hairline) at the right. At 44 rem of body width or more both
show and a ring marks the focused side (the chart's frame or the pane's
left edge); below it only the focused side shows and `tab` swaps them,
while above it `tab` only moves the ring. The chart is one `XyElement`
per tile over a model built when the results, the draft, the production
document or the residual toggle change, never per frame, with five slots
in a fixed order: 1 the stage's series points — its first input's
`TermPoints`, each a mid with a lo–hi bar — in the series color; 2 the
filter's curve, the stage's last result, solid in the same color; 3 the
draft's curve dashed in the ring color; 4 the production curve muted —
the `rate_curve` document keyed `[underlying, series]` among the
documents already in hand for the source stage that reads the dataset the
publish stage writes (else any source's), so no new query; 5 the
residuals, each point less the filter read linearly at its tenor (`NaN`
past the curve's ends, so a point outside the fit shows a gap, not a
residual against an extrapolation), as muted points on a lower pane that
takes 28% of the height while `v` shows it. A slot whose data is absent is
left out rather than painted empty, so the numbers can skip. The series
color is the hue palette's for the stage's position among the pipeline's
fit stages (the first fit the theme's first chart hue, each next one a
golden angle on, as the vol slice colors its expiries), fixed when the
view opens. The legend sits in the chart's top-right corner, clear of the
left axis's labels, naming each visible slot in its color and then `no
prod curve` muted when there is none, so the absence is named rather than
guessed from a missing line. The chart takes no gesture of its own beyond
the element's hover tooltip: no zoom, no drag. The pane holds a row per
parameter — the knot tenor in mono (`0.25`, `2.00`: a knots basis names
its parameters after their tenors), the filter's value muted beside it
only where the draft moved it, and the value as a steppable chip, the
settings dialog's own — then a hairline, then the read-only stats: `rmse`,
`max residual` with its tenor and `innovation` in basis points to one
decimal, and `last run` as `HH:MM:SS` through the app clock, trailing `·
seeded HH:MM:SS` while the filter is a seed's. Every value is `—` before
the stage has a fit; the cursor's row takes the active fill.

**Draft and evaluate.** The draft is the trader's edit of the filter's
parameters and the source of truth for the dashed curve. `j`/`k` and the
arrows move the parameter cursor, clamped at the first and last; `l`/`h`
step the cursor's parameter one basis point (`1e-4`) up or down,
`shift+l`/`shift+h` ten; `i` opens a field in the footer whose
placeholder is the shown value, and `enter` reads `1.25%`, `125bp` or a
plain ratio into the parameter (a text that is not a rate is a notice
with the field still up; `escape` cancels the typing alone and the view
stays); `u` walks the latest edit back, at most 64 deep and not saved;
`shift+r` drops the draft and its curve outright. Every edit that leaves
the draft differing from the filter submits `RunAction::Evaluate { stage,
params }` under the tile's run counter, remembered as its own
`evaluate_tag` apart from the run and user tags; only that tag's answer is
read, so a held key paints the last answer and no earlier one, and the
answer's `Fit` becomes the draft curve and nothing else — it never enters
the results, so the cards, the filter curve and the stats stand until a
run or a seed replaces them. An edit that brings the draft back onto the
filter's values drops it and its curve, nothing evaluated. A refused
submission (`calibration queue full`) is a status notice with the curve
left where it was; the next edit retries. A step or a typed value on a
stage that has not run yet is refused `no fit yet — run first`. Hidden,
an edit updates the draft and evaluates nothing; one evaluation goes out
on show. A draft parks when the view leaves its stage (`]`, `[`,
`escape`) and returns with the view, evaluated again so its curve
repaints. A dropped draft (`shift+r`, an undo or step back onto the
filter, a reload that reshaped its stage) takes its answer with it: an
evaluation still out lands on nothing, since the answer paints only for a
present draft of the view's stage. A held step key therefore paints a
continuous curve only if the engine's evaluate and the model build stay
well inside a frame; both are measured in
[performance](performance.md#current-reference-measurements).

**Publishing and seeding from the draft.** With the view open on a draft,
`p` (and `:publish`, and the menu's `Publish`) asks `Publish <series>
curve for <underlying> to <target> from draft? y/n`, `<series>` being the
draft stage's, and the question captures the draft's parameters as they
are then; `y` runs the filter publish's checks and one more — the view
must still hold a draft of that stage at those parameters, a view that
left the stage or a draft dropped since counting as changed — and sends
`Publish { from: Draft { stage, params } }` with what was captured, else
refuses `draft changed — press p again` and sends nothing. The engine
rasterizes every series with the draft standing in for its fit's filter,
so the answer uploads as a filter publish's does; the draft is kept,
since a publish changes no filter state. Without a draft `p` is the
graph's filter publish. `s` asks `Replace the <stage> filter state with
the draft? y/n` — refused `no draft to seed` while the view shows the
filter's own values, `publish in flight` or `seed in flight` while a user
action is out (and `p` is refused `seed in flight` in turn), and as a run
is for a missing underlying or an owed source; `y` first requires the
draft unchanged (`draft changed — press s again`, a view closed since
included) and sends `Seed { stage,
params }` on the user lane, the draft standing until the answer. The
answer merges its stages — the seeded stage and its downstream, in the
engine's words — into the results as any outcome does, then drops that
stage's draft and its curve wherever it is (the open view's or a parked
one) while it still holds the seeded values (a draft moved since `y`
stays) and notes the time: the card's status line and the pane's `last run`
row end `· seeded HH:MM:SS` until the next outcome touching the stage, a
flip or a pipeline switch takes it off. `seeded_at` is an annotation
beside the results, as `uploaded_at` is, never written into them. The
menu's `Seed…` row is live only with the view open on a draft, the user
lane free and the tile ready, as `s` checks (`open a fit stage and edit a
parameter` otherwise, else the key's own refusal), and `calibration::seed`
reaching the graph by the palette is refused `open a fit stage first`. A
config push that closes the view or drops its draft withdraws a question
armed about that draft. A seed or publish out when a
config push lands is forgotten at the push when the stale set holds the
seed's stage or any stage downstream of it (the stages its answer
reports), or any stage while a publish is out (its rows were rasterized
over the old definition): the tag is dropped and a status notice says
`seed answered after the stage changed — run again` (or `publish …`)
then, so the trader learns at once rather than when the answer lands; the
late answer is dropped by the tag check and the stale cards stand until
an outcome computed over the new definition. An `Evaluate` in flight is
forgotten only when the open view's own stage went stale and kept its
knots (its answer was computed over the old definition and would paint
beside a card that says stale); otherwise its tag is its own.

**Drafts and the underlying.** Every draft is bound to the underlying it
was made under. A change of underlying (a followed group's scope naming
another) or of pipeline drops every draft and closes the view before
anything is asked for the new one, so one underlying's parameters are
never shown or evaluated under another's name; a config push keeps the
view while its stage survives with the knot count it opened on, else
closes it under `<stage> changed — fit view closed` and drops its draft,
and drops any parked draft whose stage is no longer a fit of as many
knots. The session saves each draft and the open view beside their
underlying (see Session).

**Fit view keys.** Under `view == fit && mode == normal`:

| Key | Action |
|---|---|
| `escape` | Back to the graph, the cursor on the stage (`fit_close`) |
| `]`, `[` | The next and previous fit stage of the pipeline, wrapping (`fit_next`, `fit_prev`) |
| `j` / `down`, `k` / `up` | The next and previous parameter, clamped (`param_down`, `param_up`) |
| `l` / `right`, `h` / `left` | Step the parameter one basis point up or down (`param_step_up`, `param_step_down`) |
| `shift+l`, `shift+h` | Step it ten (`param_step_up_10`, `param_step_down_10`) |
| `i`, `enter` | Type a value into the footer's field for the cursor's row (`param_type`) |
| `u` | Undo the last draft edit (`draft_undo`); `u` after `shift+r` restores the reverted draft |
| `shift+r` | Drop the draft (`draft_revert`), undoable by `u` until the next edit |
| `p` | `calibration::publish`, as on the graph; from the draft while the view holds one |
| `s` | Seed the filter from the draft through the y/n bar (`seed`) |
| `v` | Show or hide the residual pane (`residuals`) |
| `tab` | The focused side, chart or pane (`fit_pane`); below 44 rem the one that shows |
| `.` | `calibration::menu`, as on the graph |

Under `view == fit && mode == insert` (the typed value) `enter` is
`calibration::commit` and `escape` `calibration::cancel`. The shell's
shared `motion::*` steps walk the parameters and step the cursor's one;
a cursor move scrolls the pane to its row in a short tile. The graph's
editor verbs reach the view only by the palette and are refused `back to
the graph first`, since the view paints no picker or graph cursor.
`calibration::fit_open` (`Open fit view`) has no key of its own: `enter`
on a fit stage reaches the view through the shell's `config::calibration`,
and the palette names the action.

**Fit view pointer.** A left press on a parameter row is the cursor and
propagates, so the shell's tile-focus press still arrives; a double press
on a row is `i`; a press on a row's value chip is the cursor then one
basis point up, or down with shift (the chip steps by one as the dialog's
does; ten is the keyboard's), and is inert until the stage has a filter;
a right press anywhere in the view is `.`, the menu hung from the
pointer. The chart takes no pointer gesture. Each route goes through the
key's own function, so the two cannot disagree.

**Session.** The table saves `underlying`, `pipeline` and `cursor`, each
while set, then `drafts.<stage> = { params = [..], underlying = "<u>" }`
for every draft of the fit view and `fit = { stage, residuals, underlying
}` while the view is open, `<u>` being the underlying the draft was made
under. A record without `pipeline` means the document's first pipeline,
and once the tile knows which that is it saves the name. The drafts and
the view are parked until the tile's underlying and the live pipeline are
known and adopted then, only on a tile showing the underlying they were
saved under: a draft whose stage is not a fit of as many knots is
dropped, a view whose stage is gone stays closed, and a draft or view of
another underlying is dropped rather than shown under this one.

**Failures.** An edit the reader would refuse is refused before it is
written, as a danger notice naming the first diagnostic; the dialog shows
the same finding on the field. A reload whose document the reader refuses
keeps the last valid graph under the finding's notice (above). An engine
`Failed` is the card's danger tone with the reason and its downstream in
the same action `Skipped`, a publish among them; the next run that
succeeds replaces both. A `Held` publish is the warning tone, the dashed gate edge and `p`
refused with the reason. A full queue is a status notice on the run route
and on a document read, and a warning notice on the publish route (the
verb's refusal); either way nothing is lost: the documents stay and the
next publication, `r` or reload retries.
A hidden tile keeps its reads (their answers land) and submits no run; a
run that completed while hidden goes out once on show, and a source
changed while hidden is asked on show. A restart begins the demo engine's
filters afresh (its state is process memory; the real engine owns its
own) and restores the tile from the session; the first run re-initialises.
In the fit view: a step or a typed value before the stage has a fit is
refused `no fit yet — run first`, the pane showing `—` in every row; a
refused `Evaluate` (`calibration queue full`) is a status notice and the
draft curve stays where it was, the next edit retrying; `p` from a draft
is refused as a filter publish is (`publish is held: <reason>` while the
engine holds the stage, `publish already in flight`, `seed in flight`)
and `draft changed — press p again` when the draft moved since the
question was armed, sending nothing; a seed the engine refuses is a
danger notice with the draft kept, and a seeded stage the engine failed
stands as its card says under a danger notice, the draft kept too; a seed
or publish out when a reload stales its stage is forgotten at the push
under a status notice (`seed answered after the stage changed — run
again`). A hidden tile keeps its draft, evaluates nothing and sends one
evaluation on show. A restart restores the view and its drafts from the
session but no curve: the engine's filters begin afresh, the pane shows
`—` until the stage's first run, and the restored draft's evaluation goes
out when that run's fit lands.

Known limitations:

- The fit view has one basis: a parameter is the curve's value at a knot
  tenor (`basis = "knots"`), the pane names its rows by tenor, and nothing
  else of the stage is steppable there; the knots themselves and the
  noises are the dialog's.
- The chart has no zoom or drag and its residual split is fixed; the
  element's hover tooltip is its only gesture.
- `seeded_at` is one slot per tile: seeding `box_fit` takes `repo_fit`'s
  `· seeded HH:MM:SS` off its card and pane before its next outcome would.
- The document query seam cannot tell "never published" from "published
  empty": both answer zero rows, and the tile treats both as a source still
  waiting until the dataset's next publication re-reads it.
- An inherited (builtin or desk) stage cannot be hidden: a whole-object
  removal takes only the user layer's copy, so `d` and the dialog both
  refuse until the config path has a tombstone.
- A header notice is one pressable element: a press on a notice that names
  a stage both lands the cursor there and dismisses it; a two-target notice
  is a `geode-tile` change.
- The demo calibration engine keeps its filter state in process memory
  only; a restart begins every filter afresh from the next publish, and a
  fit view draft restored from the session has no curve until then.
- A stage's `kind` cannot be changed in place; the dialog refuses and the
  stage is deleted and re-added.
- Add has no pointer route; `a` and the menu's `Add stage…` are its routes.
- A `Stale` mark compares each stage's merged table, so a change to a key
  the reader ignores (`basis`) marks the stage stale too; the next outcome
  clears it.
- The graph has no zoom: a wide pipeline scrolls.

See the [crate guide](../../crates/geode-calibration/README.md) for the
module map, the element names and the invariants.

## Demo and application composition

`geode-demo-data` generates deterministic risk batches and market-data
documents. The [generator guide](../../crates/geode-demo-data/README.md)
describes risk grains, deliberate ingestion edge cases, document sequences,
and the demo configuration files. `geode-app --demo` writes risk files under
a seed-specific temporary directory and streams serialized documents through
an in-process adapter. The demo transports (the document bus, the series
sources, the reference database and the position service) live in
[`geode-compose`](../../crates/geode-compose/README.md), so a headless
process can run them too. The position service, `demo_positions`, rewrites
those risk files to carry a Move LHU, so a move survives a relaunch until
the directory is deleted.
Both use the same ingestion, parsing, query, and delivery paths as configured
sources. Demo configuration remains below desk and user overrides. Cached
sources and database contents are reused, so schema or generator changes may
require clearing the demo directory; see the [application README](../../crates/geode-app/README.md).

Demo series provide deterministic minute bars in fixed weekday sessions from
14:30 to 21:00 UTC, without holiday or daylight-saving rules. One source
advertises identities and another requires manual entry. Document production
and ingestion are asynchronous; starting the app does not guarantee data is
ready for the first frame.

`geode-app` is the composition root. It loads configuration, builds the
engine configuration through `geode-compose` (the store-deciding builtin
documents, paths, adapters and `engine_setup`), initializes GPUI
and logging, builds registries, creates the data service and bridge, registers
module factories (one per market-data panel, then one per scenario shape)
and the row menu's actions (Open in Nemo, from
`geode-nemo`, then Move LHU, from `geode-positions`), installs globals, and opens the window. Cross-layer policy
that depends on the assembled binary belongs here; feature behavior does not.

## Testing and performance

Feature state machines are tested without a window. GPUI tests host the real
tile for focus, key, pointer, popup, and delivery behavior. Render delegates
are tested through prepared models rather than pixel claims unavailable to a
headless context. Display checks remain necessary for exact color, geometry,
and animation.

`geode-app`'s startup-composition tests build the real services from
configuration directories and open the real shell window, but do not attach
the data bridge: its event drain is woken from the real data thread, which
gpui's test scheduler refuses. The bridge's own tests attach it over a test
data handle, and each feature crate tests delivery into its tiles.

Benchmarks cover blotter flattening and formatting, market-data model building,
chart preparation, series querying, document parsing, line-pricer core
operations, the line-pricer grid build, and the scenario pivot build and
window prepare. Budgets and current gaps are
recorded in [performance.md](performance.md).
