# Geode Calibrator — UI specification and migration guide

Date: 2026-11-26. Supersedes `2026-11-24-geode-calibrator-ui-design.md`.

**Who this is for.** An agent (or engineer) who has already built a working
calibrator UI in a fork of geode and is now asked to bring its user experience
in line with this design. You have not seen the conversation that produced
this document; everything you need is here and in the mockups beside it.

**What is being asked.** Keep your backend, protocol, data model and real
parameter lists. Change what the operator sees and does so that it matches
this document. Section 15 says how to go about it.

**Mockups.** Twelve artboards, lettered A–L, in `mockups/` beside this file.
Each exists twice:

- `<letter>-<name>.png` — the picture, at twice its nominal size. Look at
  these first.
- `<letter>-<name>.html` — the same artboard as a self-contained page that
  opens in any browser, with no network or script. It is plain HTML with
  inline styles: read it for exact sizes, grid templates, hex values and
  copy.

| | File | Shows |
| --- | --- | --- |
| A | `A-Scan` | Scan with the inspector open |
| B | `B-Cockpit` | Cockpit: CVI slice with a draft |
| C | `C-Replay` | Cockpit in replay, Metrics tab as the time axis |
| D | `D-TermArb` | Centre split: Term over Arbitrage |
| E | `E-BoxRepo` | Centre and right pane for Box/Repo |
| F | `F-ScanGrouped` | Scan grouped by profile, inspector hidden, selection, y/n bar |
| G | `G-ScanDialogs` | Jobs… dialog, Columns… chooser, filter and empty states |
| H | `H-DraftStates` | Cockpit header in every draft, trial and push state |
| I | `I-Compare` | Comparing parameterizations on the Slice |
| J | `J-Levels` | Settings levels, Set at tags, parameter and exclusion rows |
| K | `K-AsOf` | As-of control, Scan in replay, connection states |
| L | `L-Language` | Tones, glyphs, line grammar, sizes, number formats |

**How to read the mockups.** They are the reference for layout, density,
tone and wording. Every number in them is invented, and so is every
parameter, hyperparameter and data-setting name. Use your real names and
lists. Hex colors are one theme (Kanagawa Wave); the app reads theme tokens.

**Markers.** **(owner)** is the owner's decision and is not to be changed
without asking them. **(call)** is the designer's judgment; follow it unless
your real system makes it wrong, and if so say why and ask.

---

## 1. Intent

`geode-calibrator-app` is the control surface for a vol calibrator that runs
as a separate process. An operator uses it to:

1. see, across a few thousand underlyings, whether anything needs attention
   and why;
2. open one underlying and understand its fit;
3. change what is fitted and how, safely;
4. look back at how the fits behaved earlier.

The calibrator fits, per underlying, one or more **vol parameterizations**
(CVI, Quartic, more later) and the **box and repo curves** (parametric,
up to about 20 parameters, fitted by a Kalman or extended Kalman filter to
forward and box rates implied from option quotes).

## 2. What makes this design what it is

These seven ideas are the design. Most of the detail below follows from them.
When this document is silent, decide by them.

1. **One context, many views.** The app is always showing one as-of time,
   and the Cockpit is always showing one underlying, one active model, one
   expiry cursor and one draft. Every pane is a view of that one context.
   No pane has its own underlying, its own time, or its own copy of a value.
2. **A healthy universe is quiet.** Emphasis is a budget spent only on what
   needs a person. An ok row has no color. If the screen is busy when nothing
   is wrong, the operator stops seeing it when something is.
3. **Say why, in words.** Wherever the app flags something it also says what
   and why in a sentence: `Upload held: 2 butterfly · RMSE above 25 bp`.
   Never a red dot the operator has to investigate to understand.
4. **Nothing reaches the calibrator by accident.** Edits collect in a draft.
   The server fits the draft on request and publishes nothing. Only an
   explicit, confirmed Push changes the live calibrator. The draft is one
   visual tone everywhere, so the operator can always tell tried from live.
5. **Every value says where it comes from.** A setting resolves through
   `default → profile → underlying → expiry`, and each row carries the name
   of the level that set it. Editing wider than one underlying says how many
   underlyings it reaches before it happens.
6. **The past is unmistakable.** Replay rewinds the whole app, says so in
   three places on every screen, and cannot push.
7. **Keys first, pointer equal.** Every action has a key and a visible
   control. The footer always lists the keys that work right now.

### Non-goals

A tiling or docking workspace (the pages are fixed). Hosting calibrator panes
inside geode. Editing the multistage pipeline graph. Authentication.
Multi-user editing beyond the changed-underneath check in section 9.

### Anti-goals (a build that does these has failed, even if it works)

- An experiment that reaches consumers before a confirmed Push.
- A plausible wrong picture: chart, parameter pane, arbitrage grid and
  metrics describing different underlyings, models, expiries, drafts, quote
  ticks or times. A pane that cannot be current says so.
- A past state mistaken for live.
- A healthy universe that looks busy.

## 3. Vocabulary

Use these words in the UI, exactly.

| Word | Meaning |
| --- | --- |
| **Job** | One model on one underlying (SX5E · CVI), running continuously. |
| **Model** | A vol parameterization (CVI, Quartic) or Box/Repo. |
| **Live fit** | What the calibrator last produced with its current settings. |
| **Draft** | Unpushed edits for one underlying and model, held in the app. |
| **Trial** | A fit of the draft, run by the server on request, published nowhere. |
| **Push** | Applying a draft to the live calibrator. Operator's act. |
| **Upload** | The calibrator sending fits to prod. Calibrator's act; it may **hold** an upload, for example on an arbitrage violation. |
| **Profile** | A named group of underlyings sharing settings. One per underlying. |
| **Level** | Where a setting is set: default, a profile, an underlying, an expiry. |
| **Mode** | Per-expiry treatment: Fit, Hold, Ignore, No upload. |
| **As-of** | The time the whole app is showing: Live, or a past instant. |
| **Replay** | Being at a past as-of. |

