# Varos from the shell

`varos` is on PATH (`vectorcraft-cli` is the same program). Run `varos --help` once: it has a
quick-start example that works as printed, and every option.

## Two ways to run steps

- **Without the app** (fast, nothing on screen): `varos run --commands steps.json --export out.png`
- **Inside the open app**, where the person watches the agent work and can undo each step:
  `varos run --live --as "<your name>" ...`. If Varos is not open it runs without the app and says
  so in the first line it prints (`"live": false`).

`steps.json` is a JSON array of `{"command": ID, "params": {...}}`.

## Rules that save time

- Find a command: `varos commands --search TEXT --ids`. Do not print the whole catalogue (455 KB).
  `"enabled": false` with "no document open" there only means the catalogue was printed without a
  document; the command works inside a run.
- Paint and transform commands act on the selection; a newly created object is selected.
- New shapes get a 1 pt black stroke. Remove it with `paint.setStroke {"none": true}`.
- Coordinates are points, y down, origin at the first artboard's top-left.
- Look at your result before reporting: export a PNG and read it.

## Keep the artwork editable (Appearance)

Build a look on ONE object with its appearance stack. Do not stack duplicated shapes for an
outline, a shadow or a 3D side, and do not turn text into outlines: the person must be able to
retype the word and have the whole look follow.

- `appearance.addFill` / `appearance.addStroke`: the new item lands on top; index 0 is the bottom.
  They return null, so count the indexes yourself.
- `appearance.setItem {index, color | swatch, weight}`, `stroke.set {item, join, cap}`,
  `appearance.moveItem {from, to}`.
- `effect.apply {effect, item, params}` puts a live effect on one item (`item: null` is the whole
  object). Proven: `distort.transform {moveH, moveV, copies}` for a hard shadow or 3D depth,
  `path.offsetPath {offset, joins}` for a halo, `warp.arc {bend}`, `warp.arch {bend}`.
- A live dot or texture fill, also inside live text: `object.pattern.make {name, edit: false,
  tileType: "brickByRow", width, height}`, then `edit.clear`, then `appearance.setItem {index,
  swatch: name}`.
- A lettering stack, top to bottom: pattern fill, face fill, outline stroke, depth fill with
  transform copies, depth stroke with the same transform. A thick stroke closes small counters,
  so keep strokes modest.
- Starting state the indexes depend on: a new text has no items; a new path has fill 0 and
  stroke 1.
- `effect.list` returns the whole effect catalogue (63 KB): save it to a file once and search it.
- Check it is live: `text.setText {text}` on the selection, export, and look.

## Working in the person's open document

- `varos boards` lists the open documents (id, title, path, unsaved changes, which is in front).
- The document is never guessed. Give `--in FILE`, or `--board ID`, or make one in the first step
  (`file.new`, `document.open`).
- A live run never touches the person's selection, tool, view or tab.
- It never writes over an existing file: give each export a new name.
- Do not edit a file on disk while it is open in Varos (the app would overwrite it on the next
  save). Use `--live --in FILE` instead.
- Start a NEW document unless the person asked you to change theirs.

## Other commands

`varos convert IN OUT` (any readable format to any writable one), `varos info FILE` (JSON summary),
`varos pages FILE`.
