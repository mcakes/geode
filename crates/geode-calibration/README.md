# geode-calibration

The calibration graph tile: one pipeline of the `calibration` document over
one underlying, drawn as a DAG of stages. The tile computes no fit itself:
every run goes through the data tier's calibration door
(`DataHandle::calibrate`) and comes back as a `Delivery::Calibration`.

The crate holds the factory, the config push, the header, the data flow,
the painted graph with its cursor keys and filter, the run and publish
verbs with the y/n bar, the graph edits (connect, disconnect, add and
delete a stage, each a whole-object edit of the `calibration` document
through the shell's config path; `enter` opens a stage in the shell's
dialog, or the fit view for a `kalman_fit`), the fit view (a fit stage's
chart and parameter pane with a draft the engine evaluates on every edit),
the `.` action menu, the `:` line, and the pure layout, render model, menu
rows, edits, draft and fit model under `core/`.

## Module map

- `lib.rs`: `KIND` (`calibration`) and `init`, which reserves `tab` and
  `shift-tab` in the picker field's context (`tile::PICKER_CONTEXT`), so
  `Root`'s focus cycling cannot take the keyboard out of the name field.
- `core/`: the GPUI-free core, computed once per change and never per
  frame. `layout.rs` places a pipeline as a layered DAG in design pixels:
  a stage's layer is the longest path from a source, a layer orders by the
  barycentre of its inputs' rows then its consumers' rows (two sweeps,
  ties by document order), columns and rows spread evenly to the viewport
  down to `MIN_GAP_REM` and past that `content_w`/`content_h` exceed it so
  the tile scrolls; `caption` names each layer (`inputs`, `stage {n} ·
  fit`, `derive`, `check`, `publish`, joined with ` · ` when a layer
  mixes kinds), `neighbour` steps a cursor by `Move` (first input or
  consumer, else the nearest card of the adjacent layer; up and down
  within a layer, no wrap) and `nth` indexes layout order. `model.rs`
  builds the `GraphModel` paint reads: per card the title, `{kind} ·
  {detail}`, the `{HH:MM:SS} · {summary}` status (cut to `STATUS_CHARS`,
  whole in `status_full`), its `Tone`, cursor, preview and filter
  dimming (`geode_shell::palette::fuzzy_match`); per edge its endpoints
  and `EdgeTone` (`Preview` over `Gate` over `Into`/`OutOf`); the
  captions at their columns' x; and the footer line, which names every
  waiting source (`waiting for a, b`, document order) before the cursor's
  `{stage} · {status}`, since a restored cursor must not hide what blocks
  the pipeline.
  `menu.rs` builds the `.` action menu's rows over action ids (`Run from
  here`, `Run all`, `Publish`, then `Open stage`, `Connect…`,
  `Disconnect…`, `Add stage…`, `Delete stage`), each carrying the reason
  it cannot be picked now: no cursor (every row acting on the cursor's
  stage), no pipeline (`Run all`, `Add stage…` and the rest), or the
  publish refusal `p` would give. `Open stage` is the shell's
  `config::calibration` (`OPEN_STAGE`): its pick asks the shell through
  `FrameRef::request_action`, since the tile cannot open the dialog
  itself; the shell offers the action to the focused tile first, so over
  a `kalman_fit` the pick opens the fit view as `enter` does.
  `edits.rs` is the graph edits as whole-object `ConfigEdit`s over the
  pipeline's typed ports: `open_port` (the first unfilled fixed port,
  which is the port at `inputs.len()` since inputs match fixed ports by
  position, or a variadic kind's slot, never filled), `connect_candidates`
  (same pipeline, not the stage, not an input already, emitting what the
  open port takes or, for a variadic kind, its gate type, which the reader
  accepts any number of, and not downstream of the stage, which would close
  a cycle the reader refuses by dropping the pipeline), `connect_edit` and
  `disconnect_edit`
  (the stage's table with `inputs` extended at the port or struck),
  `delete_edits` (`None` for the stage, then each consumer's table without
  it, in document order, with the count of edges into those consumers),
  `add_table` and `add_edit` (`pipeline`, `kind` and the kind's required
  fields at the builtin document's values, no `inputs`), `valid_new_name`
  (`[a-z0-9_]+`, not `request`, not a name the document holds in any
  pipeline, since the writer would replace that stage's table), `KINDS`
  (the add picker's rows, the reader's kind words in its order) and
  `would_read` (the reader's verdict on a batch before it is written: the
  first diagnostic naming the pipeline or one of its stages when the
  pipeline would be dropped).
  `fit.rs` is the fit view's editable `Draft` of a `kalman_fit` stage's
  parameters: `from_filter`, `step` (by `STEP_BP`, one basis point),
  `set`, `undo` (at most `UNDO_DEPTH` deep, not saved), `differs_from`,
  and `to_table`/`from_table` (`{ stage, params }`, the session shape;
  refused whole when the stage is not a string or a param not a float);
  `parse_value` reads `1.25%`, `125bp` and a plain ratio, `format_rate`
  writes `1.25%`, `fit_stages` lists the pipeline's fit stages in
  document order and `next_fit` steps between them, wrapping.
  `fitmodel.rs` builds the fit view's `XyModel` from a `FitInput` (the
  tile passes the three theme colors; core stays theme-free): slot 1 the
  stage's series points, 2 the filter's curve, 3 the draft's (dashed), 4
  the production curve read off the `rate_curve` document's `tenor` axis
  and `value` column, 5 the residuals on the lower pane, `visible` with
  the toggle and `split` `SPLIT` or `1.0` with it; a slot whose data is
  absent is left out and `legend` names a missing production curve.
  `residuals` reads the filter linearly at each point's tenor (`NaN`
  past the curve's ends: a gap, not an extrapolation). `rows` is the
  pane: a `ParamRow` per knot named `{tenor:.2}` as the engine names
  the params, showing the draft's value else the filter's with the
  filter's beside it where the draft moved, a separator, then `rmse`,
  `max residual @ tenor`, `innovation` (basis points to one decimal) and
  `last run` (`HH:MM:SS` through `Clock`), all `—` before a fit;
  `cursor_targets` are the parameter rows.
- `commands.rs`: the `:` line's vocabulary as data: `run [stage]`,
  `publish`, `pipeline <name>`, `layout`, `fit <stage>`, `graph`, with
  the usage line each refuses with, and `completions` (the verbs; stage
  names after `run`, pipeline names after `pipeline`, fit stage names
  after `fit`).
- `content.rs`: `CalibrationConfig` (what the app pushes: the pipelines
  `from_doc` accepted and `check_against` kept, the schema the service
  serves, the egress targets with the documents each accepts, every
  finding of both reads, `sources`, every stage's merged table by name,
  read or refused, which the edits rewrite whole, `pipelines_table`, the
  merged `pipelines` table the pre-write read needs, and `inherited`, the
  winning non-user layer per stage a lower layer defines, which a delete
  refuses; `stage_tables`, `pipelines_table` and `inherited_stages` read
  them off the merged document and its layers for the bridge and the
  tests alike),
  `CalibrationFactory` (kind `calibration`, title
  `Calibration`, accepts `underlying_ref`, launch table `{ underlying =
  "<u>" }`, `set_config` to store a config and tell every live tile), the
  tile's `TileContent` door (`follows()` is `true`), `ACTIONS` and the
  `DEFAULT_KEYMAP` fragment: the graph's four tables (its normal and
  insert ones under `view == graph`) and the fit view's two, under `view
  == fit`, so the two views' tables are disjoint.
- `tile/`: the hosted entity and its tests. `mod.rs` holds the state,
  `dispatch`, the `:` line's routing and `Render`; `data.rs` the data flow
  (source reads, the request builder, runs, outcomes, the pipeline switch,
  the config push's reconciliation) and `rebuild_model`; `fit.rs` the fit
  view (`View`, `FitView`: open, close and the `]`/`[` cycle, the
  parameter cursor and draft keys, the typed value's field, the
  `Evaluate` submission under `evaluate_tag` and its answer into the
  draft curve, the cached chart model and legend, the parked drafts and
  their session tables); `fitpaint.rs` the fit view's body (the chart
  element with its legend, the parameter pane with its prepared row
  names and value chips, the one-side-or-both rule by measured width,
  the series hue palette); `keys.rs` the cursor moves, the `g N` jumps, the
  filter field's lifecycle, the scroll that keeps the cursor's card in
  view and the viewport measurement; `verbs.rs` the run, publish and
  delete verbs, the `ConfirmHost` (the y/n bar's payload
  `Pending::{Publish, Delete}`), the publish answer's uploads and their
  answers, and the edit queue (`queue_edits`, the one door every graph
  edit leaves through; `take_edit_notices`, the shell's answers read off
  the frame); `picker.rs` the edit pickers (the connect and disconnect
  lists, the kind list and the name field) and their popup; `menu.rs` the
  action menu's lifecycle and `MenuHost`; `pointer.rs` the pointer routes
  (a card's presses, the wheel, the port drag with its `PortDrag` payload
  and eligibility, the notice press, the fit view's row and chip
  presses), each going through its key's own function; `paint.rs` the
  graph body (the edge canvas, the captions, the cards with their ports
  and drop targets, the picker under the cursor's card, a right-press
  menu at the pointer) and the footer (the model's line, the fit view's
  line or a field, the hint row for whatever holds the keys).
  `tile/tests/harness.rs` hosts the tile as the
  shell does: built by the factory, keys resolved through the app's keymap
  with the module's fragment spliced in (bare keys against the tile's
  context alone in `insert`), deliveries through `TileContent::deliver`,
  config through the factory, a frame drawn after every key; the edits a
  tile queues and the actions it requests are read off the stand-in frame
  as the shell's observer reads them, and the shell's answers are posted
  on it (`post_tile_notice_for_test`).

## Commands

```sh
cargo test -p geode-calibration
cargo bench -p geode-calibration --bench fit_model   # the fit view's model build
```

## What it paints

The header: `Calibration · {underlying}` (the followed group's single
underlying, else the tile's own; `› {stage}` after it while the fit view
is open), a muted `{n} stages · {k} fits` for the
shown pipeline (`k` counts its `kalman_fit` stages), then the shared
cluster: the mode icon, the config's findings as notices (a dropped
pipeline is a warning, a structural error danger), the newest source
publication time among the documents in hand as `{dataset} HH:MM` on the
display clock (`Sources::times`, from each answer's provenance; rebuilt
when a source answers, cleared with the documents on a flip or a pipeline
switch, and dropped with a source a push removes; in the warning text tone
once that source is older than `stale_after`, see below), link chips, the
health chip for the source stages' datasets, the `⋯` trigger (which opens
the action menu, as `.` does) and the shell's ×. The menu hangs from the
header's right edge (one a right press opened hangs from the pointer in
the body instead); an armed y/n question asks on its own bar under the
header, whole at any tile width, with Yes and No buttons.

The body: the graph while a pipeline is shown, or `no pipeline` when the
config has none of the tile's name (or no config has been pushed). The
graph is a clipped surface the tile scrolls by its own offset. A `canvas`
under the cards strokes every edge as a cubic Bézier from the right middle
of its input's card to the left middle of its reader's, both control
points at the horizontal midpoint, ending in a small disc at the reader;
the edge's `EdgeTone` picks its color (`Into` the foreground, `OutOf` the
ring, `Gate` the warning color dashed, `Preview` the ring dashed, `Quiet`
the border). Over it one absolutely placed card per stage
(`calibration-card-{tile}-{stage}`): the stage name, `{kind} · {detail}`,
the status line; the `Tone` colors the border and the status (failed
danger, held warning, waiting info, stale muted and italic); a source
whose publication is older than `stale_after` paints its status time as
its own run, italic in the stale tone, the rest of the line and the
border in the card's own tone (`CardModel::stale_time`); the cursor's
card takes the ring and the list's active fill; a card failing the filter
paints at reduced opacity; a status cut to `STATUS_CHARS` carries the
whole line in a tooltip; a strip down the card's right edge, marked by a
dot at its middle where its edges leave, is the port a connect drag
starts from (`calibration-port-{tile}-{stage}`), with the grab cursor and
the bare control's hover fill. The layer captions sit above the first row
at each column's x. The body's size is measured in the canvas's prepaint
and, when it changed, handed to the tile after the draw, which rebuilds
the model once at the real viewport; nothing is laid out per frame.

The fit view's body (`calibration-fit-{tile}`, while the view is open): a
row with the stage's chart and the parameter pane. The chart
(`calibration-fit-{tile}-{stage}`) is an `XyElement` over the cached
model at its full x range, one element per tile so its path caches live
across stages, taking no gesture of its own beyond the element's hover
tooltip; the legend sits in its top-right corner (clear of the left
axis's labels), each visible slot's label beside a swatch in its color,
then `no prod curve` muted when there is none. The series color is the
hue palette's for the stage's position among the pipeline's fit stages
(`HuePalette`, as the vol slice colors its expiries: the first fit the
theme's first chart hue, each next one a golden angle on), the draft
curve the ring, the production curve and the residuals muted. The pane
(`calibration-fit-pane-{tile}`, `PANE_W_REM` = 18 rem wide, a hairline at
its left) holds a row per parameter (`calibration-param-{tile}-{tenor}`:
the tenor in mono, the filter's value muted beside it where the draft
moved it, and the value as a chip, `calibration-param-chip-{tile}-{tenor}`,
the dialog's steppable value chip, inert until the stage has a filter to
draft from), a hairline, then the stats muted and read-only; the cursor's
row takes `list_active`. The body's width is measured in a canvas's
prepaint as the graph's is: at `FIT_MIN_W_REM` (44 rem) or more both
sides show and a ring marks the focused one (the chart's frame, or the
pane's left edge); below it only the focused side shows and `tab` swaps
them. The rows and their element names are prepared when the fit version
moves, the palette when the theme's chart colors change; nothing is
formatted per frame.

The footer: the model's line (`waiting for a, b`, else `{cursor} ·
{status}`) at the left, or the filter field while `/` has it up; at the
right a hint row (`h j k l` move, `/` filter, `r` run, `shift+r` run all,
`p` publish, `c` connect, `x` disconnect, `a` add, `d` delete, `.`
menu; `enter` keep and `escape` revert while the field is up), each chord resolved
against the live keymap on a `Chords` change and omitted while its verb
is unbound. In the fit view the line is `{stage} · {series} · {n} knots`
(or the typed value's field) and the hints are the view's (`j k` params,
`h l` step, `i` type, `u` undo, `shift+r` revert, `p` publish, `s` seed,
`v` residuals, `] [` stage, `escape` graph; `enter` set and `escape`
cancel while the field is up). In a narrow tile the hints give way first: the text keeps its
content up to `FOOTER_TEXT_SHARE` (70%) of the footer and the hint row,
holding the rest, clips at its left edge (the row is right-aligned, so
its leading hints go first); past that share the text truncates.

## Keys

Every action but `calibration::fit_open` is bound in the fragment; the
palette names that one, and `enter` on a fit stage (as the `⋯` menu's
`Open stage`, which asks for the same action) reaches the fit view
through the shell's `config::calibration`, which the focused tile is
offered first and takes when the graph's cursor is on a `kalman_fit` of
the live pipeline; a double press on a fit card opens the view there and
then, where that route ends. The graph's tables are below; the fit view's
are under [Fit view keys](#fit-view-keys).

| Key | Action |
|---|---|
| `enter` | The shell's `config::calibration`, offered to the tile first: on a `kalman_fit` of the live pipeline the tile takes it and opens the fit view; otherwise open the cursor's stage in the Calibration stages dialog at its Edit screen, and with no stage under the cursor (none, one the pipeline lacks, or a pipeline the reader dropped) the dialog opens on Browse. `config_object` names the stage; also the `⋯` menu's `Open stage` |
| `h` / `left`, `l` / `right` | Cursor to the first input (port order), to the first consumer (document order); else the nearest card of the adjacent layer |
| `k` / `up`, `j` / `down` | Cursor up and down among the stages of one depth, no wrap |
| `g 1`..`g 9` | Cursor to the Nth stage in layout order (layer-major, barycentre rows) |
| `/` | Filter stages: a field in the footer; typing dims the cards failing a fuzzy match as it goes |
| `shift+l` | Relayout the graph from the home scroll (also `:layout`) |
| `r`, `shift+r` | Run from the cursor's stage (`Run { from: Some(cursor) }`), run the whole pipeline; over the documents in hand, under the next run tag |
| `p` | Publish: asks `Publish {series} for {underlying} to {target}? y/n` on the bar; `y` sends `Publish { from: Filter }` on the user lane |
| `c` | Connect: a list under the cursor's card of the stages that may feed it (`Connect {stage} from`; each row `{name}  {kind}`), the highlighted one previewed as a dashed edge into the stage; `enter` queues the stage's table with the pick added to `inputs`; refused `{stage} has no open input` when its ports are all taken, `nothing left to connect to {stage}` when nothing fits |
| `x` | Disconnect: a list of the cursor's stage's inputs in port order (`Disconnect from {stage}`); `enter` queues the table without the pick when the reader still accepts the stage — a variadic or gate input of a publish — and refuses, in the reader's words (`calibration: stage 'parity': parity_fit takes 1 inputs (chain); 0 given`), an input whose loss leaves a fixed-arity stage short, which is changed in the dialog instead; refused `{stage} has no inputs to disconnect` with none |
| `a` | Add: a list of the kinds (`Add stage`, each with a line about it); a pick opens the name field (`Name the {kind}`, placeholder `stage name`); `enter` validates the name (`stage names are lowercase letters, digits and _`, `{name} is already a stage`, `request is reserved for the engine's answer`, the field staying up) and writes nothing: the seeded stage (`pipeline`, `kind`, the kind's required fields at the builtin's values) is proposed through `config_object` and the shell is asked for `config::calibration`, so the dialog opens at the new stage's Edit screen on a draft from the seed, where the inputs are ticked and the save is the write; the cursor stays |
| `d` | Delete: `Delete {stage} and its {n} edges? y/n` on the bar (`Delete {stage}? y/n` with none), `n` the edges into the stages that read it; `y` queues the removal and every reader's table without it as one batch, and the cursor goes to the stage's first input, else its first consumer, else the first other card. Refused for a stage a lower layer defines (`{stage} comes from the {layer} layer — there is nothing of yours to delete`: a user-layer removal would leave it in force) and, in the reader's words, when a reader would lose a required port |
| `.` | Action menu (also the header's `⋯`); `j`/`k` and the arrows step its enabled rows, `enter` picks, `escape` or `.` closes, a press outside closes |
| `escape` | End a live port drag, else answer an armed question no, else close the picker, else close the filter field, else close the menu, else dismiss the header's notices (`calibration::cancel`) |

The shell's shared `motion::*` ids (the palette's steps) move the cursor
as `h j k l` do. With no cursor, the first move lands on the first card in
layout order. Every move writes the session's `cursor` and scrolls the
graph the least that shows the card whole.

Under `mode == insert` (the filter field; the add picker's name field; an
armed question, whose prompt holds the keyboard as a field does) `enter`
commits, `escape` cancels and `up`/`down` step; under `mode == menu` with
`popup == actions` `enter` picks, `escape` closes and `.` toggles; with
`popup == list` (the connect, disconnect and kind lists, fieldless: no
fuzzy filter and no tab completion, since each holds ten rows or fewer;
only the add picker's name field takes typing, and `tab` is reserved there
so `Root` cannot cycle focus out of it) `enter`
picks and `escape` discards, the steps being the shared `tilelist` ones
(`j`/`k` and the arrows), and `.` is not bound there: a verb reaching the
tile by the palette closes the list before it runs. A pointer press on a
row picks it, a press outside closes the popup. The filter follows the
shell's dialog-filter rule: `escape`
restores the filter in force when `/` was pressed; `enter` keeps the typed
filter (an emptied field clears it) and lands the cursor on the first lit
card in layout order, or leaves it when nothing matches.

### Fit view keys

The fit view takes the tile over below the header for one `kalman_fit`
stage of the live pipeline: opened by `enter` on its card (through
`config::calibration`), `:fit <stage>` or the palette's `Open fit view`
on the cursor's stage, refused by name for any other stage (`{stage} is
not a fit stage`, `unknown stage '{stage}'`, `no pipeline`). The header
reads `Calibration · {underlying} › {stage}`, the footer `{stage} ·
{series} · {n} knots`, the graph cursor sits on the stage (so `escape`
lands on its card and the dialog's object is the stage) and the context
says `view == fit`, under which alone these tables resolve.

The view shows the stage's filter curve (its last result's `Fit`), the
points it fits (its first input's `TermPoints`), the production curve
(the document keyed `[underlying, series]` among the source stage's rows
that reads the document the publish stage writes, else any source's) and
the draft's curve. The draft is the trader's edit of the filter's
parameters and the source of truth: every edit that leaves it differing
from the filter submits `RunAction::Evaluate { stage, params }` under the
next run tag, remembered as `evaluate_tag` apart from the run and user
tags; only that tag's answer is read, so a held key paints the last
answer and no earlier one, and the answer's `Fit` becomes the dashed draft
curve and nothing else — it never enters the results, so the cards and
the filter curve stand until a run replaces them. A refused submission
(`calibration queue full`) is a status notice and the curve stays; the
next edit retries. An edit that brings the draft back onto the filter's
values drops it (and its curve), nothing evaluated. A step or a typed
value on a stage with no fit yet is refused `no fit yet — run first`,
and the pane shows `—` in every row. Hidden, an edit still updates the
draft but evaluates nothing; one evaluation goes out on show.

A draft parks when the view leaves its stage (`]`, `[`, `escape`) and
returns with the view, evaluated again so its curve repaints. A dropped
draft (`shift+r`, an undo or step back onto the filter, a reload that
reshaped its stage) takes its answer with it: an evaluation still out
lands on nothing, since the answer paints only for a present draft. Every
draft is bound to the underlying it was made under: the session saves it
beside each draft (`drafts.<stage> = { params, underlying }`) and the open
view (`fit = { stage, residuals, underlying }`); a restored draft or view
is adopted only on a tile showing that underlying, once the pipeline is
known to hold its stage as a fit with as many knots, and one saved under
another underlying is dropped. A change of underlying or pipeline drops
every draft and closes the view before anything is asked for the new one;
a config push keeps the view while its stage survives with the knot count
it opened on, else closes it under `{stage} changed — fit view closed`
and drops its draft.

| Key | Action |
|---|---|
| `escape` | `fit_close`: back to the graph |
| `]`, `[` | `fit_next`, `fit_prev`: the next and previous fit stage |
| `j` / `down`, `k` / `up` | `param_down`, `param_up`: the next and previous parameter |
| `l` / `right`, `h` / `left` | `param_step_up`, `param_step_down`: step the parameter |
| `shift+l`, `shift+h` | `param_step_up_10`, `param_step_down_10`: step it ten |
| `i`, `enter` | `param_type`: type a value into the cursor's row |
| `u` | `draft_undo`: undo the last draft edit; with no draft, `u` after `shift+r` restores the reverted draft |
| `shift+r` | `draft_revert`: revert the draft (undoable by `u` until the next edit) |
| `p` | `calibration::publish`, as on the graph; from the draft when the view holds one (see Run and publish) |
| `s` | `seed`: `Replace the {stage} filter state with the draft? y/n`; `y` seeds the filter from the draft (see Run and publish) |
| `v` | `residuals`: toggle the residual pane |
| `tab` | `fit_pane`: the focused side, chart or pane. In a body narrower than `FIT_MIN_W_REM` (44 rem) only that side shows; at or above it both show and the ring marks it |
| `.` | `calibration::menu`, as on the graph |

Under `view == fit && mode == insert` (a typed value: `i` opens a field
in the footer whose placeholder is the value shown; `enter` reads
`1.25%`, `125bp` or a plain ratio into the cursor's parameter and
evaluates, a text that is not a rate being a notice with the field still
up) `enter` is `calibration::commit` and `escape` `calibration::cancel`,
the graph's verbs: `escape` cancels the typing alone and the view stays.
`u` walks the latest edit back and evaluates (or drops a draft that no
longer differs); `shift+r` drops the draft and its curve, and `u` after
`shift+r` restores the reverted draft, its undo steps with it, and
evaluates it — until any new edit, a close or a flip forgets it. `j`/`k`
clamp at the first and last parameter, and scroll the pane's cursor row
into view when the tile is too short for its rows. The graph's editor
verbs (`connect`, `disconnect`, `add`, `delete`, the cursor's walks and
jumps, `relayout`, `filter`, `run_from`) reach the view only by the
palette, and are refused `back to the graph first`; `run_all`,
`publish`, `menu` and `seed` are the view's too. The shell's shared `motion::*`
steps walk the parameters (rows) and step the cursor's one (columns).
`calibration::fit_open` (`Open fit view`) has no key: `enter` on a fit
stage reaches the view through the shell's `config::calibration`, and the
palette names the action.

## Pointer

Every pointer action is a key's twin and goes through the key's own
function (`tile/pointer.rs`), so the two cannot disagree. A plain left
press is left to propagate, so the shell's tile-focus press beneath still
arrives; a press with any modifier is the shell's (its tile drag and
fullscreen) and does nothing here.

| Pointer | Key | What happens |
|---|---|---|
| Left press on a card | `h j k l` | The cursor (`set_cursor`) |
| Double press on a card | `enter` | The cursor, then: on a `kalman_fit` of the live pipeline the fit view opens (`open_fit`, where a bound `enter` ends); on any other stage the shell is asked for `config::calibration` through the frame (`FrameRef::request_action`), the route a bound `enter` takes, and runs it for the focused tile, which the press focused |
| Left press on a fit view parameter row | `j k` | The cursor (`set_param_cursor`); the press propagates as a card's does |
| Double press on a parameter row | `i` | The cursor, then the typed value's field (`open_typing`) |
| Press on a parameter row's value chip | `l`; shift `h` | The cursor on the row, then its parameter steps one basis point up, or down with shift (`fit_step`, the chip stepping by one as the dialog's does; ten is the keyboard's); the press stops at the chip. Inert until the stage has a filter: the press then falls to the row |
| Right press anywhere in the fit view | `.` | The action menu hung from the pointer, as on the graph's body. The chart takes no other gesture: no zoom, no drag, only the element's hover tooltip |
| Right press on a card | `.` | The cursor, then the action menu hung by its top-left corner from the pointer in the body rather than from the header; the press stops at the card. A right press on the body off every card opens the menu for the cursor as it stands. `escape`, `.`, a pick or a press outside close it as they close the keyboard's |
| Wheel over the body | — | The tile's own scroll offset moves against the pixel delta (`ScrollDelta::pixel_delta` at the window's line height, so a line-wise mouse wheel and a trackpad agree) and clamps to `content - viewport` on each axis, never below zero. A horizontal delta scrolls x; so does a vertical one with shift held |
| Drag a card's port onto a card | `c` + `enter` | The port on the dragged card's right edge carries `PortDrag { tile, stage }`; when the drag passes gpui's threshold the tile computes once the cards it may land on (`core::edits::drop_targets`: every stage `can_feed` says yes to, `can_feed` being the connect picker's `connect_candidates` asked one name at a time) over the painted pipeline, and every card's `can_drop` reads that set through a handle, so no frame of the drag builds anything; a drag from another tile is never eligible. Over an eligible card the dashed preview edge paints as the picker's does; the drop target is the consumer and the dragged stage the input, and the drop asks `can_feed` again and calls the same validated `connect`, so a drop the reader would refuse shows the reader's danger notice and queues nothing. A connect that went out lands the cursor on the consumer, where `c` + `enter` leaves it, so `x`, `d` and `enter` act on the stage the edit landed on. An ineligible card never takes the drop: nothing previews, nothing is queued and nothing is said, since the drop was never offered. A drag passing the threshold closes the picker and the menu; the preview and the targets leave with the drag: a drop anywhere, a release off the tile, or `escape`, which ends a live drag through `calibration::cancel` (gpui alone would end it only on a release) and is spent on it |
| Left press on a header notice | `escape` | Dismisses the notice as a press always has and, when the notice names a stage (a config finding or the reader's refusal at `stages.<name>…`, kept beside the notice when it was made, never read off the painted text) whose card the painted graph has, lands the cursor on it |

There is no add by pointer: `a` stays the keyboard's and the menu's. A
card whose status was cut still shows the whole line in its tooltip;
hovering starts no drag, since a drag needs a press and a move.

## Commands and session

The `:` line reads `run [stage]` (the whole pipeline, or `stage` and its
consumers; `unknown stage '<s>'` for a name the pipeline lacks), `publish`
(the y/n question `p` asks), `pipeline <name>` (another pipeline of the
document: the results, documents, watches and drafts of the old one go,
the question, the menu and the fit view close, a cursor the new pipeline
lacks is dropped, and a shown tile asks the new sources; `unknown
pipeline '<name>'` otherwise), `layout` (the graph placed again from the
home scroll, the cursor left where it is), `fit <stage>` (the fit view
on a `kalman_fit` of the live pipeline, switching in place when the view
is up) and `graph` (back to the graph; nothing when already there). A
refusal the key would show as a notice is the line's answer here
(`waiting for a, b`, `publish is held: …`, `parity is not a fit stage`);
every other line is refused `unknown command '<verb>'` or the verb's
usage. `completions` offers the verbs, then stage names after `run `,
pipeline names after `pipeline ` and fit stage names after `fit `.

## Run and publish

A run (`r`, `shift+r`, `:run`) goes out over every source's documents in
hand under the next run tag, and is refused while no underlying is loaded
(`no underlying`), while a source is still owed (`waiting for a, b`), or
when the data handle's queue is full (`calibration queue full`); `r`
with no cursor is refused `no stage under the cursor`. The refusal is a
warning notice in the header, replaced by the next verb's and cleared
when a verb goes out; `escape` dismisses it.

`p` is refused, naming the object, when the pipeline has no publish stage
(`no publish stage in {pipeline}`), when that stage's last result is held
(`publish is held: {reason}`), and while a publish is in flight (`publish
already in flight`: the user lane is never replaceable in the worker, so
a second one would queue behind the first and run twice). Otherwise the
bar asks `Publish {series} for {underlying} to {target}? y/n`, the series
being those of the fits behind the publish stage's rasterize inputs, in
port order (`repo, box` for the builtin). `y` runs the checks again and
submits `RunAction::Publish { from: Filter }` on the user lane under the
next tag, remembered as the publish in flight; the delivered outcome,
matched by that tag and its `Publish` action, merges its stages as a
run's does and then sends `publish_rows` on, one `UploadParams { key,
tag, target, document, rows }` per document under the tile's own upload
counter. Rows on any other action's outcome go nowhere. Each upload's
answer is a notice: `uploaded {document} {key} to {target} {HH:MM:SS}`
(the key's parts joined with `/`, the time through the app clock); once
every document of the publish has landed, the publish card's status line
ends `· uploaded {HH:MM:SS}` after the engine's words. A failure is
`upload {document} {key} to {target} failed: {reason}` and keeps the time
off the card. An upload never rewrites the stage's result: only an
outcome does, so a publish the engine has since held is still held, still
paints its gate and still refuses `p`. An answer under a tag not out, or
another tile's, is dropped. The question is armed over one underlying,
document and target, all three checked again at `y`; a change of
underlying or pipeline withdraws an armed question unanswered, closes the
menu and forgets the publish and uploads in flight with the rest, so `y`
can never publish for an underlying the question did not name.

With the fit view open on a draft, `p` (and `:publish`) asks `Publish
{series} curve for {underlying} to {target} from draft? y/n`, `{series}`
being the draft stage's, and the question captures the draft's parameters
as they are then; `y` runs the same checks and one more — the view must
still hold a draft of that stage at those parameters, by the draft's own
tolerance (`draft_matches`), a view that left the stage or a draft dropped
since (a reload that reshaped the stage) counting as changed — and sends
`RunAction::Publish { from: Draft { stage, params } }` with what was
captured, else refuses `draft changed — press p again` and sends nothing.
The engine rasterizes every series with the draft standing in for its
fit's filter, so the answer uploads as a filter publish's does; the draft
is kept, since a publish changes no filter state. `p` is also refused
`seed in flight` while a seed is out.

`s` is the fit view's (`calibration::seed` reaching the graph by the
palette is refused `open a fit stage first`): it asks `Replace the
{stage} filter state with the draft? y/n`, refused `no draft to seed`
while the view shows the filter's own values, `publish in flight` or
`seed in flight` while a user action is out, and as a run is for a
missing underlying or an owed source. `y` first requires the draft
unchanged (`draft changed — press s again`, a view closed since
included), then runs the checks again and sends
`RunAction::Seed { stage, params }` on the user lane under the next tag,
remembered as the seed in flight; the draft stands until the answer. The
answer, matched by that tag, merges its stages into the results as any
outcome does (the seeded stage and its downstream, in the engine's
words), then drops that stage's draft and its curve wherever it is (the
open view's or a parked one) while it still holds the seeded values — a
draft moved since `y` is the trader's newer edit and stays — and notes
the time: the card's status line
and the pane's `last run` row end `· seeded HH:MM:SS` through the app
clock until the next outcome touching the stage, a flip or a pipeline
switch takes it off. `seeded_at` is an annotation beside the results, as
`uploaded_at` is, never written into them. A refused request (the
`request` stage) is a danger notice that ends the flight with the draft
kept; a seeded stage the engine failed stands as its card says, under a
danger notice, the draft kept too. The menu's `Seed…` row is live only
with the view open on a draft, the user lane free and the tile ready, as
`s` checks (`open a fit stage and edit a parameter` otherwise, else the
key's own refusal). A config push that closes the view or drops its
draft withdraws a publish-from-draft or seed question armed about it,
so `y` never lands on a prompt about parameters that are gone.

A seed or publish out when a config push lands is forgotten at the push
when the stale set holds the seed's stage or any stage downstream of it
(the stages its answer reports), or any stage while a publish is out (its
rows were rasterized over the old definition): `last_user_tag`,
`seeding` and `publishing` are cleared and the status notice `seed
answered after the stage changed — run again` (or `publish answered after
the stage changed — run again`) is set then, so the trader learns at once
rather than when the answer lands; the late answer is dropped by the tag
check and the stale cards stand until an outcome computed over the new
definition. An `Evaluate` in flight blocks neither verb and keeps its
own tag, except when the open view's stage itself went stale and kept its
knots: then `evaluate_tag` is forgotten, since its answer was computed over
the old definition and would paint beside a card that says stale.

The session table holds `underlying`, `pipeline` and `cursor`, each while
set, then `drafts.<stage> = { params = [..], underlying = "<u>" }` for
every draft of the fit view and `fit = { stage, residuals, underlying }`
while the view is open, `<u>` being the underlying the draft was made
under. A record without `pipeline` means the config's first pipeline, and
once the tile knows which that is it saves the name. The launch table
`{ underlying = "<u>" }` restores through the same reader. The drafts and
the view are parked until the tile's underlying and the live pipeline are
known (a following tile learns its underlying from its group; a restored
tile may see its config later) and adopted then, only when the tile shows
the underlying they were saved under: a draft whose stage is not a fit of
as many knots is dropped, a view whose stage is gone stays closed, and a
draft or view of another underlying is dropped rather than shown under
this one. The first load of the underlying they were saved under keeps
them; a load of any other drops them.

## Graph edits

Every edit is a whole-object `ConfigEdit` on the `calibration` document
(`doc`, the bare stage name as `object`, `Some(table)` or `None`), queued
through `FrameRef::queue_config_edits`, which the shell drains on its
frame observer into the object dialogs' pending batch: one debounce, one
user-layer write (an inherited stage is forked, as a dialog edit forks
it), one reload, which pushes the new config and so the new graph. The
tile holds no draft: until the reload the graph is the old one, and a
picker list up when the config lands closes (its rows were about the old
pipeline; the name field stays, checked against the document at `enter`).

Every batch is read before it is written (`core::edits::would_read`: the
document rebuilt from the config's `sources` and `pipelines_table` with
the edits applied, read by `from_doc` and `check_against` over the
config's schema and targets). An edit that would drop the pipeline is
refused as a danger notice in the reader's own words and nothing is
queued, since a written refusal would come back one reload later as a
dropped graph the tile could no longer edit. So a connect writes the
stage's whole table with `inputs` extended at the open port; a disconnect
strikes only an input whose loss still reads (a publish's second raster
or its gate), and a required input is changed in the dialog `enter`
opens; a delete queues the stage's removal and every reader's rewrite in
ONE call, so no reload can see a reader naming a stage that is gone, and
only for a stage whose readers keep their required ports. A delete is also
refused for a stage a lower layer defines (`CalibrationConfig::inherited`,
the winning non-user layer per stage): a whole-object `None` removes the
user layer's copy and nothing below it, so the stage would stay in force
with its readers stripped; hiding an inherited stage needs a tombstone the
config path does not have (`docs/open-items.md`).

An add writes nothing. The name picked seeds a table (`pipeline`, `kind`,
the kind's required fields at the builtin document's values, no `inputs`)
held as `pending_add`, which `config_object` answers with the `seed`, and
the tile asks the shell for `config::calibration`; the shell reads the
proposal in its frame observer, which runs before the tile's own, and
opens the dialog at the new stage's Edit screen on a draft from the seed
(`render::open_new`), where the inputs are ticked and the save is the one
write. The tile's observer then clears the proposal, so `enter` names the
cursor's stage again.

The shell answers on the frame (`TileNotice`), read on the next frame
change: a fork is a status notice (the shell's words, `copied '{stage}' to
your config — r restores …`), kept until the next edit goes out; a
refusal (no writable user directory) a danger notice `escape` dismisses.
The connect picker previews the highlighted candidate as a dashed edge
into the stage (`preview_edge`, rebuilt on a highlight change only) and
drops it when it closes.

## Config push

The app pushes `CalibrationConfig` whole to the factory at startup and on
every reload (`set_config`), and every live tile's `config_changed` reads
the shown pipeline again by name and compares it, stage by stage, with the
definition the results in hand were computed over: `last_pipeline` beside
`definition`, each stage's merged table from `sources` (`reconcile`). A
stage whose table, kind or inputs changed, and every stage downstream of
it in the new pipeline, keeps its result with its status set to `Stale`
(time and summary kept, so the card still says what ran, muted and italic)
until the next outcome replaces it; a stage the new pipeline lacks loses
its result; a new stage has none (`not run`). The cursor, the filter, the
scroll and the documents in hand stand; a cursor on a stage that is gone
moves to the first card in layout order. The sources are asked again only
when a source stage's dataset or series changed or a source was added,
since the documents in hand are the old source's: at once when the tile is
shown, on the next show when hidden (`requery_due`), the changed source
waiting meanwhile so no run reads its old documents; a source stage gone
takes its documents and its wait with it. The push itself submits no run;
the next publication or `r` does. A push that drops the shown pipeline
compares nothing: the held graph and its results stand under the finding's
notice, and the baseline waits for the fix, so a change made while the
pipeline was dropped is still found when it reads again. A connect,
disconnect or kind list up when the push lands closes; the name field
stays. The model is rebuilt once per push.

## Failure states

- `no pipeline` in the body: the config holds no pipeline of the tile's
  name, or none has been pushed.
- The last valid graph, under the finding's notice, when a reload dropped
  the shown pipeline (`graph_pipeline`: the name is absent from the config
  and a finding names one of the held pipeline's stages or the pipeline).
  Its results and the cursor stand, nothing marked stale, and the cursor
  still walks it; the runs, the publish and `enter` read the live pipeline
  alone, so they refuse (`no pipeline`) or open the dialog on Browse until
  the document is fixed. A pipeline absent for any other
  reason (renamed, never declared) is `no pipeline`.
- A header notice per config finding, in the message the diagnostics page
  shows (`calibration: pipeline 'p' dropped: …`); a click or `escape`
  dismisses it, and it shows again when the finding leaves and returns. A
  click on a notice whose finding is at `stages.<name>…` also lands the
  cursor on that card when the painted graph has it (see Pointer).
- A verb's refusal as a warning notice (see Run and publish); an upload
  failure or a refused seed as a danger notice; a seed or publish
  forgotten under a config push as a status notice. A menu row that
  cannot act says why in its lane, and a pick on it gives that reason as
  the notice and keeps the menu.
- A source whose publication in hand is older than `stale_after`
  (`[blotter] stale_after`, the threshold the blotter and the market-data
  panels share, pushed by the app through `CalibrationFactory::
  set_stale_after` at startup and on every settings reload) paints its
  card's status time italic in the stale tone, and the header's time takes
  the warning tone when that source is the newest. The verdict is a
  comparison with the wall clock or the tile's `StaleTimer` having fired
  for that time, armed from `Sources::times` whenever a source answers,
  the documents clear, a push drops a source or the threshold changes,
  and dropped while hidden; so an idle tile turns stale on time, with no
  delivery behind it, and a republished source arrives fresh (the re-arm
  forgets the old verdict). The card's own tone is its result's: old
  documents, not a wrong fit. A source with no run time has no time to
  turn; the header still says so.

## Invariants

- The key context does not opt into counts: the tile has no counted
  motion, and the stage jumps are `g N` chords, so a bare digit is nothing.
  It always carries `view` (`graph`; `fit` in the fit view), so the fit
  view's tables resolve only there.
- The model is rebuilt when the pipeline, the results, the waiting
  sources, the stale sources, the cursor, the filter or the measured
  viewport change, never per frame (a stale wake-up notifies, and the
  tile's self-observer rebuilds once when a source's verdict moved,
  `stale_moved`); paint reads it and the strings prepared beside it (the card
  element names, the caption texts, the footer hints) and formats
  nothing. The edge canvas builds its paths per paint from the model's
  dozen edges; nothing else allocates per frame beyond the element tree.
- A card's status is cut to `STATUS_CHARS` (20): `CARD_W_REM` less the
  card's padding fits about that many `text_xs` glyphs, and the typical
  `HH:MM:SS · 6 strikes` is exactly 20.
- The tile reads no `Config` itself: everything it needs arrives in
  `CalibrationConfig`, pushed whole, so it never reads a half-updated
  configuration.
- A `set_config` push prunes closed tiles and holds no borrow across a
  tile's update; the tile reads the config just stored.
- A config push resets nothing a reload need not: the results, the
  cursor, the filter, the scroll and the documents in hand stand, a result
  going `Stale` only where its stage's definition or an upstream one
  changed, and the sources are asked again only when a source stage
  changed (`config_changed`). Only an outcome clears a stale mark.
- Paint formats nothing: the title, the counts, the health question and
  the notices are prepared when the tile is built, when a config is pushed
  and when the followed group's underlying changes.
- A registered action's key is the tile's: `dispatch` answers `true` for
  every `calibration::*` id, except `cancel` with nothing to dismiss; and
  for the shell's `config::calibration` exactly when the graph's cursor
  is on a `kalman_fit` of the live pipeline, which opens the fit view.
- The graph's normal and insert tables say `view == graph`, the fit
  view's `view == fit`: no key bound in one resolves in the other, so `l`
  is a consumer on the graph and a step in the view.
- The edits read the live pipeline and the config's `sources` alone,
  never the configuration: a held, dropped pipeline connects, adds and
  deletes nothing (`no pipeline`); a candidate is offered only if the
  reader would accept the result (type, arity, no cycle); and no batch is
  queued the reader would refuse (`would_read` runs before every
  `queue_edits`), so a tile edit never drops the pipeline.
- A delete never names a stage a lower layer defines: `None` removes the
  user layer's copy alone.
- One popup at a time: a picker opening closes the menu and the filter
  field; the name field is blurred before it is dropped.
- Only the latest request of each lane is listened for: a `Run` outcome
  must carry the last run's tag, a publish or a seed the last user
  action's, so a late run is never read as a publish answer;
  `publish_rows` are read only off a `Publish` outcome.
- A user-lane answer that lands after its stage changed is dropped with a
  notice: a config push that stales a seed's stage or a stage downstream
  of it, or any stage while a publish is out, forgets the tag at the push
  and says so, and the stale cards stand until an outcome computed over
  the new definition.
- `y` sends the parameters the question captured or nothing: a publish
  from a draft, or a seed, whose draft moved or went since the ask is
  refused.
- Only a run's, a seed's or a publish's outcome changes a stage's result.
  An upload's answer counts toward the last publish and, when every
  document landed, hands the time to the model (`ModelInput::uploaded_at`),
  which trails it on the publish card; a seed's answer hands its time the
  same way (`seeded_at`), trailed on the seeded card and the pane's last
  run row until the next outcome touching the stage; neither writes into
  the results. An `Evaluate` answer (matched by `evaluate_tag` alone, the
  stage it names being the view's) becomes the fit view's draft curve and
  never enters the results either.
- The fit view's draft is the source of truth: the curve it paints is the
  engine's answer to the draft's parameters, kept until the next answer,
  and a draft back on the filter's values is no draft. Drafts die with
  their underlying and their pipeline (`clear_loaded`, `switch_pipeline`).
- A question armed over one underlying dies with it: `clear_loaded`
  withdraws the confirm (and closes the menu) on an underlying flip and a
  pipeline switch, and `y` compares the question's underlying, document
  and target with the tile's before anything goes out.
- A verb other than the menu's own closes the menu before it runs; any
  verb but `cancel` reaching the tile past an armed question answers it
  no, as a pointer press anywhere on the tile does.
- The menu's rows are rebuilt with the model, so a row promises only what
  the results allow when it is picked; the `Publish` row and `p` give the
  same refusal.