Job states: `ok`, `stale`, `failed`, `paused`, `off`. Push and Upload are
never used for each other.

## 4. Window

One window. Top to bottom: toolbar (30 px), replay stripe (24 px, only in
replay), the page, footer (24 px). No tiling, no docks, no tabs of documents.

**Toolbar**, left to right: app name; page switch `Scan` / `Cockpit` as a
two-segment control with its keys `1` `2`; spacer; server chip; as-of button.

- Server chip: `<host> · connected · <n> jobs`, quiet tone. Other states in
  section 12.
- As-of button: `Live HH:MM:SS ▾` normally; `As of HH:MM:SS ▾` with an
  attention-tone border and text in replay.

**Footer**: left, the keys valid for the focused pane, as `Kbd` chips each
followed by a verb; right, one line of read-out for the thing under the
cursor (`Put wing · 0.62 live · 0.71 draft`). The key list changes with
focus. It is the operator's only key reference, so it must be true.

**Pages.** `Scan` and `Cockpit`. `1` and `2` switch from anywhere outside a
text field. Each page keeps its state while the other is shown.

## 5. Scan (artboards A, F, G)

Purpose: see whether anything needs attention.

### 5.1 Layout

Scan bar (32 px), then the table, with the inspector on the right when
shown. Scan bar, left to right: filter field (`/ Filter underlyings`);
`<n> underlyings`; `<n> need attention` in the attention tone (omitted at
zero); grouping and sort as quiet text (`grouped by profile · sorted by
attention`); spacer; `<n> selected` (omitted at zero); buttons `Run now`,
`Pause` (reads `Resume` when everything targeted is paused), `Jobs…`,
`Group ▾`, `Columns…`, `Inspector`.

### 5.2 Table

Virtualized, one row per underlying **(owner)**, 24 px rows. `Underlying` is
frozen at the left; the rest scrolls horizontally. A two-line header: a group
line naming each model over its columns, then the column names.

Column catalogue. Default-visible ones are marked ●.

| Scope | Column | Format |
| --- | --- | --- |
| row | ● Underlying | name, weight 600 |
| row | Profile | name |
| per model | ● Status and age | glyph, word, age: `● ok 2 s` |
| per model | ● Error | whole bp. RMSE for vol; residual, one decimal, for Box/Repo |
| per model | Worst residual | whole bp |
| per model | Error change since upload | signed bp |
| per model | Fit duration | `38 ms` |
| per model | Draft | `4 edits` in the draft tone when this app holds a draft |
| row | ● Arbitrage | count and kind `2 B`, `1 C`; `·` when none |
| row | ● Quotes | count |
| row | Excluded quotes | count |
| row | Held expiries | count of expiries whose mode is Hold |
| row | Expiries | count |
| row | ● Updated | time of the latest fit of any model |
| row | ● Uploaded | time of the latest upload |
| row | ● Attention | sentence; takes the spare width; ellipsis when cut |

A per-model column is chosen once and appears under every model's header
**(call)**. `Columns…` (`c`, artboard G) is a popup list with a checkbox per
column, `space` to show or hide, `shift+j` `shift+k` to reorder, `r` to
reset. The table changes as boxes change; there is no Apply. Column choice
and order persist.

### 5.3 Status and attention

Status is always glyph + word + age, never color alone:

| | Text | Tone | Rule |
| --- | --- | --- | --- |
| ● | `ok 2 s` | glyph quiet, text plain | last run succeeded, within three periods |
| ◐ | `stale 48 s` | attention | no run for three periods |
| ✕ | `failed` | failure | last run failed |
| ‖ | `paused` | quiet | paused by an operator |
| ○ | `off` | quiet | model not running on this underlying |

A row **needs attention** when any of these holds, in this order of
precedence **(call)**:

1. a job failed → `<Model> failed: <server's reason>` (failure tone);
2. an upload is held → `Upload held: <reason>`;
3. a job is stale → `<Model>: no new quotes for <age>`, or the server's
   reason;
4. a model's error is over its threshold → `RMSE above <n> bp`. The rule
   covers every model including Box/Repo; the threshold is a setting.

The Attention cell shows the first two reasons joined by ` · `, then
`+<n> more`. The row's tone is that of its first reason. A paused job raises
no attention; its cell reads `Paused by <who> <time>` in the quiet tone.
An ok row has no semantic color anywhere.

A failing job's Updated time is its last *successful* fit, so the column
answers "how old is what consumers have".

### 5.4 Sort, filter, group

- Default sort: attention first (by the precedence above), then name.
- `h` `l` move a column cursor; `s` sorts by that column (again to reverse,
  a third time to return to the default); `shift+s` sorts by absolute value.
  The sorted header is in the text tone with `▾` or `▴`.
- `/` focuses the filter. It matches name and long name, words in any order.
  `enter` keeps the filter and returns to the rows; `esc` restores what was
  there before. An active filter shows as a chip `"sx" ×` in the Scan bar.
- `a` toggles **Attention only** **(call)**, shown as a chip in the
  attention tone.
- `Group ▾` (`shift+p`) groups by profile or not at all **(call)**. A group
  row (24 px, raised background) reads: disclosure `▾`/`▸`, profile name,
  `<n> underlyings`, `<n> need attention` (attention tone unless zero), and
  at the right `median RMSE <n> bp · <n> jobs`. `l`/`h` or `enter` on a group
  row expand and collapse it. Within a group the sort applies.

### 5.5 Selection and verbs

`space` toggles the cursor row into the selection; `V` starts a range, as in
the VolMonitor grammar; `space` on a group row toggles all its rows. A
selected row shows `▪` in the leading column and a raised background. The
cursor row is the cursor fill plus a 1 px ring; a row can be both.

