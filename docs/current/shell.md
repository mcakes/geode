# The shell

The shell is Geode's persistent workspace. It owns the window, tile layout,
keyboard routing, shared frame state, dialogs, configuration surfaces, and the
contract used to host modules. Feature crates own their domain behavior; the
shell gives them a place to live and common interaction rules.

The shell never depends on `geode-data` or on a module crate. `geode-app`
composes those layers. This dependency boundary lets a module carry its own
data handle while receiving only shell concepts such as `TileId`, `Frame`, and
`Delivery` from the host.

## State ownership

`ShellView` is the retained GPUI entity for one window. It owns transient
window state: the workspace it shows, tile occupants, focus restoration,
palette, modal, command line, and drag state. Its `render` method describes
the current frame; it must not become a second domain model or perform
blocking work.

`ShellApp` is the one app-level entity behind every window. It owns
`ShellServices` (config, the action registry, the keymap, the theme, the
module roster, and `Workspaces`) and the desk and user config directories,
and issues each window a `WindowKey` as it registers. A `ShellView` reads
them through `services(cx)`, `workspaces(cx)`, `workspace(cx)` and
`config(cx)` and writes them only inside `with_services`, `with_workspaces`
and `with_workspace`, so a second window sees the same config revision and
the same tile allocator as the first. Render reads through the `&App`
accessors and never updates the app entity; `app.update` runs only on event,
dispatch, constructor and deferred paths, because an update of the owner from
inside a window's draw would be a nested update of an entity that window is
reading. The restore inputs are consumed once, at construction: `ShellApp::new`
takes the restored tile records into `parked_tiles` and the restored page
records into `parked_pages`, applies the frame, pinned-lane and link-scope
records and seeds the palette usage, and `ShellView::new` takes the parked
tile records it hosts (`take_parked_records`) out of the app before it
creates its occupants, so no restore input is read twice or by a second
window. Page records stay the app's until a page of the kind opens, in
whichever window (`take_parked_page`, on the open's dispatch path): a view
that took them whole at construction would carry every kind's record away
with it, so a page opened in a second window would restore nothing and the
first window's close would drop the tables from every later save. The
rosters hand out module and page factories as `Arc`s, so a factory's
`create` runs with no lease on the owner.

`ShellApp` also owns the session: the dirty flag, the baselines the periodic
writer compares against, the palette's usage history, and the tile records
no window holds an occupant for (`parked_tiles`: the restored session's
until a window takes them, and the records a window parks when a workspace
it hosted leaves for another window, see [workspaces moving between
windows](#workspaces-moving-between-windows)). A window takes the parked
records it should host through `take_parked_records`: a record whose tile
sits in a workspace the window hosts (`Workspaces::window_of`), and, for the
oldest open window only, a record whose tile is in no workspace, so the
first window owns unplaced records and writes them back as it always has;
every other record stays parked for the window that hosts it. A window
pulls at construction and on the event and dispatch paths that make it
host more (a switch that `Shown` or `Moved` a workspace to it, a `Parked`
announcement), never from its draw. Each `ShellView` registers
itself with the app at the end of its constructor (`register_view`: its
key, its window's handle and a weak handle to the view). That is the
window registry (`ShellApp::windows`, `handle`, `is_last_window`), and it
is what "open" means to the app (`any_window_open`: true until the first
window registers, then while the registry lists one): the watcher and the
app bridge's drain and retry lanes run while it says so, the session is
saved only while it lists a window, the diagnostics histogram sums the
views it lists, a data answer is routed through it (`ShellApp::deliver`:
a keyed answer to the window hosting its tile's workspace, a keyless or
shell-keyed one to every window, one for a parked tile dropped, see
[routing into the windows](request-delivery.md#routing-into-the-windows)),
and the title names an index only when
it lists two (`window_title`: `Geode`, or `Geode · N` with N the shown
index). A window sets its own title (`ShellView::sync_title`) where it can
have changed and a `Window` is at hand — the end of its constructor, the
`WindowsChanged` event, and its own switch or tear-out — comparing against
the title it last set, so an unchanged title is never re-set; render never
reads or sets it. Neither `cx.windows()` nor a view entity's liveness decides, since
a host such as the bridge or the quit hooks holds a view or the app past
its window. A window leaves the registry through `ShellApp::window_closed`,
which the close path calls while the window still stands: the view parks
the page it holds (`WindowClosing`, answered by `ShellView::park_page`,
which serializes the page into `parked_pages`; a page has no workspace,
so no `Park` would carry it), then every index the
window hosted leaves `Workspaces` (`remove_window`) and is parked through
the ordinary `Park` event, so its tiles' records wait in `parked_tiles`
for the next window to show the index or for the session file; the key
then leaves the registry and `WindowsChanged` is emitted. A deregistered
window can be drawn once more before gpui removes it (the parks notify its
view); its render paints nothing then. The writer unions every registered
view's records (`ShellView::current_tiles`: its non-placeholder occupants,
then its own unplaced records and the records it has pulled but not yet
built, which left the parked set when they were taken) with the parked
ones, earlier sources winning an id; page records are the parked ones
(`parked_pages`: kinds never opened, unknown kinds, a kind a window
replaced, a closed window's) overlaid by each registered view's one
retained page (`ShellView::current_pages`), so a live page wins a parked
record of its kind. A window marks the session dirty through
`ShellView::mark_session_dirty`, which updates the app entity, so it is
called from event, dispatch and constructor paths only; the one render-time
case, a divider drag cancelled because an overlay, page, fullscreen or
workspace switch hid its boundary, defers the mark to the effects that flush
after the draw. The palette records a chosen row the same way
(`ShellApp::note_palette_use`), and the distinct-request tags the dimension
pickers, the expression suggestions and a row action's value choice submit
under come from the app's one counter (`ShellApp::next_tag`, drawn on those
dispatch paths): their requests share a few reserved keys and their answers
reach every window, so a tag that repeated across windows would let one
window's reply fill another's picker.

`ShellApp` also owns the app-wide settings a reload or a settings row changes
(`font_size`, `find_style`, `add_direction`, `line_numbers`, `default_source`,
`link_include_tile_filter`), the reload state (`config_revision`, the last
outcome and its status text, the restart notice and the startup baselines it
compares against) and the cached date, each behind a read accessor the status
bar, the settings rows and the prepared dialog rows use; a settings row writes
them through `ShellView::with_app` on its dispatch path. The watcher loop is
the app's too, started once by `ShellApp::new` (`spawn_watcher`) and ended
once the window registry is empty (`watcher_runs`: the registry decides,
not the entity, since the bridge's closures and the quit hooks hold a view
or the app past its window; a tick for nobody would wake diagnostics and
write a session no one reads): every tick sweeps the flip barrier, refreshes
the diagnostics histogram (every registered window's, summed) and the memory
sample, refreshes the date, writes a dirty session and scans config, applying
a changed candidate through `ShellApp::apply_reload`. `ShellApp` is
the one emitter of `ShellEvent`: the bridge subscribes to it for
`ConfigReloaded`, `AppSettingsReloaded` and `DistinctRequested` (a window's
picker emits through the app), and each window subscribes in its constructor
(`on_app_event`) for `Reloaded`, which carries the reload's "changed" flags so
the window rebuilds only what the reload touched (its picker vocabulary, an
open palette, its emitters' composition rule, an open expression dialog's
offers, every open dialog's rows), for `ReloadRejected` (repaint the status),
for `DayChanged` (repaint the scope bar), and for the pair that moves a
workspace between windows, `Park` and `Parked` (below). `Reloaded` is queued
after the bridge's events and before the frame's notifications, so a window
sees a revision only after the bridge refreshed its views.

### Workspaces moving between windows

A live module entity renders only in the window that created it. When a
workspace changes window, its occupants are not handed over: the window it
leaves parks them into records and the window it reaches rebuilds them from
those records, as a restore does. Three routes move a workspace: a switch in
one window to an index another window hosts hidden (`Workspaces::switch`
answers `Moved { from }`), a new window opening on such an index
(`Workspaces::add_window` answers `TakenFrom`; a tear-out is this, for the
index the old window showed), and a window closing (`ShellApp::window_closed`
parks every index it hosted, for no destination yet). A switch within one window
(`Shown`, `Unchanged`), a switch to an index another window shows
(`Raise`, which asks that window forward and changes nothing) and a refused
one (`Invalid`) move nothing and park nothing.

The move runs in two app events, because subscriber order is not a
contract and one event could not order the source's park before the
destination's pull. `ShellApp::switch` (or `add_window`) commits the move
in `Workspaces` and emits `ShellEvent::Park { window, workspace }`. The
named window's `park_workspace` takes every tile in that workspace in id
order: the occupant hears `park` with a live context (a module flushes
unsaved work there; the pricer saves a dirty sheet), its record (kind,
serialized state, the frame's membership) is put in `ShellApp::parked_tiles`,
then it hears `set_visible(false)` and `closed`, as a closing tile does, and
is dropped with its emitter subscription, its stack and focus bookkeeping
and its visible-set entry. A record the window held but had not built (a
restored record awaiting its first draw, an unplaced record behind a
placeholder, an `add_tile` request not yet drawn) moves as a record too.
Link membership stays on the frame: the tile lives on, in the same groups,
and the destination's rebuild reads it there as a restore does. The source
then calls `ShellApp::records_parked`, which emits `ShellEvent::Parked {
workspace }`; the window showing that workspace pulls the records
(`pull_parked_records`, through `take_parked_records`) into its own
restored-record map, and its next draw's `ensure_occupants` builds the
occupants from them, under the same tile ids. The draw pass itself never
reads the app's parked records.

### Opening windows

`ShellApp` opens every window, the first included, through one installed
`WindowOpener` (`set_window_opener`, a closure the composition root
installs once, before the first window: it builds the platform window and
a `ShellView` for a key, installs the window's own hooks, and returns the
window's handle, or `None`). At startup the composition root
(`startup::open_startup_windows` in `geode-app`) opens one window per
restored `[windows.K]` record, in K order, each on the index its record
names and placed where the record says, so the first record's window is
the oldest (it writes `active` at the next save and hosts the restored
indexes no window shows); a record whose open is refused (its index is
shown by an earlier record's window, which the session reader already
prevents; the opener failed) is skipped with a warning and the rest still
open. With no record, or none that opened, one window opens on the
session's initial index (the one the oldest window showed when the session
was last saved; 1 without a session) at the platform's default placement,
and a refusal there ends the run: without a window there is nothing to
run. `ShellApp::open_window(app,
spec, cx)` takes a `WindowSpec` (the workspace to show and a `Placement`:
beside a window, where a restored session recorded it, or the platform's
default) and runs three steps. Reserve, under one app update: the key is
issued and the index opened in `Workspaces` (one code path with
`add_window`, which the test fixtures that build a window by hand use),
refusing
`NoFreeWorkspace` with nothing changed when the index is shown elsewhere;
an index hidden in another window emits that window's `Park`. Open, with
no lease on the app: the opener's `ShellView::new` updates the app itself
(`register_view`, `take_parked_records`), and an update of an entity
already leased is refused, so the opener cannot run inside the reserve
step; this is why `open_window`, `open_fresh` and `tear_out` are
associated functions over the entity rather than methods. Confirm, under
a second update: the registry must list the key (the view registered it),
and `ShellEvent::WindowsChanged` is emitted; otherwise the reservation is
removed (`Workspaces::remove_window`) and `OpenerFailed` returned. With no
opener installed, `NoOpener` is refused before anything is reserved.

`open_windows(app, specs, cx)` opens several windows as one batch, one
answer per spec in order, and is what startup uses: the reserve step runs
for every spec under one app update before the first opener runs, and
each window is then opened and confirmed in order, lease-free around the
opener. `open_window` is `open_windows` of one. The batch exists because
the first window hosts every restored workspace no other window claims
(`Workspaces::add_window` is `open_on`, which hosts the shown index alone,
followed, for the first window, by `host_unclaimed`, which gives it every
materialised index nobody hosts); opened one record at a time, the first
window's view would take and build every restored tile, the second
record's reserve would answer `TakenFrom` and the first window would park
and drop what it built for that index while the second window painted
placeholders and rebuilt on `Parked`: two module constructions and two
query submissions per tile in every window but the first, at every
launch. With every record's index hosted by its own key before any view
exists, the first window takes only what it hosts and no park fires; a
spec refused at the reserve step reserves nothing, and `host_unclaimed`
goes to the first spec that reserved. If the first window's opener then
fails, its reservation is rolled back and the unclaimed indexes it hosted
are unhosted again; their records stay parked and are written by every
save, as a tile in a workspace no window hosts always is.

`open_fresh(app, beside, cx)` opens on `lowest_free`, beside the asking
window; nine windows exhaust it. `tear_out(app, from, cx)` moves the
workspace `from` shows into a new window beside it: under the reserve
update, `from` is switched to `lowest_free` (refused first if there is
none, so nothing changes) and the index it showed is reserved for the new
key, which `Workspaces` answers `TakenFrom(from)`, parking its occupants
through the ordinary `Park` for the new window to rebuild. If the opener
fails, `from` is switched back before the queued `Park` is delivered, and
a window's `Park` arm ignores a park for the workspace it shows, so the
rolled-back tear-out parks nothing. The window that dispatched a tear-out
has been switched by the app, not by its own dispatch, and runs its own
post-switch work on the verb's path: the same `after_shown_changed` a
`Shown` or `Moved` switch runs (pull parked records, session mark, flip
baseline and scope field, focus, title). `activate_window(key, cx)` asks a
registered window forward (`Switch::Raise`). None of these runs from render.

The opener maps the spec's `Placement` to the platform's `display_id` and
`window_bounds` through `placement::options_for` in `geode-app`, a pure
function over facts gathered for it: the spawning window's frame and
display, which the verb reads from the window it was dispatched in and
carries in `Beside` (a window under update cannot be read again through
its handle, so the opener reads it that way only when the payload is
absent, as an app-level caller leaves it), the attached displays with
their bounds, and the primary. `Beside` asks for the spawning window's
display and its frame shifted by `CASCADE` (28 logical pixels) in x and
y, clamped so the whole window stays inside that display: shifted back by
the overflow on each axis, and at the display's origin when it is larger
than the display. The frame cascaded from is the spawner's restore frame
(`WindowBounds::get_bounds`), so a maximized spawner's new window lands at
its pre-maximize frame plus `CASCADE`; the clamp is against the display's
bounds, not its visible frame, so a dock or taskbar may cover part of a
window clamped to the display's edge. With the spawner gone, or its
display unknown, the platform places the window or the shifted frame
alone is asked for. `Restored` asks for the
recorded display and frame, maximized when the record says so; a recorded
display no longer attached falls back to the primary, with the recorded
size at the primary's origin plus `CASCADE`, so a window saved on a
monitor since unplugged comes back on screen rather than off it; no
recorded display leaves the frame alone to the platform, and no recorded
frame leaves the size to it. `Default` asks for nothing. Every coordinate
is a logical pixel in the global space, so a display to the left of the
primary has a negative origin and the clamp needs no special case for it.

The trader reaches the two through the palette: `window::tear_out` ("Tear
out into a new window") and `window::open` ("New window"), category
Workspace, with no default chord. Each acts on the window it was
dispatched in and carries that window's frame and display
(`Spawner::of`, read from the `Window` the dispatch holds) for the opener
to place the new window beside it; a `window::open` changes nothing in
that window but its title. Under a modal both are refused with the dialog's notice, as a
workspace switch and the pin toggle are: a tear-out would switch the
window under a dialog bound to its lane, and either opens a window while
that dialog holds the lane. Over a page both are refused with `close the
page first (esc)`, as the layout verbs are (every `workspace::`, `dock::`
and `stack::` action but the switches, which close the page and then
switch): a tear-out would move the tiles the page covers to a window the
trader is not looking at. A refusal from the app leaves
a notice and nothing else: `NoFreeWorkspace` shows `all nine workspaces
are on screen`; `NoOpener` and `OpenerFailed` are the composition root's
fault, logged under `geode::shell`, and show `could not open a window`.

A draw can come before the records do: gpui draws a new window once inside
`open_window`, before the effects carrying the two events flush, so a window
opened on a taken index has already painted a placeholder for each of its
tiles. A pulled record replaces such a placeholder the way `add_tile` fills
one (the placeholder is closed and dropped, and the next draw builds the
record's module); a real occupant is never replaced. The switch dispatch
also pulls on every `Shown` or `Moved` outcome, so records parked earlier
(a closed window's, or a move's that this window did not show at the time)
reach the window that now hosts them.

A moved workspace is rebuilt, not handed over, so it requeries when it is
shown. The destination's module entities are new, built from records as
a restore's are: a module's staged result, an in-flight query's answer
and anything its state does not serialize are gone with the old
entities, and each rebuilt tile asks its queries again against the frame
it now reads. The cost is a restore's cost for that workspace's tiles,
paid once per move; a switch within one window parks nothing and pays
nothing, which is why the plain switch is kept apart from the move.

`ShellApp` also creates the shared `Frame` and the `Diagnostics` entities
(`frame()`, `diagnostics()`) and applies the session's restored frame state to
the frame once, before any window exists: the `[frame]` record to the shared
lane, each `workspaces.N.frame` record to its pinned lane, and each
`[links.<letter>]` scope to its group, with scope history cleared. It seeds
the diagnostics entity with the startup config, keymap and composition
diagnostics in the same order `apply_reload` restates them. Each `ShellView`
holds clones of both handles, observes them for its own window (the flip
barrier, the page-open drain) and seeds its flip baselines from the frame it
is handed, so a restored session is never read as a change by the first
window or by a second one.

State with a narrower owner stays outside `ShellView`:

- `Workspaces` and the tiling tree own layout and structural focus.
- `Frame` owns the scope, grouping, as-of value (shared, or per pinned
  workspace), the link groups (each group's scope and board, and which tile
  follows and emits into which), recent publications, and version counters
  observed by tiles.
- Each module entity owns its cursor, subscriptions, draft, and prepared
  presentation.
- GPUI component state, such as `InputState` and `TableState`, owns reusable
  control behavior.
- Six GPUI globals carry state that is genuinely app wide and visible to
  modules: `UiSettings`, `Chords`, `AppClock`, `SeriesSettings`,
  `ReferenceGlobal` (live reference tables), and `WatchlistGlobal`
  (resolved watchlists).

New state belongs in the narrowest owner that can keep it correct. A global is
appropriate only when independently hosted modules must observe the same
application setting.

`ShellApp::new` installs all six, before any window, so a second window
opening resets none of them; the app writes the first four on a reload or a
settings change. It installs `ReferenceGlobal` and
`WatchlistGlobal` empty, and the app's bridge alone replaces them; modules
only read and observe them (the watchlist tile observes both: its lists
from `WatchlistGlobal`, the reference name beside each member from
`ReferenceGlobal`). At attach
the bridge reads every reference dataset of the startup schema at
`AsOf::Live` under the reserved `REFERENCE_KEY`, and it reads a dataset again
on each of its publishes. Only a dataset's latest-tagged answer
is applied, and the global is set only when a table changed, so an observer
wakes for a real change and never for a republish of the same rows. A dataset
with nothing published is removed. A failed read keeps the last table and logs
one warning on `geode::reference` per run of failures; a `Busy` refusal rereads
after one second, with at most one timer per dataset; `Stopped` drops the
demand. The tables are always live, never at the frame's as-of.

`WatchlistGlobal` holds a `WatchlistSnapshot`: every list defined in
`watchlists.toml` with its definition, provenance, rule errors, members with
their origins, `resolved_at`, and a status of `Resolving`, `Current` or
`Failed(reason)`. The bridge's `WatchlistCache` replaces it when a list's
definition, members or status changes, and on every accepted answer, since
`resolved_at` moves; an observer that wants member changes alone compares
the members it holds. The cache folds every list against the schema the
service started with and resolves each through `DataHandle::watchlist`
under its own key from the `WATCHLIST_KEY_BASE` range (`WATCHLIST_KEY_COUNT`
keys, recognized by `is_watchlist_key`), handed out on first sight of a name
and never reused within the run: the query pool and the app's mailbox
coalesce per key, so a shared key would let one list's refresh cancel
another's resolution in flight. Answers never reach a tile. Resolution runs
at attach, on a non-local publish of a dataset a list has a good rule over
(a list whose only rule over it is bad is left alone, since that rule
contributes nothing), and on a reload that emits `ConfigReloaded`, which
one touching `watchlists`, `scopes`, `expressions` or `dimensions` does;
there, lists no longer defined leave the snapshot; a list is resolved
again when its definition, its folded rules, or the derived dimensions its
rules read change (a rule over a classification folds to the same scope
whatever the classification maps, so the mapping travels with the fold);
a change of provenance alone keeps the members. Only a list's latest tag
is applied, and each list keeps a tag
floor: after its definition is replaced or removed, an in-flight answer for
the old definition is dropped even while the new definition's refresh waits
on a refused submission, so a slow old answer cannot stand in for the new
list. A successful answer sets `Current`, the members and the rule errors
(the fold's plus the rules the data layer could not compile or run, by
index), so a list with one bad rule is still `Current` for its good ones; a
failed resolution keeps the last members, marks the list `Failed` and warns
once per run of failures on `geode::watchlist`. A `Busy` refusal resolves
again after one second with at most one timer per list; `Stopped` drops the
demand. Lists are always live, never at the frame's as-of.

## Tiles, workspaces, and stacks

The pure tiling model has three node kinds: split, leaf, and stack. Layout is
computed once by `Tree::layout`; painting, directional focus, divider
geometry, and drop targets use that answer rather than maintaining parallel
geometry. Each workspace also owns left, right, and bottom dock trees.

See [tiling and workspaces](tiling.md) for region crossing, empty-dock focus,
insertion/removal rules, drag geometry, and restoration limits.

Every window draws its workspaces from the one `Workspaces` the app owns.
A window *shows* one index, 1–9, and *hosts* every index whose occupants
it has built and keeps: the one it shows, each one it showed and switched
away from (hidden in that window until another window takes it), and,
for the first window of the process, every index the restored session
materialised, since no other window existed to build them. An index is
shown by at most one window; a tile's window is its workspace's host,
which need not be showing it. `workspace::switch_N` is not the pure
router's action: the shell dispatches it through `ShellApp::switch` and
acts on what `Workspaces::switch` answers. `Unchanged`, the window
already shows N: focus is reconciled as after any workspace action.
`Shown`, N was free, hidden in this window or not yet created: the window
shows it (and now hosts it), pulls any records already parked for what it
hosts, then re-seeds its flip baseline from N's lane. `Raise`, another
window shows N: nothing changes, and that window is asked forward
instead (`ShellApp::activate_window`). `Moved`, another window hosted N
hidden: this window now shows and hosts it, and N's occupants are parked
in the window they leave and rebuilt here, under [workspaces moving
between windows](#workspaces-moving-between-windows). `Invalid`, an
index outside 1–9 or a window the map does not list, does nothing. Only
`Shown` and `Moved` advance the window's switch generation. The map's own
rules (`add_window`, `remove_window`, `lowest_free`) are under [windows,
shown and hosted](tiling.md#windows-shown-and-hosted).

A stack occupies one layout slot and keeps two or more leaf tiles alive. Only
its active member is visible. Focusing a member activates it, so structural
focus cannot point at a hidden member. The shell sends each occupant a
`StackHandle`; modules paint its marker through the shared builder and use it
to open the shell-owned member list. `stack::pull_*` moves the visible
neighbor into the focused tile's slot and `stack::split` turns a stack back
into tiles. The shell dispatches both rather than the pure workspace router:
the split's orientation needs the slot's geometry, and a refused pull leaves a
notice.

Every tile paints a × that closes it. The shell sends each occupant a
`CloseHandle` once, when the occupant is created
(`TileContent::set_close`, required so a new occupant cannot silently lack
the button); the handle is a closure over the shell's weak entity and the
tile's id, so a module closes its own tile without a path to `ShellView`.
`CloseHandle::button` paints the × itself: a bare muted glyph with the
control door's hover and pressed fills, tooltip `Close tile` with the live
key of `workspace::close_tile`, selector `tile-close-{tile}`. A module puts
it last in its header's fixed tail (after health and `⋯`), which never
shrinks, so a narrow tile keeps it; the placeholder, which has no header,
paints it in its top-right corner. The × is always painted, not gated on
hover or focus, so the header never reflows under the pointer.

A press closes the tile whose × it is, never "the focused tile". It
stops at the button and prevents default: the press is the button's, so no
listener beneath it — the tile cell's focus and gestures, a module's own
header handlers — also acts on it. A modified press is not the button's: it
passes to the tile, where mod+press arms a tile drag. If the pressed tile
was focused, the result is exactly `ctrl+w`'s (stack sibling, else
tree-order neighbor; an emptied dock hides and focus falls back). If another
tile held focus, that tile keeps it (`Workspace::close_tile_id`).

A double-click on a × closes one tile, and the rest of that double-click
reaches nothing. Closing changes what lies under the pointer — a
neighbor's ×, a focused placeholder whose double-click opens the tile
picker, the empty tree's hint, a module header's own double-click — so a
successful pointer close arms `ShellView::swallow_double_click_followup`,
and the shell root's capture-phase press listener, which runs before every
tile's and module's listener, stops any press with `click_count > 1` while
it is set. The next first press clears it and passes. The button also
ignores a press with `click_count > 1` itself. There is no confirmation and
no undo; the pricer flushes a dirty sheet when its tile drops, so only
layout and view state go.

The press runs the key's path (`ShellView::close_tile_by_pointer`): it leaves
an open `:` line as any press on another tile does, records
`workspace::close_tile` in the action tail, and asks the same
`action_refusal` predicate as `dispatch`, then marks the session dirty and
arms focus restoration. Over a page the close is refused with
`close the page first (esc)`; the page covers the tiles in any case. A dialog
does not refuse it (the palette may close a tile behind a dialog), but the
modal overlay covers every ×. A handle outliving its tile closes nothing.

A fullscreen tile paints with the same chrome as a workspace's only tile,
so the status bar marks it instead. The bar's right region is its
view-state section: how the window is being shown, then the active
theme's name. While a main-tree tile is fullscreen, a muted segment there
reads `fullscreen · N hidden` (just
`fullscreen` when it hides nothing). N comes from
`Workspace::fullscreen_hidden`. The segment's tooltip names the
`workspace::fullscreen_tile` key, resolved on hover. Clicking the segment
dispatches that action and restores the layout. Dock trees cannot be
fullscreen, so a dock never shows the segment.

The same section opens with a `following A` segment while the focused tile
follows a link group, with the group's underlying after it (`following A ·
SPX.Z`) when the group's scope names exactly one. A tile that only emits
shows none, and a page hides it. The label is cached on the focused tile,
its group and the group's scope generation, and refreshed while a render is
prepared, so a repaint formats nothing. Its tooltip names the
`tile::link_group` key and a click dispatches that action. Each tile's own
header carries the matching chip (`geode_tile::header::link_chips`): the
group's letter with a down arrow for follow and an up arrow for emit. See
[link groups](#link-groups) for what following and emitting do.

Tile occupants are created through the app-supplied `ModuleRoster`. Each
factory names its kind and its title, `ModuleFactory::title` (the
capitalized kind unless the factory says otherwise: a market-data panel its
panel title, a scenario shape its shape title). `ModuleRoster::titled_kinds`
pairs them, and every place that names a kind to the trader reads the title:
the palette's add rows (`Vega K/T: Split`), the tile picker's rows and the
row menu's `Open {title}`. A new occupant begins hidden and receives an explicit visibility value during the
next reconciliation. Hidden occupants may release live subscriptions and
must requery when shown if their followed versions changed. Removing an
occupant (closing its tile, or filling a placeholder in place) calls
`set_visible(false)` and then `closed`, once, before the occupant is dropped.
Hiding never calls `closed`: a workspace switch, a dock toggle or a stack
cycle only hides. `park` is the one moment before that teardown: when the
shell is about to serialise a tile's record and drop its occupant because
the workspace is moving to another window or its window is closing (a live
module entity never renders in a window other than the one that created
it; the record rebuilds it there), it calls `park` first, with a live
context, so a module queues unsaved work it would otherwise have saved on
a timer that never fires; `closed` follows. The pricer queues its dirty
sheet's save there. `park` is never called for a plain workspace switch,
dock toggle or stack cycle, which only hide, nor for an ordinary tile
close, which does not rebuild the occupant. The default does nothing.

### Dimension context

A tile reports `TileContent::dimension_context` on demand: every dimension or
key with one value at its cursor row (`geode_core::context::DimensionContext`,
column name to value; the blotter reads its grouping path, shown columns and
hidden context columns, the pricer the cursor line's sole underlying as
`underlying_ref`). A column is absent whenever the row names no single value
(NULL, mixed, or above the column's grouping level), never a guessed key,
because a panel opened on a made-up value is a plausible wrong answer. A
tile with no cursor row answers `None`, the default.

`tile::open_with` pulls the focused tile's context and lists, in the shared
choice dialog, every roster kind whose `ModuleFactory::accepts` (column
names, such as `underlying_ref`) names at least one column present in it; the
other columns a row carries do not block a kind. The dialog is titled
`Open {subject} in…`, the subject being the first context value, in context
order, of a column a listed kind accepts. `ModuleRoster::context_columns` is
every factory's `accepts`, then every row menu action's column (see
[Row menu](#row-menu)); `geode-app` hands it to the data service so each row
carries those values. A pick always splits: the factory's
`launch_state` translates the context into that kind's own restored-state
table, so a source and a target agree without depending on each other. A
context holding no registered context column (empty, or only columns such as
`lhu` that no factory accepts) falls back to the plain tile picker; one
holding a registered column that no listed kind accepts produces a notice
instead of opening anything. The context is captured when
the dialog opens, so moving the source tile's cursor afterward does not
change what a pick creates.

`TileContent::launched` runs once, deferred with `cx.defer_in` past the
current render, for an occupant `ShellView::add_tile` created (an add or a
duplicate, never a session restore) that is the focused tile on its first
render. A module that is useless without further state, such as a panel
added with no state — from the palette, the tile picker, or
`tile::open_with` falling back to the picker — asks for it here.

`TileContent::set_focused` tells an occupant whether it is the focused tile
of the window's shown workspace's focused region. The shell diffs the focused tile
during its render, before the tiles render, and tells the tile that lost
focus and the one that gained it; a fresh occupant under the focused id is
told again. Focus is reported after visibility in the same render, so a tile
hidden beneath an opening page hears `set_visible(false)` and then
`set_focused(false)`. The call runs inside the draw, so a module keeps the
flag and reads it when it paints, and must not notify the frame from it. A module
uses it to paint a focus-only state or to let a press that merely focused
the tile do nothing else (the shell's own tile handler runs after the
module's, so the flag still says whether the tile was focused before the
press).

### Row menu

The row menu lists what a row's single-valued columns let the user do. The
shell owns it (`shell/row_menu.rs`), so every grid gets the same menu from
its one `dimension_context`. Two routes open it:

- `tile::context_menu` ("Row actions…", category Tiles) takes the focused
  tile's `dimension_context` and hangs the menu at the context's `anchor`
  (window-space logical pixels, the cursor row's lower-left as the tile
  last painted it), or at the tile's top-left when it records none. The
  blotter and pricer bind it to `g .` in normal mode, beside `g m`.
- A right press on a tile first focuses it, as a left press does, then
  asks the occupant's `TileContent::press_context` for the pressed row. The
  tile cell hears the press in the capture phase, so an occupant that stops
  its propagation (gpui-component's table does, on a cell) cannot hide it.
  The shell reads `press_context` one deferred effect later
  (`open_row_menu_after_press`): every mouse-down listener, capture and
  bubble, has run by then, so an occupant records its pressed row
  synchronously in a mouse-down listener (any phase). Handling it routes
  through an event may land after the menu opens, and must not move window
  focus.
  The default answers `None` and nothing opens; an answer opens the menu at
  the pointer. The blotter and the pricer answer it.

`dimension::menu_rows` builds the rows. Each context column, the clicked
column (`DimensionContext::first`) first and then the rest in context
order, gets a section headed `{column} · {value}` holding "Open {Kind}" for
every roster kind whose `accepts` names that column, then every registered
action on that column. A kind accepting several present columns sits in the
first such section only. Sections with no rows are left out, and
separators part the rest. A context with no rows at all opens nothing: the
status notice reads "no actions for this row" (`NO_ROW_ACTIONS`). That is
also the answer with no tile focused or a tile that answers no context.

#### Color…

One section may end in a `Color…` row, which sets the color one dimension
value paints in. It is for the clicked column (`DimensionContext::first`)
when that is a text dimension with a value at the row, else for the row's
own column (`DimensionContext::own`, the column the row stands for) under
the same test. A text dimension is a column some dataset declares as a
`utf8` dimension or key, or a derived dimension
(`geode_core::colour::text_dimensions`); the shell caches the names and
rebuilds them on a configuration reload. A row standing for no single value
(a grand total) offers none.

Picking it opens a choice list titled `Color · {column} {value}` (see
[choice lists](input-and-dialogs.md#tile-log-and-column-choices)):
one row per named color in `colors.toml`, alphabetical, each with its
swatch, then the twelve presets, each with its swatch and labelled
`preset · {name}`: `red` 0, `orange` 30, `yellow` 60, `lime` 90, `green`
120, `teal` 150, `cyan` 180, `azure` 210, `blue` 240, `violet` 270,
`magenta` 300 and `rose` 330, all tone normal. Then `Custom…` (with the
swatch of the color in force), then `New named color…`, then `None`, then
`Follow desk ({label})`
only when the user layer holds an entry for this value and a lower layer
holds a different, colored one. The label is the lower entry's color name,
or for an inline entry `hue 210`, `hue 30 light`, or the token's name. It
opens on the named color in force; on that preset when an inline entry
equal to a preset (same hue, tone normal) is in force; on `Custom…` when
any other inline entry is in force; or on `None` when the value has no
color or its color is no longer defined, so `enter` on an untouched list
changes nothing (on `Custom…` it opens the hue stage on the color in force,
whose Apply writes nothing). A query typed and then cleared back to blank
lights that opening row again, so `enter` on it is still no change. A row
stands for its pick by position, so a color named `None` or `Custom…` is
still that color. With no named color the list begins with the presets.

While the query is a whole number 0–360 (360 reads as 0; `07` is 7, while
`-5`, `1e2` or `21a` are no hue), a pinned top row `Hue {n}` with its
swatch appears, lit, with `New named color…` pinned beneath it (the
digits would filter it out by text), and the other rows still filter
beneath them. Enter on `Hue {n}` writes `{ hue = n }`; moving down one
reaches `New named color…`, which seeds the new color from the typed hue.
Moving the highlight off the typed row keeps the move: enter does not
re-pin an unchanged query.

`New named color…` pushes the Colors dialog over the list at its naming
stage, the name field prefilled with the value lowercased, whitespace, `.`
and `"` replaced by `_` (`SX5E Index` offers `sx5e_index`). The new color's
draft is seeded from the typed `Hue {n}` while the query shows one, else
the color in force (inline or named), else hue 240, normal. Enter creates
the color as the dialog's own `n` does: the pick list is removed at once,
and once the color's write to `colors.toml` succeeds the value is set to
it (`SPX colored spx`). The Colors dialog continues to its edit stage,
where hue and tone edits repaint the value through the named color.
`escape` or `‹` at naming returns to the list intact, writing nothing. A
refused name (taken, reserved or invalid) stays on naming with the
dialog's notice. A failed color write colors nothing; the value is written
only after the color is, so it never names a color the file lacks. If the
color is written but the reload rejects the batch, the value is still
written and paints once the configuration is valid. If an edit made while
the create's write was in flight extends the batch and that later write
fails, the color is written but the value stays uncolored: the batch, with
its pending value write, is dropped. A failed value write shows its error,
and the color remains.

`Custom…` opens the hue stage: a second stage of the same modal, under the
same title, with the title row's `‹` back button. The preview shows the
value's text in its resolved color beside the same text in the foreground
color, both on the theme background, as a cell paints it in this theme,
contrast floor included. Below it a slider runs 0–359 over a gradient of
the wheel resolved through the current theme, beside a hue field (degrees)
and a `Normal` | `Light` tone control; `Apply` and `Cancel` close the row.
The field accepts a whole number 0–360 (360 reads as 0); out of range or
empty it shows `a hue is 0–360` and disables Apply, and the last valid hue
stays in force. The stage starts on the in-force color's hue and tone (an
inline entry or a named hue color), else hue 240, normal. Nothing is
written until Apply, which makes one inline pick and closes the list.
Apply on the hue and tone of the color in force writes nothing, whether
that color is inline or a named hue color: an inline copy of a name's hue
would detach the value from the name. `escape`, `Cancel` or `‹`
returns to the list as it was, writing nothing. The track and the preview
are resolved once per theme signature (the track also per tone, the
preview per hue and tone), in the handler that changes the key: opening
the stage resolves both, a step or slider move only the preview, a tone
change both. A paint only reads them, except after a theme change while
the stage is open, which resolves once at the next paint.

A pick writes only the user layer's `value_colors.toml`, through
`config_write`, off the UI thread, keeping the rest of the file:

| Pick | User-layer write |
|---|---|
| A color | `{dimension}.{value} = "{name}"`, the value one quoted key whatever its text (`"BRK.B"`) |
| An inline color (a preset, typed hue, or the hue stage) | `{dimension}.{value} = { hue = n }` (`tone = "light"` only when light), one quoted key holding an inline table, replacing a string or another table in place |
| `None`, a lower layer colors the value | `{dimension}.{value} = "none"` |
| `None`, no lower entry | the key removed, and the dimension table with it when that empties it |
| `Follow desk` | the key removed, and an emptied dimension table |

A pick equal to the color as painted writes nothing and says nothing; a
name `colors.toml` no longer defines paints nothing, so `None` over it
writes nothing either (a dangling user entry with no lower one is not
cleared this way).
After a write the status bar reads `SPX colored blue`, `SPX colored hue 210`,
`SPX colored hue 30 light`, `SPX colored warning`, `SPX colored blue preset`,
`SPX color cleared` or `SPX follows the desk`. A preset row says `SPX
colored blue preset`; a typed hue or the stage says `SPX colored hue
240`, even when the hue equals a preset. The ordinary reload repaints. A
failed write (a dimension entry that is not a table, an unreadable file)
shows the writer's error as the notice and leaves the file untouched. With no user
configuration directory the notice reads `no user configuration directory:
the color was not saved`.

While open, the menu owns the keys: `j`/`down` and `k`/`up` step over
enabled rows, `enter` picks the highlighted row, and `escape` closes it.
Any other bare key is consumed. A chord passes to the matcher, and its
dispatch closes the menu. The menu also closes on a pick, a press outside
it, any dispatched action, a dialog opening, or the palette opening. It
does not open while a modal is open, and it is refused over a page. A
disabled row shows its reason and is inert, to a click or to `enter`.
Picking "Open {Kind}" splits a new tile of that kind beside the focused
one, restored from its factory's `launch_state` of the context, as a
`tile::open_with` pick does. When a dismissal (`escape`, a press outside)
closes it, focus returns to the scope bar's text field only if that field
held focus and a key opened the menu; otherwise to the shell root. Opening
the menu closes the palette, the command line and the stack list, and takes
the shell root's focus.

A crate adds a row by implementing `dimension::DimensionAction`: `id`,
`title`, the `column` whose section it sits in, `available` (enabled, or
disabled with the reason its row shows; enabled by default), `run`, and
`chosen` (a value picked from `choose_value`; does nothing by default).
`geode-app` registers it with `ModuleRoster::add_action` in
`add_bridge_modules` (through `add_dimension_actions`), before the roster's
`context_columns` are published, so each row carries the action's column.
`run` gets the menu's context and an `ActionCx`, after the menu has closed:
`open_tile(kind, state)` splits a tile beside the focused one, as `g m`
does; `open_url(url)` hands a URL to the OS (`App::open_url`), or to the
`dimension::UrlOpener` global's function when one is set, as tests set it;
and `notice(text)` sets the status notice. The notice takes any text, so an
action can report what it did, not only a fixed refusal. Nothing reports
whether a handler took a URL, so a notice says only what Geode did.

`choose_value(context, column, title, exclude, empty)` opens the
shared choice dialog, titled `title`, over `column`'s distinct live values,
unscoped, minus `exclude`. It asks for them with a `Request::Distinct`
under the reserved `ACTION_KEY` and a fresh tag, and reads `loading…` until
they arrive, its footer offering only `escape`; `enter` does nothing while
loading, and a query typed meanwhile filters the rows when they do.
`ShellView::deliver_distinct` routes `ACTION_KEY` replies to the open
dialog, which drops one whose tag or column is not its own. No values left
after the exclusion closes the dialog with the notice `empty`; a failed
fetch closes it with `could not load {column} values: {reason}`. Nothing is
asked when a choice dialog is already open. A pick closes the dialog first,
then calls the action that asked (the running one) with
`chosen(context, value)`, so a dialog that
`chosen` opens lands on the stack the list was opened over.

`confirm(question, on_yes)` opens a plain y/n dialog asking `question`. `y`,
`enter`, or the Yes button closes it and then runs `on_yes` with a fresh
`ActionCx`; `n`, `escape` (with any modifiers: shift or ctrl with escape
is consumed as No too), or Cancel closes it. Any other bare key is
consumed; a chord or a shift-modified key passes to the matcher. A confirm
asked while a plain dialog is already on top is refused with the notice
`another dialog is already open`.

`ShellView::note_command` shows a position-system command's answer as the
status notice, worded by `geode_core::positions::outcome_notice`, which
shares its wording with the action's `sent_notice`. The app's bridge calls
it for every `DataEvent::Command`. It replaces the current status notice,
as any notice does, and checks no tag: the latest answer wins.

Three actions are registered, in this order. Two are from `geode-nemo` and
both titled "Open in Nemo": `nemo::open_position` on `position_ref`, opening
`nemo://position/<id>`, and `nemo::open_instrument` on `instrument_ref`,
opening `nemo://instrument/<id>`. The id is percent-encoded as one path
segment (RFC 3986 unreserved characters pass). Each opens the target row's
value only, ignoring any selection riding in the context, and sets the
notice `opened <url>`. The third, from `geode-positions`, is "Move LHU…"
(`positions::move_lhu`) on `position_ref`. It acts on the selection riding
in the context when there is one, chooses the target LHU with
`choose_value`, asks with `confirm`, and sends one command through the data
handle; see [Move LHU](features.md#move-lhu). `add_dimension_actions` takes
whether startup resolved a position service (`positions.toml`, which is
restart-required) and passes it to the action, which is disabled without
one.

## Actions and keyboard routing

The action registry is the vocabulary shared by the keymap and command
palette. The keymap resolves layered bindings against an ordered stack of
contexts and supports chords, sequences, and numeric counts. The focused
surface contributes its context; module fragments extend the vocabulary
without giving a feature access to `ShellView`.

See [input and dialogs](input-and-dialogs.md) for routing before the matcher,
focused text ownership, palette and completion behavior, and frame pickers.

The [keymap contract](keymaps.md) defines precedence, immediate exact matches,
sequence cancellation, count handling, and the limits of fragment filtering
and binding-editor resolution.

One logical command has one action or owner method. Keyboard bindings, palette
rows, toolbar controls, and pointer handlers route to that command instead of
copying its mutation. Every pointer command exposed to the user must have a
keyboard route.

The workspace and window verbs are application-wide and live in the
registry. `workspace::switch_N` (`mod+N`) is dispatched through
`ShellApp::switch` and acts on the outcome (see [tiles, workspaces, and
stacks](#tiles-workspaces-and-stacks)): a window already showing N is
brought forward (`Switch::Raise`, `ShellApp::activate_window`) and the
dispatching window changes nothing. `window::tear_out` ("Tear out into a
new window") and `window::open` ("New window"), category Workspace with
no default chord, open windows through the app's opener (see [opening
windows](#opening-windows)). Under a modal the switches, the pin toggle
and the window verbs are refused with the dialog's notice; over a page the
window verbs are refused with `close the page first (esc)` as the layout
verbs are, while a switch closes the page and then switches. A window
verb the app refuses leaves only a notice: `all nine workspaces are on
screen` when every index is shown, `could not open a window` when the
opener is missing or failed.

The per-tile `:` command line is local to that tile. It may change the tile's
query, presentation, cursor, or draft. Frame-wide and application-wide
commands belong in the action registry and palette. The existing `[ui]
find_style` setting chooses each new `/` prompt's behavior. Vim routes
incremental `FindEvent`s to the occupant. Fzf opens a tile-local ranked results
table through `TileContent::start_fuzzy_find`: the occupant supplies labels,
ancestor paths, and reveal callbacks; the shell owns query input and selection.
Exact, prefix, and contiguous label matches rank ahead of looser fuzzy matches.
The tile keeps its header and uses its normal table columns, widths, numeric
formatting, and row density. Tree results retain matches and their ancestors,
each parent once, with sibling branches ranked by their strongest match.
Context-only ancestors are muted; their numeric totals remain unchanged.
Rows retain their original indentation and chevrons. Blotter search uses the
normal cell's disclosure alignment, flex shrinking, and direct label layout,
including blank grand-total cells and leaf markers. Both normal and search
gutters size to the painted numbers, with a two-digit minimum. Expansion does
not preallocate digit space for offscreen descendants. The tree column reserves
only that compact minimum; larger visible numbers use some label space without
moving the numeric columns. Line numbers follow the
On / Relative / Off setting and address the displayed rows, including parents.
Column headers
use the tile's original renderer, preserving typography, alignment, colors,
and separators. The selected
row's ancestor path and direct-match count appear above the prompt. Numeric values
provide context; names and ancestor paths are the search keys. The results
table tells the occupant which source rows it shows (`set_table`'s `on_rows`)
whenever its visible range changes and at the next layout after any result-set
change, clamped to the rows that remain (the tail of the same height when none
do, so a lone match is reported); before its first range it reports the first
64 rows. Market data and the pricer format only those rows, outside paint, and
a cell the occupant has not prepared paints blank. `refresh_rows` has the table
re-report the same rows (the pricer's price refresh), and `set_notice` puts the
occupant's word on the results in the status line in place of the match count
(the pricer's "Results out of date — reopen /").
Search text is prepared once per dataset. Ranking runs off the UI thread;
query revisions cancel obsolete work and prevent stale results being accepted.
Single-word extensions rescore the last completed query's candidates; edits,
backspace, multi-word queries, and dataset replacement search the full index.
Results retain only row indices. Match positions are calculated for visible
rows and cached in the table, so a broad match does not allocate highlights
for every row or free millions of highlight buffers on the UI thread.
Up/Down or Ctrl-N/P select any displayed row. Clicking a chevron or pressing Tab
folds the selected branch in the search view only; editing the query reopens
matching branches. Enter or a row click reveals the selected row in the tree, and Escape
or leaving the tile cancels without moving the tree. No matches keeps the
prompt open. The table virtualizes results and scrolls to keyboard selection.

Blotter, pricer, market-data and classifications implement Fzf search. Tree
searches include collapsed descendants within the current scope. The blotter
requests the full grouping depth when necessary. Every loaded parent and leaf
is displayed together in full tree order, using labels prepared only for
visible rows. Search text is indexed on a worker; completing that index does
not change the empty-query display order. Queries entered during preparation
wait for the complete index. The index is reused while the snapshot, column
plan, and sort are unchanged; closing the prompt cancels pending preparation.
Searching does not expand the tree; choosing a result opens its ancestors and
restores the normal tree with that row active. Pricer results also include
legs inside closed packages. Unsupported tiles retain their existing find
behavior.

## Focus

GPUI window focus and the tiling model's focused tile are separate state and
must be reconciled deliberately. Left and right tile presses focus the tile
and arm `pending_focus_restore`; a right press does not start a drag or a
double-click gesture, and is heard in the capture phase, so an occupant that
stops its propagation still has its tile focused. This gives a module's context menu the same tile's key
context. Keyboard commands that move structural focus also arm restoration.
The shell returns window focus to the appropriate tile surface, except while
that occupant intentionally holds an insert-mode input.

An occupant that closes a focused input must blur it before dropping its
handle. Switching workspaces also restores focus immediately when the old
occupant remains alive but is no longer mounted. Likewise, the render that
takes a tile off screen returns focus to the shell root unless a shell input
or a still-painted occupant (through `holds_focus`) owns it, so a pull into a
tile that is typing leaves its editor focused. Without these steps GPUI can
retain or fall back from a handle that no longer receives the shell's key
listeners, leaving subsequent chords ineffective.

Dialogs open through `open_shell_dialog`. That door closes competing
transient surfaces, establishes the modal state, and calls `prevent_default`
so a dialog opened from mouse-down keeps the focus it assigns. Dialog content
is built from a borrowed `&ShellView` during render; it must not re-enter the
entity with `Entity<ShellView>::read` while that entity is already rendering.

## Dialog filtering

Object dialogs (Browse, Edit, Column, and Values), Settings, and Keybindings
share `dialogmode`'s filter transitions. `/` and a click on the frozen filter
row both record the current query before focusing the input. Escape restores
that entry query; bare Enter keeps the edited query. Both leave Filter mode
without opening a row, committing an edit, starting key capture, or closing
the dialog. A second Enter in Normal mode performs the selected row's normal
action where supported: opening an object or nested editor, opening a Settings
choice, or starting a Keybindings capture.

`enter_filter`, `filter_exit`, and `exit_filter` own the snapshot and key rules;
`sync_dialog_text` reconciles the resulting query and focus. Escape accepts
modifiers, while the keep-query Enter must be unmodified. Restoring a different
query resets the list toward the first match; object edit stages then settle
on an eligible row under their [cursor rules](configuration-dialogs.md#stages-and-ownership).
Leaving unchanged text keeps selection. In Normal mode, subsequent Escape
presses clear a query, return from a nested stage, then pop this dialog off
the stack: an entry beneath it, if any, is revealed with its own query, caret,
mode, and focus restored, rather than the whole stack closing (see
[modal lifetime](input-and-dialogs.md#modal-lifetime-and-focus)). The modal
title row's Back button is the pointer route for the return step: one click
discards what the earlier Escape presses would and leaves the stage.

Naming, open object value fields, Settings typeahead, and keybinding capture
have their own commit/cancel handling before filter routing. They can focus
the same input or use the same mode value without adopting filter-exit
semantics. Palette, dimension picker, and as-of surfaces likewise keep their
own interaction rules. See [configuration dialogs](configuration-dialogs.md)
and [keybinding editing](keymaps.md#editing-unbinding-and-reset).

## The shared frame

`Frame` is a pure value held in a GPUI entity. It combines workspace scope,
grouping, and as-of selections with link groups, recent publications, saved
scopes, named expressions, and version counters. Every mutation bumps only
the counters affected by that change, so a tile can cheaply ignore dimensions
it does not follow.

### Workspace lanes

The selection lives in a lane: scope with its undo/redo stacks and open text
session, the grouping, and as-of with its one remembered previous value. A
lane's grouping is one of three choices: each view's own grouping, a
numbered slot, or the lane's own ad hoc chain. The ad hoc chain is stored on
the lane beside the choice, so it survives a switch to a slot and can be
returned to (`frame::grouping_adhoc`, "Ad hoc grouping", no default
binding; with no chain stored it reports that in the status bar). The
Grouping dialog is where a chain is typed, edited, and saved to a slot. The
toolbar's grouping readout reads `n · chain` for a slot, `* · chain` for an
ad hoc chain, and `view default` otherwise; a click on it opens the
Grouping dialog on the lane (see
[configuration dialogs](configuration-dialogs.md#the-grouping-dialog)).
A lane also remembers the saved scope its scope was last loaded from or saved
as (`loaded_from`). Every load of a saved scope sets it, even when the scope
was already current, and so does a successful save; clearing the scope forgets
it; every other edit keeps it, and undo and redo leave it alone. Clearing a
followed link group's scope leaves the lane's provenance alone. A pinned
workspace's lane starts with a copy of the shared lane's.
The frame holds one shared lane and one lane per pinned workspace. An
unpinned workspace reads and writes the shared lane; a pinned one reads and
writes only its own. Definitions
stay shared across lanes — grouping slot contents, saved scopes, named
expressions — as do recent publications and the data and config versions.

Every lane draws its scope, grouping, and as-of generations from one
frame-wide counter, so a generation number names exactly one value in any
lane. A tile compares numbers, not content; with per-lane counters a tile
whose workspace changed lanes could see an equal number over different
content and skip a requery it needed. Pinning copies the shared lane's values
and generations into the new lane with empty history — equal content under
equal numbers, so nothing requeries. Unpinning discards the lane, its history
included, without a confirm; nothing is promoted to the shared lane, and the
workspace reads the shared lane again. A grouping reload (`replace_slots`)
bumps grouping in every lane, hidden pinned ones included, and clears an
active slot that no longer exists in each lane separately; saving a slot
(`save_slot`) bumps grouping only in the lanes where that slot is active.
`stage_slot` holds a chain in a slot in memory ahead of its config write
and queues no write of its own. A changed chain bumps grouping in the lanes
on that slot and the frame's config version, because a tile pinned to the
slot follows config, and the promotion's reload finds equal slots and bumps
nothing; an equal chain bumps nothing.
A reload that changes `groupings`, `datasets` or `dimensions` also checks
each lane's ad hoc chain against the groupable columns. A chain naming a
column outside them is dropped whole, with a warning, and a lane it was
active in returns to each view's own grouping. It is never narrowed: a
partly kept chain would be a plausible wrong grouping.

Tiles receive a `FrameRef` bound to their own tile and its workspace (see
[architecture](architecture.md)), so a pin or unpin changes the lane a tile
reads, and following a [link group](#link-groups) changes whose scope it
reads, without it re-subscribing. Any lane's or group's change notifies every
observer; each tile's version compare filters out the ones it does not read.

A window answers a frame change for the lane its shown workspace reads,
its active lane: that workspace's visible tiles are the ones a barrier
coordinates, so each window compares and answers against its own shown
lane. Two windows showing workspaces on one lane both answer a change to
it; the second answer joins the barrier the first opened
(`Frame::join_flip` keys the barrier by the frame generation, see
**Flips** under [link groups](#link-groups)), and the one frame-wide
`flip` releases both windows' tiles together. A workspace switch is not a
frame change: it re-seeds the window's flip baseline from the newly shown
lane instead of opening a barrier. When the
switch leaves or enters a pinned workspace, the old lane's text session ends
and the scope field re-reads the new lane; a focused field keeps focus and
opens a fresh session there, so Escape restores the new lane's text. A switch
between two unpinned workspaces leaves the field's session whole, because
ending it would split one edit into two undo entries. Pinning and unpinning
rebind the field the same way.

The toolbar's first readout control is a pin glyph, before the as-of chip:
a bare, muted verb while the window's shown workspace is unpinned, a solid chip in
the theme's primary color while it is pinned (`Tone::Active`: the fill is
moved toward `foreground` where a theme's primary sits too close to its title
bar, so the on state reads at a glance on every bundled theme). The glyph
keeps a chip's height in both states, so toggling it does not shift the
readout. Its tooltip is "Pin the frame to workspace N" or "Frame
pinned to workspace N". A click toggles the pin, as does the palette action
`frame::pin_workspace` ("Toggle the frame pin for this workspace", category
Frame), which has no default binding. The pin covers scope, grouping, and
as-of together; there is no per-part pin.

Shell surfaces resolve their lane through `ShellView::target_frame`: the
workspace recorded on the base entry of the modal stack when a dialog is
open, else the workspace the window shows. A dialog therefore reads and
commits the lane it was opened from. The flip barrier and the toolbar's
scope text field use the shown workspace's lane directly. Under a modal
the two name the same
workspace: the palette refuses `workspace::switch_*` and
`frame::pin_workspace` while a dialog is open (see
[input and dialogs](input-and-dialogs.md#palette-and-which-key)), so the
active lane cannot move, and the toolbar cannot mix two lanes, beneath an
open dialog. The session's `[frame]` record is
written from and restored into the shared lane explicitly, whatever is
active.

A scope (`geode_core::scope::Scope`) has four parts: dimension selections, a
list of named-expression references (`named`), a text filter, and an
expression. A query combines all four with AND. Composing scope layers
(`Scope::and_then`, the frame scope with a tile's own) treats each part by its
own rule: dimension selections on the same column intersect, named references
append in outer-then-inner order without repeating one already present,
expressions combine with AND, and an inner text filter replaces an outer one.
A named reference is not itself expression syntax — the grammar has no token
for it — so it cannot combine with `or` or `not`, and a named expression
cannot itself reference another one.

`FrameView::effective_scope` composes the frame and tile layers and then resolves
every named reference through `Scope::resolve` against the frame's own
`NamedExpressions` (read from `expressions.toml`; see
[configuration](configuration.md#documents)), folding each into `expression`
in list order, ANDed together and then with whatever expression the scope
already carried. Resolution runs before every query a scope reaches — a tile's
own requery and the shell's distinct-value requests (the dimension picker and
the expression-suggestion lists) all
resolve the scope they are about to ask for values or rows under. A missing or
invalid name is that request's error instead: a blotter tile paints it in
place of a result, keeping whatever snapshot it had already painted rather
than clearing it, and the other surfaces show it as their own
values-unavailable text. Nothing is queried in any of these cases — dropping
the name would widen the scope into a plausible wrong total, which this
guards against by refusing outright. `geode-data`'s scope compiler refuses a
scope that still carries `named`, as a safety net behind these call sites: a
resolution reaching the query layer unresolved is a defect, not a case to
serve.

Editing a named expression's text, or adding or removing one, reaches every
scope that ticks it without editing the scope itself: an `expressions`
(or `datasets`/`dimensions`) reload rebuilds the frame's `NamedExpressions`
and, when the content actually changed, bumps the frame's config version, so
every tile whose effective scope depends on it requeries (see
[hot reload](configuration.md#hot-reload)). A definition that stops parsing,
or a name a scope ticks that is removed, becomes that scope's resolution
error the same way a name that was always missing does.

Dataset and document watches narrow publication invalidation to consumers
that read the affected data. The frame keeps weak watches, allowing closed
tiles to disappear without explicit deregistration.

A document watch names an encoded batch key, and it also hears every document
under that key when the key is a shorter prefix of a multi-part key: a watch
on `SPX` in `option_chain` fires for `SPX␟2026-10-16` and every other SPX
expiry. Matching happens at a key-part boundary (`is_key_prefix`), so the same
watch never fires for `SPXW␟…`. On each publish the frame looks up the batch
and each of its key-part prefixes, so the cost grows with key arity, not with
the number of watches. `PublicationWatch::matches` answers whether a publish
concerns a watch and follows the same prefix rule; `PublicationWatch::is_for`
is the exact identity test a tile uses to decide whether it can keep a watch
or must register a new one for a different key.

A scope, grouping, or as-of change opens a flip barrier. Following tiles stage
their results until all participants answer or the deadline passes, then
promote together. This prevents one frame from showing tiles evaluated under
different global states. The barrier holds each awaited tile to the version
tuple that tile itself reads, so an old result cannot satisfy it. A later
change to the active lane replaces the barrier with one over every visible
tile: whatever was awaited before answered an older frame. A link group's
scope change concerns only that group's followers, so it joins the open
barrier instead of replacing it (see [link groups](#link-groups)). Two
windows showing workspaces on one lane both answer a change to it, each with
its own visible tiles; the second answer joins the barrier the first opened,
so the tiles in both windows flip together (the rule is under **Flips** in
[link groups](#link-groups)).

Only visible occupants are barrier participants. Hiding a following tile (a
stack, dock or workspace switch) cancels nothing: its in-flight query
finishes, the reply applies when it lands (unless a counter the tile follows
moved since it asked, in which case it is dropped, as a superseded stage is)
and still answers any barrier the tile was enrolled in, and on return the tile
requeries only if a counter it follows moved while it was hidden. Closing is
different: removal calls `TileContent::closed`, and a following tile cancels
its query by key and answers any open barrier still waiting on it. The shell
calls `closed` and `set_visible` inside its render, where gpui drops a notify
to the frame (the render reads it), so a release made there would leave the
other tiles holding their stages until the deadline. Every following tile
therefore makes an arrival from either door, a close or a show whose requery
is refused or has nothing to ask, through
`geode_tile::following::DeferredDoor`: the arrival and its notify land after
the draw, and the other tiles promote at once. Frame observers, deliveries and
key handlers keep `FrameDoor`, which notifies in the same pass. `closed` fires
for removal while the window lives, and for every occupant of a closing
window: the close hook deregisters the window while it still stands
(`ShellApp::window_closed`), whose `Park` reaches the view with a live
context, and the view parks each occupant (`park`, then its record, then
`closed`) whether another window stays open or this was the last one.
Quitting the application (Dock Quit, logout) runs no close hook and calls
`closed` for no occupant. A tile with its own error and no query
to send (a blotter whose view is no longer configured, or whose scope names an
undefined expression) answers the barrier at once, as a failed query does.
The pricer submits no frame query and answers every barrier at once.
Diagnostics is a page: opening it hides the tiles and leaves no visible tile
keys for a barrier. The rules live once, in `geode_tile::following`, which
reads the frame only through the tile's `FrameRef`: a tile in a pinned workspace
answers the barrier with its own lane's versions, not the shared lane's, and
a tile following a link group with that group's scope generation.

Scope text editing is one undoable session. The first real change records the
base scope, subsequent keystrokes coalesce, and returning exactly to the base
removes the no-op undo entry. Changes made through another surface during the
session remain distinct.

The toolbar's scope segment paints the dimension chips, then one chip per
named-expression reference (`≡ name`, in `Scope.named` order), then one chip
per top-level `and` term of the expression (`Expr::conjuncts`: nested `and`s
flatten on both sides; an `or`, a `not`, or a single comparison is one term),
then the contradiction chip. The frame still holds one `Expr`; the terms are
a view of it, and an edit rebuilds a left-folded `and` chain from the
remaining terms (`Expr::from_conjuncts`). A term chip's body opens the
expression dialog on that term; the `×` inside it drops that term alone
(`FrameViewMut::drop_expression_term`). As on a dimension chip, the `×` occludes the
body's hitbox, which is what keeps its press from also opening the dialog.
Term chips are addressed by index, which is stable within one scope version;
the term dialog also carries the term it was seeded with and refuses inline
unless that term is still at its index at commit time. Every term
edit, append, and clear goes through undoable `set_scope`.

A named chip's tooltip is the expression text. A name the frame's
`NamedExpressions` cannot resolve paints as a danger-toned chip,
`≡ name · missing` or `≡ name · invalid`, whose tooltip is the reason
`Scope::resolve` gives; every tile that scope reaches refuses to query until
the name is defined again or removed. The `×` inside a named chip removes that
name (`FrameViewMut::drop_named`, undoable through `set_scope`) and does nothing
else. Named chips are keyed by name, so their element ids survive a
neighbour's removal. The chip body has the chips' hover and pressed fills,
and a click on it opens that name's definition in the Scope dialog, alone
(`scopedialog::view::open_definition`): a defined name opens seeded with its
text, an invalid one included, since editing it is how it gets fixed; a
missing name opens nothing and says `that expression no longer exists` on
the status bar. The keyboard route to one name's removal, and to every other
chip's, is the [Scope dialog](input-and-dialogs.md#scope-dialog): `d` on
that name's `≡` row. A scope whose only content is a name is not empty: the
chips row and the save glyph paint for it.

The save glyph, when the scope is savable, follows the `+`. A click on it
opens the Scope dialog's [save prompt](input-and-dialogs.md#save-prompt)
alone, as `scope::save_current` does, seeded with the saved scope the lane's
scope was loaded from.

The `+` verb opens the [Scope dialog](input-and-dialogs.md#scope-dialog)
(`frame::scope`, `mod+o`), where every ingredient is added — by key, or by
pointer through each section header's `add` control or an empty section's
row — and holds its pressed fill while the Scope dialog is up, whichever
door opened it. It is the scope bar's only door to that dialog: the saved
scopes and expressions are part of it (`o` there), so the bar paints no
separate load glyph. Its tooltip names `frame::scope`'s chord. It paints on an empty scope too, since adding a filter is how a scope
starts. Opened while the scope text field held focus, the dialog hands focus
back to the field when it closes.

### Link groups

A link group ties tiles together more narrowly than a workspace does. There
are four, fixed: A, B, C and D (`geode_core::link::Group`). A tile may follow
one group and emit into one, the same group or two different ones. A group
carries a scope and a board of draft documents. It carries no grouping and no
as-of: a follower keeps its workspace lane's.

**Following.** `Frame::view_for(ws, tile)`, which a tile's `FrameRef`
resolves to, composes the tile's reading: the workspace lane, with the scope
and the scope generation of the group the tile follows in place of the
lane's. `effective_scope` composes the group's scope with the tile's own
layer; the lane's scope is not composed in, the group replaces it. A follow
or an unfollow changes the tile's scope generation, so the tile requeries by
itself and nothing else waits for it. (The one exception is a lane and a
group that were both never written: both hold the empty scope at generation
zero, equal content under an equal number, so nothing requeries and nothing
needs to.)

Only a tile whose content the frame's scope decides can follow: its module
answers `TileContent::follows()` true, which the blotter and the pricer do
(they query under it), the scenario tiles do (they query under it too), and
the vol slice viewer and the market-data panel do
(each takes its underlying from it, the scope's one `underlying_ref`; see
[features](features.md#link-groups)). A timeseries tile never reads the scope
and answers false, so the chooser offers it no follow row and `set_follow`
refuses it: a group's chip over content the group does not select would
misreport what the tile shows.

Group scope generations come from the same frame-wide counter as the lanes',
so a number names one scope in any lane or group.

**Writing a group's scope.** A group's scope is written by its emitters (see
below). Through a following tile's own handle (`FrameRef::update`),
`set_scope` and `clear_scope` also write the followed group's scope instead
of the lane's; a group keeps no undo history, and no module calls them. Every
other scope verb (the text session, undo and redo, dimension and term edits,
loading and saving a scope) reads and writes the workspace lane even through
a follower's view. The scope bar edits the workspace: its handle is bound to
no tile, and its model is built from the lane.

**Membership** lives on the frame, keyed by tile id. A module stores no
group: its header reads its chips from the frame at paint
(`geode_tile::header::link_chips`), so a change made through the shell cannot
leave a stale copy in a tile. The shell's doors are `ShellView::set_follow`
and `set_emit`. They refuse, with a debug log line naming the tile and the
reason, a tile id with no occupant and a placeholder: a membership lives
until its occupant closes or is replaced, and one written for either would
have nothing to end it. `set_follow` never sets a tile following whose
module answers `TileContent::follows()` false, and `set_emit` never sets one
emitting whose module answers `emits()` false. Closing a tile, or filling a
placeholder in place, drops the tile's membership after `TileContent::closed`
(a closing follower answers the flip barrier under its group's identity,
which it reads only while still a member). Duplicating a tile copies its
serialized module state, which holds no membership: the copy starts in no
group.

**Emission is a pull.** A module has no door to a group. The frame's
membership and emission writes (`follow`, `emit`, `post_emission`,
`forget_tile`), the tile-bound writable view and the barrier's per-tile
keying are private to the shell crate, so a module, which reaches the frame
through its handle, cannot link a tile or post for one. Its only write for a
group is `set_scope` / `clear_scope` through its own handle while it follows
one. (A module does write the frame for other things through that handle:
it reports its arrival at a flip barrier and registers its watches.) What a
module does is answer `TileContent::emission()` with the parts of a posting
(`geode_core::link::Emission`): where its cursor stands (`CursorScope`), its
own `:filter` layer, its `:unscoped` flag, and its board entries. The shell,
which knows the tile's lane and memberships, composes the scope
(`geode_core::link::compose`; see **Composition** below). The cursor part
is one of:

- `Path(scope)`: the cursor row's grouping path, one value per level, root
  first, plus a leaf row's own single-valued columns. The blotter, the
  pricer and the market-data panel each build it from their own rows (see
  [features](features.md#link-groups)); the market-data panel's is its one
  underlying. A total row's path is empty.
- `NullIn(column)`: the path passes through a NULL, or an empty value, in
  `column`. Nothing is posted (see **The NULL refusal** below).
- `Nothing`: no snapshot or no cursor row yet, a market-data panel with no
  underlying, or a market-data panel following the group it emits into (its
  underlying is then the group's own; composed over its lane, `lane ∧
  underlying` would replace a co-emitter's narrower path and widen every
  follower). The group's scope is left as it is; the panel's board still
  posts.

Only a market-data panel posts board entries: its draft document, while
the draft is not clean (`Editing`, `Behind` and `Sent` alike). Each entry carries
a `DraftMark` (`Editing`, `Behind` or `Sent`, with `label()` the word a
follower shows, none for a live edit): the rows alone cannot tell a live
edit from the old base held behind a newer document or an upload awaiting
its echo. A follower shows the mark's word beside the draft (the vol slice
viewer's `cvi draft · behind`). A tile's content is type-erased
(`Box<dyn TileContent>` beside an `AnyView`), so the shell cannot observe
the tile's entity. `TileContent::watch_emission(changed)`
has the module subscribe to its own entity and call `changed`, which carries
nothing. The shell holds that subscription exactly while the tile emits. On
each call it defers a pull until the update that called it has finished, then
reads `emission()`, composes it and posts it with `Frame::post_emission`;
deferring lets a module call `changed` from inside its own update. Joining a group pulls once
at once, so the group hears the tile's current emission without waiting for
its next change.

A post writes only what changed:

- An emission equal to the tile's last (the same scope, and board entries
  comparing equal by allocation, `Arc::ptr_eq`, and by mark) writes nothing
  and notifies nobody, so a pull on every notification of an emitting tile
  is cheap. It also does not retake a board key another emitter posted
  since, or restore a scope another writer moved.
- A posting with no scope (`Nothing`, or a refused `NullIn`) leaves the
  group's scope as it is. A total row is not that case: its empty path
  posts the base alone, which widens the group back to the emitter's whole
  view.
- A scope equal to the group's draws no generation. A tile that follows and
  emits into one group therefore does not loop: it composes over its lane,
  not over the group, so its own posting moves the group once, the frame
  change reaches the tile, the shell pulls again, and the equal posting ends
  it there.

**Composition.** A posting's scope is
`base.and_then(layer).and_then(path)` (`Scope::and_then`: selections on one
column intersect, so a path value outside the base gives an impossible
scope, never a wider one). The layer is included only while
`[links] include_tile_filter` is on (the default; see
[configuration](configuration.md#theme-time-and-logging)), so a follower
shows the rows under the emitter's cursor as the emitter shows them; off,
tile filters stay local to their tile. An `:unscoped` emitter's base is
empty, matching what it shows. The base (`Frame::emit_base`) is:

- for a tile emitting into the group it follows, its lane's scope. Composed
  over the group's own scope it would narrow the group further on every
  pass, a ratchet no row could undo: its total row could never widen the
  group back;
- for a tile following another group, that group's scope, so a chain
  `A → B` carries A's selection into B;
- for a tile following nothing, its lane's scope.

**Re-pulls.** An emitter's base moves without the tile announcing anything:
a lane scope edit, the followed group moving, a pin. The shell's frame
observer therefore re-pulls every emitter whenever the frame's generation
has advanced since its last re-pull (`ShellView::repull_emitters`); equal
postings write nothing, so the pass is cheap and a chain settles after one
extra pass. Emitters are re-pulled oldest posting first (the frame keeps
them in last-posted order, a tile moving to the back when its posting
changes), so a group two tiles emit into stays on the one whose posting
changed most recently rather than on whichever tile id sorts last. Changing
`include_tile_filter`, from the settings dialog or a reload, moves no frame
number, so it re-pulls every emitter unconditionally.

**Loops.** A membership that follows one group and emits into another is an
edge between them; a loop of such edges (`A → B` and `B → A`, or longer)
would narrow every group on it a little more on each pass. `set_follow`
and `set_emit` refuse a change that would close one
(`Frame::closing_cycle`; the tile's own current edge is left out, since the
change replaces it), leave the frame untouched and put `would link B back
into A` on the status bar's notice. The link chooser asks the same question
before it closes: a row that would close a loop keeps the chooser open,
with the same notice, so another row can be picked. A restored session
whose records close a loop restores tiles in id order and drops the later
tile's emit, with a `geode::session` warning naming the tile and the edge.

**The NULL refusal.** A scope cannot say `IS NULL`, and leaving a NULL level out of the path would widen every follower
to all of that column's values, a plausible wrong answer. So a path through
a NULL or an empty value posts nothing and the frame records the column for
the tile (`Frame::link_refusal`), with its warning text formatted once as it
is recorded (`Frame::link_refusal_text`), so a standing refusal formats
nothing per paint. The tile's shared header paints it from
frame state as a warning in its cluster text, `group A not updated · book
is NULL`, for every emitting module without plumbing; it takes no press and
cannot be dismissed (a hidden refusal would hide its successor). It clears
with the tile's next pull that is not itself refused, when the tile leaves
or switches the group it emits into, and when the tile closes. A tile emitting into no group records
none. A NULL in a leaf row's own columns is not a refusal: that column is
simply left out of the path.

**The board** is derived, not stored: each group's board is rebuilt from the
last emission of every tile emitting into it, the latest post winning a key
(dataset plus document key). An entry leaves the moment its emitter stops
listing it, leaves or switches group, or closes, and a key another emitter
still posts is uncovered, not lost. The group's scope stays as last written
when an emitter leaves. A tile switching group takes its entries off the old
board at once and puts nothing on the new one until its next post, which the
shell pulls as it joins.

A reader holds a `BoardWatch` (`Frame::watch_board`, for a dataset or one
document key, or a key prefix at a part boundary) and compares its
`revision()`; `Frame::board_entry` returns the posted `BoardEntry` (its rows
and mark) and `board_gen` counts a board's changes. A key changes when its
entry arrives, leaves, or holds another allocation or another mark, so a
draft falling behind or being sent moves the watch with the same rows.
Board changes move only these revisions. They never move the frame's `data`
version, so a draft edited at typing speed does not requery
tiles that watch published data, and they are never staged behind a flip
barrier: a draft is not a publish. Watches are held weakly and reaped at the
next registration.

**Flips.** A flip barrier keys each awaited tile to its own identity
(`Frame::open_flip_each`), because a follower's scope generation is its
group's: enrolled under the lane's, its arrival would never match and every
flip beside a follower would wait out the 250 ms deadline. The shell keeps
two baselines, the active lane's versions and the four group scope
generations. When the lane moved, it answers with every visible tile, each
under its own reading, through `Frame::join_flip`: a barrier opened at the
same frame generation is joined, any other is replaced. The generation is
the frame-wide counter every lane and group write advances, so "same
generation" means "the same change": each window's `ShellView` observes the
frame and answers a lane change with its own visible tiles, and the second
window's answer must join the first's or the first window's tiles would no
longer be awaited and the two windows would flip apart. The barrier is one
per generation, not one per window, because the `flip` counter it releases
is frame-wide: a per-window barrier releasing early would promote the other
window's staged tiles before their answers arrived. A later edit advances
the generation and its answer replaces the barrier, so keys carried from a
workspace shown before (hidden tiles that submit nothing) never hold a new
flip to its deadline. When only a group's scope moved, it calls
`Frame::extend_flip` with that group's visible followers: an open barrier
keeps its other keys and its deadline and takes the followers under their new
identity, and with no barrier open one opens over those followers alone. A
group with no visible follower adds nothing and opens nothing. A follow
change opens no barrier; if a barrier already awaits the tile, its key is
re-identified (`Frame::reidentify`) so the tile's next answer still matches.
The group baseline is not re-seeded on a workspace switch: the numbers are
frame-wide, and re-seeding would swallow a group change whose notification is
still pending.

**The chooser.** `tile::link_group` (`mod+u`, the palette, and a click on the
status bar's `following` segment) opens the link chooser on the focused tile
(see [input and dialogs](input-and-dialogs.md#tile-log-and-column-choices)).
It lists the follow rows for a tile whose module follows and the emit rows
for one whose module emits. A tile that does neither (a timeseries tile) has
nothing to choose: no dialog opens and the status bar reads `this tile has
no link group to join`. A press on a tile's header link chip opens the
chooser on that tile: the chip queues `Frame::request_link_chooser`, since a
module never reaches the shell, and the shell's frame observer drains it,
focuses the chip's tile (it may not have held focus) and dispatches
`tile::link_group`. The press stops at the chip. The request moves no frame
version and so opens no flip.

**The chip.** A tile in a group shows a solid chip per group in its header:
the group's color as the fill, the letter and the role arrows as text floored
against that fill. `geode_shell::link::group_color` resolves each group's hue
(215, 25, 285 and 130 degrees) between the theme's anchors and floors it
toward 3:1 against the theme's background; the header paints it unchanged. A
sweep over every bundled theme holds each painted fill to that ratio, its
text to the 4.5:1 text ratio on that fill, and the four fills a minimum
distance apart. A custom theme is not swept and can fall short. The letter
is the identity; the color is a second cue.

**Session.** A tile's record carries `follow` and `emit`, and each group's
scope is saved under `[links.<letter>]` (see
[session format](#session-format)). A group keeps its last scope across a
restart: it is set on the group before any tile exists, so a restored
follower's first query reads it with no emitter present. Restored empty, a
follower that showed one position's rows would show the whole book under the
same chip until its emitter is pulled. A restored emitter is subscribed and
pulled once after the first render and then posts as it would live: its
cursor's path over its base, its base alone on a total row, nothing when it
has no cursor row yet or its path is refused. A group's board is not
session state: it is rebuilt from what its emitters post.

Moving a group's scope advances the frame generation the session writer
treats as dirt, but the writer compares its snapshot without the groups'
scopes, so a group's scope alone writes nothing: an emitting tile's cursor
does not rewrite `session.toml`. Every snapshot the writer does write, and
the close- and quit-time saves, carry each group's scope as it is then. After a crash a
group's scope is therefore the one in the last session write, which may be
older than the last one the group held.

**Known limitations.**

- The 3:1 guarantee for a chip's fill is measured against the theme's
  background, which is the tile's. A chip painted on any other surface is not
  covered by the sweep.
- A `:unscoped` blotter or pricer that follows a group ignores the group's
  scope, as it ignores the workspace's, while its header still shows the
  chip and the status bar still names the group.
- The vol-slice viewer reads a group's `cvi_params` draft. Other document
  kinds can be posted to the board but have no consumer in the shipped tiles.
- A market-data panel follows by underlying only: it takes the group
  scope's one `underlying_ref` and ignores the rest, and a scope naming zero
  or several underlyings leaves it on none. A panel that follows and emits
  into one group posts no scope there, only its board: the group's scope
  is whatever its other emitters post. Following one group and emitting
  into another, it posts its underlying over the followed group's scope.
- A blotter or pricer that follows and emits into one group re-posts when a
  requery moves its cursor (its cursor row vanished from the new rows), as
  it does for a cursor move the trader made. With a second emitter in the
  group (a linked pair), that delivery-driven re-post overwrites the other
  emitter's selection. Telling a trader's move from a delivery's would need
  a rule the emitters do not have yet.
- While an emitter's NULL refusal stands, its group keeps the scope it last
  posted, composed over the base it had then. If the emitter's base moves
  meanwhile (a lane scope edit, a pin or unpin), the group keeps a base the
  emitter has since left. Only the emitter's header warns; a follower shows
  no cue that its group is stale.
- A path level on a non-text column (the pricer's `strike`, `qty`,
  `barrier` or a shift column) is emitted like any other. A pricer
  following the group refuses it explicitly (`scope refused: 'strike' is
  not a text column, so it cannot be selected by value`); a blotter
  follower's SQL honours it.

## Module hosting and delivery

`TileContent` is the module boundary. An occupant supplies its key context,
handles actions and local commands, receives find events and deliveries,
reports focus ownership, and accepts visibility, stack state and its close
handle. Required methods make lifecycle obligations explicit for every
feature.

`Delivery` is an exhaustive enum. Adding a new outcome type forces every
occupant to decide how it handles that variant at compile time. Query, pricing,
series, upload, and text file outcomes route by tile key, as do vol board
(`Delivery::VolBoard`), history key listing (`Delivery::HistoryKeys`) and
calibration (`Delivery::Calibration`) answers, and so does a
distinct-values answer under a tile's key (`Delivery::Distinct`); answers
under the shell's own keys (`shell::is_shell_key`) never reach a tile. A
series fetch completion has no tile key and is broadcast to visible occupants
because several tiles may watch the same `(identity, source)` pair.

The app bridge supplies these deliveries from a coalescing mailbox. See
[requests and UI delivery](request-delivery.md) for admission/refusal,
stale-result handling, publication routing, and window lifetime.

A delivery that rebuilds a list tile's rows (a watchlist snapshot, a vol
board) goes through `geode_tile::rows::RowModel`, which the watchlist and
the VolMonitor tile run over their own row types. The cursor, a selection's
anchor and a restored cursor are held by name: a cursor the trader put on a
row follows it across the rebuild, a cursor nobody moved keeps its index,
and a restored cursor waits for the rows that hold its name. The vol
watchlist gives it a tree (group rows over members, in preorder): a sort
orders siblings under one parent, `/` keeps a group while a member under it
matches, and a collapsed group hides its members and keeps its row; a fold
hiding the put cursor's row rests the cursor on that group, and the row takes
it back when the group unfolds.

### Pages

`PageContent` and `PageFactory`, beside the tile seam in
[`module.rs`](../../crates/geode-shell/src/module.rs), host a surface that
replaces the tile surface instead of living in a tile. While a page is open
the tile surface, divider strips, drag catchers, and the command line are
neither built nor painted, and the page takes the tile surface's rect: from
the sidebar's right edge to the window's, and from below the toolbar (and
the historical as-of stripe) to the status bar. The toolbar, which is also
the window's title bar, the stripe, the sidebar, and the status bar stay,
and every toolbar control (scope field, chips, `+`, as-of chip,
grouping readout, pin) stays live over the page, so the frame's scope and
as-of stay visible and editable beside it. Modals, the palette, which-key,
the performance overlay, and notifications paint above the page as they do
above the workspace. A page owns its own inputs, has no `:` line, and
receives no deliveries. `geode-app` registers factories in a `PageRoster`; the shell
stays ignorant of any page's content, and a page changes application state
only through the `Diagnostics` request channels or the `ShellActions`
handle it was created with, never by holding `ShellView`.

The shell holds one page at a time, created by its factory on the first
open and retained for the window's lifetime so a round trip keeps its
state; only the open flag changes between toggles. Toggling a different
kind replaces the retained page after stashing its `serialize()` table, so
the replaced kind's state still reaches the next save and its next open.
A page opens through its registered `page::toggle_<kind>` action, from the
keymap, the palette, the sidebar button, or the status bar's diagnostics
summary, and closes through `page::close`, the same toggle, or any
`workspace::switch_N`, which closes the page and then switches. A toggle
naming a kind no factory registered logs a warning and opens nothing.

A tile opens the diagnostics page by queueing `request_diagnostics_page` on
the shared `Diagnostics` entity with a source name (its health chip does
this, naming its worst source); the shell's diagnostics observer drains it
through `open_page`, never the toggle, so the request only ever opens. The
shell then passes the source to `PageContent::reveal`, whether the page was
just opened or already open, so the page shows that source rather than the
section it last showed (the diagnostics page selects Sources at its row; the
default `reveal` does nothing). It begins as a dispatched action does: the crash
report's action tail records `page::toggle_diagnostics`, and the shell's
notice, stack list and add-filter menu expire. Under a modal it is then
refused with the toggle's `close the dialog first` notice.

While a page is open the key context stack is `page`, then the page's own
context, then `palette` when it is open. `workspace` and `tile` are absent,
so tile movement, dock, stack, `:`, and `/` bindings cannot fire into a
page; workspace switches are bound context-free for this reason. Action ids
the shell does not recognise go to the open page's `dispatch` instead of
the focused occupant. The palette still reaches every action id over a
page, so `ShellView::dispatch` refuses with a notice the ones that would
open chrome or change a layout the trader cannot see: the tile command
line, find, `tile::add` and every per-kind add action, `tile::open_with`,
`tile::context_menu`, `tile::autosize_columns`, and every `workspace::`, `dock::`, and `stack::`
action other than the workspace switches, which close the page first. The
refusal is one predicate in `input.rs`; `Close tile` over a page would
otherwise destroy an unseen tile with no undo.

`page::toggle_*` and `page::close` are refused with the close-the-dialog
notice while a modal is open: the dialog was opened over the page and
would otherwise be left over a workspace it did not come from. The modal
and palette routes take Escape first, so Escape reaches `page::close` only
with nothing above the page; see
[keyboard ownership](input-and-dialogs.md#keyboard-ownership). The page
sees `page::close` before the shell acts and may consume it by returning
`true` when it has something of its own to dismiss; otherwise the shell
closes it.

Opening focuses the page's handle; closing returns focus to the shell
root. A page reports `holds_focus` while one of its inputs owns the
keyboard, and its context then carries `mode == insert`: the insert route
consults the open page before any tile, so bare keys type into the input
and only chords resolve against the stack. A page's bare-key bindings
therefore live in a `mode == normal` table
([keymaps](keymaps.md#context-predicates)). Focus restoration after an
overlay closes, and after Escape or Enter in the scope field, goes to the
open page's handle (`focus_home`) rather than the shell root. A press on
bare chrome (the toolbar background, the sidebar, the status bar) can still
leave focus on the shell root; the page's bindings keep working there,
because the context stack follows the open page, not the focused element.
Chords typed in the scope field resolve
against `workspace` over a page as they do without one. A mouse open calls
`prevent_default` so the press cannot bubble to the shell root and take
the focus back.

Tiles beneath a page are hidden: the occupant reconciliation announces
`set_visible(false)` to every occupant, which releases their watched
demand, and `visible_tile_keys` is empty, so no flip barrier waits on a
tile nobody can see. Closing shows them again. A divider or tile drag in
flight is cancelled when a page opens.

The sidebar paints one button per registered page between the workspace
discs and the settings avatar, in roster order, with the factory's icon
and a tooltip naming the page and its toggle binding. The open page's
button takes the shown workspace disc's treatment and no pointer states,
because selected must stay distinct from hovered.

A page persists as `[pages.<kind>]` in the session file, written from
`serialize()` on the coalesced flush; a page-state change with no shell
action behind it still flushes, because the flush compares the snapshot.
Whether a page was open at quit is not saved; Geode starts in the
workspace. The restored tables are the app's (`ShellApp::parked_pages`),
not any window's: a page opening takes its kind's table from there on its
dispatch path (`take_parked_page`) and hands it to the factory, so a page
opened in a second window restores the session's record as the first
would; a replaced kind's last state goes back there (`park_page`), and a
closing window serializes the page it holds back there too
(`ShellView::park_page`, on `ShellEvent::WindowClosing`), so the table
survives the window. A table for a kind that never opens, or that no
factory knows, stays parked and is written back unchanged; a `pages`
entry that is not a table warns and is dropped.

## Diagnostics state and demand

[`Diagnostics`](../../crates/geode-shell/src/diagnostics.rs) holds operational
state beside the frame. The app bridge supplies data events; the shell
supplies config-load diagnostics. The model does no I/O or clock reads and
has no GPUI context. Callers supply timestamps and notify after mutation.
The [diagnostics page](features.md#diagnostics) prepares its own tables
from this state.

The combined `version` invalidates the cached status summary. `DiagVersions`
provides narrower counters so the page can ignore updates its selected
section does not read:

| Counter | Changes |
|---|---|
| `sources` | Source description, health/detail, poll times, ingest activity, stopped data threads |
| `data` | Publication events and catalog snapshots |
| `config` | Current config-load batch, batch history, retained data conditions |
| `log_levels` | Target-level settings |
| `perf` | Copied frame histogram, copied process memory reading, dropped-event count, and the mirrored overlay value |
| `reference` | A stored reference answer, a reference or poll refusal, or a changed reference-dataset list |
| `reference_published` | A publication of a dataset in `reference_datasets` (the page re-asks for the table it shows) |

Equal snapshots leave their counters unchanged; loading and publication events
always advance theirs. Frame as-of/config versions and log ring sequences are
separate inputs observed by the page. Catalog resource metrics and frame
requery statistics have no dedicated perf invalidation, so they appear on the
next perf-section rebuild.

The reload poll copies the frame histogram and the process memory reading only
while a page watches. The histogram copies when its count or maximum changes.
Memory copies on the first refresh after the page becomes watched, when
current moves past a hysteresis (the larger of 128 MiB and 5% of the copied
value), or when the displayed peak text changes; idle jitter under the
hysteresis never notifies. Memory is sampled and logged on every tick
regardless; see [memory instrumentation](performance.md#memory).

`set_catalog` stores the snapshot together with the arrival time its caller
supplies, `catalog_at`. An equal snapshot changes neither the counters nor
`catalog_at`: the page's header shows when the stored answer arrived, not
when the database was last asked, so a repeat answer that changes nothing
does not move it.

Source health remains absent until the first report, even if description or
poll events created the source entry. Unreported sources do not contribute to
the status summary. A changed health or detail records a transition, including
recovery, with the most recent 16 retained per source.

Each source's description carries the dataset it loads into
(`SourceSummary.dataset`, from `SourceSpec.dataset` at attach). A tile asks
`health_for_datasets` or `health_for_sources` for a `TileHealth`: the worst
unhealthy source it reads by `Health::severity`, the lowest name on a tie, the
reason (the health's own, else the source's detail) and how many other read
sources are also unhealthy. Only described, reported sources count for the
dataset question; Ok and Pending are silent; an unknown dataset or source is
ignored.

Config loads replace the current diagnostic batch; a clean load clears it and
an identical load adds no history. The model retains the latest 16 changed
batches, including the current one. Data-layer conditions append separately,
deduplicate against retained entries, and keep at most 256; above that the
oldest warning or info is evicted first, and an error only when nothing but
errors remains, so a flood of benign warnings cannot hide schema drift or a
worker failure. Config reloads do
not clear them, and they have no per-condition resolution operation. The
summary counts current config errors and retained data errors independently;
history is excluded. Cache hits share an `Rc<str>` without copying text.

Catalog demand has two lifetimes. `watch` registers a visible page and queues
its initial refresh; publications and visible as-of changes queue watched
refreshes. The last `unwatch` clears that pending demand. `request_catalog`
records an explicit consumer's request, which survives diagnostics hiding.
When both are pending, `take_catalog_request` consumes them together as
explicit demand, preserving its retry policy.

Reference demand has the same two lifetimes. `reference_datasets` lists the
startup schema's reference-family datasets in declaration order; the bridge
sets it at attach and it does not change while Geode runs, because the data
service serves the schema it started with. `request_reference(dataset)` queues
a read only while a page watches, and the last `unwatch` drops it, so a hidden
page costs no database read. `request_poll(dataset)` is an explicit poll-now of
the snapshot source filling that dataset and is queued whether or not a page
watches. The bridge submits a reference read under `DIAGNOSTICS_KEY` with the
active frame's as-of and a fresh tag, and stores only the answer carrying the
latest tag in `reference`; an older answer cannot replace a newer one. It
neither retries nor re-asks: the page reads a stored answer whose `as_of`
differs from the frame as `Loading` and asks again on the edges below.
A refused reference or poll submission sets `reference_refusal` to a
`ReferenceRefusal` naming the dataset, a reason (`Busy` names `r` to retry;
`Stopped` says the service stopped) and its `ReferenceLane`, so the page shows
why nothing arrived. Each lane clears only on its own success: an answer for
the dataset clears a `Read` refusal, and `note_poll_submitted`, which the
bridge calls when a poll is accepted, clears a `Poll` refusal, because a read
answer says nothing about whether the sources were polled. The page asks for a
reference read only on edges (section or page shown, as-of change, dataset
change, `r`, a `reference_published` bump), never because `reference` moved
or the stored answer is stale, since a refusal bumps `reference` and asking
on it would loop.

Two request channels let the page change application state without
holding `ShellView`. `request_level` queues a target and level; the shell
drains it, applies the new `[log]` levels to the log control, and persists
them to the user layer. `request_overlay_toggle` queues a flip of the
performance overlay. The shell sets the overlay through one door for both
the keyboard action and the drained toggle and mirrors the value back with
`set_overlay_visible`, which advances the `perf` counter so the page's
switch repaints; the switch and the overlay cannot disagree. Request
methods do not notify observers themselves; the caller notifies in the
same entity update.

Demand changes do not advance data versions. Callers must still notify in the
same entity update so the bridge observes them. The bridge allows one catalog
request in flight, coalesces follow-up demand, and retries busy-refused or
failed requests with a delay. A request refused because the data service has
stopped drops its demand instead: nothing can serve a retry. It reads the
current frame as-of when submitting.

Histogram copying is limited to watched diagnostics and changes in sample
count or maximum. This keeps idle polling from causing needless repaints,
but misses changes solely to discarded-idle counts or a reset/refill that
reproduces the same count and maximum.

### Stopped threads and refusals

`Diagnostics::stopped` lists data threads that died despite containment (a
`DataEvent::ThreadStopped`), in report order, each with its spawn name, a
readable label (`thread_label`: `data service`, `ingest`, `discovery`,
`pricing`, `query worker N`, `fetch <source>`, `subscription <source>`,
`egress <target>`), the reason, and the arrival time. `note_thread_stopped`
records each thread once — a redelivered report is a no-op — rebuilds the
prepared `StoppedSegment`, and advances the `sources` counter. Nothing
removes an entry: a stopped thread stays stopped until Geode restarts, so the
segment never clears.

The stopped segment is the first thing on the status bar's left side, before
the count prefix, in the danger tone. Its text is one of:

- `<label> stopped` for one thread, for example `ingest stopped`;
- `N data threads stopped` for two or more;
- `data service stopped — restart Geode` whenever the request loop
  (`geode-data`) is among them, including a service that failed to open. The
  loop outranks the rest, because every other count on the bar then
  describes a service that no longer runs.

The tooltip carries the reason: the one thread's reason; `label: reason`
pairs joined by `; ` for several; or the loop's reason followed by `; also
stopped: …` naming the others. Its detail line reads `click to open
diagnostics`. A click takes the diagnostics summary's route: it dispatches
`page::toggle_diagnostics`, the same action as `mod+d` and the sidebar's
diagnostics button, so the diagnostics page opens over the workspace (or,
already open, closes). The page keeps whatever section it was showing.

**Known limitation:** the page's Sources section does not list stopped
threads; the segment's tooltip is where the reason is read, and the
segment stays on the status bar whatever the page shows.

### The store-waiting segment

While the app's store open waits for the background collector to hand the
store over ([the app's open](data-path.md#the-apps-open)), the status
bar's left side shows `store: waiting for collector`, after the stopped segment
and before the count prefix. It is muted, like ingestion activity, and the
same indeterminate strip along the bar's top edge runs while it shows (one
strip, whether a load, the wait, or both are under way): the open is
progressing, not failing. Its tooltip reads `the background collector
(PID n) is handing the store over`, without the PID when DuckDB named
none. It has no click action and nothing to act on, so it needs no
keyboard route.

`Diagnostics::note_store_waiting` (from `DataEvent::StoreWaiting`) records the
wait and prepares the `StoreWaitingSegment` text and tooltip;
`note_store_opened` (from `StoreOpened`) clears both and advances the version
only when a wait was recorded. Both events share one mailbox key, so a burst
that ends in `StoreOpened` shows nothing. `StoreOpened` is sent when
DuckDB's open succeeds, before the DDL and workers run. A wait that fails,
like a failure after `StoreOpened`, ends in the request loop's
`ThreadStopped`: `note_thread_stopped` for `geode-data` clears the wait,
and the danger stopped segment's tooltip carries the lease error as `data
service failed to open: …`, followed by `another Geode window has this
store open` or `the background collector did not release the store
within 15 s (PID n)` (15 s is `DEFAULT_STORE_DEADLINE`).

`Diagnostics::refused` holds the data handle's cumulative count of `Busy`
refusals since launch (submissions turned away by a full request queue);
`Stopped` refusals are not counted: they describe a service that is gone,
not one that is behind, and the stopped segment already says so. The status summary shows it as `N refused` after `N dropped`
(dropped app-bridge events), omitted at zero. `note_refused` advances only the
combined version; no page section shows the count.

**Known limitation:** the bridge reads the refusal total only when it drains
an event, so a refusal made while no events flow appears at the next event.

## Persistence and configuration

### Session format

`session.toml` in the user configuration directory stores layout and transient
state. It is loaded once at startup and excluded from configuration reload
change detection. Theme and other durable preferences live in layered config.
With no configured session path, the shell skips persistence.

The writer emits `config_version = 1` and these records:

| Record | Contents |
|---|---|
| `active` | Workspace index, 1–9: the one the oldest open window shows, which the first window of the next run opens on |
| `workspaces.N` | Main tree, focused tile, optional fullscreen tile, and focused region |
| `workspaces.N.docks.<side>` | Left, right, or bottom dock tree, focused tile, visibility, and size |
| `workspaces.N.tiles.<id>` | Module name, its opaque state table, and the link groups the tile is in: `follow` and `emit`, each a group letter `"a"` to `"d"`, written only when set |
| `frame` | Dimension selections, named-expression references, text/expression scope, grouping (`slot`, or `ad_hoc` with `grouping = "ad_hoc"` while the ad hoc chain is active), as-of, and `loaded_from`, the saved scope the lane's scope was last loaded from or saved as |
| `workspaces.N.frame` | Pinned lane for workspace N (same fields as `frame`); present iff workspace N is pinned |
| `links.<letter>` | One link group's scope, under `scope`, in the encoding `frame` uses for its own (dimension selections, text, expression, named-expression references); written only for a group whose scope is not empty, and an absent table reads as an empty scope |
| `palette.usage` | Per-row usage count and last-used timestamp |
| `pages.<kind>` | One opaque table per page kind from `PageContent::serialize`, kept for kinds that never opened this session; the diagnostics page writes its `section` |
| `windows.K` | One open window per record, K its 1-based registration position (the order in `ShellApp::windows`): `workspace`, the index it showed; `display`, the platform display id, when known; `bounds = { x, y, w, h }`, the window's frame in logical pixels, what `Window::window_bounds` reports, which is the restore frame while maximized or fullscreen, when known; and `maximized = true` while it was. Fullscreen is not recorded. A file with no usable record opens one window on `active` |

`ad_hoc` holds the lane's stored chain whenever one exists; `slot` is
omitted while the chain is active. A malformed `ad_hoc` warns and is
ignored, and `grouping = "ad_hoc"` without a usable chain warns and falls
back to `slot` when one is present, else to each view's own grouping. A
restored chain is checked against the groupable columns like a reloaded
one. Each pinned workspace's record restores its own ad hoc chain, or none;
a pin made at runtime copies the shared lane's.

`loaded_from` is restored only when a saved scope of that name still exists;
otherwise it is dropped with a `geode::session` trace. A value that is not a
non-blank string warns and is ignored. A pinned workspace's record restores
its own provenance, or none, never the shared lane's.

Trees use recursive `leaf`, `split`, and `stack` nodes. Splits store orientation,
children, and ratios; stacks store tile IDs and the active member index. All
materialized workspaces are saved, including empty ones. Default docks, empty
module state, empty usage history, an empty pages table and a window table
with no record are omitted. Only
tile records whose IDs belong to the workspace's main or dock trees are
written. Whether a page was open is not recorded.

The legacy dock `tile = N` encoding loads silently as a single-leaf tree. If
both `tile` and `node` appear, `node` wins with a warning. Unknown keys are
ignored during loading and lost on the next save; serialization reconstructs
the document and does not preserve comments. See
[`session.rs`](../../crates/geode-shell/src/session.rs) for the node encoding.

### Recovery and restoration

A missing file starts a fresh session without warnings. An unreadable file,
invalid TOML, or rejected session starts fresh with warnings logged by the app.
A missing version warns and assumes version 1; any other present version value
rejects the session. Loading and recovery do not rewrite or back up the file;
a later save replaces it with the current state.

| Problem | Recovery |
|---|---|
| Invalid workspace index, workspace shape, or main-tree structure | Reject the entire session, including tile records, frame state, and usage |
| Positive finite split ratios with valid arity | Normalize the ratios |
| Repeated/already-claimed stack members, invalid active index, or fewer than two surviving members | Prune members, reset the index, and collapse or remove the stack as needed |
| Dangling focus or fullscreen ID | Drop the reference; give a nonempty tree a valid focused tile |
| Invalid dock subtree | Drop that dock's tree with a warning; retain the workspace |
| Duplicate dock tile claims | Main trees take priority, then earlier docks; prune duplicate dock claims with warnings |
| Hidden focused dock | Choose a fallback region; visible empty docks remain valid focus targets |
| Main fullscreen combined with dock focus | Clear fullscreen and keep dock focus, with a warning |
| Malformed or locally dangling tile record | Warn and drop the record |
| A tile's `follow` or `emit` is not a string or names no group | Warn and read that key as unset; keep the tile, its module and its state |
| `links` is not a table, a key under it names no group, a group's entry or its `scope` is not a table | Warn and read that group's scope as empty; the other groups and the rest of the file still read. A scope's own fields recover as `frame`'s do |
| Invalid optional frame or palette data | Retain usable fields/entries and warn for the errors their readers report |
| `workspaces.N.frame` is not a table | Warn; the workspace restores unpinned |
| `windows` is not a table | Warn; no window record is restored |
| A `windows` key that is not an integer, a record that is not a table, or a record whose `workspace` is missing, not an integer, or outside 1–9 | Warn and skip the record |
| A window record claims a workspace a lower K already claimed | Warn and skip the later record: two windows cannot show one workspace. Records are read in K order, whatever their order in the file |
| A window record's `display` is not a non-negative integer; its `bounds` is not a table or lacks a numeric `x`, `y`, `w` or `h` (integer or float); its `maximized` is not a boolean | Warn and read that field as unknown, unknown, or `false`; keep the record |
| A window record's open is refused at startup (its index is shown by an earlier record's window; the opener failed) | Warn and skip the record; the other records still open. With none opened, one window opens on `active` |
| A window record's display is no longer attached | Open the window on the primary display, its recorded size at the primary's origin plus the cascade offset (see [Opening windows](#opening-windows)) |
| A window record without `display`, or without `bounds` | Open the window with the platform choosing what the record lacks: no display, and the recorded frame alone is asked for; no frame, and the recorded display alone |

Frame restoration parses scope expressions but does not validate columns
against the current schema. Invalid slots, expression syntax, date strings,
and non-array dimension entries warn; some wrong-type fields and non-string
dimension values are silently ignored. `Scope::impossible` is not persisted.
`named` restores as an ordered, deduplicated list of strings the same way a
saved scope's does — a non-array value warns and is dropped, but names are
kept without checking they are defined; a missing or invalid one becomes the
frame's resolution error on the next query rather than failing restoration.
The shell applies scope, slot, and as-of, then clears scope history. Undo/redo
history and recent publishes start fresh; saved scopes come from config.
A `workspaces.N.frame` table is read by the same reader, so a partial record
keeps its usable fields. Each restored pinned lane is pinned, filled, and has
its scope history cleared like the shared one, before the flip baseline is
seeded, so a restored lane never reads as just changed. Its active slot is
cleared before the recorded one applies, so a recorded slot that is now empty
leaves the lane with no slot rather than the shared lane's. A pinned record
whose workspace the restored layout lacks is skipped with a warning; this is
a defensive check, since one session read supplies both the layout and the
pins and cannot produce such a record.

The shell creates occupants from restored records through the module roster.
Only the factory matching a record's module name receives its state. An
unavailable module displays a placeholder and retains the original record for
subsequent saves. Closing the tile discards it; filling the placeholder replaces
it with the new occupant's state. Restored IDs seed subsequent tile allocation
so ordinary additions do not reuse them.

A record's `follow` and `emit` are applied to the frame before any occupant
exists, so a restored follower's first query is already scoped by its group.
They are applied only to a record whose module has a factory and whose tile
is placed in some workspace, on screen or not: any other tile will never have
a module occupant to end the membership. A record behind a placeholder keeps
its two keys as read and writes them back on every save, so the membership
returns with the module. A restored `follow` on a tile whose module does not
follow, and a restored `emit` on one whose module does not emit, are cleared
once the occupant exists. A restored membership that would close a loop of
groups drops the later tile's emit (see [link groups](#link-groups)). A
restored emitter is subscribed, and its emission pulled, after the render
that created the occupants: pulled between two
occupants of one pass, a follower would start on a different scope according
to whether its tile id sorts before or after its emitter's. Restoring a
membership moves no lane version and no group scope generation, so it opens
no flip.

Each `links.<letter>` scope is set on its group before the memberships are
applied and before the flip baseline is seeded, without a notification. It
draws the group a scope generation from the frame's counter like any group
scope write; because the baseline is seeded after it, the restored scope is
not read as a change and opens no flip.

### Saving and failure behavior

Workspace actions mark the app's layout state dirty and return without
session file I/O. The writer is the app's (`ShellApp::take_dirty_session_write`,
`ShellApp::save_session`): one loop, one writer, one snapshot over every
registered window's records (its tiles and its one retained page) and the
parked ones (`parked_tiles`, `parked_pages`), however many windows are
open. The app's reload watcher checks for a session snapshot on its 500 ms
tick, before any configuration-scan early return, from the app entity's own
update and never from inside a window's, since the snapshot reads every
window's view. It
also compares serialized module state, the frame's generation counter, and
palette usage versions, so those changes can trigger a save independently of
layout dirt. This is periodic coalescing, not a timer reset after each
action; other work adds to the interval. A link group's scope moves with an
emitter's cursor and advances the frame's generation each time, so the
snapshot is compared, as text without the `links` tables, with the last one
extracted, and an equal one is not written again. A group's scope alone
therefore never causes a write; the text handed to the file includes the
`links` tables whenever one is written.

Each snapshot and each final save first collects one placement record per
registered window from the live windows (`ShellApp::window_records`: the
shown index, display and bounds, in registration order), then builds the
text. Reading a window's bounds updates it and needs `&mut App`, which no
read lease on the app can share, so the final save is an associated
function, `ShellApp::save_session(app, current, cx)`: the records are
collected under a short update of the app with nothing else inside, then
the app is read once to build and write. `current` is the window whose
update the call runs inside: the should-close hook passes its own, whose
bounds are read from the `Window` it holds because a window cannot be
updated again from within its own update, and without which the usual way
of quitting would record no window; the quit hook and the watcher pass
`None`. A window move or resize marks the session dirty through the
view's bounds observer (`observe_window_bounds`, a platform event path,
never the draw pass), so the new bounds reach the file with the next
periodic snapshot or the final save. A registered window that shows no
workspace, or whose handle no longer updates, is skipped with a warning or
a debug line rather than failing the save.

Snapshot collection and TOML serialization run on the UI thread. The watcher
awaits the file write on the background executor before continuing its loop.
The layout dirty flag clears before serialization, and comparison baselines
advance when serialization succeeds, before disk I/O. A failed write is logged
but does not retry unchanged state on the next tick. A serialization failure
leaves comparison baselines unchanged, but a layout-only change can lose its
dirty flag. These baselines track extracted snapshots, not confirmed saves.

The session is saved synchronously, regardless of dirty flags and with the
link groups' scopes included, when the last window closes and when the
application quits. Every window carries the same should-close hook,
installed by the opener as the window opens (`bridge::attach_window`), and
what a close means depends on whether another window stays open
(`ShellApp::is_last_window`). A close that leaves another window open
parks and writes nothing: the hook deregisters the window while it still
stands (`ShellApp::window_closed`), so its page, if it holds one, is
serialized into the app's parked pages and its occupants park with a live
context (`park`, which lets a module queue its unsaved work, then the
record, then `closed`); their records wait in the app's parked tiles for
the next window to show the workspace or for the next save, the page's
for the next open of its kind, the remaining
windows carry on, and the session file changes only at the next periodic
snapshot or the last close. The last window's close saves: the session
first, then unsaved pricer sheets, in the order the quit hooks run them,
and only then deregisters the window; the close then proceeds and Geode
quits on every platform (`QuitMode::LastWindowClosed`). The order is the
guard against an empty save: gpui removes a closing window before it runs
the quit hooks, and the window's view and occupants go with it unless a
host still holds the view, so a snapshot taken then would write the layout
with that window's tile records missing, and the next start would restore
empty tiles over the close's save. `ShellApp::save_session` therefore
writes nothing while no window is registered, and a save after the
deregistration would be that nothing. The last close's save includes the
records earlier closes parked, so a workspace closed with its window
earlier in the run is restored with its tiles. The quit hook saves once,
from the app entity, and walks no windows: on an explicit application quit
(Dock Quit, logout) no should-close runs, every window is still registered
with its occupants live, and that one save covers all of them; after the
last window's close the hook finds the registry empty and writes nothing,
so the session is written once either way. A view a host still holds past
its window keeps its occupants with it, so a save it does reach writes
that window's own records, not placeholders.

Limit: on Linux with client-drawn decorations, gpui-component's `TitleBar`
close button removes the window directly and never runs should-close, so a
close there loses session changes since the last periodic snapshot, as it did
before. Linux is not a target platform.
Session writes use the shared atomic replacement primitive: a unique sibling
temporary file, file sync, then rename. Readers see a complete old or new file;
the directory is not synced, so durability across system failure is best-effort.
Errors can leave temporary files. Session writes bypass the configuration
submission queue and transaction lock. Neither the close nor the quit save joins an in-flight
periodic save, so the last rename can leave an older snapshot on disk. Separate
processes writing the same session path likewise have no ordering guarantee.

### Configuration writes and reloads

The [configuration-dialog contract](configuration-dialogs.md) covers draft
ownership, stages, validation, inherited objects, and the boundary between
local application and successful persistence.

Runtime configuration writes target only the user layer. `config_write` is
the common door for ordered, atomic edits. Accepted writes to one directory
run in submission order on the background executor. The target file is parsed
before editing, temporary files live beside it and do not end in `.toml`, and
rename exposes either the old or new complete file to the reload poll.

### The config door

A module never writes configuration: it queues whole-object edits through its
tile's handle with `FrameRef::queue_config_edits`, which stamps the tile as
each edit's `origin` and notifies the frame, so no caller forgets the notify.
Each `ConfigEdit` names a document, an object, and the whole new value, or
`None` to remove the user layer's object. On its frame observation the shell
drains the queue into the object dialogs' pending batch, with the same 250 ms
debounce, user-layer promotion and revert on failure, so a burst of edits from
a tile becomes one write and one reload, and a later edit to the same object
replaces an earlier one. The write reaches tiles through the reload it causes;
queuing moves no frame version.

A tile asks for one of the shell's own actions the same way: a module cannot
hold the shell view, and no other route carries a tile's request for a named
action (pages hold a `ShellActions` handle; tiles do not). `FrameRef::request_action`
queues `(tile, action)` on the frame (`Frame::request_action`; a handle bound
to no tile asks nothing) and notifies. The shell's frame observer drains the
queue right after the config edits and runs each request through the same
`dispatch` a bound key takes, so the shell's arms and then the tile's own
`dispatch` are consulted in the usual order — but only for the focused tile:
the action acts on the focused tile, so a request from any other tile would
act on the wrong one, and is dropped with a `geode::shell` debug line. The
Calibration tile's `⋯` menu `Open stage` row uses it to run
`config::calibration`, whose binding `enter` resolves in the shell before the
tile sees the key. The shell's `config::calibration` arm offers the action to
the focused tile's `dispatch` before it opens anything: a tile answering
`true` has opened a view of its own for the cursor's stage (the Calibration
tile's fit view for a `kalman_fit`), which the shell cannot tell from a stage
the dialog edits, so the tile has to be asked; one answering `false` gets the
dialog exactly as before. Only a tile whose `config_object` names the
calibration document is asked: any other tile's `dispatch` would read the
id as foreign and might close its own editor or notices in passing. The tile's `a` relies on the drain order as well: it holds
the seeded new stage as `pending_add`, requests `config::calibration`, and
clears the seed on its own next frame notification, which is sound only
because the shell's frame observer is registered before any tile's
(`ShellView::new`, ahead of the first occupant) and so reads
`config_object` and dispatches the request in the same notification, before
the tile's observer runs.

Setting an object whose winning copy comes from the desk or builtin layer
forks it as an object-dialog edit does: the shadowed copy is recorded in the
user `overrides.toml` sidecar in the same batch, so drift and the `r` revert
see it. Whether an object is inherited is read with the pending batch folded
in, and with earlier edits of the same drain applied, so an object forked a
moment ago is already the user's and a second edit neither forks again nor
overwrites the recorded baseline.

The tile that asked hears the outcome through the frame: a fork posts
`TileNotice::Forked` (`copied '<name>' to your config — Revert… restores the
<layer> copy`, naming the layer the copy shadows; not the dialogs' wording,
whose `r` no tile binds), and a refusal posts
`TileNotice::Refused` once per tile per drain. The shell posts from a deferred
update and then notifies the frame once; the tile drains its own notices with
`Frame::take_tile_notices` on that notification. Notices live on the frame,
not a lane, so a pin or unpin keeps them; closing the tile drops the ones it
never took, so they neither accumulate nor reach a later occupant under the
same id. An edit with no origin forks the
same way but tells no one. With no writable user directory nothing is queued
and the refusal also shows as the status bar's configuration write error.

The door does not validate. A caller validates the object before queuing it
(a classification through `geode_core::classification::validate`). An edit
whose in-memory reload is rejected, keeping the last good configuration, is
still written to the user file; the status bar then reports
`saved to disk · rejected by the merge` with the error count.

A tile shows its edit before the write, so the batch remembers each origin
tile once and tells it when its edit is not what is in force: a failed write,
which reverts memory to the batch's start, posts `TileNotice::Refused` with
the status bar's `config not saved — reverted: …`, and a written batch whose
merge was rejected posts `saved to disk · rejected by the merge — showing the
configuration in force`. Either goes to every tile whose edits joined the
batch, deferred and followed by one frame notification, as the drain posts.

Hot reload keeps the last valid configuration when a changed document is
rejected by the file, modifier, clock, or keymap checks. Later typed readers
do not roll back the whole reload. Every accepted reload advances the frame's
config revision and republishes `Chords`; the other module-visible globals
update only when their values change. See the
[reload contract](configuration.md#hot-reload) for detection, validation,
notification ordering, and restart requirements.

## Presentation rules

Shared builders own repeated shell presentation: semantic chips, list rows,
control interaction states, colors, and the rem-based geometry scale. Use
stable domain-derived element IDs. A list row paints its highlight and
hover through `listrow::paint_row`, which takes only an identified
element: gpui repaints on a hover transition only for an element with an
id, so an id-less row's hover fill lags the pointer until an unrelated
repaint. Stateful inputs, lists, and tables are
created once and retained rather than rebuilt during render.

Every pressable element on the toolbar calls `occlude()`. `TitleBar`
starts a window move from any press that reaches its own hitbox, even one
a child has already handled. On Windows its drag area also answers the
caption hit test. Occluding keeps both from seeing a press on a control,
so dragging in the scope field selects text. Only bare title-bar space
moves the window.

Theme values provide colors and radii. Chrome geometry is authored against
the rem scale so application zoom changes the interface coherently. Prepared
models and caches must include every value that can change their output,
including theme or rem revisions where geometry is involved.

## Verification and limitations

Pure tests cover tiling, key resolution, frame transitions, parsing, and
ranking. GPUI context and window tests cover focus, keyboard and pointer
routes, dialogs, occupants, and persistence. Tests should exercise the public
interaction route for focus-sensitive behavior; calling an internal mutation
does not prove that keys reach it.

The `test-support` feature exposes the recording occupant and test accessors
used by feature crates. CI builds that feature explicitly. Visual facts still
require a real-window display check when headless tests cannot observe color,
exact geometry, or animation.

See the [geode-shell crate README](../../crates/geode-shell/README.md) for the
module map and commands.