Verbs act on the selection, else the cursor row:

- `r` Run now. `p` Pause or Resume. `e` Jobs….
- These are **live controls, not drafts** **(call)**. Each opens the y/n bar
  (28 px, directly under the Scan bar, takes the keyboard): bold question,
  quiet detail, then `<Verb> y` (primary) and `Cancel n`. Examples:
  - `Pause every job on 3 underlyings?` · `DAX, CAC, SMI · 8 jobs · they
    stop fitting and uploading until resumed`
  - `Run CVI, Quartic and Box/Repo on SX5E now?`
  - More than five names: the first three, then `and 12 more`.
- `Jobs…` (artboard G) is a dialog with two sections. **Models**: one
  checkbox per model, with `running on all 3` / `was 2 of 3`; a mixed
  selection shows `–` and `space` sets it for all. **Profile**: a radio list
  of profiles with member counts, `New profile…` (`n`), rename (`r`). Under
  them a **This will** summary in the draft tone, one sentence per change
  (`Start Quartic on SMI with the settings of Major indices.`), and for a
  profile change how many resolved values change. `Apply <n> change…` opens
  the y/n bar. With nothing changed, Apply is disabled.
- `enter` opens the Cockpit on the cursor underlying (on its first running
  model, or the model of the cursor column when that is a model's column).

### 5.6 Inspector (artboard A)

A read-only right-hand pane that follows the cursor **(owner)**. `i` and the
Scan bar button toggle it; hidden, the table takes the width. Width (default
420 px) and visibility persist. Sections, each under a quiet caption:

1. Header: name (600), long name, `profile <name> · <n> expiries`,
   `Open cockpit enter`.
2. **Jobs**: per model — name, status, last run time, duration, summary
   (`14 expiries · rmse 31 bp`, `waiting for quotes`, `resid 0.9 bp`).
3. **Term structure · <model>**: a 150 px mini chart of one quantity against
   expiry on a square-root-of-time axis, segment control `ATM vol / Skew /
   RMSE`. Fit as a line, market as hollow points, points off by more than the
   threshold in the attention tone, with a one-line legend.
4. Per-expiry table: Expiry, Days, RMSE bp, Arb, Quotes, Updated.
5. **Recent**: time and one sentence per event for this underlying, newest
   first, attention and failure events in their tones.

The inspector never edits. It follows the cursor without stealing focus and
must not make cursor movement wait: show the header at once and fill the rest
when it arrives; if the cursor has moved on, drop the late answer.

### 5.7 States

- Connecting: header and placeholder rows, no numbers; the chip says so.
- Disconnected: last snapshot kept; ages keep counting so `ok` turns `stale`
  by the ordinary rule; verbs refused with a notice. See section 12.
- Filter matches nothing: `No underlying matches "<query>".` and
  `esc clears the filter`.
- No jobs: `No jobs are running on <host>.` and `Select underlyings and
  press e to choose their models.`

## 6. Cockpit (artboards B, C, D, E, H, I, J)

Purpose: understand and change one underlying's fit for one model.

### 6.1 Header (34 px; artboard H for every state)

Left, fixed: underlying picker button `SX5E ▾` (`o`, a fuzzy pick list);
model switch, a segment control of the models running here (`m` forward,
`shift+m` back); `Compare ▾` (`c`, section 7), reading `Compare · Quartic ▾`
with the model in its hue when on.

Middle: live summary `Live HH:MM:SS · RMSE <n> bp` in the quiet tone, then
any upload hold in the attention tone: `Upload held · 2 butterfly`.

Right, only when a draft exists: the **draft line** in the draft tone,
`Revert`, and `Push…`. With no draft there is nothing on the right — Push is
not shown, so it cannot look available.

`r` (Run now) and `p` (Pause/Resume) act on this underlying's active model
through the y/n bar **(call)**.

### 6.2 Panes

Three panes: left 280 px, centre flexible, right 320 px. Dividers drag;
widths persist. `tab` / `shift+tab` cycle pane focus; each pane keeps its
own cursor; the focused pane's cursor has the ring, the others keep the fill
only. `[` and `]` move the **expiry cursor** from any pane; it is one cursor
shared by the left table, the Slice, the Term marker, the arbitrage grid row
and the right pane's parameters. `esc` returns to Scan and keeps the draft.

### 6.3 Left pane: expiries and per-expiry data settings

**Expiry table** (22 px rows). Columns: Expiry; Days; Live (error, bp;
attention tone over the threshold); Draft (error under the trial, draft
tone, shown **only on rows the draft changes**); one error column per
compared model, header in that model's hue; Mode.

**Mode** **(owner)**, per expiry and per model:

| Mode | Meaning |
| --- | --- |
| `Fit` | Fitted and uploaded. |
| `Hold` | Not refitted; the last fit is kept. A `Re-anchor` setting appears beside it (what is re-anchored is a backend matter). |
| `Ignore` | Left out entirely. Its row is quiet and its error reads `–`. |
| `No upload` | Fitted and shown, left out of upload. |

`Fit` is drawn quiet, every other mode in the text tone, so the exceptions
stand out. Mode is a setting like any other: drafted, inherited through the
levels. `space` cycles it; `enter` opens its choice list.

**`<Expiry> data`**, below the table: the cursor expiry's data settings as
setting rows (section 8) — mode, strike range, max spread, min quotes, price
source, weights, max quote age are placeholders for your real list.

**Excluded quotes · <n>**, below that (artboard J): one row per excluded
quote: strike and side; reason; `×` to restore.

- By hand: `by hand · <who> <time>`, restorable.
- By a filter: names the filter and the numbers, `Max spread: 4.1 > 3.0`.
  Not restorable here; the way back is to change the filter.
- Excluded in the draft: whole row in the draft tone, `excluded in draft`.
- Restored in the draft: strike struck through, `restored in draft`.

A quote is excluded or restored from the chart (click its mark, or `x` with
the quote cursor on it) and from this list.

### 6.4 Right pane: parameters and hyperparameters

Always the active model's, for the cursor expiry (vol) or the curve
(Box/Repo). Three blocks, each under a caption.

**Parameters · <expiry>.** Columns: name; Live (quiet); Draft; Pin.
Row states (artboard J):

1. Untouched: Draft repeats Live in the text tone, so the column always
   reads as "what the trial fitted".
2. Moved by the trial, not by hand: draft tone, no mark.
3. Typed or stepped on an unpinned parameter: draft tone with `▸`. The value
   is where the **next fit only** starts; after that fit the row is state 2.
   It is not a persistent prior **(call)**.
4. Pinned live: `◆` in the text tone; held at every fit.
5. Pinned with a new draft value: value and `◆` in the draft tone.
6. Unpinned in the draft: `◇` in the draft tone; released at the next fit.

Keys: `h` `l` step by the parameter's own step (`shift` ×10); `enter` types
a value; `x` pins or unpins; `u` undoes the last edit anywhere in the draft.
A hint line under the block repeats these. Each change requests a trial;
steps within 150 ms of each other become one request **(call)**.

**Hyperparameters · <model>.** Setting rows (section 8).

**Draft against live.** A three-column table, Live and Draft: error for the
cursor expiry; error over all expiries; butterfly violations; calendar
violations; largest move against live with where (`+74 at 60%`). Under it
one sentence: `Trial fit ran on the server at 14:02:31 in 41 ms over the
14:02:09 quotes. The live calibrator is unchanged until Push.` With no draft
the block shows the Live column only and no sentence.

### 6.5 Centre

A tab bar (28 px): `Slice`, `Term`, `Arbitrage <count>`, `Metrics`; the
active tab has a 2 px primary underline; the arbitrage count is in the
attention tone when above zero. `g s`, `g t`, `g a`, `g m` switch. Tab-local
controls sit at the right of the bar. `Split` (`|`) shows two tabs one above
the other, each with its own tab picker as a `▾` button (artboard D);
`g` chords then address the focused half.

Every chart follows one **line grammar** (artboard L): live fit solid in the
text tone; draft dashed in the draft tone; a stale trial the same at 45 %
strength; a compared model solid in its hue and named at the line end; prod
dotted and quiet; a quote as a bid–ask bar with a hollow mid mark, a cross
when excluded.

**Slice** (artboard B). Sub-bar: expiry (600), `115 d · forward 5,412.3 ·
31 of 33 quotes fitted`, legend at the right. Implied vol against moneyness
(`Moneyness ▾` offers strike and delta). A dashed vertical at the forward.
Below, a residual pane (fit − mid, bp): one bar per fit per quote, side by
side, live quiet and draft in its tone; `v` toggles it. `h` `l` move a quote
cursor; the footer reads that quote for every fit drawn; `x` excludes or
restores it.

**Term** (artboard D). One quantity against expiry: market-implied where it
exists (hollow points in the market tone), live (line with dots), draft
(dashed, drawn only across the expiries it changes plus one either side), a
dashed vertical at the expiry cursor. A segment control picks the quantity:
with no comparison, the active model's parameters.

**Arbitrage** (artboard D). A grid, expiry down, moneyness across, 20 px
rows. A cell is clean `·`, near the bound `▫`, a butterfly violation `B` or
a calendar violation `C`; letters carry the meaning and sit on an
attention-tone cell. Bar: `Live | Draft` switch (`v`), the counts in words
(`2 butterfly`, `0 calendar · draft clears both`), and a legend that defines
each mark (`B butterfly: negative density`, `C calendar: total variance
falls`, `▫ within 10% of the bound`). `h j k l` move; `n` jumps to the next
violation; `enter` opens the Slice at that expiry with the quote cursor at
that moneyness. The footer reads the cursor cell's measure for live and
draft: `Mar27 · 65% · butterfly · density −0.004 · draft +0.011`.

**Metrics** (artboard C). Stacked timeseries sharing one time axis: error
(cursor expiry and all expiries), arbitrage count, any parameter. `a` adds a
metric; a range button (`Today ▾`). Upload markers `▲` on the axis; a
settings push appears as a short quiet annotation (`13:41 wing weight set to
0.50 at SX5E`). `h` `l` move a time cursor that reads every series; `enter`
travels there (section 10). It is the replay scrubber.

**Box/Repo** (artboard E). Tabs are `Curves`, `Residuals`, `Metrics`; no
Arbitrage tab. Curves: repo and box rate against expiry in two stacked
charts — implied points with ±1σ bars, gated points as crosses with the
reason written beside them, the filtered curve with its band, draft dashed,
prod dotted. The right pane's parameter table gains a `±σ` column, is grouped
by curve (`Repo`, `Box`), uses 20 px rows, scrolls, and says `7 more below`;
`s` seeds the filter from the draft. The left pane lists the implied points:
days, residual, strikes used, and a mode of `Fit` or `Ignore` only; the
settings below are those that govern implying the point; a gated point shows
its reason there **(call)**.

## 7. Comparison (artboard I) **(owner; shape is a call)**

`c` opens a popup listing the other models running on this underlying, a
checkbox each, with each one's live error and fit time. Checked ones are
compared. The active model remains the only one edited.

- Slice: one more solid curve per compared model in its hue, labelled at the
  line end; one more residual bar per quote. `d` switches the chart to
  differences from the active live fit, in vol points.
- Expiry table: one error column per compared model.
- Term: the selector offers quantities every model has (ATM vol, 25Δ skew,
  25Δ convexity, vol at fixed moneyness), one line per model.
- Arbitrage: the `Live | Draft` switch gains one entry per model.
- Metrics: one series per model for model-independent metrics.
- A compared model is drawn from its **live** fit even if it has a draft of
  its own; the popup marks it `has draft`.
- A compared model keeps its hue on every tab. Hues come from the theme's
  series tokens.
- If a compared model's fit used an older quote tick than the one on screen,
  the popup and the footer say so (`fitted 14:01:21, 48 s behind`). Do not
  silently draw it as current.
- Box/Repo is listed disabled with `not comparable with a vol model`;
  with Box/Repo active, Compare is disabled.

## 8. Settings levels (artboard J) **(owner: profiles; call: the chain)**

Every data setting and hyperparameter resolves through four levels:
`default → profile → underlying → expiry`. An underlying has exactly one
profile, so the chain is linear and a value's origin is one name.

**A setting row** has three columns: name (quiet); value; **Set at** tag,
right-aligned. The tag is the level's own name (`default`, `Indices`,
`SX5E`, `Mar27`), never "inherited", "override" or an icon: the operator
needs to know where to go to change it. Row states:

| State | Value | Tag |
| --- | --- | --- |
| Inherited from default or profile | text tone | quiet |
| Set at this underlying or expiry | text tone | text tone |
| Drafted | draft tone, then `was <live>` quiet | draft tone |
| Drafted clear | the value it falls back to, `was <old> · cleared` | the level it falls back to, draft tone |
| Drafted above the underlying | draft tone, `was <live>` | level and reach: `Indices · 29` |
| Changed underneath | as drafted, plus `△ now <value>` in the attention tone | draft tone |
| Shared by the vol models | value, then `· CVI and Quartic` quiet | as above |

**Editing.**

- `enter` edits in place, in the row, at the most specific level available:
  the expiry for per-expiry settings, the underlying otherwise.
- `shift+enter` opens the **level picker**: a popup showing the whole chain,
  most specific first, one row per level with **Set at**, **Reaches** and
  **Value** (`not set` where the level holds none). `●` marks the level in
  effect. Choosing a level puts an edit field at that level. `backspace`
  there clears that level.
- `backspace` on a row clears the value at the level it is set at, so it
  inherits.
- Editors by kind: a number field with its unit beside it; a choice list
  (`Mid ▾`); a toggle. A value that fails validation stays in the field with
  a failure-tone border and the allowed range beside it (`0 to 20 vol pts`);
  it never enters the draft; `esc` restores.

**Reach.** "Reaches" is the number of underlyings whose resolved value would
change: the members of that level that do not set the value at a more
specific level. It is counted whether or not the level currently sets the
value. The same number appears in the tag, the draft line and the Push
question. A build that shows `0` for a profile edit of a key the profile did
not yet set has this wrong.

An edit above underlying level is part of the draft it was made in and is
not shown in any other underlying's Cockpit before Push **(call)**.

Profiles are created, renamed and assigned in the Scan's `Jobs…` dialog; a
dedicated profile editor is out of scope.

## 9. Draft, trial, push (artboard H)

### 9.1 Rules

- A draft belongs to (underlying, model). It survives leaving the Cockpit,
  switching model, and restarting the app (stored with the session). A
  restored draft requests a fresh trial.
- Any edit creates or extends the draft and requests a trial. A newer request
  supersedes an older one; only the latest answer is shown.
- **A live trial follows the quotes** **(call)**: while a draft exists, the
  trial is re-requested whenever a new live fit of that underlying and model
  arrives (coalesced, latest wins), so live and draft are always drawn over
  the same quotes. A trial older than the live fit on screen is stale.
- **Push is available only when the current trial has answered and
  succeeded.**
- `u` undoes one edit without asking. `Revert` (`shift+r`) discards the
  draft after a y/n.
- If live settings change underneath a draft, the affected edits are marked
  `△` and Push asks again naming them.
- Edits are accepted while disconnected; trials wait.
- A draft that edits a quote-side setting shared by the vol models says so,
  and its trial covers both models.

### 9.2 The draft line, state by state

Row numbers match artboard H.

| # | State | Draft line (draft tone unless noted) | Push |
| --- | --- | --- | --- |
| 1 | No draft | *(nothing)* | not shown |
| 2 | First trial out | `Draft · 1 edit · trial running` | disabled |
| 3 | Trial current | `Draft · 4 edits · trial 14:02:31 · RMSE 17 bp · no arbitrage` | **primary** |
| 4 | Newer trial out | `Draft · 5 edits · trial running` + quiet `showing 14:02:31, stale`; previous curve at 45 % | disabled |
| 5 | Trial failed | failure tone: `Draft · 5 edits · trial failed: <server's reason>` | disabled |
| 6 | Edit above underlying | `Draft · 2 edits · 1 at Major indices, reaches 29 underlyings · trial …` | primary |
| 7 | Shared setting | `Draft · 3 edits · affects CVI and Quartic · trial … · RMSE 17 bp · 21 bp` | primary |
| 8 | Changed underneath | as 3, plus attention tone `1 changed underneath` | primary |
| 9 | Disconnected | `Draft · 4 edits · trial pending · disconnected` | disabled |
| 16 | Replay | `Draft on the 09:02:14 quotes · 2 edits · RMSE 22 bp · no arbitrage` | shown disabled; `Carry draft to live` beside it |

Arbitrage in the line: `no arbitrage`, or `2 butterfly`, `1 calendar` in the
attention tone. A disabled Push shows why on hover and when its key is
pressed, as a notice: `Push is waiting for the trial`, `Push refused: trial
failed`, `not connected`, `not available in replay`.

### 9.3 Confirmations (y/n bar under the header)

| # | Question (600) | Detail |
| --- | --- | --- |
| 10 | `Push 4 edits to SX5E · CVI?` | `3 at SX5E · 1 at Mar27 · trial RMSE 17 bp, no arbitrage` |
| 11 | `Push 2 edits to CVI on 29 underlyings?` | attention tone: `Wing weight 0.50 → 0.25 at Major indices reaches the 29 that do not set it · 1 at SX5E · trial covers SX5E only` |
| 12 | `Push 4 edits to SX5E · CVI? 1 changed underneath` | attention tone: `Max spread is now 4.0 (was 3.0 when you edited) · your 5.0 replaces it`; button `Push anyway` |
| 15 | `Discard 4 edits to SX5E · CVI?` | `The live calibrator is unchanged`; button `Discard` in the failure tone |
| 17 | `Carry 2 edits to live, replacing the live draft of 3 edits?` | attention tone, one clause per setting that moved since the replay instant |

With reach above one underlying the question itself changes (row 11) and the
widest level leads; it is the count that level reaches.

### 9.4 Outcomes

- Acknowledged (13): notice `Pushed 4 edits to SX5E · CVI at 14:02:44`, a
  few seconds; the draft clears; the live summary reads `… · next fit
  pending` until the next live fit arrives.
- Refused (14): failure-tone notice `Push refused: <server's reason>`, until
  dismissed; the draft is kept exactly as it was.

## 10. Replay (artboards C, K)

- **Entering.** The as-of control (`t`); `enter` on a time in Metrics; or
  stepping from anywhere: `,` `.` one fit back or forward, `<` `>` one
  upload back or forward.
- **Stepping has a subject** **(call)**: one underlying and model — the
  Cockpit's, or in Scan the cursor row and the model of the cursor column
  (its first running model otherwise). The whole app moves to that instant.
- **The as-of control** is a popup under the toolbar button: a time field
  (`HH:MM` or `HH:MM:SS`), a day button, `stored since <time>`; presets
  `Live`, `1 minute ago`, `1 hour ago`, `Open`; then `Uploads · <underlying>
  · <model>` listing upload times with their error. `enter` goes, `esc`
  stays. A time with nothing stored: `Nothing is stored at 07:30:00.` /
  `Nearest is 08:00:00. enter goes there.` The app does not move until a
  time is accepted and never lands on a time other than the one it names.
- **In replay the whole app** — Scan and Cockpit — shows quotes, fits,
  settings, job states, attention and metrics as they were at that instant
  **(owner)**. It says so in three places: the as-of button (attention
  tone), the **replay stripe** under the toolbar (`Replay` · `Everything is
  shown as it was at 09:02:14 today.` · stepping keys · `Back to live
  shift+t`), and the footer's right side (`Replay 09:02:14 · push is off`).
  Ages count from the as-of time. Column headers that say `Live` say `Then`.
- **Live controls are off.** Run, Pause, Jobs and Push are drawn disabled and
  refused with the notice `<Verb> is not available in replay`.
- **Drafting works** **(owner)**: trials run against the past snapshot. There
  is one replay draft per underlying and model, separate from the live one.
  Moving as-of keeps it and requests a trial at the new instant. Returning to
  live without carrying keeps it for the next replay; Revert discards it.
- **Carry draft to live**: returns to live, applies the replay draft's edits
  over the current settings as the live draft, and requests a trial on
  current quotes. Settings that changed since the replay instant are listed
  first (row 17); if a live draft exists the question asks to replace it.
  The right pane explains this in two sentences while in replay (artboard C).

## 11. Keys

Global (outside a text field): `1` Scan, `2` Cockpit, `t` as-of…, `shift+t`
back to live, `,` `.` one fit, `<` `>` one upload, the shell's palette key.

| Scan | |
| --- | --- |
| `j` `k`, `g g`, `G` | move |
| `h` `l` | column cursor |
| `enter` | open cockpit |
| `space`, `V` | select, range |
| `r` `p` `e` | run now, pause/resume, jobs… |
| `s`, `shift+s` | sort, sort by absolute value |
| `/`, `a` | filter, attention only |
| `shift+p` | group by profile |
| `c`, `i` | columns…, inspector |

| Cockpit | |
| --- | --- |
| `tab`, `shift+tab` | next, previous pane |
| `j` `k` | move in the pane |
| `[` `]` | expiry cursor |
| `o`, `m` / `shift+m`, `c` | underlying…, model, compare… |
| `g s` `g t` `g a` `g m`, `\|` | centre tab, split |
| `enter`, `shift+enter`, `backspace` | edit, pick level…, clear to inherit |
| `space` | cycle mode (expiry table) |
| `h` `l`, `shift` | step a parameter ×1, ×10 (right pane) |
| `x` | pin (right pane); exclude quote (Slice, exclusion list) |
| `s` | seed the filter from the draft (Box/Repo) |
| `u`, `shift+r`, `mod+enter` | undo, revert, push… |
| `r`, `p` | run now, pause/resume this job |
| `esc` | back to Scan |

| Centre tab | |
| --- | --- |
| Slice | `h` `l` quote cursor, `x` exclude, `v` residuals, `d` differences |
| Arbitrage | `h j k l` move, `n` next violation, `v` live/draft, `enter` open slice here |
| Metrics | `h` `l` time cursor, `enter` travel, `a` add metric… |

y/n bar: `y` confirm, `n` or `esc` cancel; nothing else is live while it is
open. Popups: `j` `k`, `space` or `enter`, `esc` closes and returns focus to
what opened it. Where a key collides with your shell's bindings, keep the
intent and say what you changed.

## 12. Connection (artboard K)

| State | Server chip | Behavior |
| --- | --- | --- |
| Connecting | `<host> · connecting…` quiet | Scan placeholder rows; as-of button disabled `Live –:–:–` |
| Connected | `<host> · connected · <n> jobs` quiet | normal |
| Disconnected | failure tone `✕ <host> · disconnected 14:03:02 · retrying in 4 s`, `Retry now` | last snapshot kept; ages keep counting; as-of button reads `Last seen 14:03:02` in the attention tone; Run, Pause, Jobs, Push and replay refused with `not connected`; edits still accepted |

On reconnect the snapshot is replaced whole; no notice unless a draft's
settings changed underneath. The UI thread never waits on the server: every
request is answered, refused, or superseded, and a pane waiting on an answer
shows what it had, marked as such.

## 13. Visual language (artboard L)

**Tones.** Four carry meaning: **draft**, **attention**, **failure**, and a
**compared model's hue**. Everything else is text or quiet. Each tone always
travels with a word or glyph, so the screen reads without color. Draft is
one tone in every pane and nothing else is ever that tone. Read tones from
the theme (nearest gpui-component tokens: `background`, `secondary`,
`border`, `input`, `foreground`, `muted_foreground`, `list_active` with a
`primary` ring, `primary`, `info` for draft, `warning`, `danger`, `chart_n`
for market and compared models). No literal colors in code.

**Glyphs.** `●` ok, `◐` stale, `✕` failed, `‖` paused, `○` off; `·` zero or
clean, `–` no value; `▫` near bound, `B` butterfly, `C` calendar; `◆` pinned,
`◇` unpinned; `▸` start value; `△` changed underneath; `▪` selected; `▲`
upload; `×` excluded / restore; `▾` `▸` disclosure.

**Sizes** (px at a 16 px rem; use the rem scale): toolbar 30; stripe,
sub-bar, footer 24; Scan bar 32; Cockpit header 34; y/n bar and tab bar 28;
Scan, popup and group rows 24; pane rows 22; dense rows and column headers
20; buttons, fields, segments 20; pane padding 12; column gap 8; radius 4
(controls), 6 (popups), 3 (cursor). Text 12, labels and numerals 11, keys
10. Weight 600 only for the underlying's name, a y/n question, and the
primary button.

**Numbers.** Monospace, tabular figures, right-aligned in tables. Vol error
whole bp with the unit in the header; curve residual one decimal; vol two
decimals; parameters to their step's decimals with a true minus `−`; changes
always signed; counts with grouped thousands and `·` for zero; clock
`HH:MM:SS` 24 h in the app clock's zone, another day as `Tue 16:30`; ages in
one unit (`2 s`, `48 s`, `3 min`, `2 h`); durations `38 ms`, `1.4 s`.
A changed value reads `0.25 was 0.50`; an arrow is used only inside a
sentence.

**Words.** Sentence case. Buttons are verbs and name their object where it
is not obvious; a button that opens something ends in `…`. Errors say what
happened and, where there is one, what to do. No "Are you sure?", no "OK".

## 14. What the UI needs from the server

A checklist for your backend, not a protocol. If something here is missing,
that is a finding to report, not something to fake in the UI.

- **Universe**: underlyings with long names and profile; per job: state,
  last successful fit time, age, duration, headline error, worst residual,
  failure reason; per underlying: arbitrage counts by kind, quote and
  exclusion counts, held expiries, last upload time, upload hold and its
  reason, attention reasons in order; recent events. Pushed as updates.
- **Underlying detail at an as-of**: expiries; quotes with bid, ask, mid and
  exclusion reason (by hand with who and when, or by which filter and the
  numbers); per model: parameters with pin state and step, fitted curve,
  residuals per quote, arbitrage grid with the measure per cell, **the quote
  tick the fit used**; resolved settings with the level each is set at and
  the value at every level; per setting its kind, unit, range, step, choices,
  whether it is per-expiry, and whether it is shared across vol models;
  **reach counts** per level.
- **History** for an underlying and model over a range: every metric the
  Metrics tab can show, upload times, settings pushes with a sentence each.
  The nearest stored time when one is asked for that is not stored.
- **Trial**: (underlying, model, as-of, draft) → result of the same shape as
  a fit, or a failure with a sentence. Published nowhere.
- **Push**: → acknowledged, or refused with a sentence, or refused because
  settings changed, naming which.
- **Controls**: run now, pause, resume, set models, set profile, create and
  rename profile → acknowledged or refused with a sentence.

Two facts worth getting right because the UI shows them:

- A fit and the quotes on screen can be from different ticks (a stale or
  failed job; two models on different schedules). The UI must be able to
  tell, and says so rather than drawing a residual against a quote the fit
  never saw.
- A typed value on an unpinned parameter is a one-shot starting point, not a
  standing prior. If your calibrator treats it as persistent, tell the owner:
  the `▸` mark and its wording would then be wrong.

## 15. Migrating the fork

You have a working app and a different UX. Do this in order.

### 15.1 Inventory first, change nothing

Walk this document section by section against your build and produce one
table: **section · what the fork does today · matches / differs / missing ·
what changing it touches**. Include screenshots or text sketches of your
current Scan and Cockpit. Give the table to the owner before you change
code. They have said they do not like the fork's UX; the table tells both of
you how far apart the two are, and lets them tell you which differences they
actually care about.

While you inventory, collect:

- your real model list, parameter names, hyperparameters and data settings,
  with kinds and units — they replace every invented name here;
- anything your backend cannot supply from section 14;
- anything in this document your real calibrator makes impossible or wrong.

### 15.2 What is fixed and what bends

Fixed (the design): the seven ideas in section 2; two fixed pages; the three
Cockpit panes and what each is for; one shared context; draft → trial →
confirmed push; levels with Set at tags and reach; replay as a whole-app
state; the status vocabulary; the tone budget; keyboard parity; the wording
patterns.

Bends (your reality): names and counts of models, parameters, settings;
which columns exist; thresholds; exact keys where your shell already uses
one; pane default widths; how the chrome is assembled; crate and module
layout; anything about the wire.

Do not port a different client vocabulary or simulator into the fork for its
own sake. If your backend already answers what section 14 lists, keep it.

### 15.3 Order of work

Each step leaves the app working and is reviewable on its own.

1. **Shared context.** If each pane or view holds its own underlying, model,
   expiry, time or copy of a value, fix that first: one model owns as-of,
   connection, the universe snapshot and the Cockpit context (underlying,
   active model, compared models, expiry cursor, centre tab or split, draft,
   last trial). Everything else is hard without it and easy with it.
2. **Visual language.** Tones, glyphs, sizes, number formats, line grammar
   (section 13). Cheap, global, and it makes every later step look right.
   Remove color that carries no meaning.
3. **Chrome.** Toolbar, page switch, server chip, as-of button, footer key
   list, y/n bar, notices.
4. **Scan.** Status cells, the attention sentence and default sort, then
   columns, filter, grouping, selection and verbs, then the inspector.
5. **Cockpit frame.** Header, three panes, focus, the shared expiry cursor.
6. **Draft line and its states** (section 9), including every refusal.
7. **Settings levels**: setting rows, tags, in-place editing, the level
   picker, reach.
8. **Centre tabs**: Slice, then Term, Arbitrage, Metrics, Split.
9. **Replay**, then **comparison**, then **Box/Repo**.

### 15.4 Departures to look for

You know your build; this document's author does not. These are the common
ways a calibrator UI ends up unlike this one. Where you find one, the right
column is the replacement.

| If the fork has… | Replace with |
| --- | --- |
| Status shown by color or icon alone | glyph + word + age (5.3) |
| A flag with no reason beside it | the attention sentence (5.3) |
| Colored cells, badges or stripes on healthy rows | no tone unless something is wrong (13) |
| An Apply or Save button per field or per form | one draft per underlying and model, trial on every edit (9) |
| Settings edited in a modal dialog or separate page | in the row, in place (8) |
| "Inherited" / "overridden" badges | the level's name as the Set at tag (8) |
| Edits that reach the calibrator as they are made | draft, trial, confirmed Push (9) |
| A Push that is enabled with no trial, a stale one, or a failed one | 9.1, 9.2 |
| "Are you sure?" confirmations | the question names count, target, levels, reach (9.3) |
| A profile or default edit with no count of what it reaches | reach in the tag, the line and the question (8) |
| Panes that each pick their own underlying, expiry or time | one context (2, 6.2) |
| Dockable, floating or tiled panels | two fixed pages, three fixed panes |
| A history view separate from the live screens | replay: the same screens, rewound (10) |
| A past view that could be mistaken for live | stripe, as-of button, footer (10) |
| Live and trial fits drawn alike, or in arbitrary colors | the line grammar (6.5, 13) |
| One model per screen, compared by switching | Compare (7) |
| Toasts for things that persist | the state is written where it lives; a notice only for an event |
| Actions reachable only by pointer, or keys listed nowhere | key + control for each; footer list (4, 11) |
| Spinners that block a pane | keep what was there, marked stale (9.2 row 4, 12) |

### 15.5 Acceptance walks

The migration is done when each of these can be performed with the keyboard
alone and the screen reads as described.

1. **Find the problem.** Open the app on a universe of a few thousand. The
   rows needing attention are at the top, each with a sentence. Everything
   below them is two greys. `a` leaves only those rows.
2. **Understand it.** Cursor to a held row. The inspector shows which
   expiries are off without leaving Scan. `enter`; the Cockpit opens on that
   underlying with the worst expiry reachable by `]`; the Arbitrage tab
   carries the violation count; `n` then `enter` lands on the Slice at the
   violating strike.
3. **Try a fix.** Widen the strike range on that expiry and step a
   parameter. The header counts the edits and says `trial running`, then
   gives the trial's time and error. Left table, chart, residuals, right pane
   and the "Draft against live" block all show the draft in one tone. The
   Scan row for this underlying is unchanged.
4. **Push it.** `mod+enter`. The bar names the count, the target and the
   levels. `y`. A notice confirms; the draft tone is gone from every pane.
5. **Reach.** Edit a hyperparameter at profile level through the level
   picker. Tag, draft line and Push question all give the same number of
   underlyings, and it is not zero.
6. **Go back.** `t`, pick the open. Stripe, as-of button and footer all say
   replay; Scan is rewound too; `p` is refused in words. Draft a change; the
   line says which quotes it is on; Push is disabled. Carry it to live; the
   question lists what moved since.
7. **Compare.** `c`, check Quartic. A second curve in its own hue, named at
   its end; a second residual bar; an extra column in the expiry table.
   `d` shows differences.
8. **Lose the server.** Kill the connection. The chip says when; ages go
   stale on their own; an edit is accepted and the line reads `trial pending
   · disconnected`; Push says `not connected`. Nothing freezes.
9. **Unplug the colors.** View the app in grayscale. Every state above is
   still legible from words and glyphs.

### 15.6 Ask, do not guess

Bring these to the owner rather than deciding:

- anything marked **(owner)** that your build contradicts;
- a real setting or model that does not fit the level chain or the mode list;
- section 14 items your backend cannot supply;
- the open points below.

## 16. Open points for the owner

- Quote-side settings (strike range, spread and age filters, exclusions) are
  assumed shared by an underlying's vol models, so Compare always shows fits
  to the same quotes; mode and hyperparameters are per model. Confirm
  against the real calibrator.
- Push and upload are treated as different acts, with the calibrator able to
  hold an upload. Confirm.
- One profile per underlying. Confirm, or say whether an underlying needs
  settings from more than one group.
- Whether profile- and default-level edits belong in the Cockpit at all, or
  only in a dedicated place.
- Whether a typed value on an unpinned parameter should instead persist as a
  prior. If so it needs its own mark and a way to clear it.
